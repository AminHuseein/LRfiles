//! Application behaviour: navigation, file operations, menus, search,
//! clipboard, properties and language/theme switching.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gio::prelude::*;
use gtk::prelude::*;
use gtk::{glib, Align, Orientation};

use crate::app::{entry_at, App, ClipboardData, Tab, UndoAction};
use crate::config::ThemeMode;
use crate::dialogs;
use crate::fsops;
use crate::i18n::{self, t, Lang, Msg};
use crate::model::{self, Entry, Location, SortKey, ViewMode};
use crate::popup::Popup;

pub fn entry_key(e: &Entry) -> String {
    match &e.path {
        Some(p) => p.to_string_lossy().to_string(),
        None => e.file.uri().to_string(),
    }
}

#[derive(Clone, Debug)]
pub struct PlanItem {
    pub src: PathBuf,
    pub dst: PathBuf,
    pub name: String,
    pub replace: bool,
    pub cut: bool,
}

struct PasteProgress {
    current: String,
    done: usize,
    total: usize,
    /// True while item byte sizes are being calculated for the progress bar.
    preparing: bool,
    /// Total number of bytes to copy/move (0 for empty files/folders).
    total_bytes: u64,
    /// Bytes belonging to fully completed items.
    committed_bytes: u64,
    /// Value of the shared transferred-bytes counter when the current item started.
    item_base: u64,
    /// Precomputed byte size of the current item (used to clamp the counter).
    item_size: u64,
    finished: bool,
    canceled: bool,
    errors: Vec<String>,
    done_paths: Vec<PathBuf>,
    done_pairs: Vec<(PathBuf, PathBuf)>,
    replaced: bool,
}

/// Size in bytes of a top-level item for copy/move progress. Symlinks copy no
/// data, files use their length and folders are summed recursively.
fn copy_progress_bytes(path: &Path, cancel: &AtomicBool) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        0
    } else if meta.is_dir() {
        model::tree_stats(path, cancel).2
    } else {
        meta.len()
    }
}

/// Compute the progress bar fraction and whole percentage for a paste job.
fn compute_paste_progress(
    bytes_now: u64,
    total_bytes: u64,
    committed_bytes: u64,
    item_base: u64,
    item_size: u64,
    done_items: usize,
    total_items: usize,
) -> (f64, u32) {
    let fraction = if total_bytes > 0 {
        let delta = bytes_now.saturating_sub(item_base).min(item_size);
        let bytes = committed_bytes.saturating_add(delta).min(total_bytes);
        bytes as f64 / total_bytes as f64
    } else if total_items > 0 {
        done_items.min(total_items) as f64 / total_items as f64
    } else {
        1.0
    };
    let fraction = fraction.clamp(0.0, 1.0);
    let pct = ((fraction * 100.0).floor() as u32).min(100);
    (fraction, pct)
}

impl App {
    // ------------------------------------------------------------------
    // Small helpers
    // ------------------------------------------------------------------

    /// Run `f` with the `syncing` guard raised, restoring the previous value.
    fn synced<F: FnOnce()>(&self, f: F) {
        let prev = self.syncing.get();
        self.syncing.set(true);
        f();
        self.syncing.set(prev);
    }

    pub(crate) fn parent_win(&self) -> Option<gtk::Window> {
        self.window.borrow().clone().map(|w| w.upcast::<gtk::Window>())
    }

    pub fn error_message(&self, title: &str, body: &str) {
        let lang = self.lang();
        if let Some(win) = self.parent_win() {
            dialogs::message(&win, lang, self.dark(), self.amoled(), title, body);
        } else {
            eprintln!("{title}: {body}");
        }
    }

    pub fn show_error(&self, msg: Msg, detail: Option<String>) {
        let lang = self.lang();
        let mut body = t(lang, msg).to_string();
        if let Some(d) = detail {
            let d = d.trim();
            if !d.is_empty() {
                body.push('\n');
                body.push_str(d);
            }
        }
        self.error_message(t(lang, Msg::ErrTitle), &body);
    }

    pub fn refresh_buttons(&self) {
        self.update_buttons();
    }

    pub(crate) fn remember_popup(&self, p: &Rc<Popup>) {
        if let Some(old) = self.last_popup.borrow_mut().take() {
            old.popdown();
        }
        *self.last_popup.borrow_mut() = Some(p.popover.clone());
        *self.last_popup_root.borrow_mut() = Some(Rc::downgrade(p));
    }

    /// Dismiss whichever popup menu is currently open.
    pub fn close_popups(&self) {
        if let Some(p) = self.last_popup.borrow_mut().take() {
            p.popdown();
        }
    }

    fn scroll_top(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let view = self.state.borrow().cfg.view_mode();
        let scroll = match view {
            ViewMode::Details => &ui.details_scroll,
            ViewMode::Icons => &ui.icons_scroll,
            ViewMode::List => &ui.list_scroll,
        };
        let adj = scroll.vadjustment();
        adj.set_value(adj.lower());
    }

    pub fn selected_entries(&self) -> Vec<Entry> {
        let Some(ui) = self.ui.borrow().clone() else {
            return Vec::new();
        };
        let n = ui.sorted.n_items();
        let mut out = Vec::new();
        for i in 0..n {
            if ui.selection.is_selected(i) {
                if let Some(e) = entry_at(&ui.selection, i) {
                    out.push(e);
                }
            }
        }
        out
    }

    pub fn selected_local_paths(&self) -> Vec<PathBuf> {
        self.selected_entries()
            .into_iter()
            .filter_map(|e| e.path)
            .collect()
    }

    fn selected_keys(&self) -> Vec<String> {
        self.selected_entries().iter().map(entry_key).collect()
    }

    pub fn selected_count(&self) -> usize {
        let Some(ui) = self.ui.borrow().clone() else {
            return 0;
        };
        let n = ui.sorted.n_items();
        let mut c = 0;
        for i in 0..n {
            if ui.selection.is_selected(i) {
                c += 1;
            }
        }
        c
    }

    pub fn clear_selection(&self) {
        if let Some(ui) = self.ui.borrow().clone() {
            ui.selection.unselect_all();
        }
        self.typeahead.borrow_mut().buffer.clear();
    }

    /// Select entries whose key (path string or trash URI) matches.
    pub fn select_keys(&self, keys: &[String]) -> usize {
        self.typeahead.borrow_mut().buffer.clear();
        let Some(ui) = self.ui.borrow().clone() else {
            return 0;
        };
        ui.selection.unselect_all();
        let mut count = 0;
        let n = ui.sorted.n_items();
        for i in 0..n {
            if let Some(e) = entry_at(&ui.selection, i) {
                if keys.iter().any(|k| *k == entry_key(&e)) {
                    if ui.selection.select_item(i, false) {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// Select displayed entries by file name. Returns how many were selected.
    pub fn select_names(&self, names: &[&str]) -> usize {
        self.typeahead.borrow_mut().buffer.clear();
        let Some(ui) = self.ui.borrow().clone() else {
            return 0;
        };
        ui.selection.unselect_all();
        let mut count = 0;
        let n = ui.sorted.n_items();
        for i in 0..n {
            if let Some(e) = entry_at(&ui.selection, i) {
                if names.iter().any(|n| *n == e.name) && ui.selection.select_item(i, false) {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn select_all_entries(&self) {
        self.typeahead.borrow_mut().buffer.clear();
        if let Some(ui) = self.ui.borrow().clone() {
            ui.selection.select_all();
        }
    }

    pub fn select_none_entries(&self) {
        self.clear_selection();
    }

    /// Select every unselected item and deselect every selected one.
    pub fn invert_selection(&self) {
        self.typeahead.borrow_mut().buffer.clear();
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let n = ui.sorted.n_items();
        for i in 0..n {
            if ui.selection.is_selected(i) {
                ui.selection.unselect_item(i);
            } else {
                ui.selection.select_item(i, false);
            }
        }
    }

    /// Give keyboard focus back to the active file view.
    pub(crate) fn focus_file_view(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        if matches!(self.current_location(), Location::ThisPc) {
            return;
        }
        if ui.file_stack.visible_child_name().as_deref() != Some("files") {
            return;
        }
        match self.current_view_mode() {
            ViewMode::Details => {
                let _ = ui.details_view.grab_focus();
            }
            ViewMode::Icons => {
                let _ = ui.icons_view.grab_focus();
            }
            ViewMode::List => {
                let _ = ui.list_view.grab_focus();
            }
        }
    }

    /// Clicking the empty area of a view clears the selection and refocuses it.
    pub(crate) fn handle_blank_area_click(&self) {
        self.clear_selection();
        self.focus_file_view();
    }

    /// Scroll the active view roughly to the item at `pos` (GTK 4.10 does not
    /// expose GtkListView/ColumnView scroll_to yet).
    fn scroll_index_into_view(&self, pos: u32) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let adjust = |adj: &gtk::Adjustment, y: f64, item_h: f64| {
            let page = adj.page_size();
            if page <= 0.0 {
                return;
            }
            let val = adj.value();
            if y < val {
                adj.set_value(y.max(adj.lower()));
            } else if y + item_h > val + page {
                adj.set_value((y + item_h - page).min(adj.upper() - page).max(adj.lower()));
            }
        };
        match self.current_view_mode() {
            ViewMode::Details => {
                adjust(&ui.details_scroll.vadjustment(), pos as f64 * 31.0, 31.0);
            }
            ViewMode::List => {
                adjust(&ui.list_scroll.vadjustment(), pos as f64 * 30.0, 30.0);
            }
            ViewMode::Icons => {
                let width = ui.icons_view.width().max(1) as f64;
                let cols = (width / 124.0).floor().max(1.0);
                let row = (pos as f64 / cols).floor();
                adjust(&ui.icons_scroll.vadjustment(), row * 104.0, 104.0);
            }
        }
    }

    /// Type-ahead: typing letters selects the next item whose displayed name
    /// starts with the typed prefix. Repeating one letter cycles matches.
    pub(crate) fn typeahead_select(&self, ch: char) -> bool {
        if matches!(self.current_location(), Location::ThisPc) {
            return false;
        }
        let Some(ui) = self.ui.borrow().clone() else {
            return false;
        };
        let n = ui.sorted.n_items();
        if n == 0 {
            return false;
        }
        let now = Instant::now();
        let (raw_prefix, cycling) = {
            let mut ta = self.typeahead.borrow_mut();
            if ta.buffer.is_empty()
                || now.duration_since(ta.last) > Duration::from_millis(1200)
            {
                ta.buffer.clear();
            }
            ta.buffer.push(ch);
            ta.last = now;
            let raw = ta.buffer.clone();
            let mut chars = raw.chars();
            let first = chars.next();
            let cycling = raw.chars().count() > 1 && chars.all(|c| Some(c) == first);
            (raw, cycling)
        };
        let entries: Vec<Entry> = (0..n)
            .filter_map(|i| entry_at(&ui.selection, i))
            .collect();
        let find = |lower_prefix: &str, start: usize| -> Option<u32> {
            for step in 0..n as usize {
                let idx = (start + step) % n as usize;
                let Some(e) = entries.get(idx) else {
                    continue;
                };
                let shown = self.display_name(e).to_lowercase();
                let raw = e.name.to_lowercase();
                if shown.starts_with(lower_prefix) || raw.starts_with(lower_prefix) {
                    return Some(idx as u32);
                }
            }
            None
        };
        let single = ch.to_lowercase().to_string();
        let (mut needle, start) = if cycling {
            let start = (0..n as usize)
                .find(|&i| ui.selection.is_selected(i as u32))
                .map(|i| i + 1)
                .unwrap_or(0);
            (single.clone(), start)
        } else {
            (raw_prefix.to_lowercase(), 0)
        };
        let mut found = find(&needle, start);
        // If extending the old prefix matches nothing, treat this key as the
        // start of a fresh search — so typing "s" right after "k" jumps to an
        // s-item instead of staying stuck on "ks".
        if found.is_none() && !cycling && raw_prefix.chars().count() > 1 {
            needle = single.clone();
            found = find(&needle, 0);
            if found.is_some() {
                self.typeahead.borrow_mut().buffer = ch.to_string();
            }
        }
        let Some(pos) = found else {
            return false;
        };
        ui.selection.select_item(pos, true);
        self.scroll_index_into_view(pos);
        self.focus_file_view();
        true
    }

    /// Window-level capture key handler for Escape (clear selection) and
    /// type-ahead. Returns Stop when the key was consumed.
    pub(crate) fn handle_window_key(
        &self,
        key: gtk::gdk::Key,
        mods: gtk::gdk::ModifierType,
    ) -> glib::Propagation {
        use gtk::gdk;
        if key == gdk::Key::Escape && mods.is_empty() {
            if self.has_focused_text_input() || self.rename_state.borrow().is_some() {
                return glib::Propagation::Proceed;
            }
            if self
                .last_popup
                .borrow()
                .as_ref()
                .map(|p| p.is_visible())
                .unwrap_or(false)
            {
                return glib::Propagation::Proceed;
            }
            if self.selected_count() > 0 {
                self.clear_selection();
                self.focus_file_view();
                return glib::Propagation::Stop;
            }
            return glib::Propagation::Proceed;
        }
        if key == gdk::Key::space {
            return glib::Propagation::Proceed;
        }
        let blocked = gdk::ModifierType::CONTROL_MASK
            | gdk::ModifierType::ALT_MASK
            | gdk::ModifierType::SUPER_MASK
            | gdk::ModifierType::META_MASK;
        if mods.intersects(blocked) {
            return glib::Propagation::Proceed;
        }
        if self.has_focused_text_input() {
            return glib::Propagation::Proceed;
        }
        let Some(ui) = self.ui.borrow().clone() else {
            return glib::Propagation::Proceed;
        };
        if !ui.window.is_active() {
            return glib::Propagation::Proceed;
        }
        if self.quicklook.borrow().is_some() {
            return glib::Propagation::Proceed;
        }
        if self
            .last_popup
            .borrow()
            .as_ref()
            .map(|p| p.is_visible())
            .unwrap_or(false)
        {
            return glib::Propagation::Proceed;
        }
        if matches!(self.current_location(), Location::ThisPc) {
            return glib::Propagation::Proceed;
        }
        let Some(ch) = key.to_unicode() else {
            return glib::Propagation::Proceed;
        };
        if ch.is_control() || ch.is_whitespace() {
            return glib::Propagation::Proceed;
        }
        self.typeahead_select(ch);
        glib::Propagation::Stop
    }

    pub fn displayed_names(&self) -> Vec<String> {
        let Some(ui) = self.ui.borrow().clone() else {
            return Vec::new();
        };
        let n = ui.sorted.n_items();
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..n {
            if let Some(e) = entry_at(&ui.selection, i) {
                out.push(e.name);
            }
        }
        out
    }

    pub fn on_selection_changed(&self) {
        if self.ui.borrow().is_none() {
            return;
        }
        self.update_status();
        self.update_buttons();
    }

    /// Replace the shared model contents and restore selection by key.
    fn apply_entries(&self, entries: Vec<Entry>, select_keys: Option<&[String]>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        self.reset_inline_rename_ui();
        {
            let mut st = self.state.borrow_mut();
            st.entries = entries.clone();
        }
        let items: Vec<glib::BoxedAnyObject> = entries
            .iter()
            .cloned()
            .map(glib::BoxedAnyObject::new)
            .collect();
        let old_n = ui.store.n_items();
        // Clear before splicing: GTK may bind the new rows synchronously
        // inside splice(), and those bindings register in these maps.
        self.item_entries.borrow_mut().clear();
        self.item_roots.borrow_mut().clear();
        ui.store.splice(0, old_n, &items);
        ui.selection.unselect_all();
        if let Some(keys) = select_keys {
            let n = ui.sorted.n_items();
            for i in 0..n {
                if let Some(e) = entry_at(&ui.selection, i) {
                    if keys.iter().any(|k| *k == entry_key(&e)) {
                        ui.selection.select_item(i, false);
                    }
                }
            }
        }
        self.refresh_placeholder();
        self.update_status();
        self.update_buttons();
    }

    // ------------------------------------------------------------------
    // Navigation and loading
    // ------------------------------------------------------------------

    pub fn navigate(self: &Rc<Self>, loc: Location, record: bool) {
        if let Location::Local(p) = &loc {
            match std::fs::metadata(p) {
                Ok(m) if m.is_dir() => {}
                _ => {
                    self.show_error(Msg::ErrNotFound, Some(p.to_string_lossy().to_string()));
                    return;
                }
            }
        }
        let same = {
            let st = self.state.borrow();
            st.tabs[st.active].location == loc
        };
        if same {
            self.refresh_current(false, None);
            return;
        }
        {
            let mut st = self.state.borrow_mut();
            let active = st.active;
            let tab = &mut st.tabs[active];
            if record {
                tab.history.truncate(tab.hist_idx + 1);
                tab.history.push(loc.clone());
                tab.hist_idx = tab.history.len() - 1;
            }
            tab.location = loc;
        }
        self.load_current(false, None);
    }

    pub fn go_history(self: &Rc<Self>, delta: i32) {
        let changed = {
            let mut st = self.state.borrow_mut();
            let active = st.active;
            let tab = &mut st.tabs[active];
            let target = tab.hist_idx as i64 + delta as i64;
            if target < 0 || target as usize >= tab.history.len() {
                false
            } else {
                tab.hist_idx = target as usize;
                tab.location = tab.history[tab.hist_idx].clone();
                true
            }
        };
        if changed {
            self.load_current(false, None);
        }
    }

    pub fn go_up(self: &Rc<Self>) {
        match self.current_location() {
            Location::Local(p) => {
                // Up from a drive's root (and from "/") goes to This PC.
                if model::is_drive_mount_root(&p) {
                    self.navigate(Location::ThisPc, true);
                } else if let Some(parent) = p.parent() {
                    self.navigate(Location::Local(parent.to_path_buf()), true);
                }
            }
            Location::ThisPc | Location::Trash => {}
        }
    }

    pub fn new_tab(self: &Rc<Self>, loc: Option<Location>) {
        let target = loc.unwrap_or_else(|| self.current_location());
        {
            let mut st = self.state.borrow_mut();
            st.tabs.push(Tab::new(target));
            st.active = st.tabs.len() - 1;
        }
        self.load_current(true, None);
        self.refresh_chrome();
    }

    pub fn switch_tab(self: &Rc<Self>, idx: usize) {
        {
            let mut st = self.state.borrow_mut();
            if idx >= st.tabs.len() || st.active == idx {
                return;
            }
            st.active = idx;
        }
        self.load_current(true, None);
    }

    fn remember_closed_tab(&self, tab: Tab) {
        let mut closed = self.closed_tabs.borrow_mut();
        closed.push(tab);
        if closed.len() > 20 {
            let excess = closed.len() - 20;
            closed.drain(0..excess);
        }
    }

    pub fn close_tab(self: &Rc<Self>, idx: usize) {
        let (was_active, removed) = {
            let mut st = self.state.borrow_mut();
            if idx >= st.tabs.len() {
                return;
            }
            if st.tabs.len() == 1 {
                drop(st);
                if let Some(w) = self.window.borrow().clone() {
                    w.close();
                }
                return;
            }
            let was_active = st.active == idx;
            let removed = st.tabs.remove(idx);
            if st.active > idx {
                st.active -= 1;
            }
            if st.active >= st.tabs.len() {
                st.active = st.tabs.len() - 1;
            }
            (was_active, removed)
        };
        self.remember_closed_tab(removed);
        if was_active {
            self.load_current(true, None);
        } else {
            self.refresh_chrome();
        }
    }

    /// Open a copy of tab `idx` right after it and switch to it.
    pub fn duplicate_tab(self: &Rc<Self>, idx: usize) {
        let loc = {
            let st = self.state.borrow();
            match st.tabs.get(idx) {
                Some(t) => t.location.clone(),
                None => return,
            }
        };
        {
            let mut st = self.state.borrow_mut();
            let insert_at = (idx + 1).min(st.tabs.len());
            st.tabs.insert(insert_at, Tab::new(loc));
            st.active = insert_at;
        }
        self.load_current(true, None);
        self.refresh_chrome();
    }

    /// Move tab `from` so it sits at logical index `to`, keeping the same tab
    /// active and without reloading any folder.
    pub fn move_tab(self: &Rc<Self>, from: usize, to: usize) {
        let changed = {
            let mut st = self.state.borrow_mut();
            let n = st.tabs.len();
            if from >= n || to >= n || from == to {
                false
            } else {
                let active = st.active;
                let tab = st.tabs.remove(from);
                st.tabs.insert(to, tab);
                st.active = if active == from {
                    to
                } else {
                    let mut a = active;
                    if active > from {
                        a -= 1;
                    }
                    if a >= to {
                        a += 1;
                    }
                    a
                };
                true
            }
        };
        if changed {
            self.close_popups();
            self.refresh_chrome();
        }
    }

    pub fn close_other_tabs(self: &Rc<Self>, idx: usize) {
        let closed: Vec<Tab> = {
            let mut st = self.state.borrow_mut();
            if idx >= st.tabs.len() || st.tabs.len() <= 1 {
                return;
            }
            let keep = st.tabs.remove(idx);
            let others: Vec<Tab> = st.tabs.drain(..).collect();
            st.tabs.push(keep);
            st.active = 0;
            others
        };
        for t in closed {
            self.remember_closed_tab(t);
        }
        self.load_current(true, None);
    }

    pub fn close_tabs_to_right(self: &Rc<Self>, idx: usize) {
        let (closed, active_closed) = {
            let mut st = self.state.borrow_mut();
            if idx + 1 >= st.tabs.len() {
                return;
            }
            let active_closed = st.active > idx;
            let removed: Vec<Tab> = st.tabs.drain(idx + 1..).collect();
            if active_closed {
                st.active = idx;
            }
            (removed, active_closed)
        };
        for t in closed {
            self.remember_closed_tab(t);
        }
        if active_closed {
            self.load_current(true, None);
        } else {
            self.refresh_chrome();
        }
    }

    /// Reopen the most recently closed tab (Ctrl+Shift+T).
    pub fn reopen_closed_tab(self: &Rc<Self>) {
        let Some(tab) = self.closed_tabs.borrow_mut().pop() else {
            return;
        };
        let loc = tab.location.clone();
        if let Location::Local(p) = &loc {
            if !p.is_dir() {
                self.show_error(Msg::ErrNotFound, Some(p.to_string_lossy().to_string()));
                return;
            }
        }
        {
            let mut st = self.state.borrow_mut();
            st.tabs.push(Tab::new(loc));
            st.active = st.tabs.len() - 1;
        }
        self.load_current(true, None);
        self.refresh_chrome();
    }

    fn stop_search(&self) {
        self.search_gen.set(self.search_gen.get() + 1);
        if let Some(c) = self.search_cancel.borrow_mut().take() {
            c.store(true, AtomicOrdering::Relaxed);
        }
        if let Some(id) = self.search_timer.borrow_mut().take() {
            id.remove();
        }
    }

    fn clear_search_ui_and_state(&self) {
        self.stop_search();
        {
            let mut st = self.state.borrow_mut();
            st.search_query.clear();
            st.search_loading = false;
            st.search_truncated = false;
        }
        if let Some(ui) = self.ui.borrow().clone() {
            if !ui.search_entry.text().is_empty() {
                self.synced(|| ui.search_entry.set_text(""));
            }
        }
    }

    fn read_current_entries(&self, show_error: bool) -> Vec<Entry> {
        let loc = self.current_location();
        let hidden = self.state.borrow().cfg.show_hidden;
        match model::read_location(&loc, hidden) {
            Ok(e) => e,
            Err(err) => {
                if show_error {
                    let lang = self.lang();
                    self.error_message(t(lang, Msg::ErrTitle), &err.message(lang));
                }
                Vec::new()
            }
        }
    }

    pub fn load_current(self: &Rc<Self>, reset_scroll: bool, select: Option<Vec<PathBuf>>) {
        self.clear_search_ui_and_state();
        let keys: Option<Vec<String>> = select.map(|v| {
            v.iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect()
        });
        let entries = self.read_current_entries(true);
        self.apply_entries(entries, keys.as_deref());
        if reset_scroll {
            self.scroll_top();
        }
        let loc = self.current_location();
        self.setup_monitor(&loc);
        self.refresh_chrome();
        self.apply_pending_launch_selection();
    }

    /// After the initial folder loads, select a file passed on the command line
    /// (e.g. from `xdg-open` / "Show in folder") and optionally show its properties.
    fn apply_pending_launch_selection(self: &Rc<Self>) {
        let Some(path) = self.pending_select.borrow_mut().take() else {
            self.pending_properties.set(false);
            return;
        };
        let want_properties = self.pending_properties.replace(false);
        let Some(parent) = path.parent() else {
            return;
        };
        if self.current_local_dir().as_deref() != Some(parent) {
            return;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        if self.select_names(&[name]) > 0 && want_properties {
            let entries = self.selected_entries();
            self.open_properties(entries);
        }
    }

    pub fn refresh_current(self: &Rc<Self>, manual: bool, select: Option<Vec<PathBuf>>) {
        if self.ui.borrow().is_none() {
            return;
        }
        // A background directory-monitor refresh must not tear down an active
        // inline rename box; the rename itself refreshes once committed.
        if !manual && select.is_none() && self.rename_state.borrow().is_some() {
            return;
        }
        let (searching, loading, query) = {
            let st = self.state.borrow();
            (
                !st.search_query.is_empty(),
                st.search_loading,
                st.search_query.clone(),
            )
        };
        if searching {
            if !loading && manual {
                self.run_search(query);
            }
            return;
        }
        let keys: Vec<String> = match select {
            Some(paths) => paths
                .iter()
                .map(|p| p.to_string_lossy().to_string())
                .collect(),
            None => self.selected_keys(),
        };
        let entries = self.read_current_entries(manual);
        self.apply_entries(entries, Some(&keys));
        if manual {
            self.refresh_chrome();
        } else {
            self.update_free_space();
            self.update_status();
            self.update_buttons();
            self.refresh_placeholder();
        }
    }

    // ------------------------------------------------------------------
    // Directory monitoring
    // ------------------------------------------------------------------

    pub fn teardown_monitor(&self) {
        if let Some(m) = self.monitor.borrow_mut().take() {
            m.cancel();
        }
    }

    fn setup_monitor(self: &Rc<Self>, loc: &Location) {
        self.teardown_monitor();
        let Location::Local(path) = loc else {
            return;
        };
        let file = gio::File::for_path(path);
        let monitor = match file.monitor_directory(
            gio::FileMonitorFlags::WATCH_MOVES,
            None::<&gio::Cancellable>,
        ) {
            Ok(m) => m,
            Err(_) => return,
        };
        monitor.set_rate_limit(200);
        let app = self.clone();
        monitor.connect_changed(move |_, _, _, _| {
            if app.syncing.get() || app.refresh_pending.get() {
                return;
            }
            app.refresh_pending.set(true);
            let app2 = app.clone();
            glib::timeout_add_local_once(Duration::from_millis(160), move || {
                app2.refresh_pending.set(false);
                if app2.paste_busy.get() || app2.ui.borrow().is_none() {
                    return;
                }
                let searching = !app2.state.borrow().search_query.is_empty();
                if !searching {
                    app2.refresh_current(false, None);
                }
            });
        });
        *self.monitor.borrow_mut() = Some(monitor);
    }

    // ------------------------------------------------------------------
    // Display settings: view, sort, hidden items, theme, language
    // ------------------------------------------------------------------

    pub fn set_view_mode(&self, mode: ViewMode) {
        self.state.borrow_mut().cfg.view = mode.as_str().to_string();
        if let Some(ui) = self.ui.borrow().clone() {
            ui.view_stack.set_visible_child_name(mode.as_str());
        }
    }

    pub fn current_view_mode(&self) -> ViewMode {
        self.state.borrow().cfg.view_mode()
    }

    pub fn set_sort(&self, key: SortKey, asc: bool) {
        {
            let mut st = self.state.borrow_mut();
            st.cfg.sort_key = key.as_str().to_string();
            st.cfg.sort_asc = asc;
        }
        self.sort_ctx.key.set(key);
        self.sort_ctx.asc.set(asc);
        if let Some(ui) = self.ui.borrow().clone() {
            ui.sorter.changed(gtk::SorterChange::Different);
        }
        self.update_sort_indicators();
    }

    pub fn set_sort_key(&self, key: SortKey) {
        let (cur_key, cur_asc) = {
            let st = self.state.borrow();
            (st.cfg.sort(), st.cfg.sort_asc)
        };
        if cur_key == key {
            self.set_sort(key, !cur_asc);
        } else {
            let asc = !matches!(key, SortKey::DateModified);
            self.set_sort(key, asc);
        }
    }

    pub fn toggle_hidden(self: &Rc<Self>) {
        {
            let mut st = self.state.borrow_mut();
            st.cfg.show_hidden = !st.cfg.show_hidden;
        }
        let query = self.state.borrow().search_query.clone();
        if !query.is_empty() {
            self.run_search(query);
        } else {
            self.refresh_current(false, None);
        }
    }

    /// Toggle "Show file name extensions"; labels refresh in place.
    pub fn set_show_extensions(self: &Rc<Self>, on: bool) {
        if self.show_extensions() == on {
            return;
        }
        self.state.borrow_mut().cfg.show_extensions = on;
        if self.search_active() {
            let q = self.state.borrow().search_query.clone();
            self.run_search(q);
        } else {
            self.refresh_current(false, None);
        }
    }

    /// Where a newly launched window opens ("last", "home", "thispc", ...).
    pub fn startup_location(&self) -> &'static str {
        self.state.borrow().cfg.startup_location()
    }

    /// Update the startup-location preference. Choosing Home / This PC /
    /// Desktop / Documents / Downloads takes effect immediately (the current
    /// window navigates there) and the config is saved right away so a new
    /// window or the next launch uses it without closing the app first.
    pub fn set_startup_location(self: &Rc<Self>, id: &str) {
        let normalized = crate::config::normalize_startup_location(id);
        self.state.borrow_mut().cfg.startup_location = normalized.to_string();
        if normalized != "last" {
            let loc = self.state.borrow().cfg.initial_location();
            self.navigate(loc, true);
        }
        if self.launch.save_config {
            let cfg = self.config_snapshot();
            let _ = cfg.save(&self.launch.config_path);
        }
    }

    /// Toggle single-click activation (Windows Folder Options style).
    pub fn set_single_click(self: &Rc<Self>, on: bool) {
        if self.state.borrow().cfg.single_click == on {
            return;
        }
        self.state.borrow_mut().cfg.single_click = on;
        if let Some(ui) = self.ui.borrow().clone() {
            ui.details_view.set_single_click_activate(on);
            ui.icons_view.set_single_click_activate(on);
            ui.list_view.set_single_click_activate(on);
        }
    }

    /// Convenience wrapper for explicit light/dark switching.
    pub fn set_theme(self: &Rc<Self>, dark: bool) {
        self.set_theme_mode(if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        });
    }

    pub fn rebuild_window(self: &Rc<Self>) {
        self.close_popups();
        self.close_quick_look();
        self.reset_inline_rename_ui();
        self.teardown_monitor();
        self.stop_search();
        let old = self.window.borrow().clone();
        if let Some(ui) = self.ui.borrow().clone() {
            let maximized = ui.window.is_maximized();
            {
                let mut st = self.state.borrow_mut();
                st.cfg.maximized = maximized;
                if !maximized {
                    let (w, h) = (ui.window.width(), ui.window.height());
                    if w >= 700 {
                        st.cfg.width = w;
                    }
                    if h >= 460 {
                        st.cfg.height = h;
                    }
                }
            }
        }
        self.build_window();
        if let Some(old) = old {
            old.destroy();
        }
    }

    pub fn set_language(self: &Rc<Self>, lang: Lang) {
        if self.lang() == lang {
            return;
        }
        self.state.borrow_mut().cfg.lang = lang;
        self.rebuild_window();
    }

    // ------------------------------------------------------------------
    // Config persistence
    // ------------------------------------------------------------------

    pub fn config_snapshot(&self) -> crate::config::Config {
        let mut cfg = self.state.borrow().cfg.clone();
        cfg.last_location = self.current_location().to_config();
        if let Some(win) = self.window.borrow().clone() {
            let maximized = win.is_maximized();
            cfg.maximized = maximized;
            if !maximized {
                let (w, h) = (win.width(), win.height());
                if w >= 700 {
                    cfg.width = w;
                }
                if h >= 460 {
                    cfg.height = h;
                }
            }
        }
        cfg
    }

    pub fn on_close(&self) {
        self.close_popups();
        self.close_quick_look();
        self.teardown_monitor();
        self.stop_search();
        if self.launch.save_config {
            let cfg = self.config_snapshot();
            let _ = cfg.save(&self.launch.config_path);
        }
    }

    // ------------------------------------------------------------------
    // Search
    // ------------------------------------------------------------------

    pub fn run_search(self: &Rc<Self>, query: String) {
        let q = query.trim().to_string();
        if q.is_empty() {
            self.exit_search();
            return;
        }
        // This PC is an overview of folders and drives, not a searchable folder.
        if matches!(self.current_location(), Location::ThisPc) {
            return;
        }
        self.stop_search();
        let gen = self.search_gen.get() + 1;
        self.search_gen.set(gen);
        // Keep the search box in step when search is started programmatically.
        if let Some(ui) = self.ui.borrow().clone() {
            if ui.search_entry.text().trim() != q {
                self.synced(|| ui.search_entry.set_text(&q));
            }
        }
        let loc = self.current_location();
        {
            let mut st = self.state.borrow_mut();
            st.search_query = q.clone();
            st.search_loading = true;
            st.search_truncated = false;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *self.search_cancel.borrow_mut() = Some(cancel.clone());
        self.apply_entries(Vec::new(), None);

        match loc {
            Location::Trash => {
                let needle = q.to_lowercase();
                let hidden = self.state.borrow().cfg.show_hidden;
                let res = model::read_trash(hidden).unwrap_or_default();
                let hits: Vec<Entry> = res
                    .into_iter()
                    .filter(|e| e.name.to_lowercase().contains(&needle))
                    .collect();
                if self.search_gen.get() != gen {
                    return;
                }
                {
                    let mut st = self.state.borrow_mut();
                    st.search_loading = false;
                    st.search_truncated = hits.len() >= model::SEARCH_LIMIT;
                }
                self.apply_entries(hits, None);
                self.refresh_placeholder();
            }
            Location::ThisPc => {}
            Location::Local(root) => {
                let show_hidden = self.state.borrow().cfg.show_hidden;
                let slot: Arc<Mutex<Option<Vec<PathBuf>>>> = Arc::new(Mutex::new(None));
                let q2 = q.clone();
                let slot2 = slot.clone();
                let cancel2 = cancel.clone();
                std::thread::spawn(move || {
                    let res = model::search_paths(
                        &root,
                        &q2,
                        show_hidden,
                        &cancel2,
                        model::SEARCH_LIMIT,
                    );
                    if let Ok(mut g) = slot2.lock() {
                        *g = Some(res);
                    }
                });
                let app = self.clone();
                let cancel3 = cancel.clone();
                glib::timeout_add_local(Duration::from_millis(25), move || {
                    if app.search_gen.get() != gen {
                        cancel3.store(true, AtomicOrdering::Relaxed);
                        return glib::ControlFlow::Break;
                    }
                    let taken = slot.lock().ok().and_then(|mut g| g.take());
                    if let Some(paths) = taken {
                        let truncated = paths.len() >= model::SEARCH_LIMIT;
                        {
                            let mut st = app.state.borrow_mut();
                            st.search_loading = false;
                            st.search_truncated = truncated;
                        }
                        let hits: Vec<Entry> = paths
                            .iter()
                            .filter_map(|p| model::entry_from_path(p))
                            .collect();
                        app.apply_entries(hits, None);
                        app.refresh_placeholder();
                        app.update_status();
                        return glib::ControlFlow::Break;
                    }
                    glib::ControlFlow::Continue
                });
            }
        }
    }

    pub fn exit_search(self: &Rc<Self>) {
        let active = {
            let st = self.state.borrow();
            !st.search_query.is_empty() || st.search_loading
        };
        self.stop_search();
        {
            let mut st = self.state.borrow_mut();
            st.search_query.clear();
            st.search_loading = false;
            st.search_truncated = false;
        }
        if let Some(ui) = self.ui.borrow().clone() {
            if !ui.search_entry.text().is_empty() {
                self.synced(|| ui.search_entry.set_text(""));
            }
        }
        if active {
            let entries = self.read_current_entries(false);
            self.apply_entries(entries, None);
            self.refresh_chrome();
        }
    }

    pub fn search_active(&self) -> bool {
        !self.state.borrow().search_query.is_empty()
    }

    pub fn search_in_progress(&self) -> bool {
        self.state.borrow().search_loading
    }
}

impl App {
    // ------------------------------------------------------------------
    // Opening items
    // ------------------------------------------------------------------

    pub fn action_open(self: &Rc<Self>, entry: Entry) {
        if entry.is_dir {
            if let Some(p) = entry.path.clone() {
                self.navigate(Location::Local(p), true);
            } else {
                self.show_error(Msg::ErrUnsupported, None);
            }
            return;
        }
        match &entry.path {
            Some(p) => {
                if let Err(detail) = fsops::open_path(p) {
                    self.show_error(Msg::ErrOpen, Some(detail));
                }
            }
            None => self.show_error(Msg::ErrUnsupported, None),
        }
    }

    pub fn new_window(&self, dir: Option<PathBuf>) {
        let Ok(exe) = std::env::current_exe() else {
            self.show_error(Msg::ErrGeneric, None);
            return;
        };
        let mut cmd = std::process::Command::new(exe);
        if let Some(d) = dir {
            cmd.arg("--dir").arg(d);
        }
        cmd.arg("--config").arg(&self.launch.config_path);
        if cmd.spawn().is_err() {
            self.show_error(Msg::ErrGeneric, None);
        }
    }

    pub fn action_open_terminal(self: &Rc<Self>, dir: PathBuf) {
        if let Err(detail) = fsops::open_in_terminal(&dir) {
            self.show_error(Msg::ErrOpen, Some(detail));
        }
    }

    // ------------------------------------------------------------------
    // Clipboard: copy / cut / paste
    // ------------------------------------------------------------------

    pub fn action_copy(self: &Rc<Self>, cut: bool) {
        if self.paste_busy.get() {
            return;
        }
        let entries = self.selected_entries();
        if entries.is_empty() {
            return;
        }
        let mut paths = Vec::new();
        for e in &entries {
            match &e.path {
                Some(p) => paths.push(p.clone()),
                None => return,
            }
        }
        self.state.borrow_mut().clipboard = Some(ClipboardData { paths, cut });
        self.refresh_current(false, None);
    }

    pub fn clipboard(&self) -> Option<ClipboardData> {
        self.state.borrow().clipboard.clone()
    }

    pub fn action_copy_path(self: &Rc<Self>) {
        let mut lines: Vec<String> = Vec::new();
        for e in self.selected_entries() {
            if let Some(p) = &e.path {
                lines.push(p.to_string_lossy().to_string());
            } else if let Some(p) = &e.orig_path {
                lines.push(p.to_string_lossy().to_string());
            }
        }
        if lines.is_empty() {
            return;
        }
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(&lines.join("\n"));
        }
    }

    pub fn action_paste(self: &Rc<Self>) {
        if self.paste_busy.get() {
            return;
        }
        let Some(clip) = self.state.borrow().clipboard.clone() else {
            return;
        };
        let Some(dest) = self.current_local_dir() else {
            self.show_error(Msg::ErrUnsupported, None);
            return;
        };
        self.paste_into(dest, clip.cut, clip.paths);
    }

    pub fn paste_into(self: &Rc<Self>, dest: PathBuf, cut: bool, paths: Vec<PathBuf>) {
        if self.paste_busy.get() {
            return;
        }
        let existing: Vec<PathBuf> = paths
            .into_iter()
            .filter(|p| std::fs::symlink_metadata(p).is_ok())
            .collect();
        if existing.is_empty() {
            return;
        }
        let queue: Rc<RefCell<VecDeque<PathBuf>>> = Rc::new(RefCell::new(existing.into()));
        let plan: Rc<RefCell<Vec<PlanItem>>> = Rc::new(RefCell::new(Vec::new()));
        resolve_paste_queue(self, &dest, cut, &queue, &plan);
    }

    fn start_paste(self: &Rc<Self>, items: Vec<PlanItem>, dest: PathBuf, cut: bool) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let lang = self.lang();
        let dark = self.dark();
        let amoled = self.amoled();
        let title = t(lang, if cut { Msg::Moving } else { Msg::Copying }).to_string();
        let parent: gtk::Window = ui.window.clone().upcast();
        let dialog = Rc::new(dialogs::progress(&parent, lang, dark, amoled, &title));
        let cancel = dialog.cancel.clone();
        self.paste_busy.set(true);
        self.update_buttons();

        let prog = Arc::new(Mutex::new(PasteProgress {
            current: String::new(),
            done: 0,
            total: items.len(),
            preparing: true,
            total_bytes: 0,
            committed_bytes: 0,
            item_base: 0,
            item_size: 0,
            finished: false,
            canceled: false,
            errors: Vec::new(),
            done_paths: Vec::new(),
            done_pairs: Vec::new(),
            replaced: false,
        }));
        let done_bytes = Arc::new(AtomicU64::new(0));
        let prog2 = prog.clone();
        let cancel2 = cancel.clone();
        let bytes2 = done_bytes.clone();
        std::thread::spawn(move || {
            // Measure the total amount of data first so the dialog can show a
            // real percentage instead of an indeterminate pulsing bar.
            let mut sizes: Vec<u64> = Vec::with_capacity(items.len());
            for item in &items {
                if cancel2.load(AtomicOrdering::Relaxed) {
                    break;
                }
                sizes.push(copy_progress_bytes(&item.src, &cancel2));
            }
            let total_bytes: u64 = sizes.iter().sum();
            if let Ok(mut p) = prog2.lock() {
                p.total_bytes = total_bytes;
                p.preparing = false;
            }
            for (idx, item) in items.iter().enumerate() {
                if cancel2.load(AtomicOrdering::Relaxed) {
                    break;
                }
                let item_size = sizes.get(idx).copied().unwrap_or(0);
                if let Ok(mut p) = prog2.lock() {
                    p.current = item.name.clone();
                    p.item_base = bytes2.load(AtomicOrdering::Relaxed);
                    p.item_size = item_size;
                }
                let mut res: std::io::Result<()> = Ok(());
                if item.replace && std::fs::symlink_metadata(&item.dst).is_ok() {
                    if let Ok(mut p) = prog2.lock() {
                        p.replaced = true;
                    }
                    res = fsops::remove_path(&item.dst);
                }
                if res.is_ok() {
                    res = if item.cut {
                        fsops::move_path(&item.src, &item.dst, &bytes2, &cancel2)
                    } else {
                        fsops::copy_path(&item.src, &item.dst, &bytes2, &cancel2)
                    };
                }
                match res {
                    Ok(()) => {
                        if let Ok(mut p) = prog2.lock() {
                            p.done += 1;
                            p.committed_bytes = p.committed_bytes.saturating_add(item_size);
                            p.item_size = 0;
                            p.done_paths.push(item.dst.clone());
                            p.done_pairs.push((item.src.clone(), item.dst.clone()));
                        }
                    }
                    Err(e) => {
                        if let Ok(mut p) = prog2.lock() {
                            // Count a failed item as processed so the percentage
                            // still reaches 100% when the job finishes.
                            p.committed_bytes = p.committed_bytes.saturating_add(item_size);
                            p.item_size = 0;
                        }
                        if cancel2.load(AtomicOrdering::Relaxed)
                            || e.kind() == std::io::ErrorKind::Interrupted
                        {
                            if let Ok(mut p) = prog2.lock() {
                                p.canceled = true;
                            }
                        } else if let Ok(mut p) = prog2.lock() {
                            p.errors.push(format!("{}: {}", item.name, e));
                        }
                    }
                }
            }
            if let Ok(mut p) = prog2.lock() {
                p.preparing = false;
                p.finished = true;
                p.current.clear();
            }
        });

        let app = self.clone();
        let prog3 = prog.clone();
        let dialog3 = dialog.clone();
        let bytes_ui = done_bytes.clone();
        glib::timeout_add_local(Duration::from_millis(60), move || {
            let bytes_now = bytes_ui.load(AtomicOrdering::Relaxed);
            let (
                finished,
                _canceled,
                errors,
                done,
                total,
                current,
                done_paths,
                done_pairs,
                replaced,
                preparing,
                total_bytes,
                committed_bytes,
                item_base,
                item_size,
            ) = {
                let p = prog3.lock().unwrap();
                (
                    p.finished,
                    p.canceled,
                    p.errors.clone(),
                    p.done,
                    p.total,
                    p.current.clone(),
                    p.done_paths.clone(),
                    p.done_pairs.clone(),
                    p.replaced,
                    p.preparing,
                    p.total_bytes,
                    p.committed_bytes,
                    p.item_base,
                    p.item_size,
                )
            };
            if !finished {
                let lang = app.lang();
                if preparing {
                    dialog3.label.set_text(t(lang, Msg::Preparing));
                    dialog3.bar.pulse();
                    return glib::ControlFlow::Continue;
                }
                if current.is_empty() {
                    dialog3.label.set_text(t(lang, Msg::Preparing));
                } else {
                    let shown = (done + 1).min(total);
                    dialog3
                        .label
                        .set_text(&format!("{} — {}/{}", current, shown, total));
                }
                let (fraction, pct) = compute_paste_progress(
                    bytes_now,
                    total_bytes,
                    committed_bytes,
                    item_base,
                    item_size,
                    done,
                    total,
                );
                dialog3.bar.set_fraction(fraction);
                dialog3.percent.set_text(&format!("{pct}%"));
                return glib::ControlFlow::Continue;
            }
            dialog3.close();
            app.paste_busy.set(false);
            if cut && !done_paths.is_empty() {
                let mut st = app.state.borrow_mut();
                if let Some(c) = &st.clipboard {
                    if c.cut {
                        st.clipboard = None;
                    }
                }
            }
            let cur_dir = app.current_local_dir();
            if cur_dir.as_deref() == Some(dest.as_path()) {
                app.refresh_current(false, Some(done_paths.clone()));
            } else {
                app.refresh_current(false, None);
            }
            // Remember what was pasted so Ctrl+Z can undo it (not when an
            // existing item was replaced, since its old contents are gone).
            if !done_paths.is_empty() && !replaced {
                if cut {
                    app.push_undo(UndoAction::Moved { items: done_pairs });
                } else {
                    app.push_undo(UndoAction::Copied { items: done_paths });
                }
            }
            app.update_buttons();
            if !errors.is_empty() {
                let lang = app.lang();
                app.error_message(t(lang, Msg::ErrTitle), &errors.join("\n"));
            }
            glib::ControlFlow::Break
        });
    }

    // ------------------------------------------------------------------
    // New folder / rename
    // ------------------------------------------------------------------

    pub fn create_folder_here(self: &Rc<Self>, name: &str) -> Result<PathBuf, String> {
        let lang = self.lang();
        let dir = self
            .current_local_dir()
            .ok_or_else(|| t(lang, Msg::ErrUnsupported).to_string())?;
        let name = name.trim();
        fsops::validate_name(name).map_err(|e| e.message(lang))?;
        if dir.join(name).exists() {
            return Err(t(lang, Msg::ErrExists).to_string());
        }
        let path = fsops::new_folder(&dir, name)
            .map_err(|_| t(lang, Msg::ErrCreateFolder).to_string())?;
        self.push_undo(UndoAction::NewFolder { path: path.clone() });
        self.refresh_current(false, Some(vec![path.clone()]));
        Ok(path)
    }

    pub fn action_new_folder(self: &Rc<Self>) {
        if self.current_local_dir().is_none() {
            self.show_error(Msg::ErrUnsupported, None);
            return;
        }
        if self.search_active() {
            self.exit_search();
        }
        let Some(dir) = self.current_local_dir() else {
            return;
        };
        let Some(win) = self.parent_win() else {
            return;
        };
        let lang = self.lang();
        let dark = self.dark();
        let amoled = self.amoled();
        let initial = fsops::unique_new_folder_name(&dir, lang);
        let app = self.clone();
        dialogs::prompt(
            &win,
            lang,
            dark,
            amoled,
            t(lang, Msg::NewFolder),
            t(lang, Msg::NewName),
            &initial,
            t(lang, Msg::NewFolder),
            true,
            |_| Ok(()),
            move |name| {
                if let Err(msg) = app.create_folder_here(&name) {
                    app.error_message(&t(app.lang(), Msg::ErrTitle), &msg);
                }
            },
        );
    }

    pub fn rename_entry_to(self: &Rc<Self>, path: &Path, new_name: &str) -> Result<PathBuf, String> {
        let lang = self.lang();
        let new_name = new_name.trim();
        fsops::validate_name(new_name).map_err(|e| e.message(lang))?;
        let parent = path.parent().unwrap_or_else(|| Path::new("/"));
        let dest = parent.join(new_name);
        if dest == path {
            return Ok(path.to_path_buf());
        }
        if std::fs::symlink_metadata(&dest).is_ok() {
            return Err(t(lang, Msg::ErrExists).to_string());
        }
        let out = fsops::rename_path(path, new_name)
            .map_err(|_| t(lang, Msg::ErrRename).to_string())?;
        if out != path {
            self.push_undo(UndoAction::Rename {
                from: path.to_path_buf(),
                to: out.clone(),
            });
        }
        if self.search_active() {
            let q = self.state.borrow().search_query.clone();
            self.run_search(q);
        } else {
            self.refresh_current(false, Some(vec![out.clone()]));
        }
        Ok(out)
    }

    /// Whether an inline rename edit is currently open.
    pub fn inline_rename_active(&self) -> bool {
        self.rename_state.borrow().is_some()
    }

    /// The inline-rename entry widget while editing (self-test helper).
    pub(crate) fn inline_rename_widget(&self) -> Option<gtk::Entry> {
        self.rename_state.borrow().as_ref().map(|r| r.entry.clone())
    }

    fn finish_inline_rename_ui(state: &crate::app::InlineRename) {
        state.entry.set_visible(false);
        state.label.set_visible(true);
    }

    /// Dismiss any active inline rename without renaming the file.
    pub(crate) fn reset_inline_rename_ui(&self) {
        let st = self.rename_state.borrow_mut().take();
        if let Some(st) = st {
            Self::finish_inline_rename_ui(&st);
        }
    }

    /// Begin editing an item's name in place (the Windows Explorer rename
    /// box inside the row/grid cell instead of a separate dialog window).
    pub fn start_inline_rename(self: &Rc<Self>, entry: &Entry) -> bool {
        let Some(path) = entry.path.clone() else {
            return false;
        };
        let key = entry_key(entry);
        let root = {
            let roots = self.item_roots.borrow();
            roots
                .values()
                .find(|(k, w)| *k == key && w.is_mapped())
                .map(|(_, w)| w.clone())
        };
        let Some(root) = root else {
            return false;
        };
        let Some(label) = find_descendant_with_class::<gtk::Label>(&root, "file-name")
            .or_else(|| find_descendant_with_class::<gtk::Label>(&root, "grid-label"))
        else {
            return false;
        };
        let Some(edit) = find_descendant_with_class::<gtk::Entry>(&root, "inline-rename") else {
            return false;
        };
        self.reset_inline_rename_ui();
        edit.set_text(&entry.name);
        let chars = entry.name.chars().count() as i32;
        let stem_len = if entry.is_dir {
            chars
        } else {
            let (stem, _) = fsops::split_name_ext(&entry.name);
            stem.chars().count() as i32
        };
        let sel = if stem_len > 0 && stem_len < chars {
            stem_len
        } else {
            chars
        };
        label.set_visible(false);
        edit.set_visible(true);
        if sel > 0 {
            edit.select_region(0, sel);
        } else {
            edit.select_region(0, -1);
        }
        edit.set_position(sel.max(0));
        *self.rename_state.borrow_mut() = Some(crate::app::InlineRename {
            key: key.clone(),
            path,
            original: entry.name.clone(),
            root: root.clone(),
            entry: edit.clone(),
            label,
        });
        edit.grab_focus();
        let edit2 = edit.clone();
        glib::idle_add_local_once(move || {
            if gtk::prelude::WidgetExt::is_visible(&edit2) && gtk::prelude::WidgetExt::is_mapped(&edit2) && !edit2.has_focus() {
                edit2.grab_focus();
            }
        });
        true
    }

    /// Commit the active inline rename (Enter, or focus leaves the box).
    pub fn commit_inline_rename(self: &Rc<Self>, edit: &gtk::Entry) {
        let Some(state) = self.rename_state.borrow().as_ref().cloned() else {
            return;
        };
        if state.entry.as_ptr() != edit.as_ptr() {
            return;
        }
        let new_name = edit.text().to_string();
        self.rename_state.borrow_mut().take();
        Self::finish_inline_rename_ui(&state);
        if new_name.trim() == state.original {
            self.focus_file_view();
            return;
        }
        let err = self.rename_entry_to(&state.path, &new_name).err();
        self.focus_file_view();
        if let Some(msg) = err {
            self.error_message(&t(self.lang(), Msg::ErrTitle), &msg);
        }
    }

    /// Cancel the active inline rename (Escape) and keep the original name.
    pub fn cancel_inline_rename(self: &Rc<Self>, edit: &gtk::Entry) {
        let Some(state) = self.rename_state.borrow().as_ref().cloned() else {
            return;
        };
        if state.entry.as_ptr() != edit.as_ptr() {
            return;
        }
        self.rename_state.borrow_mut().take();
        Self::finish_inline_rename_ui(&state);
        self.focus_file_view();
    }

    pub fn action_rename(self: &Rc<Self>) {
        if self.rename_state.borrow().is_some() {
            return;
        }
        if self.has_focused_text_input() {
            return;
        }
        let entries = self.selected_entries();
        if entries.len() != 1 {
            return;
        }
        let entry = &entries[0];
        if entry.path.is_none() {
            self.show_error(Msg::ErrUnsupported, None);
            return;
        }
        if !self.start_inline_rename(entry) {
            // The view may not have mapped its rows yet; retry once on idle.
            let app = self.clone();
            glib::idle_add_local_once(move || {
                if app.rename_state.borrow().is_some() {
                    return;
                }
                let entries = app.selected_entries();
                if let Some(entry) = entries.first() {
                    if !app.start_inline_rename(entry) {
                        app.show_error(Msg::ErrGeneric, None);
                    }
                }
            });
        }
    }

    // ------------------------------------------------------------------
    // Delete / trash / restore / empty trash
    // ------------------------------------------------------------------

    pub fn action_delete(self: &Rc<Self>, permanent_request: bool) {
        let entries = self.selected_entries();
        if entries.is_empty() {
            return;
        }
        let Some(win) = self.parent_win() else {
            return;
        };
        let lang = self.lang();
        let dark = self.dark();
        let amoled = self.amoled();
        let in_trash = matches!(self.current_location(), Location::Trash);
        let permanent = permanent_request || in_trash;
        let n = entries.len() as u64;
        let app = self.clone();
        if permanent {
            let names: Vec<String> = entries.iter().map(|e| e.name.clone()).collect();
            dialogs::confirm_permanent_delete(
                &win,
                lang,
                dark,
                amoled,
                &names,
                n,
                move || app.delete_entries_direct(entries, true),
            );
        } else {
            dialogs::confirm_move_to_trash(
                &win,
                lang,
                dark,
                amoled,
                n,
                move || app.delete_entries_direct(entries, false),
            );
        }
    }

    pub fn delete_entries_direct(self: &Rc<Self>, entries: Vec<Entry>, permanent_request: bool) {
        let lang = self.lang();
        let in_trash = matches!(self.current_location(), Location::Trash);
        let permanent = permanent_request || in_trash;
        let mut errors: Vec<String> = Vec::new();
        let mut trashed: Vec<(PathBuf, PathBuf)> = Vec::new();
        for e in &entries {
            if permanent {
                let res = match &e.path {
                    Some(p) => fsops::remove_path(p).map_err(|err| err.to_string()),
                    None => fsops::delete_trashed(&e.file)
                        .map_err(|err| err.message(lang)),
                };
                if let Err(m) = res {
                    errors.push(format!("{}: {}", e.name, m));
                }
            } else if let Some(p) = &e.path {
                match fsops::trash_path(p) {
                    Ok(()) => {
                        if let Some(stored) = model::find_trashed_stored(p) {
                            trashed.push((stored, p.clone()));
                        }
                    }
                    Err(err) => errors.push(format!("{}: {}", e.name, err.message(lang))),
                }
            }
        }
        if !trashed.is_empty() {
            self.push_undo(UndoAction::Trashed { items: trashed });
        }
        self.refresh_current(false, None);
        if !errors.is_empty() {
            self.error_message(t(lang, Msg::ErrTitle), &errors.join("\n"));
        }
    }

    pub fn action_restore(self: &Rc<Self>) {
        let entries = self.selected_entries();
        if entries.is_empty() {
            return;
        }
        if !matches!(self.current_location(), Location::Trash) {
            self.show_error(Msg::ErrUnsupported, None);
            return;
        }
        self.restore_entries_direct(entries);
    }

    pub fn restore_entries_direct(self: &Rc<Self>, entries: Vec<Entry>) {
        let lang = self.lang();
        let mut errors: Vec<String> = Vec::new();
        for e in &entries {
            if e.path.is_some() {
                continue;
            }
            if let Err(err) = fsops::restore_from_trash(&e.file, e.orig_path.as_deref(), lang) {
                errors.push(format!("{}: {}", e.name, err.message(lang)));
            }
        }
        self.refresh_current(false, None);
        if !errors.is_empty() {
            self.error_message(t(lang, Msg::ErrTitle), &errors.join("\n"));
        }
    }

    pub fn action_empty_trash(self: &Rc<Self>) {
        if !matches!(self.current_location(), Location::Trash) {
            self.show_error(Msg::ErrUnsupported, None);
            return;
        }
        let Some(win) = self.parent_win() else {
            return;
        };
        let lang = self.lang();
        let dark = self.dark();
        let amoled = self.amoled();
        let app = self.clone();
        dialogs::confirm_empty_trash(&win, lang, dark, amoled, move || {
            app.empty_trash_direct()
        });
    }

    pub fn empty_trash_direct(self: &Rc<Self>) {
        let lang = self.lang();
        match fsops::empty_trash() {
            Ok(_) => self.refresh_current(false, None),
            Err(err) => {
                self.refresh_current(false, None);
                self.error_message(
                    t(lang, Msg::ErrTitle),
                    &format!("{}\n{}", t(lang, Msg::ErrEmptyTrash), err.message(lang)),
                );
            }
        }
    }

    // ------------------------------------------------------------------
    // Properties
    // ------------------------------------------------------------------

    pub fn action_properties(self: &Rc<Self>) {
        let mut entries = self.selected_entries();
        if entries.is_empty() {
            if let Some(dir) = self.current_local_dir() {
                if let Some(e) = model::entry_from_path(&dir) {
                    entries.push(e);
                }
            }
        }
        if entries.is_empty() {
            return;
        }
        self.open_properties(entries);
    }

    // ------------------------------------------------------------------
    // Undo
    // ------------------------------------------------------------------

    pub(crate) fn push_undo(&self, action: UndoAction) {
        let mut stack = self.undo_stack.borrow_mut();
        stack.push(action);
        if stack.len() > 30 {
            let excess = stack.len() - 30;
            stack.drain(0..excess);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.borrow().is_empty()
    }

    /// Undo the most recent reversible file operation (Ctrl+Z).
    pub fn action_undo(self: &Rc<Self>) {
        let Some(action) = self.undo_stack.borrow_mut().pop() else {
            return;
        };
        let lang = self.lang();
        let mut errors: Vec<String> = Vec::new();
        let mut select: Vec<PathBuf> = Vec::new();
        match action {
            UndoAction::Rename { from, to } => {
                if from != to {
                    if std::fs::symlink_metadata(&from).is_ok() {
                        errors.push(format!("{}: {}", from.to_string_lossy(), t(lang, Msg::ErrExists)));
                    } else {
                        match std::fs::rename(&to, &from) {
                            Ok(()) => select.push(from),
                            Err(e) => errors.push(format!("{}: {}", to.to_string_lossy(), e)),
                        }
                    }
                }
            }
            UndoAction::NewFolder { path } => {
                if path.is_dir() {
                    match std::fs::remove_dir(&path) {
                        Ok(()) => select.push(path),
                        Err(e) => errors.push(format!("{}: {}", path.to_string_lossy(), e)),
                    }
                }
            }
            UndoAction::Copied { items } => {
                for path in items {
                    if std::fs::symlink_metadata(&path).is_ok() {
                        if let Err(e) = fsops::remove_path(&path) {
                            errors.push(format!("{}: {}", path.to_string_lossy(), e));
                        }
                    }
                }
            }
            UndoAction::Moved { items } => {
                let done = AtomicU64::new(0);
                let cancel = AtomicBool::new(false);
                for (orig, cur) in items {
                    if std::fs::symlink_metadata(&cur).is_err() {
                        continue;
                    }
                    if let Some(parent) = orig.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::symlink_metadata(&orig).is_ok() {
                        errors.push(format!(
                            "{}: {}",
                            orig.to_string_lossy(),
                            t(lang, Msg::ErrExists)
                        ));
                        continue;
                    }
                    match fsops::move_path(&cur, &orig, &done, &cancel) {
                        Ok(()) => select.push(orig),
                        Err(e) => errors.push(format!("{}: {}", cur.to_string_lossy(), e)),
                    }
                }
            }
            UndoAction::Trashed { items } => {
                for (stored, orig) in items {
                    let file = gio::File::for_path(&stored);
                    match fsops::restore_from_trash(&file, Some(&orig), lang) {
                        Ok(dest) => select.push(dest),
                        Err(err) => errors.push(format!(
                            "{}: {}",
                            orig.to_string_lossy(),
                            err.message(lang)
                        )),
                    }
                }
            }
        }
        if self.search_active() {
            let q = self.state.borrow().search_query.clone();
            self.run_search(q);
        } else {
            let sel = if select.is_empty() { None } else { Some(select) };
            self.refresh_current(false, sel);
        }
        if !errors.is_empty() {
            self.error_message(t(lang, Msg::ErrTitle), &errors.join("\n"));
        }
    }

    // ------------------------------------------------------------------
    // Quick Look (Space)
    // ------------------------------------------------------------------

    pub fn preview_window_open(&self) -> bool {
        self.quicklook.borrow().is_some()
    }

    pub fn close_quick_look(&self) {
        // Drop the RefCell borrow before closing: closing fires close_request,
        // whose handler clears the slot again.
        let win = self.quicklook.borrow_mut().take();
        if let Some(w) = win {
            w.close();
        }
    }

    /// Show the Quick Look preview window for the single selected item.
    pub fn action_quick_look(self: &Rc<Self>) {
        let entries = self.selected_entries();
        if entries.len() != 1 {
            return;
        }
        self.close_quick_look();
        let entry = entries[0].clone();
        if let Some(win) = self.open_quick_look_window(&entry) {
            *self.quicklook.borrow_mut() = Some(win);
        }
    }

    fn open_quick_look_window(self: &Rc<Self>, entry: &Entry) -> Option<gtk::Window> {
        let parent = self.parent_win()?;
        let lang = self.lang();
        let dark = self.dark();
        let win = gtk::Window::builder()
            .transient_for(&parent)
            .modal(false)
            .resizable(true)
            .default_width(720)
            .default_height(540)
            .title(&entry.name)
            .build();
        dialogs::style_window(&win, lang, dark, self.amoled());
        win.add_css_class("quicklook-window");

        let card = gtk::Box::new(Orientation::Vertical, 10);
        card.add_css_class("dialog-card");
        card.set_margin_top(12);
        card.set_margin_bottom(12);
        card.set_margin_start(12);
        card.set_margin_end(12);

        let header = gtk::Box::new(Orientation::Horizontal, 10);
        let icon = gtk::Image::new();
        icon.set_pixel_size(32);
        if entry.is_dir {
            icon.set_icon_name(Some("folder-symbolic"));
            icon.add_css_class("folder-icon");
        } else {
            icon.set_from_gicon(&entry.icon);
        }
        let title_box = gtk::Box::new(Orientation::Vertical, 1);
        title_box.set_hexpand(true);
        let name_lbl = gtk::Label::new(Some(&entry.name));
        name_lbl.add_css_class("prop-name");
        name_lbl.set_xalign(0.0);
        name_lbl.set_halign(Align::Fill);
        name_lbl.set_hexpand(true);
        name_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        let meta = if entry.is_dir {
            model::type_label(entry, lang)
        } else {
            format!(
                "{} • {}",
                model::type_label(entry, lang),
                model::format_size(entry.size, lang)
            )
        };
        let meta_lbl = gtk::Label::new(Some(&meta));
        meta_lbl.add_css_class("ql-meta");
        meta_lbl.set_xalign(0.0);
        meta_lbl.set_halign(Align::Fill);
        title_box.append(&name_lbl);
        title_box.append(&meta_lbl);
        header.append(&icon);
        header.append(&title_box);
        card.append(&header);
        let sep = gtk::Separator::new(Orientation::Horizontal);
        sep.add_css_class("prop-sep");
        card.append(&sep);

        let body = gtk::Box::new(Orientation::Vertical, 0);
        body.add_css_class("ql-body");
        body.set_hexpand(true);
        body.set_vexpand(true);
        body.set_halign(Align::Fill);
        body.set_valign(Align::Fill);

        let mut preview_text: Option<String> = None;
        let mut preview_image: Option<PathBuf> = None;
        if let Some(p) = &entry.path {
            if !entry.is_dir {
                let lower = entry.name.to_lowercase();
                let is_img = [".png", ".jpg", ".jpeg", ".gif", ".bmp", ".webp", ".tif", ".tiff"]
                    .iter()
                    .any(|ext| lower.ends_with(ext));
                if is_img {
                    preview_image = Some(p.clone());
                } else {
                    preview_text = read_text_preview(p);
                }
            }
        }

        if let Some(p) = preview_image {
            let pic = gtk::Picture::for_filename(&p);
            pic.set_content_fit(gtk::ContentFit::Contain);
            pic.set_can_shrink(true);
            pic.set_hexpand(true);
            pic.set_vexpand(true);
            pic.set_size_request(-1, 300);
            pic.add_css_class("ql-image");
            body.append(&pic);
        } else if let Some(text) = preview_text {
            let scroll = gtk::ScrolledWindow::new();
            scroll.add_css_class("ql-scroll");
            scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
            scroll.set_hexpand(true);
            scroll.set_vexpand(true);
            scroll.set_min_content_height(300);
            scroll.set_min_content_width(560);
            let tv = gtk::TextView::new();
            tv.add_css_class("ql-text");
            tv.set_editable(false);
            tv.set_cursor_visible(false);
            tv.set_wrap_mode(gtk::WrapMode::WordChar);
            tv.set_left_margin(10);
            tv.set_right_margin(10);
            tv.set_top_margin(8);
            tv.set_bottom_margin(8);
            tv.buffer().set_text(&text);
            scroll.set_child(Some(&tv));
            body.append(&scroll);
        } else {
            let fallback = gtk::Box::new(Orientation::Vertical, 12);
            fallback.set_halign(Align::Center);
            fallback.set_valign(Align::Center);
            fallback.set_vexpand(true);
            fallback.set_hexpand(true);
            let big = gtk::Image::new();
            big.set_pixel_size(88);
            if entry.is_dir {
                big.set_icon_name(Some("folder-symbolic"));
                big.add_css_class("folder-icon");
            } else {
                big.set_from_gicon(&entry.icon);
            }
            let lbl = gtk::Label::new(Some(t(lang, Msg::NoPreview)));
            lbl.add_css_class("placeholder-detail");
            fallback.append(&big);
            fallback.append(&lbl);
            body.append(&fallback);
        }
        card.append(&body);
        win.set_child(Some(&card));

        {
            let app = self.clone();
            let e = entry.clone();
            let key = gtk::EventControllerKey::new();
            key.connect_key_pressed(move |_, key, _, _| match key {
                gtk::gdk::Key::Escape | gtk::gdk::Key::space => {
                    app.close_quick_look();
                    glib::Propagation::Stop
                }
                gtk::gdk::Key::Return => {
                    app.close_quick_look();
                    app.action_open(e.clone());
                    glib::Propagation::Stop
                }
                _ => glib::Propagation::Proceed,
            });
            win.add_controller(key);
        }
        {
            let app = self.clone();
            win.connect_close_request(move |_| {
                if let Ok(mut slot) = app.quicklook.try_borrow_mut() {
                    *slot = None;
                }
                glib::Propagation::Proceed
            });
        }
        win.present();
        Some(win)
    }

    // ------------------------------------------------------------------
    // Compress to ZIP / Extract here (worker threads)
    // ------------------------------------------------------------------

    pub fn action_compress_zip(self: &Rc<Self>) {
        if self.archive_busy.get() {
            return;
        }
        let Some(dir) = self.current_local_dir() else {
            self.show_error(Msg::ErrUnsupported, None);
            return;
        };
        // Paths relative to the current folder (so items in search results
        // under subfolders compress the right files).
        let names: Vec<String> = self
            .selected_entries()
            .iter()
            .filter_map(|e| {
                let p = e.path.as_ref()?;
                let rel = p.strip_prefix(&dir).ok()?;
                if rel.as_os_str().is_empty() {
                    None
                } else {
                    Some(rel.to_string_lossy().to_string())
                }
            })
            .collect();
        if names.is_empty() {
            return;
        }
        self.archive_busy.set(true);
        let lang = self.lang();
        let slot: Arc<Mutex<Option<Result<PathBuf, String>>>> = Arc::new(Mutex::new(None));
        let slot2 = slot.clone();
        let dir2 = dir.clone();
        let names2 = names.clone();
        std::thread::spawn(move || {
            let res = fsops::compress_to_zip(&dir2, &names2, lang);
            if let Ok(mut g) = slot2.lock() {
                *g = Some(res);
            }
        });
        let app = self.clone();
        let dir3 = dir.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            let taken = slot.lock().ok().and_then(|mut g| g.take());
            let Some(res) = taken else {
                return glib::ControlFlow::Continue;
            };
            app.archive_busy.set(false);
            let cur = app.current_local_dir();
            match res {
                Ok(path) => {
                    if cur.as_deref() == Some(dir3.as_path()) {
                        app.refresh_current(false, Some(vec![path]));
                    } else {
                        app.refresh_current(false, None);
                    }
                }
                Err(detail) => {
                    let lang = app.lang();
                    app.error_message(t(lang, Msg::ErrTitle), &detail);
                }
            }
            glib::ControlFlow::Break
        });
    }

    pub fn action_extract_here(self: &Rc<Self>) {
        if self.archive_busy.get() {
            return;
        }
        let archives: Vec<PathBuf> = self
            .selected_entries()
            .iter()
            .filter_map(|e| {
                if e.is_dir {
                    return None;
                }
                let p = e.path.clone()?;
                let name = p.file_name()?.to_string_lossy().to_string();
                if fsops::is_archive_name(&name) && fsops::can_extract_path(&p) {
                    Some(p)
                } else {
                    None
                }
            })
            .collect();
        if archives.is_empty() {
            return;
        }
        self.archive_busy.set(true);
        let lang = self.lang();
        let slot: Arc<Mutex<Option<Vec<Result<PathBuf, String>>>>> = Arc::new(Mutex::new(None));
        let slot2 = slot.clone();
        let archives2 = archives.clone();
        std::thread::spawn(move || {
            let mut results = Vec::new();
            for a in archives2 {
                results.push(fsops::extract_archive(&a, lang));
            }
            if let Ok(mut g) = slot2.lock() {
                *g = Some(results);
            }
        });
        let app = self.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            let taken = slot.lock().ok().and_then(|mut g| g.take());
            let Some(results) = taken else {
                return glib::ControlFlow::Continue;
            };
            app.archive_busy.set(false);
            let mut errors: Vec<String> = Vec::new();
            let mut done: Vec<PathBuf> = Vec::new();
            for r in results {
                match r {
                    Ok(p) => done.push(p),
                    Err(e) => errors.push(e),
                }
            }
            let sel = if done.is_empty() { None } else { Some(done) };
            app.refresh_current(false, sel);
            if !errors.is_empty() {
                let lang = app.lang();
                app.error_message(t(lang, Msg::ErrTitle), &errors.join("\n"));
            }
            glib::ControlFlow::Break
        });
    }

    // ------------------------------------------------------------------
    // Tab context menu
    // ------------------------------------------------------------------

    pub fn show_tab_menu(self: &Rc<Self>, idx: usize, anchor: &gtk::Widget, x: f64, y: f64) {
        let tab_count = self.state.borrow().tabs.len();
        if idx >= tab_count {
            return;
        }
        let closed_count = self.closed_tabs.borrow().len();
        let lang = self.lang();
        let p = Popup::new();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::DuplicateTab),
                Some("tab-new-symbolic"),
                None,
                false,
                true,
                move || app.duplicate_tab(idx),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::CloseTab),
                Some("window-close-symbolic"),
                Some("Ctrl+W"),
                false,
                true,
                move || app.close_tab(idx),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::CloseOtherTabs),
                None,
                None,
                false,
                tab_count > 1,
                move || app.close_other_tabs(idx),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::CloseTabsRight),
                None,
                None,
                false,
                idx + 1 < tab_count,
                move || app.close_tabs_to_right(idx),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::ReopenClosedTab),
                Some("edit-undo-symbolic"),
                Some("Ctrl+Shift+T"),
                false,
                closed_count > 0,
                move || app.reopen_closed_tab(),
            );
        }
        let Some(win_widget) = self.window_widget() else {
            return;
        };
        let pos = anchor
            .compute_point(
                &win_widget,
                &gtk::graphene::Point::new(x as f32, y as f32),
            )
            .map(|pt| (pt.x() as f64, pt.y() as f64))
            .unwrap_or((x, y));
        self.remember_popup(&p);
        p.show_at(&win_widget, pos.0, pos.1);
    }

    pub fn action_about(self: &Rc<Self>) {
        if let Some(win) = self.parent_win() {
            dialogs::about(&win, self.lang(), self.dark(), self.amoled());
        }
    }
}

/// Read up to 128 KiB of a file and return it when it looks like text.
fn read_text_preview(path: &Path) -> Option<String> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    file.take(128 * 1024).read_to_end(&mut buf).ok()?;
    if buf.is_empty() {
        return Some(String::new());
    }
    if buf.iter().take(8192).any(|b| *b == 0) {
        return None;
    }
    let text = String::from_utf8_lossy(&buf).to_string();
    let total = text.chars().count().max(1);
    let control = text
        .chars()
        .filter(|c| c.is_control() && !c.is_whitespace())
        .count();
    if control > total / 50 + 2 {
        return None;
    }
    Some(text)
}

fn unique_plan_name(dest: &Path, name: &str, lang: Lang, planned: &[PlanItem]) -> String {
    let mut candidate = fsops::unique_copy_name(dest, name, lang);
    if !planned.iter().any(|p| p.dst == dest.join(&candidate)) {
        return candidate;
    }
    let (stem, ext) = fsops::split_name_ext(name);
    let suffix = match lang {
        Lang::En => " - Copy",
        Lang::Ar => " - نسخة",
    };
    let mut n = 2u32;
    loop {
        candidate = format!("{stem}{suffix} ({n}){ext}");
        if !planned.iter().any(|p| p.dst == dest.join(&candidate)) {
            return candidate;
        }
        n += 1;
    }
}

fn resolve_paste_queue(
    app: &Rc<App>,
    dest: &Path,
    cut: bool,
    queue: &Rc<RefCell<VecDeque<PathBuf>>>,
    plan: &Rc<RefCell<Vec<PlanItem>>>,
) {
    loop {
        let Some(src) = queue.borrow_mut().pop_front() else {
            break;
        };
        let Some(name) = src.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        let dst = dest.join(&name);
        if cut && (src == dst || src.parent() == Some(dest)) {
            continue;
        }
        let meta = std::fs::symlink_metadata(&src).ok();
        let is_dir = meta
            .as_ref()
            .map(|m| m.is_dir() && !m.file_type().is_symlink())
            .unwrap_or(false);
        if is_dir && fsops::is_same_or_inside(dest, &src) {
            app.show_error(Msg::ErrCopyIntoSelf, None);
            plan.borrow_mut().clear();
            return;
        }
        let planned_conflict = plan.borrow().iter().any(|p| p.dst == dst);
        let exists = std::fs::symlink_metadata(&dst).is_ok() || planned_conflict;
        if exists {
            let lang = app.lang();
            let Some(parent) = app.parent_win() else {
                return;
            };
            let app2 = app.clone();
            let dest2 = dest.to_path_buf();
            let queue2 = queue.clone();
            let plan2 = plan.clone();
            let src2 = src.clone();
            let name2 = name.clone();
            dialogs::conflict_choice(
                &parent,
                lang,
                app.dark(),
                app.amoled(),
                &name,
                move |choice| match choice {
                    3 => {
                        plan2.borrow_mut().retain(|p| p.dst != dest2.join(&name2));
                        plan2.borrow_mut().push(PlanItem {
                            src: src2.clone(),
                            dst: dest2.join(&name2),
                            name: name2.clone(),
                            replace: true,
                            cut,
                        });
                        resolve_paste_queue(&app2, &dest2, cut, &queue2, &plan2);
                    }
                    2 => {
                        let new_name = unique_plan_name(&dest2, &name2, lang, &plan2.borrow());
                        let new_dst = dest2.join(&new_name);
                        plan2.borrow_mut().push(PlanItem {
                            src: src2.clone(),
                            dst: new_dst,
                            name: new_name,
                            replace: false,
                            cut,
                        });
                        resolve_paste_queue(&app2, &dest2, cut, &queue2, &plan2);
                    }
                    1 => {
                        resolve_paste_queue(&app2, &dest2, cut, &queue2, &plan2);
                    }
                    _ => {
                        plan2.borrow_mut().clear();
                    }
                },
            );
            return;
        }
        plan.borrow_mut().push(PlanItem {
            src,
            dst,
            name,
            replace: false,
            cut,
        });
    }
    let items: Vec<PlanItem> = std::mem::take(&mut *plan.borrow_mut());
    if items.is_empty() {
        return;
    }
    app.start_paste(items, dest.to_path_buf(), cut);
}

impl App {
    // ------------------------------------------------------------------
    // Popup menus
    // ------------------------------------------------------------------

    pub(crate) fn window_widget(&self) -> Option<gtk::Widget> {
        self.ui
            .borrow()
            .as_ref()
            .map(|u| u.window.clone().upcast::<gtk::Widget>())
    }

    fn fill_sort_menu(self: &Rc<Self>, p: &Rc<Popup>) {
        let lang = self.lang();
        let (key, asc) = {
            let st = self.state.borrow();
            (st.cfg.sort(), st.cfg.sort_asc)
        };
        p.header(t(lang, Msg::SortBy));
        for k in [SortKey::Name, SortKey::DateModified, SortKey::Type, SortKey::Size] {
            let app = self.clone();
            let checked = k == key;
            let next_asc = if checked { asc } else { true };
            p.item(k.label(lang), None, None, checked, true, move || {
                app.set_sort(k, next_asc)
            });
        }
        p.separator();
        {
            let app = self.clone();
            p.item(t(lang, Msg::Ascending), None, None, asc, true, move || {
                app.set_sort(key, true)
            });
        }
        {
            let app = self.clone();
            p.item(t(lang, Msg::Descending), None, None, !asc, true, move || {
                app.set_sort(key, false)
            });
        }
    }

    fn fill_startup_menu(self: &Rc<Self>, p: &Rc<Popup>) {
        let lang = self.lang();
        let cur = self.startup_location();
        p.header(t(lang, Msg::StartupLocation));
        let choices = [
            ("last", Msg::LastFolder),
            ("home", Msg::Home),
            ("thispc", Msg::ThisPC),
            ("desktop", Msg::Desktop),
            ("documents", Msg::Documents),
            ("downloads", Msg::Downloads),
        ];
        for (id, msg) in choices {
            let app = self.clone();
            let checked = cur == id;
            p.item(t(lang, msg), None, None, checked, true, move || {
                app.set_startup_location(id)
            });
        }
    }

    fn fill_view_menu(self: &Rc<Self>, p: &Rc<Popup>) {
        let lang = self.lang();
        let (cur, hidden, extensions, unmounted, single_click) = {
            let st = self.state.borrow();
            (
                st.cfg.view_mode(),
                st.cfg.show_hidden,
                st.cfg.show_extensions,
                st.cfg.show_unmounted_drives,
                st.cfg.single_click,
            )
        };
        p.header(t(lang, Msg::View));
        for m in [ViewMode::Details, ViewMode::Icons, ViewMode::List] {
            let app = self.clone();
            let checked = m == cur;
            p.item(m.label(lang), None, None, checked, true, move || {
                app.set_view_mode(m)
            });
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::HiddenItems),
                None,
                Some("Ctrl+H"),
                hidden,
                true,
                move || app.toggle_hidden(),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::FileExtensions),
                None,
                None,
                extensions,
                true,
                move || app.set_show_extensions(!app.show_extensions()),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::ShowUnmountedDrives),
                None,
                None,
                unmounted,
                true,
                move || app.set_show_unmounted_drives(!app.show_unmounted()),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.submenu(t(lang, Msg::ClickItemsAsFollows), None, move |sub| {
                let lang = app.lang();
                sub.header(t(lang, Msg::ClickItemsAsFollows));
                let a1 = app.clone();
                sub.item(
                    t(lang, Msg::DoubleClickOpen),
                    None,
                    None,
                    !single_click,
                    true,
                    move || a1.set_single_click(false),
                );
                let a2 = app.clone();
                sub.item(
                    t(lang, Msg::SingleClickOpen),
                    None,
                    None,
                    single_click,
                    true,
                    move || a2.set_single_click(true),
                );
            });
        }
    }

    pub fn show_new_menu(self: &Rc<Self>, anchor: &gtk::Button) {
        let lang = self.lang();
        let local = self.current_local_dir().is_some();
        let p = Popup::new();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::NewFolder),
                Some("folder-new-symbolic"),
                Some("Ctrl+Shift+N"),
                false,
                local,
                move || app.action_new_folder(),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::NewTab),
                Some("list-add-symbolic"),
                Some("Ctrl+T"),
                false,
                true,
                move || app.new_tab(None),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::NewWindow),
                Some("window-new-symbolic"),
                Some("Ctrl+N"),
                false,
                true,
                move || app.new_window(None),
            );
        }
        self.remember_popup(&p);
        p.show_below(anchor);
    }

    pub fn show_sort_menu(self: &Rc<Self>, anchor: &gtk::Button) {
        let p = Popup::new();
        self.fill_sort_menu(&p);
        self.remember_popup(&p);
        p.show_below(anchor);
    }

    pub fn show_view_menu(self: &Rc<Self>, anchor: &gtk::Button) {
        let p = Popup::new();
        self.fill_view_menu(&p);
        self.remember_popup(&p);
        p.show_below(anchor);
    }

    pub fn show_more_menu(self: &Rc<Self>, anchor: &gtk::Button) {
        let lang = self.lang();
        let local = self.current_local_dir().is_some();
        let p = Popup::new();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::Undo),
                Some("edit-undo-symbolic"),
                Some("Ctrl+Z"),
                false,
                app.can_undo(),
                move || app.action_undo(),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::SelectAll),
                Some("edit-select-all-symbolic"),
                Some("Ctrl+A"),
                false,
                true,
                move || app.select_all_entries(),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::SelectNone),
                None,
                None,
                false,
                true,
                move || app.select_none_entries(),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::InvertSelection),
                None,
                None,
                false,
                true,
                move || app.invert_selection(),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.submenu(
                t(lang, Msg::SortBy),
                Some("view-sort-ascending-symbolic"),
                move |sub| app.fill_sort_menu(sub),
            );
        }
        {
            let app = self.clone();
            p.submenu(
                t(lang, Msg::View),
                Some("view-grid-symbolic"),
                move |sub| app.fill_view_menu(sub),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::Refresh),
                Some("view-refresh-symbolic"),
                Some("F5"),
                false,
                true,
                move || app.refresh_current(true, None),
            );
        }
        if local {
            let app = self.clone();
            p.item(
                t(lang, Msg::OpenTerminal),
                Some("utilities-terminal-symbolic"),
                None,
                false,
                true,
                move || {
                    if let Some(dir) = app.current_local_dir() {
                        app.action_open_terminal(dir);
                    }
                },
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.submenu(t(lang, Msg::Language), None, move |sub| {
                let cur = app.lang();
                sub.header(t(cur, Msg::Language));
                let a1 = app.clone();
                sub.item(
                    t(cur, Msg::English),
                    None,
                    None,
                    cur == Lang::En,
                    true,
                    move || a1.set_language(Lang::En),
                );
                let a2 = app.clone();
                sub.item(
                    t(cur, Msg::Arabic),
                    None,
                    None,
                    cur == Lang::Ar,
                    true,
                    move || a2.set_language(Lang::Ar),
                );
            });
        }
        {
            let app = self.clone();
            p.submenu(
                t(lang, Msg::StartupLocation),
                Some("go-home-symbolic"),
                move |sub| app.fill_startup_menu(sub),
            );
        }
        {
            let app = self.clone();
            p.submenu(t(lang, Msg::Theme), None, move |sub| {
                let cur = app.theme_mode();
                let lang = app.lang();
                sub.header(t(lang, Msg::Theme));
                let a1 = app.clone();
                sub.item(
                    t(lang, Msg::Light),
                    None,
                    None,
                    cur == ThemeMode::Light,
                    true,
                    move || a1.set_theme_mode(ThemeMode::Light),
                );
                let a2 = app.clone();
                sub.item(
                    t(lang, Msg::Dark),
                    None,
                    None,
                    cur == ThemeMode::Dark,
                    true,
                    move || a2.set_theme_mode(ThemeMode::Dark),
                );
                let a3 = app.clone();
                sub.item(
                    t(lang, Msg::Amoled),
                    None,
                    None,
                    cur == ThemeMode::Amoled,
                    true,
                    move || a3.set_theme_mode(ThemeMode::Amoled),
                );
                let a4 = app.clone();
                sub.item(
                    t(lang, Msg::System),
                    None,
                    None,
                    cur == ThemeMode::System,
                    true,
                    move || a4.set_theme_mode(ThemeMode::System),
                );
            });
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::About),
                Some("help-about-symbolic"),
                Some("F1"),
                false,
                true,
                move || app.action_about(),
            );
        }
        self.remember_popup(&p);
        p.show_below(anchor);
    }

    pub fn show_item_menu(
        self: &Rc<Self>,
        entry: Entry,
        area: &gtk::Widget,
        x: f64,
        y: f64,
    ) {
        let key = entry_key(&entry);
        let is_selected = match self.ui.borrow().clone() {
            Some(ui) => {
                let n = ui.sorted.n_items();
                (0..n).any(|i| {
                    ui.selection.is_selected(i)
                        && entry_at(&ui.selection, i)
                            .map(|e| entry_key(&e) == key)
                            .unwrap_or(false)
                })
            }
            None => false,
        };
        if !is_selected {
            self.select_keys(std::slice::from_ref(&key));
        }

        let lang = self.lang();
        let p = Popup::new();
        if entry.is_trashed() {
            {
                let app = self.clone();
                let e = entry.clone();
                p.item(
                    t(lang, Msg::Restore),
                    Some("edit-undo-symbolic"),
                    None,
                    false,
                    true,
                    move || app.restore_entries_direct(vec![e.clone()]),
                );
            }
            p.separator();
            {
                let app = self.clone();
                let e = entry.clone();
                p.item(
                    t(lang, Msg::DeletePermanent),
                    Some("edit-delete-symbolic"),
                    Some("Delete"),
                    false,
                    true,
                    move || app.delete_entries_direct(vec![e.clone()], true),
                );
            }
            p.separator();
            {
                let app = self.clone();
                let e = entry.clone();
                p.item(
                    t(lang, Msg::Properties),
                    Some("document-properties-symbolic"),
                    Some("Alt+Enter"),
                    false,
                    true,
                    move || {
                        app.open_properties(vec![e.clone()]);
                    },
                );
            }
        } else {
            {
                let app = self.clone();
                let e = entry.clone();
                p.item(
                    t(lang, Msg::Open),
                    Some("document-open-symbolic"),
                    Some("Enter"),
                    false,
                    true,
                    move || app.action_open(e.clone()),
                );
            }
            {
                let app = self.clone();
                let k = key.clone();
                p.item(
                    t(lang, Msg::QuickLook),
                    Some("zoom-fit-best-symbolic"),
                    Some("Space"),
                    false,
                    true,
                    move || {
                        app.select_keys(&[k.clone()]);
                        app.action_quick_look();
                    },
                );
            }
            if entry.is_dir {
                if let Some(dir) = entry.path.clone() {
                    {
                        let app = self.clone();
                        let d = dir.clone();
                        p.item(
                            t(lang, Msg::OpenNewTab),
                            Some("tab-new-symbolic"),
                            None,
                            false,
                            true,
                            move || app.new_tab(Some(Location::Local(d.clone()))),
                        );
                    }
                    {
                        let app = self.clone();
                        let d = dir.clone();
                        p.item(
                            t(lang, Msg::OpenNewWindow),
                            Some("window-new-symbolic"),
                            None,
                            false,
                            true,
                            move || app.new_window(Some(d.clone())),
                        );
                    }
                    {
                        let app = self.clone();
                        let d = dir.clone();
                        p.item(
                            t(lang, Msg::OpenTerminal),
                            Some("utilities-terminal-symbolic"),
                            None,
                            false,
                            true,
                            move || app.action_open_terminal(d.clone()),
                        );
                    }
                }
            }
            p.separator();
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::Cut),
                    Some("edit-cut-symbolic"),
                    Some("Ctrl+X"),
                    false,
                    true,
                    move || app.action_copy(true),
                );
            }
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::Copy),
                    Some("edit-copy-symbolic"),
                    Some("Ctrl+C"),
                    false,
                    true,
                    move || app.action_copy(false),
                );
            }
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::CopyAsPath),
                    Some("edit-copy-symbolic"),
                    None,
                    false,
                    true,
                    move || app.action_copy_path(),
                );
            }
            if fsops::can_compress_zip() {
                let app = self.clone();
                p.item(
                    t(lang, Msg::CompressZip),
                    Some("package-x-generic-symbolic"),
                    None,
                    false,
                    true,
                    move || app.action_compress_zip(),
                );
            }
            if !entry.is_dir {
                if let Some(archive_path) = &entry.path {
                    if fsops::is_archive_name(&entry.name) && fsops::can_extract_path(archive_path) {
                        let app = self.clone();
                        p.item(
                            t(lang, Msg::ExtractHere),
                            Some("folder-new-symbolic"),
                            None,
                            false,
                            true,
                            move || app.action_extract_here(),
                        );
                    }
                }
            }
            p.separator();
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::Rename),
                    Some("document-edit-symbolic"),
                    Some("F2"),
                    false,
                    true,
                    move || app.action_rename(),
                );
            }
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::Delete),
                    Some("edit-delete-symbolic"),
                    Some("Delete"),
                    false,
                    true,
                    move || app.action_delete(false),
                );
            }
            p.separator();
            {
                let app = self.clone();
                let e = entry.clone();
                p.item(
                    t(lang, Msg::Properties),
                    Some("document-properties-symbolic"),
                    Some("Alt+Enter"),
                    false,
                    true,
                    move || {
                        app.open_properties(vec![e.clone()]);
                    },
                );
            }
        }
        if let Some(win_widget) = self.window_widget() {
            let pos = area
                .compute_point(
                    &win_widget,
                    &gtk::graphene::Point::new(x as f32, y as f32),
                )
                .map(|pt| (pt.x() as f64, pt.y() as f64))
                .unwrap_or((x, y));
            self.remember_popup(&p);
            p.show_at(&win_widget, pos.0, pos.1);
        }
    }

    pub fn show_background_menu(self: &Rc<Self>, anchor: &gtk::Widget, x: f64, y: f64) {
        if matches!(self.current_location(), Location::ThisPc) {
            self.show_computer_menu(anchor, x, y);
            return;
        }
        let lang = self.lang();
        let local = self.current_local_dir().is_some();
        let searching = self.search_active();
        let has_clip = self.state.borrow().clipboard.is_some() && !self.paste_busy.get();
        let any = !self.state.borrow().entries.is_empty();
        let p = Popup::new();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::Undo),
                Some("edit-undo-symbolic"),
                Some("Ctrl+Z"),
                false,
                app.can_undo(),
                move || app.action_undo(),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::Paste),
                Some("edit-paste-symbolic"),
                Some("Ctrl+V"),
                false,
                has_clip && local && !searching,
                move || app.action_paste(),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::NewFolder),
                Some("folder-new-symbolic"),
                Some("Ctrl+Shift+N"),
                false,
                local && !searching,
                move || app.action_new_folder(),
            );
        }
        p.separator();
        {
            let app = self.clone();
            p.submenu(
                t(lang, Msg::SortBy),
                Some("view-sort-ascending-symbolic"),
                move |sub| app.fill_sort_menu(sub),
            );
        }
        {
            let app = self.clone();
            p.submenu(
                t(lang, Msg::View),
                Some("view-grid-symbolic"),
                move |sub| app.fill_view_menu(sub),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::Refresh),
                Some("view-refresh-symbolic"),
                Some("F5"),
                false,
                true,
                move || app.refresh_current(true, None),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::SelectAll),
                Some("edit-select-all-symbolic"),
                Some("Ctrl+A"),
                false,
                any,
                move || app.select_all_entries(),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::SelectNone),
                None,
                None,
                false,
                any,
                move || app.select_none_entries(),
            );
        }
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::InvertSelection),
                None,
                None,
                false,
                any,
                move || app.invert_selection(),
            );
        }
        if local {
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::OpenTerminal),
                    Some("utilities-terminal-symbolic"),
                    None,
                    false,
                    true,
                    move || {
                        if let Some(dir) = app.current_local_dir() {
                            app.action_open_terminal(dir);
                        }
                    },
                );
            }
            p.separator();
            {
                let app = self.clone();
                p.item(
                    t(lang, Msg::Properties),
                    Some("document-properties-symbolic"),
                    Some("Alt+Enter"),
                    false,
                    true,
                    move || app.action_properties(),
                );
            }
        }
        self.remember_popup(&p);
        p.show_at(anchor, x, y);
    }

    /// Left-clicking the empty space of a file view clears the selection.
    pub fn attach_blank_click(self: &Rc<Self>, widget: &gtk::Widget) {
        let app = self.clone();
        let area = widget.clone();
        let click = gtk::GestureClick::new();
        click.set_button(1);
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        click.connect_pressed(move |gesture, _, x, y| {
            if let Some(picked) = area.pick(x, y, gtk::PickFlags::DEFAULT) {
                if view_item_under(&picked, &area) {
                    return;
                }
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            app.handle_blank_area_click();
        });
        widget.add_controller(click);
    }

    pub fn attach_background_menu(self: &Rc<Self>, widget: &gtk::Widget) {
        let app = self.clone();
        let area = widget.clone();
        let click = gtk::GestureClick::new();
        click.set_button(3);
        click.connect_pressed(move |gesture, _, x, y| {
            if let Some(picked) = area.pick(x, y, gtk::PickFlags::DEFAULT) {
                if has_item_ancestor(&picked, &area) {
                    return;
                }
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            if let Some(ui) = app.ui.borrow().clone() {
                ui.selection.unselect_all();
            }
            if let Some(win_widget) = app.window_widget() {
                let pos = area
                    .compute_point(
                        &win_widget,
                        &gtk::graphene::Point::new(x as f32, y as f32),
                    )
                    .map(|pt| (pt.x() as f64, pt.y() as f64))
                    .unwrap_or((x, y));
                app.show_background_menu(&win_widget, pos.0, pos.1);
            }
        });
        widget.add_controller(click);
    }

    // ------------------------------------------------------------------
    // Properties window
    // ------------------------------------------------------------------

    pub fn open_properties(self: &Rc<Self>, entries: Vec<Entry>) -> Option<gtk::Window> {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};

        let parent = self.parent_win()?;
        if entries.is_empty() {
            return None;
        }
        let lang = self.lang();
        let dark = self.dark();
        let single = entries.len() == 1;
        let title = if single {
            i18n::properties_of(lang, &entries[0].name)
        } else {
            i18n::properties_of(lang, &i18n::items(lang, entries.len() as u64))
        };
        let window = gtk::Window::builder()
            .transient_for(&parent)
            .modal(false)
            .resizable(false)
            .default_width(460)
            .title(&title)
            .build();
        dialogs::style_window(&window, lang, dark, self.amoled());

        let card = gtk::Box::new(Orientation::Vertical, 8);
        card.add_css_class("dialog-card");
        card.set_margin_top(12);
        card.set_margin_bottom(12);
        card.set_margin_start(12);
        card.set_margin_end(12);

        let header = gtk::Box::new(Orientation::Horizontal, 10);
        let icon = gtk::Image::new();
        icon.set_pixel_size(40);
        icon.add_css_class("prop-icon");
        let heading = if single {
            entries[0].name.clone()
        } else {
            i18n::items(lang, entries.len() as u64)
        };
        let name_lbl = gtk::Label::new(Some(&heading));
        name_lbl.add_css_class("prop-name");
        name_lbl.set_xalign(0.0);
        name_lbl.set_hexpand(true);
        name_lbl.set_halign(Align::Fill);
        name_lbl.set_wrap(true);
        name_lbl.set_selectable(true);
        header.append(&icon);
        header.append(&name_lbl);
        card.append(&header);
        let sep = gtk::Separator::new(Orientation::Horizontal);
        sep.add_css_class("prop-sep");
        card.append(&sep);

        let rows = gtk::Box::new(Orientation::Vertical, 6);
        rows.set_hexpand(true);
        card.append(&rows);

        let add_row = |key: &str, value: &str| -> gtk::Label {
            let row = gtk::Box::new(Orientation::Horizontal, 12);
            row.set_hexpand(true);
            let k = gtk::Label::new(Some(key));
            k.add_css_class("prop-key");
            k.set_xalign(0.0);
            k.set_halign(Align::Start);
            k.set_size_request(118, -1);
            k.set_valign(Align::Start);
            let v = gtk::Label::new(Some(value));
            v.add_css_class("prop-value");
            v.set_xalign(0.0);
            v.set_halign(Align::Fill);
            v.set_hexpand(true);
            v.set_wrap(true);
            v.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            v.set_selectable(true);
            row.append(&k);
            row.append(&v);
            rows.append(&row);
            v
        };

        if single {
            let e = &entries[0];
            icon.set_from_gicon(&e.icon);
            add_row(t(lang, Msg::Type), &model::type_label(e, lang));
            if let Some(p) = &e.path {
                let loc = p
                    .parent()
                    .map(|pp| pp.to_string_lossy().to_string())
                    .unwrap_or_else(|| "/".to_string());
                add_row(t(lang, Msg::Location), &loc);
                if e.is_dir {
                    let size_lbl = add_row(t(lang, Msg::Size), t(lang, Msg::Calculating));
                    let contains_lbl = add_row(t(lang, Msg::Contains), t(lang, Msg::Calculating));
                    let cancel = Arc::new(AtomicBool::new(false));
                    let slot: Arc<Mutex<Option<(u64, u64, u64)>>> = Arc::new(Mutex::new(None));
                    let c2 = cancel.clone();
                    let slot2 = slot.clone();
                    let path2 = p.clone();
                    std::thread::spawn(move || {
                        let stats = model::tree_stats(&path2, &c2);
                        if let Ok(mut g) = slot2.lock() {
                            *g = Some(stats);
                        }
                    });
                    let size_lbl2 = size_lbl.clone();
                    let contains_lbl2 = contains_lbl.clone();
                    let cancel_timer = cancel.clone();
                    glib::timeout_add_local(Duration::from_millis(80), move || {
                        if cancel_timer.load(AtomicOrdering::Relaxed) {
                            return glib::ControlFlow::Break;
                        }
                        let taken = slot.lock().ok().and_then(|mut g| g.take());
                        if let Some((files, dirs, bytes)) = taken {
                            size_lbl2.set_text(&model::format_size(bytes, lang));
                            contains_lbl2
                                .set_text(&i18n::contains_items(lang, files + dirs));
                            return glib::ControlFlow::Break;
                        }
                        glib::ControlFlow::Continue
                    });
                    let cancel_close = cancel.clone();
                    window.connect_close_request(move |_| {
                        cancel_close.store(true, AtomicOrdering::Relaxed);
                        glib::Propagation::Proceed
                    });
                } else {
                    add_row(t(lang, Msg::Size), &model::format_size(e.size, lang));
                }
                if let Ok(md) = std::fs::metadata(p) {
                    if let Some(ts) = model::system_time_to_unix(md.created().ok()) {
                        add_row(t(lang, Msg::Created), &model::format_datetime(ts, lang));
                    }
                    if let Some(ts) = model::system_time_to_unix(md.modified().ok()) {
                        add_row(t(lang, Msg::DateModified), &model::format_datetime(ts, lang));
                    }
                    if let Some(ts) = model::system_time_to_unix(md.accessed().ok()) {
                        add_row(t(lang, Msg::Accessed), &model::format_datetime(ts, lang));
                    }
                    add_row(
                        t(lang, Msg::Permissions),
                        &model::format_permissions(md.permissions().mode()),
                    );
                    add_row(
                        t(lang, Msg::Owner),
                        &format!(
                            "{} ({})",
                            model::owner_name(md.uid()),
                            model::group_name(md.gid())
                        ),
                    );
                }
            } else {
                if let Some(orig) = &e.orig_path {
                    let loc = orig
                        .parent()
                        .map(|pp| pp.to_string_lossy().to_string())
                        .unwrap_or_else(|| "/".to_string());
                    add_row(t(lang, Msg::OriginalLocation), &loc);
                }
                add_row(t(lang, Msg::Size), &model::format_size(e.size, lang));
                if let Some(ts) = e.deletion_date {
                    add_row(t(lang, Msg::DeletedOn), &model::format_datetime(ts, lang));
                }
            }
        } else {
            icon.set_icon_name(Some(if entries.iter().all(|e| e.is_dir) {
                "folder-symbolic"
            } else {
                "text-x-generic-symbolic"
            }));
            let all_dirs = entries.iter().all(|e| e.is_dir);
            let all_files = entries.iter().all(|e| !e.is_dir);
            if all_dirs || all_files {
                add_row(
                    t(lang, Msg::Type),
                    if all_dirs {
                        t(lang, Msg::TypeFolder)
                    } else {
                        t(lang, Msg::TypeFile)
                    },
                );
            }
            let parents: Vec<Option<PathBuf>> = entries
                .iter()
                .map(|e| e.path.as_ref().and_then(|p| p.parent().map(|pp| pp.to_path_buf())))
                .collect();
            if !parents.is_empty() && parents.iter().all(|p| *p == parents[0]) {
                if let Some(Some(p)) = parents.first() {
                    add_row(t(lang, Msg::Location), &p.to_string_lossy());
                }
            }
            let total: u64 = entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
            add_row(t(lang, Msg::Size), &model::format_size(total, lang));
        }

        let buttons = gtk::Box::new(Orientation::Horizontal, 8);
        buttons.set_halign(Align::End);
        buttons.set_margin_top(6);
        let close_btn = gtk::Button::with_label(t(lang, Msg::Close));
        close_btn.add_css_class("dialog-btn");
        buttons.append(&close_btn);
        card.append(&buttons);
        window.set_child(Some(&card));
        {
            let w = window.clone();
            close_btn.connect_clicked(move |_| w.close());
        }
        {
            let w = window.clone();
            let esc = gtk::EventControllerKey::new();
            esc.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape {
                    w.close();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            window.add_controller(esc);
        }
        window.present();
        Some(window)
    }
}

/// Whether a picked widget is part of a file row / grid cell (so a click
/// there is an item click, not a click on blank view background).
fn view_item_under(picked: &gtk::Widget, area: &gtk::Widget) -> bool {
    let mut cur = Some(picked.clone());
    while let Some(w) = cur {
        if w.has_css_class("file-item")
            || w.has_css_class("grid-item")
            || w.has_css_class("pc-item")
        {
            return true;
        }
        let css = w.css_name();
        if css == "row" || css == "cell" || css == "child" {
            return true;
        }
        if &w == area {
            break;
        }
        cur = w.parent();
    }
    let _ = area;
    false
}

/// First descendant widget of type `T` carrying the given CSS class.
pub(crate) fn find_descendant_with_class<T: IsA<gtk::Widget>>(
    root: &gtk::Widget,
    class: &str,
) -> Option<T> {
    fn walk<T: IsA<gtk::Widget>>(w: &gtk::Widget, class: &str) -> Option<T> {
        if w.has_css_class(class) {
            if let Ok(t) = w.clone().downcast::<T>() {
                return Some(t);
            }
        }
        let mut child = w.first_child();
        while let Some(c) = child {
            if let Some(found) = walk::<T>(&c, class) {
                return Some(found);
            }
            child = c.next_sibling();
        }
        None
    }
    walk::<T>(root, class)
}

fn has_item_ancestor(start: &gtk::Widget, stop: &gtk::Widget) -> bool {
    let mut cur = Some(start.clone());
    while let Some(w) = cur {
        if w.has_css_class("file-item")
            || w.has_css_class("grid-item")
            || w.has_css_class("pc-item")
        {
            return true;
        }
        if &w == stop {
            break;
        }
        cur = w.parent();
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditableCmd {
    SelectAll,
    Copy,
    Cut,
    Paste,
    Delete,
}

impl App {
    /// The text input that currently has keyboard focus in the active window
    /// (search box, address bar, rename prompt, ...), if any.
    fn focused_text_input(&self) -> Option<gtk::Editable> {
        let mut focus: Option<gtk::Widget> = None;
        for w in gtk::Window::list_toplevels() {
            if let Some(win) = w.downcast_ref::<gtk::Window>() {
                if win.is_active() {
                    focus = gtk::prelude::GtkWindowExt::focus(win);
                    if focus.is_some() {
                        break;
                    }
                }
            }
        }
        if focus.is_none() {
            if let Some(ui) = self.ui.borrow().clone() {
                focus = gtk::prelude::GtkWindowExt::focus(&ui.window);
            }
        }
        let focus_ref = focus.clone();
        let mut cur = focus;
        while let Some(w) = cur {
            // For an entry the focused widget is its inner GtkText; the
            // enclosing Entry / SearchEntry implements selection and editing
            // on the whole field, so prefer it.
            if !w.is::<gtk::Text>() {
                if let Some(ed) = w.downcast_ref::<gtk::Editable>() {
                    return Some(ed.clone());
                }
            }
            if w.is::<gtk::Window>() {
                break;
            }
            cur = w.parent();
        }
        // Bare editable GtkText with no enclosing entry (fallback).
        focus_ref
            .and_then(|f| f.downcast::<gtk::Text>().ok())
            .map(|t| t.upcast::<gtk::Editable>())
    }

    fn copy_text_to_clipboard(text: &str) {
        if let Some(display) = gtk::gdk::Display::default() {
            display.clipboard().set_text(text);
        }
    }

    /// When a text field has focus, apply a text-editing command to it and
    /// return true, so keyboard shortcuts edit the text instead of the file
    /// list behind the field.
    fn delegate_editable_cmd(&self, cmd: EditableCmd) -> bool {
        let Some(ed) = self.focused_text_input() else {
            return false;
        };
        match cmd {
            EditableCmd::SelectAll => {
                ed.select_region(0, -1);
            }
            EditableCmd::Copy => {
                if let Some((start, end)) = ed.selection_bounds() {
                    let text = ed.chars(start, end);
                    Self::copy_text_to_clipboard(text.as_str());
                }
            }
            EditableCmd::Cut => {
                if let Some((start, end)) = ed.selection_bounds() {
                    let text = ed.chars(start, end);
                    Self::copy_text_to_clipboard(text.as_str());
                    ed.delete_selection();
                }
            }
            EditableCmd::Paste => {
                // Read the clipboard asynchronously and insert plain text at
                // the cursor (replacing any selection).
                let Some(display) = gtk::gdk::Display::default() else {
                    return true;
                };
                let clipboard = display.clipboard();
                let target = ed.clone();
                clipboard.read_text_async(None::<&gio::Cancellable>, move |res| {
                    if let Ok(Some(text)) = res {
                        let s = text.as_str();
                        if s.is_empty() {
                            return;
                        }
                        target.delete_selection();
                        let mut pos = target.position();
                        target.insert_text(s, &mut pos);
                        target.set_position(pos);
                    }
                });
            }
            EditableCmd::Delete => {
                if ed.selection_bounds().is_some() {
                    ed.delete_selection();
                } else {
                    let pos = ed.position();
                    let len = ed.text().chars().count() as i32;
                    if pos >= 0 && pos < len {
                        ed.delete_text(pos, pos + 1);
                        ed.set_position(pos);
                    }
                }
            }
        }
        true
    }

    /// True when a text field has focus (used to keep non-editing shortcuts
    /// from acting on the file list while the user is typing).
    pub(crate) fn has_focused_text_input(&self) -> bool {
        self.focused_text_input().is_some()
    }
}

fn add_action<F: Fn() + 'static>(group: &gio::SimpleActionGroup, name: &str, f: F) {
    let action = gio::SimpleAction::new(name, None);
    action.connect_activate(move |_, _| f());
    group.add_action(&action);
}

/// Keyboard shortcuts for the application actions: (action name, accelerator).
const SHORTCUTS: &[(&str, &str)] = &[
    ("copy", "<Control>c"),
    ("cut", "<Control>x"),
    ("paste", "<Control>v"),
    ("select-all", "<Control>a"),
    ("undo", "<Control>z"),
    ("reopen-tab", "<Control><Shift>t"),
    ("new-tab", "<Control>t"),
    ("close-tab", "<Control>w"),
    ("new-window", "<Control>n"),
    ("new-folder", "<Control><Shift>n"),
    ("rename", "F2"),
    ("delete", "Delete"),
    ("permanent-delete", "<Shift>Delete"),
    ("refresh", "F5"),
    ("search", "<Control>f"),
    ("address", "<Control>l"),
    ("up", "<Alt>Up"),
    ("back", "<Alt>Left"),
    ("forward", "<Alt>Right"),
    ("properties", "<Alt>Return"),
    ("about", "F1"),
    ("toggle-hidden", "<Control>h"),
];

/// Expose the app action group on `window` and install the global keyboard
/// shortcuts through a GtkShortcutController. This is the same mechanism
/// GtkApplicationWindow uses for accelerators, but avoids GtkApplication's
/// ~60 ms D-Bus startup cost.
pub(crate) fn install_window_actions(app: &Rc<App>, window: &gtk::Window) {
    window.insert_action_group("app", Some(&app.action_group));
    let controller = gtk::ShortcutController::new();
    controller.set_scope(gtk::ShortcutScope::Global);
    for (name, accel) in SHORTCUTS {
        if let Some(trigger) = gtk::ShortcutTrigger::parse_string(accel) {
            let action = gtk::NamedAction::new(&format!("app.{name}"));
            controller.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(action)));
        }
    }
    window.add_controller(controller);
    // Window-level capture handler: Escape clears the file selection and
    // typing letters jumps to matching files (Windows Explorer style).
    {
        let app = app.clone();
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        key.connect_key_pressed(move |_, key, _, mods| app.handle_window_key(key, mods));
        window.add_controller(key);
    }
    // Clicking anywhere outside an active inline-rename box moves focus out
    // of it, letting the focus-leave handler commit the rename (Windows style).
    {
        let app = app.clone();
        let click = gtk::GestureClick::new();
        click.set_button(1);
        click.set_propagation_phase(gtk::PropagationPhase::Capture);
        click.connect_pressed(move |_, _, x, y| {
            let Some(entry) = app.rename_state.borrow().as_ref().map(|r| r.entry.clone()) else {
                return;
            };
            let Some(ui) = app.ui.borrow().clone() else {
                return;
            };
            let Some(picked) = ui.window.pick(x, y, gtk::PickFlags::DEFAULT) else {
                return;
            };
            let win: &gtk::Widget = ui.window.upcast_ref();
            let entry_ptr = entry.as_ptr() as usize;
            let win_ptr = win.as_ptr() as usize;
            let mut cur = Some(picked);
            while let Some(w) = cur {
                let w_ptr = w.as_ptr() as usize;
                if w_ptr == entry_ptr {
                    return; // clicked inside the edit box (cursor placement)
                }
                if w_ptr == win_ptr {
                    break;
                }
                cur = w.parent();
            }
            let _ = gtk::prelude::GtkWindowExt::set_focus(&ui.window, None::<&gtk::Widget>);
        });
        window.add_controller(click);
    }
}

/// Register application-wide actions.
pub fn register_actions(app: &Rc<App>) {
    let a = app.action_group.clone();

    {
        let app = app.clone();
        add_action(&a, "copy", move || {
            if !app.delegate_editable_cmd(EditableCmd::Copy) {
                app.action_copy(false);
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "cut", move || {
            if !app.delegate_editable_cmd(EditableCmd::Cut) {
                app.action_copy(true);
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "paste", move || {
            if !app.delegate_editable_cmd(EditableCmd::Paste) {
                app.action_paste();
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "select-all", move || {
            if !app.delegate_editable_cmd(EditableCmd::SelectAll) {
                app.select_all_entries();
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "undo", move || {
            if !app.has_focused_text_input() {
                app.action_undo();
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "reopen-tab", move || app.reopen_closed_tab());
    }
    {
        let app = app.clone();
        add_action(&a, "new-tab", move || app.new_tab(None));
    }
    {
        let app = app.clone();
        add_action(&a, "close-tab", move || {
            let idx = app.state.borrow().active;
            app.close_tab(idx);
        });
    }
    {
        let app = app.clone();
        add_action(&a, "new-window", move || app.new_window(None));
    }
    {
        let app = app.clone();
        add_action(&a, "new-folder", move || app.action_new_folder());
    }
    {
        let app = app.clone();
        add_action(&a, "rename", move || app.action_rename());
    }
    {
        let app = app.clone();
        add_action(&a, "delete", move || {
            if !app.delegate_editable_cmd(EditableCmd::Delete) {
                app.action_delete(false);
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "permanent-delete", move || {
            if !app.delegate_editable_cmd(EditableCmd::Cut) {
                app.action_delete(true);
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "refresh", move || app.refresh_current(true, None));
    }
    {
        let app = app.clone();
        add_action(&a, "search", move || {
            if let Some(ui) = app.ui.borrow().clone() {
                ui.search_entry.grab_focus();
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "address", move || app.enter_address_mode());
    }
    {
        let app = app.clone();
        add_action(&a, "up", move || app.go_up());
    }
    {
        let app = app.clone();
        add_action(&a, "back", move || app.go_history(-1));
    }
    {
        let app = app.clone();
        add_action(&a, "forward", move || app.go_history(1));
    }
    {
        let app = app.clone();
        add_action(&a, "properties", move || app.action_properties());
    }
    {
        let app = app.clone();
        add_action(&a, "about", move || app.action_about());
    }
    {
        let app = app.clone();
        add_action(&a, "toggle-hidden", move || {
            if !app.has_focused_text_input() {
                app.toggle_hidden();
            }
        });
    }
    {
        let app = app.clone();
        add_action(&a, "open-terminal", move || {
            if let Some(dir) = app.current_local_dir() {
                app.action_open_terminal(dir);
            }
        });
    }

}

#[cfg(test)]
mod tests {
    use super::compute_paste_progress;

    #[test]
    fn byte_progress_percentages() {
        // First of two 500-byte items, nothing copied yet.
        assert_eq!(compute_paste_progress(0, 1000, 0, 0, 500, 0, 2).1, 0);
        // A quarter of the first item copied.
        assert_eq!(compute_paste_progress(250, 1000, 0, 0, 500, 0, 2).1, 25);
        // Second item: 500 bytes committed, 200 of its 500 bytes copied.
        assert_eq!(compute_paste_progress(700, 1000, 500, 500, 500, 1, 2).1, 70);
        // Progress reported for one item is clamped to that item's size.
        assert_eq!(compute_paste_progress(5000, 1000, 0, 0, 500, 0, 2).1, 50);
        let (fraction, pct) = compute_paste_progress(1000, 1000, 500, 500, 500, 1, 2);
        assert!((fraction - 1.0).abs() < 1e-9);
        assert_eq!(pct, 100);
    }

    #[test]
    fn item_count_fallback_when_total_bytes_is_zero() {
        assert_eq!(compute_paste_progress(0, 0, 0, 0, 0, 0, 4).1, 0);
        assert_eq!(compute_paste_progress(0, 0, 0, 0, 0, 1, 4).1, 25);
        assert_eq!(compute_paste_progress(0, 0, 0, 0, 0, 3, 4).1, 75);
        assert_eq!(compute_paste_progress(0, 0, 0, 0, 0, 4, 4).1, 100);
    }
}
