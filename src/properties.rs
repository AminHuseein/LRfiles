//! Dolphin-style multi-tab Properties window.
//!
//! Tabs: General, Permissions, Checksums and Details. The dialog is fully
//! interactive: rename from General, change POSIX permissions/ownership from
//! Permissions (with an advanced permission editor), calculate MD5/SHA1/
//! SHA256/SHA512 checksums and compare an expected checksum, and edit
//! tags/rating/comment stored per path under `$XDG_DATA_HOME/lrfiles`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gio::prelude::*;
use gtk::prelude::*;
use gtk::{glib, Align, Orientation};
use serde::{Deserialize, Serialize};

use crate::app::App;
use crate::dialogs;
use crate::fsops;
use crate::i18n::{self, t, Lang, Msg};
use crate::model::{self, Entry};

// ---------------------------------------------------------------------------
// Per-file metadata (Details tab)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct FileMetadata {
    tags: Vec<String>,
    rating: u8,
    comment: String,
}

impl FileMetadata {
    fn is_empty(&self) -> bool {
        self.tags.is_empty() && self.rating == 0 && self.comment.trim().is_empty()
    }
}

fn metadata_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| glib::home_dir().join(".local").join("share"));
    base.join("lrfiles").join("metadata.json")
}

fn load_metadata_map() -> HashMap<String, FileMetadata> {
    let Ok(text) = fs::read_to_string(metadata_path()) else {
        return HashMap::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn metadata_for(path: &Path) -> FileMetadata {
    let key = path.to_string_lossy().to_string();
    load_metadata_map().remove(&key).unwrap_or_default()
}

fn update_metadata(
    old_key: &str,
    new_key: &str,
    meta: &FileMetadata,
    lang: Lang,
) -> Result<(), String> {
    let mut map = load_metadata_map();
    if old_key != new_key {
        map.remove(old_key);
    }
    if meta.is_empty() {
        map.remove(new_key);
    } else {
        map.insert(new_key.to_string(), meta.clone());
    }
    let path = metadata_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|_| t(lang, Msg::ErrMetadata).to_string())?;
    }
    let text =
        serde_json::to_string_pretty(&map).map_err(|_| t(lang, Msg::ErrMetadata).to_string())?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|_| t(lang, Msg::ErrMetadata).to_string())?;
    fs::rename(&tmp, &path).map_err(|_| t(lang, Msg::ErrMetadata).to_string())?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Small UI helpers
// ---------------------------------------------------------------------------

fn page_box() -> gtk::Box {
    let page = gtk::Box::new(Orientation::Vertical, 8);
    page.add_css_class("prop-page");
    page.set_hexpand(true);
    page.set_vexpand(true);
    page
}

fn section_separator() -> gtk::Separator {
    let sep = gtk::Separator::new(Orientation::Horizontal);
    sep.add_css_class("prop-sep");
    sep
}

fn value_label(text: &str) -> gtk::Label {
    let lbl = gtk::Label::new(Some(text));
    lbl.add_css_class("prop-value");
    lbl.set_xalign(0.0);
    lbl.set_halign(Align::Fill);
    lbl.set_hexpand(true);
    lbl.set_wrap(true);
    lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    lbl.set_selectable(true);
    lbl
}

fn prop_row_with(
    label: &str,
    value: &impl IsA<gtk::Widget>,
    top_align: bool,
) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 12);
    row.add_css_class("prop-row");
    row.set_hexpand(true);
    let key = gtk::Label::new(Some(label));
    key.add_css_class("prop-key");
    key.set_xalign(1.0);
    key.set_halign(Align::End);
    key.set_valign(if top_align { Align::Start } else { Align::Center });
    key.set_size_request(112, -1);
    key.set_wrap(true);
    key.set_justify(gtk::Justification::Right);
    let val: &gtk::Widget = value.upcast_ref();
    val.set_hexpand(true);
    if !top_align {
        val.set_valign(Align::Center);
    }
    row.append(&key);
    row.append(val);
    row
}

fn add_info_row(rows: &gtk::Box, label: &str, text: &str) -> gtk::Label {
    let lbl = value_label(text);
    let row = prop_row_with(label, &lbl, false);
    rows.append(&row);
    lbl
}

fn add_widget_row(rows: &gtk::Box, label: &str, widget: &impl IsA<gtk::Widget>, top_align: bool) {
    let row = prop_row_with(label, widget, top_align);
    rows.append(&row);
}

fn group_digits(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn size_exact(lang: Lang, bytes: u64) -> String {
    let formatted = model::format_size(bytes, lang);
    if bytes < 1024 {
        return formatted;
    }
    match lang {
        Lang::En => format!("{formatted} ({} bytes)", group_digits(bytes)),
        Lang::Ar => format!("{formatted} ({} بايت)", group_digits(bytes)),
    }
}

fn format_time_or_dash(ts: Option<i64>, lang: Lang) -> String {
    match ts {
        Some(ts) => model::format_datetime(ts, lang),
        None => "—".to_string(),
    }
}

fn tab_button(label: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("prop-tab");
    btn.set_focus_on_click(false);
    let lbl = gtk::Label::new(Some(label));
    lbl.set_halign(Align::Center);
    lbl.set_xalign(0.5);
    btn.set_child(Some(&lbl));
    btn.set_hexpand(true);
    btn
}

fn action_button(label: &str, icon: Option<&str>, primary: bool) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("dialog-btn");
    btn.add_css_class("prop-action-btn");
    if primary {
        btn.add_css_class("primary");
    }
    let row = gtk::Box::new(Orientation::Horizontal, 6);
    row.set_halign(Align::Center);
    if let Some(icon) = icon {
        let img = gtk::Image::from_icon_name(icon);
        img.set_pixel_size(15);
        row.append(&img);
    }
    let lbl = gtk::Label::new(Some(label));
    row.append(&lbl);
    btn.set_child(Some(&row));
    btn
}

// ---------------------------------------------------------------------------
// File handlers / permissions helpers
// ---------------------------------------------------------------------------

fn rw_id(bits: u32) -> &'static str {
    match bits & 0o6 {
        0o6 => "6",
        0o4 => "4",
        0o2 => "2",
        _ => "0",
    }
}

fn rw_bits(id: Option<&str>) -> u32 {
    match id.unwrap_or("6") {
        "6" => 0o6,
        "4" => 0o4,
        "2" => 0o2,
        _ => 0,
    }
}

fn parse_id_names(path: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.lines() {
            let mut parts = line.split(':');
            let name = parts.next().unwrap_or("").trim();
            let _pw = parts.next();
            let id_s = parts.next().unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            if let Ok(id) = id_s.parse::<u32>() {
                out.push((id, name.to_string()));
            }
        }
    }
    out
}

fn users_list(current_uid: u32) -> Vec<(u32, String)> {
    let mut list = parse_id_names("/etc/passwd");
    if !list.iter().any(|(id, _)| *id == current_uid) {
        list.push((current_uid, model::owner_name(current_uid)));
    }
    list.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    list.dedup_by(|a, b| a.0 == b.0);
    list
}

fn groups_list(current_gid: u32) -> Vec<(u32, String)> {
    let mut list = parse_id_names("/etc/group");
    if !list.iter().any(|(id, _)| *id == current_gid) {
        list.push((current_gid, model::group_name(current_gid)));
    }
    list.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    list.dedup_by(|a, b| a.0 == b.0);
    list
}

fn fill_id_combo(combo: &gtk::ComboBoxText, items: &[(u32, String)], selected: u32) {
    combo.remove_all();
    for (id, name) in items {
        combo.append(Some(&id.to_string()), name);
    }
    let id_s = selected.to_string();
    if !combo.set_active_id(Some(&id_s)) {
        combo.append(Some(&id_s), &id_s);
        combo.set_active_id(Some(&id_s));
    }
}

fn combo_id(combo: &gtk::ComboBoxText) -> Option<u32> {
    combo.active_id().and_then(|s| s.parse::<u32>().ok())
}

fn change_ownership(path: &Path, uid: u32, gid: u32, lang: Lang) -> Result<(), String> {
    let spec = format!("{uid}:{gid}");
    let direct = std::process::Command::new("chown")
        .arg("-h")
        .arg(&spec)
        .arg("--")
        .arg(path)
        .status();
    if let Ok(s) = direct {
        if s.success() {
            return Ok(());
        }
    }
    if let Ok(s) = std::process::Command::new("pkexec")
        .arg("chown")
        .arg("-h")
        .arg(&spec)
        .arg("--")
        .arg(path)
        .status()
    {
        if s.success() {
            return Ok(());
        }
    }
    Err(t(lang, Msg::ErrOwnership).to_string())
}

#[derive(Clone)]
struct PermUi {
    owner: gtk::ComboBoxText,
    group: gtk::ComboBoxText,
    others: gtk::ComboBoxText,
    exec_check: gtk::CheckButton,
    exec_mask: Rc<Cell<u32>>,
    special_mask: Rc<Cell<u32>>,
    syncing: Rc<Cell<bool>>,
}

impl PermUi {
    fn mode(&self) -> u32 {
        let owner = rw_bits(self.owner.active_id().as_deref());
        let group = rw_bits(self.group.active_id().as_deref());
        let others = rw_bits(self.others.active_id().as_deref());
        (owner << 6) | (group << 3) | others | self.exec_mask.get() | self.special_mask.get()
    }

    fn set_mode(&self, mode: u32) {
        self.owner.set_active_id(Some(rw_id((mode >> 6) & 0o6)));
        self.group.set_active_id(Some(rw_id((mode >> 3) & 0o6)));
        self.others.set_active_id(Some(rw_id(mode & 0o6)));
        self.exec_mask.set(mode & 0o111);
        self.special_mask.set(mode & 0o7000);
        self.syncing.set(true);
        self.exec_check.set_active((mode & 0o111) != 0);
        self.syncing.set(false);
    }
}

fn permission_combo() -> gtk::ComboBoxText {
    let combo = gtk::ComboBoxText::new();
    combo.add_css_class("prop-combo");
    combo
}

fn fill_permission_combo(combo: &gtk::ComboBoxText, lang: Lang) {
    combo.append(Some("6"), t(lang, Msg::CanViewModify));
    combo.append(Some("4"), t(lang, Msg::CanViewOnly));
    combo.append(Some("2"), t(lang, Msg::CanModifyOnly));
    combo.append(Some("0"), t(lang, Msg::NoAccess));
}

fn open_advanced_permissions(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    mode: u32,
    on_ok: impl Fn(u32) + 'static,
) -> gtk::Window {
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .default_width(360)
        .title(t(lang, Msg::AdvancedPermissions))
        .build();
    dialogs::style_window(&window, lang, dark, amoled);
    window.add_css_class("properties-window");
    window.add_css_class("prop-advanced-window");

    let root = gtk::Box::new(Orientation::Vertical, 12);
    root.add_css_class("prop-advanced-root");

    let grid = gtk::Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(16);
    grid.set_halign(Align::Center);
    grid.set_hexpand(true);

    for (col, msg) in [(1, Msg::Read), (2, Msg::Write), (3, Msg::Execute)] {
        let h = gtk::Label::new(Some(t(lang, msg)));
        h.add_css_class("prop-advanced-head");
        h.set_halign(Align::Center);
        grid.attach(&h, col, 0, 1, 1);
    }
    let rows = [
        (Msg::Owner, 0u32, 0o400, 0o200, 0o100),
        (Msg::Group, 1u32, 0o040, 0o020, 0o010),
        (Msg::Others, 2u32, 0o004, 0o002, 0o001),
    ];
    let mut checks: Vec<Vec<gtk::CheckButton>> = Vec::new();
    for (row_idx, (msg, _shift, r_bit, w_bit, x_bit)) in rows.iter().enumerate() {
        let lbl = gtk::Label::new(Some(t(lang, *msg)));
        lbl.add_css_class("prop-key");
        lbl.set_xalign(1.0);
        lbl.set_halign(Align::End);
        lbl.set_hexpand(true);
        grid.attach(&lbl, 0, row_idx as i32 + 1, 1, 1);
        let mut row_checks = Vec::new();
        for (col, bit) in [r_bit, w_bit, x_bit].iter().enumerate() {
            let check = gtk::CheckButton::new();
            check.set_active(mode & *bit != 0);
            check.set_halign(Align::Center);
            grid.attach(&check, col as i32 + 1, row_idx as i32 + 1, 1, 1);
            row_checks.push(check);
        }
        checks.push(row_checks);
    }

    let specials = gtk::Box::new(Orientation::Vertical, 6);
    specials.set_halign(Align::Start);
    let suid = gtk::CheckButton::with_label(t(lang, Msg::SetUid));
    suid.set_active(mode & 0o4000 != 0);
    let sgid = gtk::CheckButton::with_label(t(lang, Msg::SetGid));
    sgid.set_active(mode & 0o2000 != 0);
    let sticky = gtk::CheckButton::with_label(t(lang, Msg::StickyBit));
    sticky.set_active(mode & 0o1000 != 0);
    specials.append(&suid);
    specials.append(&sgid);
    specials.append(&sticky);

    root.append(&grid);
    root.append(&specials);

    let buttons = gtk::Box::new(Orientation::Horizontal, 8);
    buttons.set_halign(Align::End);
    buttons.set_hexpand(true);
    let cancel_btn = action_button(t(lang, Msg::Cancel), Some("process-stop-symbolic"), false);
    let ok_btn = action_button(t(lang, Msg::OK), Some("object-select-symbolic"), true);
    buttons.append(&cancel_btn);
    buttons.append(&ok_btn);
    root.append(&buttons);

    window.set_child(Some(&root));
    window.set_default_widget(Some(&ok_btn));

    {
        let w = window.clone();
        cancel_btn.connect_clicked(move |_| w.close());
    }
    {
        let w = window.clone();
        let checks = checks.clone();
        let suid = suid.clone();
        let sgid = sgid.clone();
        let sticky = sticky.clone();
        ok_btn.connect_clicked(move |_| {
            let bits = [
                (0o400, 0o200, 0o100),
                (0o040, 0o020, 0o010),
                (0o004, 0o002, 0o001),
            ];
            let mut new_mode = 0u32;
            for (row_idx, row_bits) in bits.iter().enumerate() {
                if checks[row_idx][0].is_active() {
                    new_mode |= row_bits.0;
                }
                if checks[row_idx][1].is_active() {
                    new_mode |= row_bits.1;
                }
                if checks[row_idx][2].is_active() {
                    new_mode |= row_bits.2;
                }
            }
            if suid.is_active() {
                new_mode |= 0o4000;
            }
            if sgid.is_active() {
                new_mode |= 0o2000;
            }
            if sticky.is_active() {
                new_mode |= 0o1000;
            }
            on_ok(new_mode);
            w.close();
        });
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
    window
}

// ---------------------------------------------------------------------------
// "Open with" chooser
// ---------------------------------------------------------------------------

fn open_with_chooser(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    content_type: &str,
    refresh: Rc<dyn Fn()>,
) -> gtk::Window {
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .default_width(390)
        .title(t(lang, Msg::OpenWithTitle))
        .build();
    dialogs::style_window(&window, lang, dark, amoled);
    window.add_css_class("properties-window");
    window.add_css_class("prop-openwith-window");

    let root = gtk::Box::new(Orientation::Vertical, 10);
    root.add_css_class("prop-page");

    let mut apps: Vec<gio::AppInfo> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut add_app = |info: gio::AppInfo| {
        let key = info
            .id()
            .map(|s| s.to_string())
            .unwrap_or_else(|| info.name().to_string());
        if !seen.contains(&key) {
            seen.push(key);
            apps.push(info);
        }
    };
    for info in gio::AppInfo::recommended_for_type(content_type) {
        add_app(info);
    }
    for info in gio::AppInfo::all_for_type(content_type) {
        add_app(info);
    }

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_min_content_height(240);
    scrolled.set_max_content_height(360);
    scrolled.set_propagate_natural_height(true);
    scrolled.add_css_class("prop-app-list-scroll");

    let list = gtk::ListBox::new();
    list.add_css_class("prop-app-list");
    list.set_selection_mode(gtk::SelectionMode::None);
    if apps.is_empty() {
        let empty = gtk::Label::new(Some(t(lang, Msg::NoApplication)));
        empty.add_css_class("dialog-note");
        empty.set_margin_top(20);
        empty.set_margin_bottom(20);
        list.append(&empty);
    }
    let error_label = gtk::Label::new(None);
    error_label.add_css_class("prop-error");
    error_label.set_xalign(0.0);
    error_label.set_halign(Align::Fill);
    error_label.set_wrap(true);
    error_label.set_visible(false);
    for app in apps {
        let btn = gtk::Button::new();
        btn.add_css_class("prop-app-row");
        let row = gtk::Box::new(Orientation::Horizontal, 10);
        let icon = gtk::Image::new();
        icon.set_pixel_size(24);
        if let Some(gicon) = app.icon() {
            icon.set_from_gicon(&gicon);
        } else {
            icon.set_icon_name(Some("application-x-executable-symbolic"));
        }
        let col = gtk::Box::new(Orientation::Vertical, 1);
        col.set_hexpand(true);
        let name = gtk::Label::new(Some(&app.display_name()));
        name.add_css_class("prop-app-name");
        name.set_xalign(0.0);
        name.set_halign(Align::Fill);
        name.set_ellipsize(gtk::pango::EllipsizeMode::End);
        col.append(&name);
        if let Some(desc) = app.description() {
            let d = gtk::Label::new(Some(&desc));
            d.add_css_class("prop-app-desc");
            d.set_xalign(0.0);
            d.set_halign(Align::Fill);
            d.set_ellipsize(gtk::pango::EllipsizeMode::End);
            col.append(&d);
        }
        row.append(&icon);
        row.append(&col);
        btn.set_child(Some(&row));
        {
            let win = window.clone();
            let refresh = refresh.clone();
            let error_label = error_label.clone();
            let ct = content_type.to_string();
            btn.connect_clicked(move |_| {
                match app.set_as_default_for_type(&ct) {
                    Ok(()) => {
                        refresh();
                        win.close();
                    }
                    Err(_) => {
                        error_label.set_text(t(lang, Msg::ErrGeneric));
                        error_label.set_visible(true);
                    }
                }
            });
        }
        list.append(&btn);
    }
    scrolled.set_child(Some(&list));
    root.append(&scrolled);
    root.append(&error_label);

    let buttons = gtk::Box::new(Orientation::Horizontal, 8);
    buttons.set_halign(Align::End);
    let cancel_btn = action_button(t(lang, Msg::Cancel), Some("process-stop-symbolic"), false);
    buttons.append(&cancel_btn);
    root.append(&buttons);
    window.set_child(Some(&root));

    {
        let w = window.clone();
        cancel_btn.connect_clicked(move |_| w.close());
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
    window
}

// ---------------------------------------------------------------------------
// Checksums
// ---------------------------------------------------------------------------

fn compute_checksum(
    path: &Path,
    checksum_type: glib::ChecksumType,
    cancel: &AtomicBool,
) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut checksum = glib::Checksum::new(checksum_type).ok_or_else(|| "checksum".to_string())?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("canceled".to_string());
        }
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        checksum.update(&buf[..n]);
    }
    checksum.string().ok_or_else(|| "checksum".to_string())
}

fn refresh_checksum_status(
    expected: &gtk::Entry,
    results: &Rc<RefCell<Vec<gtk::Entry>>>,
    status: &gtk::Label,
    lang: Lang,
) {
    let exp = expected.text().trim().to_lowercase();
    if exp.is_empty() {
        status.set_visible(false);
        return;
    }
    let mut any = false;
    let mut matched = false;
    for entry in results.borrow().iter() {
        if !gtk::prelude::WidgetExt::is_visible(entry) {
            continue;
        }
        let text = entry.text().trim().to_lowercase();
        if text.is_empty() || entry.has_css_class("checksum-failed") {
            continue;
        }
        any = true;
        if text == exp {
            matched = true;
            break;
        }
    }
    status.remove_css_class("checksum-match");
    status.remove_css_class("checksum-mismatch");
    if !any {
        status.set_visible(false);
        return;
    }
    if matched {
        status.set_text(t(lang, Msg::ChecksumMatches));
        status.add_css_class("checksum-match");
    } else {
        status.set_text(t(lang, Msg::ChecksumMismatch));
        status.add_css_class("checksum-mismatch");
    }
    status.set_visible(true);
}

fn build_checksums_page(
    path: &Path,
    is_dir: bool,
    lang: Lang,
    cancel: &Arc<AtomicBool>,
) -> gtk::Box {
    let page = page_box();
    let intro = gtk::Label::new(Some(t(lang, Msg::ChecksumsIntro)));
    intro.add_css_class("prop-note");
    intro.set_xalign(0.0);
    intro.set_halign(Align::Fill);
    intro.set_wrap(true);
    intro.set_max_width_chars(48);
    page.append(&intro);

    if is_dir {
        let note = gtk::Label::new(Some(t(lang, Msg::ChecksumFolderNote)));
        note.add_css_class("prop-note");
        note.set_xalign(0.0);
        note.set_halign(Align::Fill);
        note.set_wrap(true);
        page.append(&note);
        return page;
    }

    let expected_row = gtk::Box::new(Orientation::Horizontal, 8);
    expected_row.set_hexpand(true);
    let expected = gtk::Entry::new();
    expected.add_css_class("checksum-expected");
    expected.set_placeholder_text(Some(t(lang, Msg::ExpectedChecksum)));
    expected.set_hexpand(true);
    let paste_btn = action_button(t(lang, Msg::Paste), Some("edit-paste-symbolic"), false);
    paste_btn.add_css_class("checksum-paste");
    expected_row.append(&expected);
    expected_row.append(&paste_btn);
    page.append(&expected_row);

    let status = gtk::Label::new(None);
    status.add_css_class("checksum-status");
    status.set_xalign(0.0);
    status.set_halign(Align::Fill);
    status.set_visible(false);
    page.append(&status);
    page.append(&section_separator());

    let results: Rc<RefCell<Vec<gtk::Entry>>> = Rc::new(RefCell::new(Vec::new()));

    {
        let expected = expected.clone();
        let results = results.clone();
        let status = status.clone();
        expected.connect_changed(move |entry| {
            refresh_checksum_status(entry, &results, &status, lang);
        });
    }
    {
        let expected = expected.clone();
        paste_btn.connect_clicked(move |_| {
            let Some(display) = gtk::gdk::Display::default() else {
                return;
            };
            let clipboard = display.clipboard();
            let target = expected.clone();
            clipboard.read_text_async(None::<&gio::Cancellable>, move |res| {
                if let Ok(Some(text)) = res {
                    target.set_text(text.trim());
                }
            });
        });
    }

    let algorithms = [
        ("md5", "MD5:", glib::ChecksumType::Md5),
        ("sha1", "SHA1:", glib::ChecksumType::Sha1),
        ("sha256", "SHA256:", glib::ChecksumType::Sha256),
        ("sha512", "SHA512:", glib::ChecksumType::Sha512),
    ];
    for (key, label, checksum_type) in algorithms {
        let block = gtk::Box::new(Orientation::Vertical, 4);
        block.add_css_class("checksum-block");
        let top = gtk::Box::new(Orientation::Horizontal, 8);
        let alg = gtk::Label::new(Some(label));
        alg.add_css_class("prop-check-alg");
        alg.set_xalign(0.0);
        alg.set_halign(Align::Start);
        alg.set_size_request(64, -1);
        let calc_btn = gtk::Button::with_label(t(lang, Msg::Calculate));
        calc_btn.add_css_class("dialog-btn");
        calc_btn.add_css_class("prop-calc-btn");
        calc_btn.add_css_class(&format!("checksum-calc-{key}"));
        top.append(&alg);
        top.append(&calc_btn);
        block.append(&top);

        let result = gtk::Entry::new();
        result.add_css_class("prop-checksum-result");
        result.add_css_class(&format!("checksum-result-{key}"));
        result.set_editable(false);
        result.set_visible(false);
        result.set_hexpand(true);
        result.set_width_chars(8);
        block.append(&result);
        results.borrow_mut().push(result.clone());
        page.append(&block);

        {
            let path = path.to_path_buf();
            let calc_btn = calc_btn.clone();
            let result = result.clone();
            let results = results.clone();
            let expected = expected.clone();
            let status = status.clone();
            let cancel = cancel.clone();
            calc_btn.connect_clicked(move |btn| {
                result.set_visible(false);
                result.remove_css_class("checksum-failed");
                btn.set_label(t(lang, Msg::Calculating));
                btn.set_sensitive(false);
                refresh_checksum_status(&expected, &results, &status, lang);

                let slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
                let slot2 = slot.clone();
                let path2 = path.clone();
                let cancel2 = cancel.clone();
                std::thread::spawn(move || {
                    let res = compute_checksum(&path2, checksum_type, &cancel2);
                    if let Ok(mut g) = slot2.lock() {
                        *g = Some(res);
                    }
                });

                let btn2 = btn.clone();
                let result2 = result.clone();
                let results2 = results.clone();
                let expected2 = expected.clone();
                let status2 = status.clone();
                let cancel3 = cancel.clone();
                glib::timeout_add_local(Duration::from_millis(60), move || {
                    if cancel3.load(Ordering::Relaxed) {
                        return glib::ControlFlow::Break;
                    }
                    let taken = slot.lock().ok().and_then(|mut g| g.take());
                    let Some(res) = taken else {
                        return glib::ControlFlow::Continue;
                    };
                    btn2.set_label(t(lang, Msg::Calculate));
                    btn2.set_sensitive(true);
                    match res {
                        Ok(hash) => {
                            result2.remove_css_class("checksum-failed");
                            result2.set_text(&hash);
                            result2.set_visible(true);
                        }
                        Err(_) => {
                            result2.add_css_class("checksum-failed");
                            result2.set_text(t(lang, Msg::ChecksumError));
                            result2.set_visible(true);
                        }
                    }
                    refresh_checksum_status(&expected2, &results2, &status2, lang);
                    glib::ControlFlow::Break
                });
            });
        }
    }
    page
}

// ---------------------------------------------------------------------------
// Public entry point
// ---------------------------------------------------------------------------

pub fn open_properties(app: &Rc<App>, entries: Vec<Entry>) -> Option<gtk::Window> {
    let parent = app.parent_win()?;
    if entries.is_empty() {
        return None;
    }
    let lang = app.lang();
    let dark = app.dark();
    let amoled = app.amoled();
    let single = entries.len() == 1;
    let entry = entries[0].clone();
    let local_path = if single { entry.path.clone() } else { None };
    let title = if single {
        i18n::properties_of(lang, &entry.name)
    } else {
        i18n::properties_of(lang, &i18n::items(lang, entries.len() as u64))
    };

    let window = gtk::Window::builder()
        .transient_for(&parent)
        .modal(false)
        .resizable(false)
        .default_width(446)
        .default_height(510)
        .title(&title)
        .build();
    dialogs::style_window(&window, lang, dark, amoled);
    window.add_css_class("properties-window");

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let cancel = cancel.clone();
        window.connect_close_request(move |_| {
            cancel.store(true, Ordering::Relaxed);
            glib::Propagation::Proceed
        });
    }

    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_vhomogeneous(true);
    stack.add_css_class("prop-stack");

    let tabs_bar = gtk::Box::new(Orientation::Horizontal, 0);
    tabs_bar.add_css_class("prop-tabs");
    tabs_bar.set_homogeneous(true);
    tabs_bar.set_hexpand(true);

    let tabs: Rc<RefCell<Vec<(gtk::Button, String)>>> = Rc::new(RefCell::new(Vec::new()));

    // ---- General page -----------------------------------------------------
    let general_page = page_box();
    let mut name_entry: Option<gtk::Entry> = None;

    if single {
        let head = gtk::Box::new(Orientation::Horizontal, 12);
        head.add_css_class("prop-general-head");
        let icon = gtk::Image::new();
        icon.set_pixel_size(46);
        if entry.is_dir {
            icon.add_css_class("folder-icon");
            icon.set_icon_name(Some("folder-symbolic"));
        } else {
            icon.add_css_class("prop-big-icon");
            icon.set_from_gicon(&entry.icon);
        }
        head.append(&icon);
        if local_path.is_some() {
            let ne = gtk::Entry::new();
            ne.add_css_class("prop-name-entry");
            ne.set_text(&entry.name);
            ne.set_hexpand(true);
            ne.set_valign(Align::Center);
            head.append(&ne);
            name_entry = Some(ne);
        } else {
            let heading = gtk::Label::new(Some(&entry.name));
            heading.add_css_class("prop-name");
            heading.set_xalign(0.0);
            heading.set_halign(Align::Fill);
            heading.set_hexpand(true);
            heading.set_wrap(true);
            heading.set_selectable(true);
            head.append(&heading);
        }
        general_page.append(&head);
        general_page.append(&section_separator());
    } else {
        let head = gtk::Box::new(Orientation::Horizontal, 12);
        let icon = gtk::Image::new();
        icon.set_pixel_size(42);
        if entries.iter().all(|e| e.is_dir) {
            icon.add_css_class("folder-icon");
            icon.set_icon_name(Some("folder-symbolic"));
        } else {
            icon.add_css_class("prop-big-icon");
            icon.set_icon_name(Some("text-x-generic-symbolic"));
        }
        let heading = gtk::Label::new(Some(&i18n::items(lang, entries.len() as u64)));
        heading.add_css_class("prop-name");
        heading.set_xalign(0.0);
        heading.set_halign(Align::Fill);
        heading.set_hexpand(true);
        head.append(&icon);
        head.append(&heading);
        general_page.append(&head);
        general_page.append(&section_separator());
    }

    let rows = gtk::Box::new(Orientation::Vertical, 7);
    rows.add_css_class("prop-rows");
    rows.set_hexpand(true);

    if single {
        let e = &entry;
        add_info_row(&rows, t(lang, Msg::Type), &model::type_label(e, lang));
        if let Some(path) = &local_path {
            if !e.is_dir {
                // Open with row.
                let open_box = gtk::Box::new(Orientation::Horizontal, 6);
                open_box.set_hexpand(true);
                let app_icon = gtk::Image::new();
                app_icon.set_pixel_size(16);
                app_icon.add_css_class("prop-app-icon");
                let app_label = gtk::Label::new(None);
                app_label.add_css_class("prop-value");
                app_label.set_xalign(0.0);
                app_label.set_halign(Align::Fill);
                app_label.set_hexpand(true);
                app_label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let content_type = if e.content_type.trim().is_empty() {
                    "application/octet-stream".to_string()
                } else {
                    e.content_type.clone()
                };
                let refresh: Rc<dyn Fn()> = {
                    let content_type = content_type.clone();
                    let app_icon = app_icon.clone();
                    let app_label = app_label.clone();
                    Rc::new(move || {
                        if let Some(info) = gio::AppInfo::default_for_type(&content_type, false) {
                            if let Some(gicon) = info.icon() {
                                app_icon.set_from_gicon(&gicon);
                            } else {
                                app_icon.set_icon_name(Some("application-x-executable-symbolic"));
                            }
                            app_label.set_text(&info.display_name());
                        } else {
                            app_icon.set_icon_name(Some("application-x-executable-symbolic"));
                            app_label.set_text(t(lang, Msg::NoApplication));
                        }
                    })
                };
                refresh();
                let change_btn = action_button(t(lang, Msg::Change), None, false);
                change_btn.add_css_class("prop-change-btn");
                {
                    let parent_win = window.clone();
                    let refresh = refresh.clone();
                    let ct = content_type.clone();
                    change_btn.connect_clicked(move |_| {
                        open_with_chooser(&parent_win, lang, dark, amoled, &ct, refresh.clone());
                    });
                }
                open_box.append(&app_icon);
                open_box.append(&app_label);
                open_box.append(&change_btn);
                add_widget_row(&rows, t(lang, Msg::OpenWith), &open_box, false);
            }
            let parent_loc = path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "/".to_string());
            add_info_row(&rows, t(lang, Msg::Location), &parent_loc);

            let md = fs::symlink_metadata(path).ok();
            if e.is_dir {
                let size_lbl = add_info_row(&rows, t(lang, Msg::Size), t(lang, Msg::Calculating));
                let contains_lbl =
                    add_info_row(&rows, t(lang, Msg::Contains), t(lang, Msg::Calculating));
                let cancel = cancel.clone();
                let slot: Arc<Mutex<Option<(u64, u64, u64)>>> = Arc::new(Mutex::new(None));
                let slot2 = slot.clone();
                let path2 = path.clone();
                let cancel2 = cancel.clone();
                std::thread::spawn(move || {
                    let stats = model::tree_stats(&path2, &cancel2);
                    if let Ok(mut g) = slot2.lock() {
                        *g = Some(stats);
                    }
                });
                let size_lbl2 = size_lbl.clone();
                let contains_lbl2 = contains_lbl.clone();
                glib::timeout_add_local(Duration::from_millis(80), move || {
                    if cancel.load(Ordering::Relaxed) {
                        return glib::ControlFlow::Break;
                    }
                    let taken = slot.lock().ok().and_then(|mut g| g.take());
                    if let Some((files, dirs, bytes)) = taken {
                        size_lbl2.set_text(&size_exact(lang, bytes));
                        contains_lbl2.set_text(&i18n::contains_items(lang, files + dirs));
                        return glib::ControlFlow::Break;
                    }
                    glib::ControlFlow::Continue
                });
            } else {
                add_info_row(&rows, t(lang, Msg::Size), &size_exact(lang, e.size));
            }
            if let Some(md) = &md {
                let disk = md.blocks().saturating_mul(512);
                add_info_row(&rows, t(lang, Msg::SizeOnDisk), &size_exact(lang, disk));
                let created = model::system_time_to_unix(md.created().ok());
                let modified = model::system_time_to_unix(md.modified().ok());
                let accessed = model::system_time_to_unix(md.accessed().ok());
                add_info_row(&rows, t(lang, Msg::Created), &format_time_or_dash(created, lang));
                add_info_row(&rows, t(lang, Msg::Modified), &format_time_or_dash(modified, lang));
                add_info_row(&rows, t(lang, Msg::Accessed), &format_time_or_dash(accessed, lang));
            }
        } else {
            if let Some(orig) = &e.orig_path {
                let loc = orig
                    .parent()
                    .map(|pp| pp.to_string_lossy().to_string())
                    .unwrap_or_else(|| "/".to_string());
                add_info_row(&rows, t(lang, Msg::OriginalLocation), &loc);
            }
            add_info_row(&rows, t(lang, Msg::Size), &size_exact(lang, e.size));
            if let Some(ts) = e.deletion_date {
                add_info_row(&rows, t(lang, Msg::DeletedOn), &model::format_datetime(ts, lang));
            }
        }
    } else {
        let all_dirs = entries.iter().all(|e| e.is_dir);
        let all_files = entries.iter().all(|e| !e.is_dir);
        if all_dirs || all_files {
            add_info_row(
                &rows,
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
                add_info_row(&rows, t(lang, Msg::Location), &p.to_string_lossy());
            }
        }
        let total: u64 = entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
        add_info_row(&rows, t(lang, Msg::Size), &size_exact(lang, total));
    }
    general_page.append(&rows);

    // Add General tab.
    {
        let btn = tab_button(t(lang, Msg::GeneralTab));
        stack.add_named(&general_page, Some("general"));
        let stack2 = stack.clone();
        let tabs2 = tabs.clone();
        btn.connect_clicked(move |_| {
            stack2.set_visible_child_name("general");
            for (b, name) in tabs2.borrow().iter() {
                if name == "general" {
                    b.add_css_class("active");
                } else {
                    b.remove_css_class("active");
                }
            }
        });
        tabs.borrow_mut().push((btn.clone(), "general".to_string()));
        tabs_bar.append(&btn);
    }

    // Full tabs only for a single local file/folder.
    let mut perm_ui: Option<PermUi> = None;
    let mut perm_initial_mode = 0u32;
    let mut perm_initial_uid = 0u32;
    let mut perm_initial_gid = 0u32;
    let mut perm_user_combo: Option<gtk::ComboBoxText> = None;
    let mut perm_group_combo: Option<gtk::ComboBoxText> = None;

    let mut details_state: Option<DetailsState> = None;

    if let Some(path) = &local_path {
        let lang_copy = lang;
        // ---- Permissions page -------------------------------------------
        let md = fs::symlink_metadata(path).ok();
        let mode = md.as_ref().map(|m| m.permissions().mode() & 0o7777).unwrap_or(0o644);
        let uid = md.as_ref().map(|m| m.uid()).unwrap_or(0);
        let gid = md.as_ref().map(|m| m.gid()).unwrap_or(0);
        perm_initial_mode = mode;
        perm_initial_uid = uid;
        perm_initial_gid = gid;

        let perm_page = page_box();
        let access_title = gtk::Label::new(Some(t(lang, Msg::AccessPermissions)));
        access_title.add_css_class("prop-section-title");
        access_title.set_halign(Align::Center);
        access_title.set_margin_top(4);
        perm_page.append(&access_title);

        let grid = gtk::Grid::new();
        grid.set_row_spacing(8);
        grid.set_column_spacing(10);
        grid.set_halign(Align::Center);

        let owner_combo = permission_combo();
        owner_combo.add_css_class("perm-rw-owner");
        fill_permission_combo(&owner_combo, lang);
        owner_combo.set_active_id(Some(rw_id((mode >> 6) & 0o6)));
        let group_combo = permission_combo();
        group_combo.add_css_class("perm-rw-group");
        fill_permission_combo(&group_combo, lang);
        group_combo.set_active_id(Some(rw_id((mode >> 3) & 0o6)));
        let others_combo = permission_combo();
        others_combo.add_css_class("perm-rw-others");
        fill_permission_combo(&others_combo, lang);
        others_combo.set_active_id(Some(rw_id(mode & 0o6)));

        for (row_idx, (msg, combo)) in [
            (Msg::Owner, &owner_combo),
            (Msg::Group, &group_combo),
            (Msg::Others, &others_combo),
        ]
        .into_iter()
        .enumerate()
        {
            let lbl = gtk::Label::new(Some(t(lang, msg)));
            lbl.add_css_class("prop-key");
            lbl.set_xalign(1.0);
            lbl.set_halign(Align::End);
            lbl.set_size_request(72, -1);
            grid.attach(&lbl, 0, row_idx as i32, 1, 1);
            combo.set_size_request(168, -1);
            grid.attach(combo, 1, row_idx as i32, 1, 1);
        }
        perm_page.append(&grid);

        let exec_check = gtk::CheckButton::with_label(t(lang, Msg::AllowExecute));
        exec_check.add_css_class("perm-exec");
        let exec_mask = Rc::new(Cell::new(mode & 0o111));
        let special_mask = Rc::new(Cell::new(mode & 0o7000));
        let syncing = Rc::new(Cell::new(false));
        syncing.set(true);
        exec_check.set_active((mode & 0o111) != 0);
        syncing.set(false);
        {
            let exec_mask = exec_mask.clone();
            let syncing = syncing.clone();
            exec_check.connect_toggled(move |check| {
                if syncing.get() {
                    return;
                }
                exec_mask.set(if check.is_active() { 0o111 } else { 0 });
            });
        }
        let exec_holder = gtk::Box::new(Orientation::Horizontal, 0);
        exec_holder.set_halign(Align::Center);
        exec_holder.append(&exec_check);
        perm_page.append(&exec_holder);

        let ui = PermUi {
            owner: owner_combo.clone(),
            group: group_combo.clone(),
            others: others_combo.clone(),
            exec_check: exec_check.clone(),
            exec_mask: exec_mask.clone(),
            special_mask: special_mask.clone(),
            syncing: syncing.clone(),
        };

        let adv_btn = action_button(t(lang, Msg::AdvancedPermissions), None, false);
        adv_btn.add_css_class("perm-advanced");
        {
            let parent_win = window.clone();
            let ui2 = ui.clone();
            adv_btn.connect_clicked(move |_| {
                let current = ui2.mode();
                let ui3 = ui2.clone();
                open_advanced_permissions(&parent_win, lang, dark, amoled, current, move |new_mode| {
                    ui3.set_mode(new_mode);
                });
            });
        }
        let adv_holder = gtk::Box::new(Orientation::Horizontal, 0);
        adv_holder.set_halign(Align::Center);
        adv_holder.append(&adv_btn);
        perm_page.append(&adv_holder);

        let ownership_title = gtk::Label::new(Some(t(lang, Msg::Ownership)));
        ownership_title.add_css_class("prop-section-title");
        ownership_title.set_halign(Align::Center);
        ownership_title.set_margin_top(10);
        perm_page.append(&ownership_title);

        let own_grid = gtk::Grid::new();
        own_grid.set_row_spacing(8);
        own_grid.set_column_spacing(10);
        own_grid.set_halign(Align::Center);

        let user_combo = permission_combo();
        user_combo.add_css_class("perm-user");
        fill_id_combo(&user_combo, &users_list(uid), uid);
        let group_owner_combo = permission_combo();
        group_owner_combo.add_css_class("perm-owner-group");
        fill_id_combo(&group_owner_combo, &groups_list(gid), gid);
        for (row_idx, (msg, combo)) in [
            (Msg::User, &user_combo),
            (Msg::Group, &group_owner_combo),
        ]
        .into_iter()
        .enumerate()
        {
            let lbl = gtk::Label::new(Some(t(lang, msg)));
            lbl.add_css_class("prop-key");
            lbl.set_xalign(1.0);
            lbl.set_halign(Align::End);
            lbl.set_size_request(72, -1);
            own_grid.attach(&lbl, 0, row_idx as i32, 1, 1);
            combo.set_size_request(168, -1);
            own_grid.attach(combo, 1, row_idx as i32, 1, 1);
        }
        perm_page.append(&own_grid);
        perm_ui = Some(ui);
        perm_user_combo = Some(user_combo);
        perm_group_combo = Some(group_owner_combo);

        {
            let btn = tab_button(t(lang, Msg::Permissions));
            stack.add_named(&perm_page, Some("permissions"));
            let stack2 = stack.clone();
            let tabs2 = tabs.clone();
            btn.connect_clicked(move |_| {
                stack2.set_visible_child_name("permissions");
                for (b, name) in tabs2.borrow().iter() {
                    if name == "permissions" {
                        b.add_css_class("active");
                    } else {
                        b.remove_css_class("active");
                    }
                }
            });
            tabs.borrow_mut().push((btn.clone(), "permissions".to_string()));
            tabs_bar.append(&btn);
        }

        // ---- Checksums page --------------------------------------------
        let checks_page = build_checksums_page(path, entry.is_dir, lang_copy, &cancel);
        {
            let btn = tab_button(t(lang, Msg::Checksums));
            stack.add_named(&checks_page, Some("checksums"));
            let stack2 = stack.clone();
            let tabs2 = tabs.clone();
            btn.connect_clicked(move |_| {
                stack2.set_visible_child_name("checksums");
                for (b, name) in tabs2.borrow().iter() {
                    if name == "checksums" {
                        b.add_css_class("active");
                    } else {
                        b.remove_css_class("active");
                    }
                }
            });
            tabs.borrow_mut().push((btn.clone(), "checksums".to_string()));
            tabs_bar.append(&btn);
        }

        // ---- Details page ----------------------------------------------
        let details_initial = metadata_for(path);
        let details_page = page_box();
        let d_rows = gtk::Box::new(Orientation::Vertical, 7);
        d_rows.set_hexpand(true);
        let e = &entry;
        add_info_row(&d_rows, t(lang, Msg::Type), &model::type_label(e, lang));
        let d_md = fs::symlink_metadata(path).ok();
        let d_size = if e.is_dir {
            model::format_size(d_md.as_ref().map(|m| m.len()).unwrap_or(e.size), lang)
        } else {
            size_exact(lang, e.size)
        };
        add_info_row(&d_rows, t(lang, Msg::Size), &d_size);
        if let Some(md) = &d_md {
            add_info_row(
                &d_rows,
                t(lang, Msg::Modified),
                &format_time_or_dash(model::system_time_to_unix(md.modified().ok()), lang),
            );
            add_info_row(
                &d_rows,
                t(lang, Msg::Accessed),
                &format_time_or_dash(model::system_time_to_unix(md.accessed().ok()), lang),
            );
            add_info_row(
                &d_rows,
                t(lang, Msg::Created),
                &format_time_or_dash(model::system_time_to_unix(md.created().ok()), lang),
            );
        }

        // Tags row.
        let tags_box = gtk::Box::new(Orientation::Horizontal, 6);
        tags_box.set_hexpand(true);
        let tag_icon = gtk::Image::from_icon_name("tag-symbolic");
        tag_icon.set_pixel_size(16);
        tag_icon.add_css_class("prop-tag-icon");
        let tags_entry = gtk::Entry::new();
        tags_entry.add_css_class("prop-tags-entry");
        tags_entry.set_placeholder_text(Some(t(lang, Msg::TagsPlaceholder)));
        tags_entry.set_text(&details_initial.tags.join(", "));
        tags_entry.set_hexpand(true);
        tags_box.append(&tag_icon);
        tags_box.append(&tags_entry);
        add_widget_row(&d_rows, t(lang, Msg::Tags), &tags_box, false);

        // Rating row.
        let rating_val = Rc::new(Cell::new(details_initial.rating.min(5)));
        let rating_box = gtk::Box::new(Orientation::Horizontal, 2);
        let star_buttons: Rc<RefCell<Vec<gtk::Button>>> = Rc::new(RefCell::new(Vec::new()));
        let refresh_stars: Rc<dyn Fn()> = {
            let rating = rating_val.clone();
            let stars = star_buttons.clone();
            Rc::new(move || {
                let r = rating.get();
                for (idx, btn) in stars.borrow().iter().enumerate() {
                    let active = idx < r as usize;
                    btn.set_label(if active { "★" } else { "☆" });
                    if active {
                        btn.add_css_class("active");
                    } else {
                        btn.remove_css_class("active");
                    }
                }
            })
        };
        for i in 1..=5u8 {
            let btn = gtk::Button::with_label("☆");
            btn.add_css_class("prop-star");
            btn.set_focus_on_click(false);
            {
                let rating = rating_val.clone();
                let refresh = refresh_stars.clone();
                btn.connect_clicked(move |_| {
                    if rating.get() == i {
                        rating.set(0);
                    } else {
                        rating.set(i);
                    }
                    refresh();
                });
            }
            star_buttons.borrow_mut().push(btn.clone());
            rating_box.append(&btn);
        }
        refresh_stars();
        add_widget_row(&d_rows, t(lang, Msg::Rating), &rating_box, false);

        // Comment row.
        let comment_view = gtk::TextView::new();
        comment_view.add_css_class("prop-comment");
        comment_view.set_wrap_mode(gtk::WrapMode::WordChar);
        comment_view.set_left_margin(6);
        comment_view.set_right_margin(6);
        comment_view.set_top_margin(4);
        comment_view.set_bottom_margin(4);
        comment_view.buffer().set_text(&details_initial.comment);
        let comment_scroll = gtk::ScrolledWindow::new();
        comment_scroll.add_css_class("prop-comment-scroll");
        comment_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        comment_scroll.set_size_request(-1, 72);
        comment_scroll.set_child(Some(&comment_view));
        add_widget_row(&d_rows, t(lang, Msg::Comment), &comment_scroll, true);

        details_page.append(&d_rows);
        details_state = Some(DetailsState {
            tags_entry,
            rating: rating_val,
            comment_view,
            initial: details_initial.clone(),
        });

        {
            let btn = tab_button(t(lang, Msg::Details));
            stack.add_named(&details_page, Some("details"));
            let stack2 = stack.clone();
            let tabs2 = tabs.clone();
            btn.connect_clicked(move |_| {
                stack2.set_visible_child_name("details");
                for (b, name) in tabs2.borrow().iter() {
                    if name == "details" {
                        b.add_css_class("active");
                    } else {
                        b.remove_css_class("active");
                    }
                }
            });
            tabs.borrow_mut().push((btn.clone(), "details".to_string()));
            tabs_bar.append(&btn);
        }
    }

    // Mark the first tab active.
    if let Some((first, _)) = tabs.borrow().first() {
        first.add_css_class("active");
    }

    // ---- Footer -----------------------------------------------------------
    let error_label = gtk::Label::new(None);
    error_label.add_css_class("prop-error");
    error_label.set_xalign(0.0);
    error_label.set_halign(Align::Fill);
    error_label.set_hexpand(true);
    error_label.set_wrap(true);
    error_label.set_visible(false);

    let ok_btn = action_button(t(lang, Msg::OK), Some("object-select-symbolic"), true);
    ok_btn.add_css_class("prop-ok-btn");
    let cancel_btn = action_button(t(lang, Msg::Cancel), Some("process-stop-symbolic"), false);
    cancel_btn.add_css_class("prop-cancel-btn");
    let buttons = gtk::Box::new(Orientation::Horizontal, 8);
    buttons.set_halign(Align::End);
    buttons.append(&ok_btn);
    buttons.append(&cancel_btn);

    let footer = gtk::Box::new(Orientation::Horizontal, 10);
    footer.add_css_class("prop-footer");
    footer.set_hexpand(true);
    // Expandable spacer keeps OK/Cancel on the trailing side: right in
    // English (LTR), left in Arabic (RTL).
    let footer_spacer = gtk::Box::new(Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    footer.append(&error_label);
    footer.append(&footer_spacer);
    footer.append(&buttons);

    let root = gtk::Box::new(Orientation::Vertical, 0);
    root.add_css_class("prop-root");
    root.set_hexpand(true);
    root.set_vexpand(true);
    root.append(&tabs_bar);
    root.append(&stack);
    root.append(&footer);
    window.set_child(Some(&root));
    window.set_default_widget(Some(&ok_btn));

    let focus_name_entry = name_entry.clone();

    // ---- Apply / Cancel ---------------------------------------------------
    {
        let w = window.clone();
        let cancel = cancel.clone();
        cancel_btn.connect_clicked(move |_| {
            cancel.store(true, Ordering::Relaxed);
            w.close();
        });
    }
    {
        let w = window.clone();
        let cancel = cancel.clone();
        let esc = gtk::EventControllerKey::new();
        esc.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                cancel.store(true, Ordering::Relaxed);
                w.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        window.add_controller(esc);
    }

    {
        let app = app.clone();
        let window = window.clone();
        let error_label = error_label.clone();
        let initial_path = local_path.clone();
        let path_cell = Rc::new(RefCell::new(initial_path.clone().unwrap_or_default()));
        let initial_name = entry.name.clone();
        let initial_uid = perm_initial_uid;
        let initial_gid = perm_initial_gid;
        let details = details_state;
        let perm_ui = perm_ui;
        let perm_user = perm_user_combo;
        let perm_group = perm_group_combo;
        ok_btn.connect_clicked(move |_| {
            let Some(initial_path) = &initial_path else {
                window.close();
                return;
            };
            let mut current = path_cell.borrow().clone();
            let mut renamed_from: Option<String> = None;

            // 1. Rename if the filename was edited.
            if let Some(ne) = &name_entry {
                let new_name = ne.text().trim().to_string();
                if new_name != initial_name {
                    if let Err(msg) = fsops::validate_name(&new_name) {
                        error_label.set_text(&msg.message(lang));
                        error_label.set_visible(true);
                        return;
                    }
                    match app.rename_entry_to(&current, &new_name) {
                        Ok(new_path) => {
                            renamed_from = Some(current.to_string_lossy().to_string());
                            current = new_path;
                            *path_cell.borrow_mut() = current.clone();
                        }
                        Err(msg) => {
                            error_label.set_text(&msg);
                            error_label.set_visible(true);
                            return;
                        }
                    }
                }
            }

            // 2. Permissions.
            if let Some(ui) = &perm_ui {
                let new_mode = ui.mode();
                if new_mode != perm_initial_mode {
                    if let Err(e) =
                        fs::set_permissions(&current, fs::Permissions::from_mode(new_mode))
                    {
                        error_label.set_text(&format!("{} {e}", t(lang, Msg::ErrPermissions)));
                        error_label.set_visible(true);
                        return;
                    }
                }
            }

            // 3. Ownership.
            if let (Some(_ui), Some(user_combo), Some(group_combo)) =
                (&perm_ui, &perm_user, &perm_group)
            {
                let new_uid = combo_id(user_combo).unwrap_or(initial_uid);
                let new_gid = combo_id(group_combo).unwrap_or(initial_gid);
                if new_uid != initial_uid || new_gid != initial_gid {
                    if let Err(msg) = change_ownership(&current, new_uid, new_gid, lang) {
                        error_label.set_text(&msg);
                        error_label.set_visible(true);
                        return;
                    }
                }
            }

            // 4. Details metadata (tags / rating / comment).
            if let Some(det) = &details {
                let tags: Vec<String> = det
                    .tags_entry
                    .text()
                    .split(',')
                    .map(|s| s.trim().trim_start_matches('#').trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let mut deduped: Vec<String> = Vec::new();
                for tag in tags {
                    if !deduped.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                        deduped.push(tag);
                    }
                }
                let buf = det.comment_view.buffer();
                let comment = buf.text(&buf.start_iter(), &buf.end_iter(), false).trim().to_string();
                let meta = FileMetadata {
                    tags: deduped,
                    rating: det.rating.get().min(5),
                    comment,
                };
                let new_key = current.to_string_lossy().to_string();
                let old_key = renamed_from
                    .clone()
                    .unwrap_or_else(|| initial_path.to_string_lossy().to_string());
                if meta != det.initial || renamed_from.is_some() {
                    if let Err(msg) = update_metadata(&old_key, &new_key, &meta, lang) {
                        error_label.set_text(&msg);
                        error_label.set_visible(true);
                        return;
                    }
                }
            }

            app.refresh_current(false, None);
            window.close();
        });
    }

    window.present();
    if let Some(ne) = &focus_name_entry {
        ne.grab_focus();
    }
    Some(window)
}

struct DetailsState {
    tags_entry: gtk::Entry,
    rating: Rc<Cell<u8>>,
    comment_view: gtk::TextView,
    initial: FileMetadata,
}
