//! Main window, application state and GTK widget construction.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use gio::prelude::*;
use glib::prelude::ToVariant;
use gtk::gdk;
use gtk::prelude::*;
use gtk::{Align, Orientation};

use crate::config::{Config, ThemeMode};
use crate::fsops;
use crate::i18n::{self, t, Lang, Msg};
use crate::model::{self, Entry, Location, SortKey};
use crate::tabs::TabDragState;

pub const NAME_COL_W: i32 = 340;
pub const DATE_COL_W: i32 = 178;
pub const TYPE_COL_W: i32 = 154;
pub const SIZE_COL_W: i32 = 108;

/// Command-line overrides and runtime options.
#[derive(Clone, Debug)]
pub struct Launch {
    pub dir: Option<PathBuf>,
    /// File to select after the initial folder is loaded (used when a file
    /// path/URI is passed on the command line or by org.freedesktop.FileManager1).
    pub select: Option<PathBuf>,
    /// Open the Properties dialog for the initially selected item.
    pub show_properties: bool,
    /// Internal: run the org.freedesktop.FileManager1 D-Bus service mode.
    pub file_manager1: bool,
    pub lang: Option<Lang>,
    pub theme: Option<ThemeMode>,
    pub selftest: bool,
    pub shots: Option<PathBuf>,
    pub config_path: PathBuf,
    pub save_config: bool,
}

#[derive(Clone, Debug)]
pub struct ClipboardData {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub location: Location,
    pub history: Vec<Location>,
    pub hist_idx: usize,
}

impl Tab {
    pub fn new(location: Location) -> Tab {
        Tab {
            history: vec![location.clone()],
            hist_idx: 0,
            location,
        }
    }
}

pub struct SortCtx {
    pub key: Cell<SortKey>,
    pub asc: Cell<bool>,
}

pub struct State {
    pub cfg: Config,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub clipboard: Option<ClipboardData>,
    /// Entries currently displayed (directory listing, search results, ...).
    pub entries: Vec<Entry>,
    pub search_query: String,
    pub search_loading: bool,
    pub search_truncated: bool,
}

pub struct Ui {
    pub window: gtk::Window,
    pub tabs_box: gtk::Fixed,
    pub tabs_scroll: gtk::ScrolledWindow,
    pub add_tab_btn: gtk::Button,
    pub max_btn: gtk::Button,
    pub back_btn: gtk::Button,
    pub forward_btn: gtk::Button,
    pub up_btn: gtk::Button,
    pub refresh_btn: gtk::Button,
    pub new_btn: gtk::Button,
    pub cut_btn: gtk::Button,
    pub copy_btn: gtk::Button,
    pub paste_btn: gtk::Button,
    pub rename_btn: gtk::Button,
    pub delete_btn: gtk::Button,
    pub sort_btn: gtk::Button,
    pub view_btn: gtk::Button,
    pub more_btn: gtk::Button,
    pub crumbs: gtk::Box,
    pub address_stack: gtk::Stack,
    pub address_entry: gtk::Entry,
    pub search_entry: gtk::SearchEntry,
    pub sidebar: gtk::ListBox,
    pub sidebar_rows: Rc<RefCell<Vec<(gtk::ListBoxRow, Location)>>>,
    pub file_stack: gtk::Stack,
    pub view_stack: gtk::Stack,
    pub details_view: gtk::ColumnView,
    pub details_scroll: gtk::ScrolledWindow,
    pub icons_view: gtk::GridView,
    pub icons_scroll: gtk::ScrolledWindow,
    pub list_view: gtk::ListView,
    pub list_scroll: gtk::ScrolledWindow,
    /// Vertical box holding the This PC page contents (folders + drives).
    pub thispc_content: gtk::Box,
    pub placeholder_icon: gtk::Image,
    pub placeholder_label: gtk::Label,
    pub placeholder_detail: gtk::Label,
    pub status_left: gtk::Label,
    pub status_right: gtk::Label,
    pub status_spinner: gtk::Spinner,
    pub store: gio::ListStore,
    pub sorted: gtk::SortListModel,
    pub sorter: gtk::CustomSorter,
    pub selection: gtk::MultiSelection,
    pub sort_arrows: Vec<(SortKey, gtk::Image)>,
}

/// A reversible file operation recorded for Ctrl+Z (Undo).
#[derive(Clone, Debug)]
pub enum UndoAction {
    /// Rename: `from` is the original path, `to` is the current path.
    Rename { from: PathBuf, to: PathBuf },
    NewFolder { path: PathBuf },
    /// Paste (copy): newly created copies that can be removed again.
    Copied { items: Vec<PathBuf> },
    /// Paste (cut): (original path, current path) pairs that can be moved back.
    Moved { items: Vec<(PathBuf, PathBuf)> },
    /// Delete to Recycle Bin: (stored path in Trash, original path) pairs.
    Trashed { items: Vec<(PathBuf, PathBuf)> },
}

/// State of an active inline rename (Windows Explorer–style edit box).
#[derive(Clone)]
pub struct InlineRename {
    pub key: String,
    pub path: PathBuf,
    pub original: String,
    pub root: gtk::Widget,
    pub entry: gtk::Entry,
    pub label: gtk::Label,
}

/// Type-ahead search state (typing letters jumps to a matching item).
pub struct TypeAheadState {
    pub buffer: String,
    pub last: Instant,
}

pub struct App {
    /// Application actions ("app.copy", "app.paste", ...) attached to the window.
    pub action_group: gio::SimpleActionGroup,
    /// Default main loop; quit when the window is closed.
    pub main_loop: glib::MainLoop,
    pub launch: Launch,
    pub window: RefCell<Option<gtk::Window>>,
    pub ui: RefCell<Option<Rc<Ui>>>,
    pub state: RefCell<State>,
    pub sort_ctx: Rc<SortCtx>,
    pub window_gen: Cell<u64>,
    /// Set while we are synchronising widgets programmatically (suppresses
    /// navigation / search side effects).
    pub syncing: Cell<bool>,
    pub search_gen: Cell<u64>,
    pub search_cancel: RefCell<Option<Arc<AtomicBool>>>,
    pub search_timer: RefCell<Option<glib::SourceId>>,
    pub monitor: RefCell<Option<gio::FileMonitor>>,
    pub refresh_pending: Cell<bool>,
    pub paste_busy: Cell<bool>,
    /// Maps item root widget addresses to the entry currently bound to them
    /// (used by context-menu gestures in recycled list items).
    pub item_entries: RefCell<HashMap<usize, Entry>>,
    /// Maps item root widget addresses to (entry key, root widget), used to
    /// find the on-screen row when starting an inline rename.
    pub item_roots: RefCell<HashMap<usize, (String, gtk::Widget)>>,
    /// Active inline rename, if any.
    pub rename_state: RefCell<Option<InlineRename>>,
    /// Type-ahead prefix buffer and last key time.
    pub typeahead: RefCell<TypeAheadState>,
    pub exit_code: Cell<i32>,
    pub selftest_started: Cell<bool>,
    /// The most recently opened popup menu (so it can be dismissed or replaced).
    pub last_popup: RefCell<Option<gtk::Popover>>,
    /// Weak handle to the most recent popup menu's state (self-test only).
    pub last_popup_root: RefCell<Option<std::rc::Weak<crate::popup::Popup>>>,
    /// Recently closed tabs, newest last (Ctrl+Shift+T reopens them).
    pub closed_tabs: RefCell<Vec<Tab>>,
    /// Undo stack for file operations (newest last).
    pub undo_stack: RefCell<Vec<UndoAction>>,
    /// Open Quick Look preview window, if any.
    pub quicklook: RefCell<Option<gtk::Window>>,
    /// Signature of the drive list last reflected in the sidebar / This PC.
    pub last_drive_sig: RefCell<String>,
    /// Number of drives currently shown (for the This PC status bar).
    pub drive_count: Cell<usize>,
    /// Block device currently being mounted (its card shows "Mounting…").
    pub mounting_device: RefCell<Option<String>>,
    /// True while a compress/extract archive job runs on a worker thread.
    pub archive_busy: Cell<bool>,
    /// Active tab press/drag gesture, if any.
    pub tab_drag: RefCell<Option<TabDragState>>,
    /// Animation timer for smooth tab sliding while dragging / settling.
    pub tab_anim_id: RefCell<Option<glib::SourceId>>,
    /// Self-test only: ignore real pointer events on the tab strip while the
    /// test drives the tab gesture methods directly.
    pub tab_input_synthetic: Cell<bool>,
    /// Resolved dark/light appearance currently applied to the window
    /// (in System theme mode this follows the desktop's colour scheme).
    pub dark_now: Cell<bool>,
    /// True when the resolved theme is the pure-black AMOLED variant.
    pub amoled_now: Cell<bool>,
    /// Session-bus connection kept alive for the desktop-portal theme watcher.
    pub portal_conn: RefCell<Option<gio::DBusConnection>>,
    /// Optional override of the desktop's colour scheme (used by the self-test
    /// to simulate the desktop switching between dark and light).
    pub system_dark_override: RefCell<Option<bool>>,
    /// Item to select after the first folder load (from the command line / D-Bus).
    pub pending_select: RefCell<Option<PathBuf>>,
    /// Open Properties for the pending selected item after the first load.
    pub pending_properties: Cell<bool>,
}

/// Orders two entries for the shared `SortListModel`.
pub fn sort_cmp(a: &Entry, b: &Entry, key: SortKey, asc: bool) -> gtk::Ordering {
    let ord = if a.is_dir != b.is_dir {
        if a.is_dir {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    } else if asc {
        model::compare_entries(a, b, key)
    } else {
        model::compare_entries(b, a, key)
    };
    match ord {
        std::cmp::Ordering::Less => gtk::Ordering::Smaller,
        std::cmp::Ordering::Equal => gtk::Ordering::Equal,
        std::cmp::Ordering::Greater => gtk::Ordering::Larger,
    }
}

pub fn entry_at(selection: &gtk::MultiSelection, pos: u32) -> Option<Entry> {
    let obj = selection.item(pos)?;
    let boxed = obj.downcast::<glib::BoxedAnyObject>().ok()?;
    let entry = boxed.borrow::<Entry>().clone();
    Some(entry)
}

pub fn same_entry(a: &Entry, b: &Entry) -> bool {
    match (&a.path, &b.path) {
        (Some(pa), Some(pb)) => pa == pb,
        (None, None) => a.file.uri() == b.file.uri(),
        _ => false,
    }
}

pub fn nth_child<T: IsA<gtk::Widget>>(parent: &impl IsA<gtk::Widget>, idx: usize) -> Option<T> {
    let mut cur = parent.first_child();
    for _ in 0..idx {
        cur = cur.and_then(|c| c.next_sibling());
    }
    cur.and_then(|c| c.downcast::<T>().ok())
}

pub fn has_ancestor_class(start: &gtk::Widget, stop: &gtk::Widget, class: &str) -> bool {
    let mut cur = Some(start.clone());
    while let Some(w) = cur {
        if w.has_css_class(class) {
            return true;
        }
        if &w == stop {
            break;
        }
        cur = w.parent();
    }
    false
}

/// Small 16px row icon. Breeze's 16px folder icons are monochrome white, so
/// directories use a symbolic folder tinted by the stylesheet instead.
fn set_item_icon(img: &gtk::Image, entry: &Entry) {
    if entry.is_dir {
        img.set_icon_name(Some("folder-symbolic"));
        if !img.has_css_class("folder-icon") {
            img.add_css_class("folder-icon");
        }
    } else {
        img.remove_css_class("folder-icon");
        img.set_from_gicon(&entry.icon);
    }
}

fn make_icon_button(icon: &str, tooltip: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("icon-button");
    btn.set_icon_name(icon);
    btn.set_tooltip_text(Some(tooltip));
    btn.set_focus_on_click(false);
    btn
}

fn bar_menu_button(label: &str, icon: &str) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("bar-button");
    btn.set_focus_on_click(false);
    let row = gtk::Box::new(Orientation::Horizontal, 5);
    let img = gtk::Image::from_icon_name(icon);
    img.set_pixel_size(16);
    let lbl = gtk::Label::new(Some(label));
    let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
    arrow.set_pixel_size(12);
    row.append(&img);
    row.append(&lbl);
    row.append(&arrow);
    btn.set_child(Some(&row));
    btn.set_tooltip_text(Some(label));
    btn
}

#[derive(Clone, Copy)]
enum WinGlyph {
    Min,
    Max,
    Restore,
    Close,
}

/// Draws Windows-style caption buttons (minimise / maximise / restore / close)
/// so they do not depend on the desktop's icon theme.
fn win_icon(kind: Rc<Cell<WinGlyph>>) -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_width(12);
    area.set_content_height(12);
    area.set_halign(Align::Center);
    area.set_valign(Align::Center);
    area.set_draw_func(move |widget, cr, width, height| {
        let color = widget.color();
        cr.set_source_rgba(
            color.red() as f64,
            color.green() as f64,
            color.blue() as f64,
            color.alpha() as f64,
        );
        cr.set_line_width(1.1);
        let w = width as f64;
        let h = height as f64;
        match kind.get() {
            WinGlyph::Min => {
                cr.move_to(1.0, h / 2.0);
                cr.line_to(w - 1.0, h / 2.0);
                let _ = cr.stroke();
            }
            WinGlyph::Max => {
                cr.rectangle(1.5, 1.5, w - 3.0, h - 3.0);
                let _ = cr.stroke();
            }
            WinGlyph::Restore => {
                cr.rectangle(1.5, 3.5, w - 5.0, h - 5.0);
                let _ = cr.stroke();
                cr.move_to(3.5, 3.0);
                cr.line_to(3.5, 1.5);
                cr.line_to(w - 1.5, 1.5);
                cr.line_to(w - 1.5, h - 3.5);
                cr.line_to(w - 3.0, h - 3.5);
                let _ = cr.stroke();
            }
            WinGlyph::Close => {
                cr.move_to(1.5, 1.5);
                cr.line_to(w - 1.5, h - 1.5);
                cr.move_to(w - 1.5, 1.5);
                cr.line_to(1.5, h - 1.5);
                let _ = cr.stroke();
            }
        }
    });
    area
}

/// Read the desktop's colour-scheme preference from the XDG desktop portal
/// (`org.freedesktop.appearance color-scheme`: 1 = prefer dark, 2 = prefer light).
fn read_portal_color_scheme(conn: &gio::DBusConnection) -> Option<bool> {
    let params = ("org.freedesktop.appearance", "color-scheme").to_variant();
    let reply_type = glib::VariantTy::new("(v)").ok()?;
    let reply = conn
        .call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            Some(&params),
            Some(reply_type),
            gio::DBusCallFlags::NONE,
            400,
            None::<&gio::Cancellable>,
        )
        .ok()?;
    // The reply is (v); some portal versions nest another variant inside.
    let mut value = reply.child_value(0);
    for _ in 0..3 {
        if value.type_().as_str() == "u" {
            let n: u32 = value.get::<u32>()?;
            return match n {
                1 => Some(true),  // prefer dark
                2 => Some(false), // prefer light
                _ => None,
            };
        }
        value = value.get::<glib::Variant>()?;
    }
    None
}

fn portal_color_scheme() -> Option<bool> {
    let conn = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>).ok()?;
    read_portal_color_scheme(&conn)
}

/// Detect whether the desktop currently prefers a dark appearance.
///
/// Order: XDG desktop portal colour-scheme (KDE, GNOME, XFCE, ...), then a
/// `GTK_THEME=...:dark` environment override, then light as the default.
pub(crate) fn detect_system_dark() -> bool {
    if let Some(dark) = portal_color_scheme() {
        return dark;
    }
    if let Ok(theme) = std::env::var("GTK_THEME") {
        let lower = theme.to_ascii_lowercase();
        if lower.contains("dark") {
            // "Adwaita:dark", "Adwaita-dark", ...
            return !lower.contains("light") || lower.ends_with(":dark") || lower.ends_with("-dark");
        }
    }
    false
}

impl App {
    pub fn new(launch: Launch) -> Rc<App> {
        let (mut cfg, _existed) = Config::load(&launch.config_path);
        if let Some(lang) = launch.lang {
            cfg.lang = lang;
        }
        if let Some(theme) = launch.theme {
            cfg.theme = theme.as_str().to_string();
        }
        if let Some(dir) = &launch.dir {
            cfg.last_location = dir.to_string_lossy().to_string();
        }
        // Normalise values that may come from hand-edited config files.
        cfg.theme = cfg.theme_mode().as_str().to_string();
        cfg.view = cfg.view_mode().as_str().to_string();
        cfg.sort_key = cfg.sort().as_str().to_string();
        cfg.startup_location = cfg.startup_location().to_string();
        cfg.width = cfg.width.clamp(700, 5000);
        cfg.height = cfg.height.clamp(460, 3500);
        cfg.col_name_width = cfg.col_name_width.clamp(140, 1400);
        cfg.col_date_width = cfg.col_date_width.clamp(100, 700);
        cfg.col_type_width = cfg.col_type_width.clamp(90, 700);
        cfg.col_size_width = cfg.col_size_width.clamp(80, 420);

        // An explicit path on the command line always wins over the startup
        // location preference; otherwise use the configured starting place
        // (last folder, Home, This PC, Desktop, Documents or Downloads).
        let explicit_path = launch.dir.is_some();
        let mut loc = if explicit_path {
            Location::from_config(&cfg.last_location)
        } else {
            cfg.initial_location()
        };
        if let Location::Local(p) = &loc {
            if !p.is_dir() {
                loc = Location::Local(glib::home_dir());
                if explicit_path || cfg.startup_location() == "last" {
                    cfg.last_location = loc.to_config();
                }
            }
        }

        let sort_ctx = Rc::new(SortCtx {
            key: Cell::new(cfg.sort()),
            asc: Cell::new(cfg.sort_asc),
        });
        let state = State {
            cfg,
            tabs: vec![Tab::new(loc)],
            active: 0,
            clipboard: None,
            entries: Vec::new(),
            search_query: String::new(),
            search_loading: false,
            search_truncated: false,
        };

        let pending_select = launch.select.clone().filter(|p| p.is_file());
        let pending_properties = launch.show_properties && pending_select.is_some();
        Rc::new(App {
            action_group: gio::SimpleActionGroup::new(),
            main_loop: glib::MainLoop::new(None, false),
            launch,
            window: RefCell::new(None),
            ui: RefCell::new(None),
            state: RefCell::new(state),
            sort_ctx,
            window_gen: Cell::new(0),
            syncing: Cell::new(false),
            search_gen: Cell::new(0),
            search_cancel: RefCell::new(None),
            search_timer: RefCell::new(None),
            monitor: RefCell::new(None),
            refresh_pending: Cell::new(false),
            paste_busy: Cell::new(false),
            item_entries: RefCell::new(HashMap::new()),
            item_roots: RefCell::new(HashMap::new()),
            rename_state: RefCell::new(None),
            typeahead: RefCell::new(TypeAheadState {
                buffer: String::new(),
                last: Instant::now(),
            }),
            exit_code: Cell::new(0),
            selftest_started: Cell::new(false),
            last_popup: RefCell::new(None),
            last_popup_root: RefCell::new(None),
            closed_tabs: RefCell::new(Vec::new()),
            undo_stack: RefCell::new(Vec::new()),
            quicklook: RefCell::new(None),
            last_drive_sig: RefCell::new(String::new()),
            drive_count: Cell::new(0),
            mounting_device: RefCell::new(None),
            archive_busy: Cell::new(false),
            tab_drag: RefCell::new(None),
            tab_anim_id: RefCell::new(None),
            tab_input_synthetic: Cell::new(false),
            dark_now: Cell::new(false),
            amoled_now: Cell::new(false),
            portal_conn: RefCell::new(None),
            system_dark_override: RefCell::new(None),
            pending_select: RefCell::new(pending_select),
            pending_properties: Cell::new(pending_properties),
        })
    }

    pub fn lang(&self) -> Lang {
        self.state.borrow().cfg.lang
    }

    /// Whether the window is currently rendered with the dark appearance.
    pub fn dark(&self) -> bool {
        self.dark_now.get()
    }

    /// Whether the pure-black AMOLED variant is active.
    pub fn amoled(&self) -> bool {
        self.amoled_now.get()
    }

    pub fn theme_mode(&self) -> ThemeMode {
        self.state.borrow().cfg.theme_mode()
    }

    /// Resolve a theme preference into (dark, amoled).
    fn resolve_theme_mode(&self, mode: ThemeMode) -> (bool, bool) {
        match mode {
            ThemeMode::Light => (false, false),
            ThemeMode::Dark => (true, false),
            ThemeMode::Amoled => (true, true),
            ThemeMode::System => (self.system_prefers_dark(), false),
        }
    }

    pub fn is_cut(&self, entry: &Entry) -> bool {
        let Some(path) = &entry.path else {
            return false;
        };
        match &self.state.borrow().clipboard {
            Some(c) if c.cut => c.paths.iter().any(|p| p == path),
            _ => false,
        }
    }

    pub fn current_location(&self) -> Location {
        let st = self.state.borrow();
        st.tabs[st.active].location.clone()
    }

    pub fn current_local_dir(&self) -> Option<PathBuf> {
        match self.current_location() {
            Location::Local(p) => Some(p),
            Location::ThisPc | Location::Trash => None,
        }
    }

    pub fn show_unmounted(&self) -> bool {
        self.state.borrow().cfg.show_unmounted_drives
    }

    pub fn show_extensions(&self) -> bool {
        self.state.borrow().cfg.show_extensions
    }

    /// Label for an entry, honouring the "Show file name extensions" setting.
    pub fn display_name(&self, entry: &Entry) -> String {
        model::visible_name(entry, self.show_extensions())
    }

    pub fn apply_gtk_theme(&self, dark: bool) {
        if let Some(settings) = gtk::Settings::default() {
            // Use GTK's bundled Adwaita theme so the look is consistent no
            // matter which desktop theme the user has configured. Setting
            // either property triggers a full GTK restyle (~10 ms each), so
            // only assign them when they actually change.
            if settings.gtk_theme_name().as_deref() != Some("Adwaita") {
                settings.set_gtk_theme_name(Some("Adwaita"));
            }
            if settings.is_gtk_application_prefer_dark_theme() != dark {
                settings.set_gtk_application_prefer_dark_theme(dark);
            }
        }
    }

    /// Switch the colour theme preference: Light, Dark, AMOLED, or System
    /// (follows the desktop's colour scheme and updates live when it changes).
    pub fn set_theme_mode(self: &Rc<Self>, mode: ThemeMode) {
        let prev_mode = self.theme_mode();
        let prev_dark = self.dark();
        let prev_amoled = self.amoled();
        {
            let mut st = self.state.borrow_mut();
            st.cfg.theme = mode.as_str().to_string();
        }
        let (dark, amoled) = self.resolve_theme_mode(mode);
        if prev_mode == mode && prev_dark == dark && prev_amoled == amoled {
            return;
        }
        self.apply_resolved_theme(dark, amoled);
    }

    /// Apply a resolved dark/light + AMOLED appearance to the active window.
    pub(crate) fn apply_resolved_theme(self: &Rc<Self>, dark: bool, amoled: bool) {
        if self.dark() != dark || self.amoled() != amoled {
            self.close_quick_look();
            self.dark_now.set(dark);
            self.amoled_now.set(amoled);
            if let Some(ui) = self.ui.borrow().clone() {
                if dark {
                    ui.window.add_css_class("dark");
                } else {
                    ui.window.remove_css_class("dark");
                }
                if amoled {
                    ui.window.add_css_class("amoled");
                } else {
                    ui.window.remove_css_class("amoled");
                }
            }
        }
        self.apply_gtk_theme(dark);
        self.refresh_chrome();
    }

    /// The desktop's current dark/light preference (portal setting, or the
    /// self-test override when one is installed).
    pub(crate) fn system_prefers_dark(&self) -> bool {
        if let Some(v) = *self.system_dark_override.borrow() {
            return v;
        }
        detect_system_dark()
    }

    /// Called when the desktop's colour scheme may have changed.
    pub(crate) fn on_system_theme_changed(self: &Rc<Self>) {
        if self.theme_mode() == ThemeMode::System {
            let dark = self.system_prefers_dark();
            if dark != self.dark() || self.amoled() {
                self.apply_resolved_theme(dark, false);
            }
        }
    }

    /// Watch GTK's interface colour-scheme setting and the XDG desktop portal's
    /// `org.freedesktop.appearance color-scheme` setting so System mode reacts
    /// live when the desktop switches between dark and light.
    fn setup_system_theme_watchers(self: &Rc<Self>, gen: u64) {
        if let Some(settings) = gtk::Settings::default() {
            if settings.find_property("gtk-interface-color-scheme").is_some() {
                let app = self.clone();
                settings.connect_notify_local(Some("gtk-interface-color-scheme"), move |_, _| {
                    if app.window_gen.get() == gen {
                        app.on_system_theme_changed();
                    }
                });
            }
        }
        if self.portal_conn.borrow().is_none() {
            if let Ok(conn) = gio::bus_get_sync(gio::BusType::Session, None::<&gio::Cancellable>) {
                let weak = Rc::downgrade(self);
                conn.signal_subscribe(
                    Some("org.freedesktop.portal.Desktop"),
                    Some("org.freedesktop.portal.Settings"),
                    Some("SettingChanged"),
                    Some("/org/freedesktop/portal/desktop"),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |_conn, _sender, _path, _iface, _signal, _params| {
                        if let Some(app) = weak.upgrade() {
                            app.on_system_theme_changed();
                        }
                    },
                );
                *self.portal_conn.borrow_mut() = Some(conn);
            }
        }
    }

    // ------------------------------------------------------------------
    // Window construction
    // ------------------------------------------------------------------

    pub fn build_window(self: &Rc<Self>) {
        crate::timing_mark("build_window: begin");
        let gen = self.window_gen.get() + 1;
        self.window_gen.set(gen);
        self.syncing.set(true);

        let cfg = self.state.borrow().cfg.clone();
        let lang = cfg.lang;
        // Widgets created from now on inherit the interface direction.
        gtk::Widget::set_default_direction(if lang.is_rtl() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        });

        let window = gtk::Window::builder()
            .title(t(lang, Msg::AppName))
            .default_width(cfg.width)
            .default_height(cfg.height)
            .build();
        // Expose the action group to the window and install the global
        // keyboard shortcuts (same shortcut-controller mechanism that
        // GtkApplicationWindow uses for accelerators, without paying for
        // GtkApplication's D-Bus registration on startup).
        crate::app_actions::install_window_actions(self, &window);
        // Resolve the appearance: Light/Dark are explicit, System follows the
        // desktop's colour scheme (portal / GTK / environment fallback).
        let theme_mode = cfg.theme_mode();
        crate::timing_mark("build_window: window created");
        let (dark, amoled) = self.resolve_theme_mode(theme_mode);
        crate::timing_mark("build_window: appearance resolved");
        self.dark_now.set(dark);
        self.amoled_now.set(amoled);
        window.add_css_class("explorer-window");
        if dark {
            window.add_css_class("dark");
        }
        if amoled {
            window.add_css_class("amoled");
        }
        if lang.is_rtl() {
            window.add_css_class("rtl");
        }
        self.apply_gtk_theme(dark);

        // ---------------- Title bar with tabs ----------------
        let header = gtk::HeaderBar::new();
        header.add_css_class("explorer-titlebar");
        header.set_show_title_buttons(false);

        // Tabs live in a GtkFixed so the drag animation can place each tab
        // freely (Chrome-style sliding reorder).
        let tabs_box = gtk::Fixed::new();
        tabs_box.add_css_class("tabs");
        tabs_box.set_hexpand(true);
        tabs_box.set_halign(Align::Fill);
        let tabs_scroll = gtk::ScrolledWindow::new();
        tabs_scroll.add_css_class("tabs-scroll");
        tabs_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
        tabs_scroll.set_propagate_natural_height(true);
        tabs_scroll.set_propagate_natural_width(false);
        tabs_scroll.set_child(Some(&tabs_box));
        tabs_scroll.set_hexpand(true);

        // Tab press / drag / release. Pressing a tab body claims the pointer
        // sequence immediately (capture phase) so the header bar's window-move
        // gesture never steals the drag; the strip then handles click-to-switch
        // and smooth drag reordering itself (see src/tabs.rs). The + button is
        // outside the tab hit areas and close buttons keep their own clicks.
        {
            let click = gtk::GestureClick::new();
            click.set_button(1);
            click.set_propagation_phase(gtk::PropagationPhase::Capture);
            {
                let app = self.clone();
                click.connect_pressed(move |gesture, _n, x, y| {
                    if app.tab_input_synthetic.get() {
                        return;
                    }
                    if app.tab_press_at(x, y) {
                        gesture.set_state(gtk::EventSequenceState::Claimed);
                    }
                });
            }
            {
                let app = self.clone();
                click.connect_released(move |_gesture, _n, x, y| {
                    if app.tab_input_synthetic.get() {
                        return;
                    }
                    app.tab_release_at(x, y);
                });
            }
            {
                let app = self.clone();
                click.connect_cancel(move |_gesture, _seq| {
                    if app.tab_input_synthetic.get() {
                        return;
                    }
                    app.tab_cancel_drag();
                });
            }
            tabs_box.add_controller(click);

            // Track motion on the whole window (capture) and convert it to
            // tab-strip coordinates so the drag keeps following the pointer
            // even when it leaves the strip.
            let app_motion = self.clone();
            let motion = gtk::EventControllerMotion::new();
            motion.set_propagation_phase(gtk::PropagationPhase::Capture);
            motion.connect_motion(move |_, wx, wy| {
                if app_motion.tab_input_synthetic.get() {
                    return;
                }
                app_motion.tab_window_pointer_moved(wx as f64, wy as f64);
            });
            window.add_controller(motion);

            // When the title bar is resized, re-run the settled layout so the
            // RTL strip stays at the right edge / the viewport is re-measured.
            let app_resize = self.clone();
            tabs_scroll.connect_notify_local(Some("width"), move |_, _| {
                app_resize.relayout_static_tabs();
            });
        }

        let add_tab_btn = gtk::Button::new();
        add_tab_btn.add_css_class("tab-add");
        add_tab_btn.set_icon_name("list-add-symbolic");
        add_tab_btn.set_tooltip_text(Some(t(lang, Msg::NewTab)));
        add_tab_btn.set_valign(Align::Center);
        add_tab_btn.set_focus_on_click(false);
        {
            let app = self.clone();
            add_tab_btn.connect_clicked(move |_| app.new_tab(None));
        }
        let tabs_row = gtk::Box::new(Orientation::Horizontal, 0);
        tabs_row.add_css_class("tabs-row");
        tabs_row.set_hexpand(true);
        tabs_row.set_halign(Align::Fill);
        tabs_row.append(&tabs_scroll);
        // Pack the tabs into the leading side of the title bar (instead of
        // using the centred title widget) so they sit flush with the start
        // edge, as in Windows 11 File Explorer.
        header.pack_start(&tabs_row);
        // An empty title widget stops GtkHeaderBar from drawing the window
        // title in the middle of the tab strip.
        let empty_title = gtk::Box::new(Orientation::Horizontal, 0);
        header.set_title_widget(Some(&empty_title));

        let controls = gtk::Box::new(Orientation::Horizontal, 0);
        controls.add_css_class("window-controls");
        let min_btn = gtk::Button::new();
        min_btn.add_css_class("win-btn");
        min_btn.set_child(Some(&win_icon(Rc::new(Cell::new(WinGlyph::Min)))));
        min_btn.set_tooltip_text(Some(t(lang, Msg::Minimize)));
        min_btn.set_focus_on_click(false);
        let max_kind = Rc::new(Cell::new(if cfg.maximized {
            WinGlyph::Restore
        } else {
            WinGlyph::Max
        }));
        let max_icon = win_icon(max_kind.clone());
        let max_btn = gtk::Button::new();
        max_btn.add_css_class("win-btn");
        max_btn.set_child(Some(&max_icon));
        max_btn.set_tooltip_text(Some(t(lang, Msg::Maximize)));
        max_btn.set_focus_on_click(false);
        let close_btn = gtk::Button::new();
        close_btn.add_css_class("win-btn");
        close_btn.add_css_class("win-close");
        close_btn.set_child(Some(&win_icon(Rc::new(Cell::new(WinGlyph::Close)))));
        close_btn.set_tooltip_text(Some(t(lang, Msg::Close)));
        close_btn.set_focus_on_click(false);
        controls.append(&min_btn);
        controls.append(&max_btn);
        controls.append(&close_btn);
        header.pack_end(&controls);

        {
            let win = window.clone();
            min_btn.connect_clicked(move |_| win.minimize());
        }
        {
            let win = window.clone();
            max_btn.connect_clicked(move |_| {
                if win.is_maximized() {
                    win.unmaximize();
                } else {
                    win.maximize();
                }
            });
        }
        {
            let win = window.clone();
            close_btn.connect_clicked(move |_| win.close());
        }
        {
            let max_btn = max_btn.clone();
            let max_kind = max_kind.clone();
            let max_icon = max_icon.clone();
            window.connect_maximized_notify(move |w| {
                let m = w.is_maximized();
                max_kind.set(if m { WinGlyph::Restore } else { WinGlyph::Max });
                max_icon.queue_draw();
                max_btn.set_tooltip_text(Some(if m {
                    t(lang, Msg::WindowRestore)
                } else {
                    t(lang, Msg::Maximize)
                }));
            });
        }
        window.set_titlebar(Some(&header));

        // ---------------- Command bar ----------------
        let cmd = gtk::Box::new(Orientation::Horizontal, 2);
        cmd.add_css_class("command-bar");
        cmd.set_valign(Align::Center);

        let new_btn = gtk::Button::new();
        new_btn.add_css_class("new-button");
        new_btn.set_focus_on_click(false);
        {
            let row = gtk::Box::new(Orientation::Horizontal, 6);
            let plus = gtk::Image::from_icon_name("list-add-symbolic");
            plus.set_pixel_size(14);
            let lbl = gtk::Label::new(Some(t(lang, Msg::New)));
            let arrow = gtk::Image::from_icon_name("pan-down-symbolic");
            arrow.set_pixel_size(12);
            row.append(&plus);
            row.append(&lbl);
            row.append(&arrow);
            new_btn.set_child(Some(&row));
        }
        {
            let app = self.clone();
            let btn = new_btn.clone();
            new_btn.connect_clicked(move |_| app.show_new_menu(&btn));
        }

        let cut_btn = make_icon_button("edit-cut-symbolic", t(lang, Msg::Cut));
        let copy_btn = make_icon_button("edit-copy-symbolic", t(lang, Msg::Copy));
        let paste_btn = make_icon_button("edit-paste-symbolic", t(lang, Msg::Paste));
        let rename_btn = make_icon_button("document-edit-symbolic", t(lang, Msg::Rename));
        let delete_btn = make_icon_button("edit-delete-symbolic", t(lang, Msg::Delete));
        {
            let app = self.clone();
            cut_btn.connect_clicked(move |_| app.action_copy(true));
        }
        {
            let app = self.clone();
            copy_btn.connect_clicked(move |_| app.action_copy(false));
        }
        {
            let app = self.clone();
            paste_btn.connect_clicked(move |_| app.action_paste());
        }
        {
            let app = self.clone();
            rename_btn.connect_clicked(move |_| app.action_rename());
        }
        {
            let app = self.clone();
            delete_btn.connect_clicked(move |_| app.action_delete(false));
        }

        let sort_btn = bar_menu_button(t(lang, Msg::SortBy), "view-sort-ascending-symbolic");
        let view_btn = bar_menu_button(t(lang, Msg::View), "view-grid-symbolic");
        let more_btn = make_icon_button("open-menu-symbolic", t(lang, Msg::More));
        {
            let app = self.clone();
            let btn = sort_btn.clone();
            sort_btn.connect_clicked(move |_| app.show_sort_menu(&btn));
        }
        {
            let app = self.clone();
            let btn = view_btn.clone();
            view_btn.connect_clicked(move |_| app.show_view_menu(&btn));
        }
        {
            let app = self.clone();
            let btn = more_btn.clone();
            more_btn.connect_clicked(move |_| app.show_more_menu(&btn));
        }

        let sep = |margin_top: i32| {
            let s = gtk::Separator::new(Orientation::Vertical);
            s.add_css_class("toolbar-sep");
            s.set_margin_top(margin_top);
            s
        };

        cmd.append(&new_btn);
        cmd.append(&sep(4));
        cmd.append(&cut_btn);
        cmd.append(&copy_btn);
        cmd.append(&paste_btn);
        cmd.append(&rename_btn);
        cmd.append(&delete_btn);
        cmd.append(&sep(4));
        cmd.append(&sort_btn);
        cmd.append(&view_btn);
        let spacer = gtk::Box::new(Orientation::Horizontal, 0);
        spacer.set_hexpand(true);
        cmd.append(&spacer);
        cmd.append(&more_btn);

        // ---------------- Navigation / address bar ----------------
        let nav = gtk::Box::new(Orientation::Horizontal, 2);
        nav.add_css_class("nav-bar");
        nav.set_valign(Align::Center);

        let back_btn = make_icon_button("go-previous-symbolic", t(lang, Msg::Back));
        let forward_btn = make_icon_button("go-next-symbolic", t(lang, Msg::Forward));
        let up_btn = make_icon_button("go-up-symbolic", t(lang, Msg::Up));
        let refresh_btn = make_icon_button("view-refresh-symbolic", t(lang, Msg::Refresh));
        {
            let app = self.clone();
            back_btn.connect_clicked(move |_| app.go_history(-1));
        }
        {
            let app = self.clone();
            forward_btn.connect_clicked(move |_| app.go_history(1));
        }
        {
            let app = self.clone();
            up_btn.connect_clicked(move |_| app.go_up());
        }
        {
            let app = self.clone();
            refresh_btn.connect_clicked(move |_| app.refresh_current(true, None));
        }

        let crumbs = gtk::Box::new(Orientation::Horizontal, 0);
        crumbs.add_css_class("crumbs");
        crumbs.set_valign(Align::Center);
        let crumbs_scroll = gtk::ScrolledWindow::new();
        crumbs_scroll.add_css_class("crumbs-scroll");
        crumbs_scroll.set_policy(gtk::PolicyType::External, gtk::PolicyType::Never);
        crumbs_scroll.set_propagate_natural_height(true);
        crumbs_scroll.set_child(Some(&crumbs));
        crumbs_scroll.set_hexpand(true);
        crumbs_scroll.set_valign(Align::Center);

        {
            let app = self.clone();
            let click_crumbs = crumbs.clone();
            let click = gtk::GestureClick::new();
            click.set_button(1);
            click.connect_pressed(move |gesture, _, x, y| {
                let picked = click_crumbs.pick(x, y, gtk::PickFlags::DEFAULT);
                if let Some(p) = picked {
                    if has_ancestor_class(&p, click_crumbs.upcast_ref::<gtk::Widget>(), "crumb") {
                        return;
                    }
                }
                gesture.set_state(gtk::EventSequenceState::Claimed);
                app.enter_address_mode();
            });
            crumbs.add_controller(click);
        }

        let address_entry = gtk::Entry::new();
        address_entry.add_css_class("address-entry");
        address_entry.set_hexpand(true);
        address_entry.set_placeholder_text(Some(t(lang, Msg::Address)));
        address_entry.set_valign(Align::Center);
        {
            let app = self.clone();
            address_entry.connect_activate(move |entry| {
                let text = entry.text().to_string();
                app.submit_address(&text);
            });
        }
        {
            let app = self.clone();
            let key = gtk::EventControllerKey::new();
            key.connect_key_pressed(move |_, key, _, _| {
                if key == gdk::Key::Escape {
                    app.leave_address_mode();
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
            address_entry.add_controller(key);
        }
        {
            let app = self.clone();
            let focus = gtk::EventControllerFocus::new();
            focus.connect_leave(move |_| {
                let app = app.clone();
                glib::idle_add_local_once(move || {
                    app.leave_address_mode_if_unfocused();
                });
            });
            address_entry.add_controller(focus);
        }

        let address_stack = gtk::Stack::new();
        address_stack.add_named(&crumbs_scroll, Some("crumbs"));
        address_stack.add_named(&address_entry, Some("entry"));
        address_stack.set_visible_child_name("crumbs");
        address_stack.set_hexpand(true);
        address_stack.set_valign(Align::Center);

        let address_bar = gtk::Box::new(Orientation::Horizontal, 0);
        address_bar.add_css_class("address-bar");
        address_bar.set_hexpand(true);
        address_bar.set_valign(Align::Center);
        address_bar.append(&address_stack);

        let search_entry = gtk::SearchEntry::new();
        search_entry.add_css_class("search-entry");
        search_entry.set_placeholder_text(Some(t(lang, Msg::Search)));
        search_entry.set_search_delay(300);
        search_entry.set_valign(Align::Center);
        {
            let app = self.clone();
            search_entry.connect_search_changed(move |entry| {
                if app.syncing.get() {
                    return;
                }
                let text = entry.text().trim().to_string();
                if text.is_empty() {
                    let active = {
                        let st = app.state.borrow();
                        !st.search_query.is_empty() || st.search_loading
                    };
                    if active {
                        app.exit_search();
                    }
                } else {
                    app.run_search(text);
                }
            });
        }
        {
            let app = self.clone();
            search_entry.connect_activate(move |entry| {
                let text = entry.text().trim().to_string();
                if !text.is_empty() {
                    app.run_search(text);
                }
            });
        }

        nav.append(&back_btn);
        nav.append(&forward_btn);
        nav.append(&up_btn);
        nav.append(&refresh_btn);
        nav.append(&address_bar);
        nav.append(&search_entry);

        // ---------------- Sidebar ----------------
        crate::timing_mark("build_window: chrome built");
        let sidebar_rows: Rc<RefCell<Vec<(gtk::ListBoxRow, Location)>>> = Rc::new(RefCell::new(Vec::new()));
        let sidebar = self.build_sidebar(&sidebar_rows);
        crate::timing_mark("build_window: sidebar built");

        let sidebar_scroll = gtk::ScrolledWindow::new();
        sidebar_scroll.add_css_class("sidebar-scroll");
        sidebar_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        sidebar_scroll.set_child(Some(&sidebar));
        sidebar_scroll.set_size_request(212, -1);
        sidebar_scroll.set_vexpand(true);

        // ---------------- Models ----------------
        let store = gio::ListStore::new::<glib::BoxedAnyObject>();
        let sorter_app = self.clone();
        let sorter = gtk::CustomSorter::new(move |a, b| {
            let (Some(a), Some(b)) = (
                a.downcast_ref::<glib::BoxedAnyObject>(),
                b.downcast_ref::<glib::BoxedAnyObject>(),
            ) else {
                return gtk::Ordering::Equal;
            };
            let ea = a.borrow::<Entry>();
            let eb = b.borrow::<Entry>();
            sort_cmp(&ea, &eb, sorter_app.sort_ctx.key.get(), sorter_app.sort_ctx.asc.get())
        });
        let sorted = gtk::SortListModel::new(Some(store.clone()), Some(sorter.clone()));
        sorted.set_incremental(false);
        let selection = gtk::MultiSelection::new(Some(sorted.clone()));
        {
            let app = self.clone();
            selection.connect_selection_changed(move |_, _, _| app.on_selection_changed());
        }

        // ---------------- Details view ----------------
        let details_header = gtk::Box::new(Orientation::Horizontal, 0);
        details_header.add_css_class("details-header");
        let mut sort_arrows: Vec<(SortKey, gtk::Image)> = Vec::new();
        let mut header_buttons: Vec<(SortKey, gtk::Button)> = Vec::new();
        let sort_keys = [
            (SortKey::Name, t(lang, Msg::Name), cfg.col_name_width, false),
            (
                SortKey::DateModified,
                t(lang, Msg::DateModified),
                cfg.col_date_width,
                false,
            ),
            (SortKey::Type, t(lang, Msg::Type), cfg.col_type_width, false),
            (SortKey::Size, t(lang, Msg::Size), cfg.col_size_width, true),
        ];
        for (key, title, width, right) in sort_keys {
            let (btn, arrow) = self.make_header_button(key, title, Some(width), right);
            details_header.append(&btn);
            header_buttons.push((key, btn));
            sort_arrows.push((key, arrow));
        }

        let details_view = gtk::ColumnView::new(Some(selection.clone()));
        details_view.set_single_click_activate(cfg.single_click);
        details_view.set_show_row_separators(false);
        details_view.set_show_column_separators(false);
        details_view.add_css_class("plain-headers");

        let name_factory = self.make_name_factory();
        let name_col = gtk::ColumnViewColumn::new(None, Some(name_factory.clone()));
        name_col.set_expand(false);
        name_col.set_resizable(true);
        name_col.set_fixed_width(cfg.col_name_width);
        details_view.append_column(&name_col);

        let date_factory = self.make_text_factory(false, |e, l| {
            model::format_datetime(e.modified.unwrap_or(0), l)
        });
        let date_col = gtk::ColumnViewColumn::new(None, Some(date_factory.clone()));
        date_col.set_fixed_width(cfg.col_date_width);
        date_col.set_resizable(true);
        details_view.append_column(&date_col);

        let type_factory = self.make_text_factory(false, |e, l| model::type_label(e, l));
        let type_col = gtk::ColumnViewColumn::new(None, Some(type_factory.clone()));
        type_col.set_fixed_width(cfg.col_type_width);
        type_col.set_resizable(true);
        details_view.append_column(&type_col);

        let size_factory = self.make_text_factory(true, |e, l| {
            if e.is_dir {
                String::new()
            } else {
                model::format_size(e.size, l)
            }
        });
        let size_col = gtk::ColumnViewColumn::new(None, Some(size_factory.clone()));
        size_col.set_fixed_width(cfg.col_size_width);
        size_col.set_resizable(true);
        details_view.append_column(&size_col);

        // Header-edge drag resizing (the native ColumnView header is hidden by
        // the custom Windows-style header, so resize handles live here).
        for (key, btn) in &header_buttons {
            let col = match key {
                SortKey::Name => &name_col,
                SortKey::DateModified => &date_col,
                SortKey::Type => &type_col,
                SortKey::Size => &size_col,
            };
            attach_column_resize(self, btn, col, *key);
        }

        {
            let app = self.clone();
            details_view.connect_activate(move |view, pos| {
                let selection = view.model().and_downcast::<gtk::MultiSelection>();
                if let Some(sel) = selection {
                    if let Some(entry) = entry_at(&sel, pos) {
                        app.action_open(entry);
                    }
                }
            });
        }

        let details_scroll = gtk::ScrolledWindow::new();
        details_scroll.add_css_class("view-scroll");
        details_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        details_scroll.set_child(Some(&details_view));
        details_scroll.set_hexpand(true);
        details_scroll.set_vexpand(true);

        let details_page = gtk::Box::new(Orientation::Vertical, 0);
        details_page.append(&details_header);
        details_page.append(&details_scroll);

        // ---------------- Icons (grid) view ----------------
        let grid_factory = self.make_grid_factory();
        let icons_view = gtk::GridView::new(Some(selection.clone()), Some(grid_factory.clone()));
        icons_view.set_single_click_activate(cfg.single_click);
        icons_view.set_min_columns(1);
        {
            let app = self.clone();
            icons_view.connect_activate(move |view, pos| {
                let selection = view.model().and_downcast::<gtk::MultiSelection>();
                if let Some(sel) = selection {
                    if let Some(entry) = entry_at(&sel, pos) {
                        app.action_open(entry);
                    }
                }
            });
        }
        let icons_scroll = gtk::ScrolledWindow::new();
        icons_scroll.add_css_class("view-scroll");
        icons_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        icons_scroll.set_child(Some(&icons_view));
        icons_scroll.set_hexpand(true);
        icons_scroll.set_vexpand(true);

        // ---------------- List view ----------------
        let list_factory = self.make_list_factory();
        let list_view = gtk::ListView::new(Some(selection.clone()), Some(list_factory.clone()));
        list_view.set_single_click_activate(cfg.single_click);
        list_view.set_show_separators(false);
        {
            let app = self.clone();
            list_view.connect_activate(move |view, pos| {
                let selection = view.model().and_downcast::<gtk::MultiSelection>();
                if let Some(sel) = selection {
                    if let Some(entry) = entry_at(&sel, pos) {
                        app.action_open(entry);
                    }
                }
            });
        }
        let list_scroll = gtk::ScrolledWindow::new();
        list_scroll.add_css_class("view-scroll");
        list_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        list_scroll.set_child(Some(&list_view));
        list_scroll.set_hexpand(true);
        list_scroll.set_vexpand(true);

        let view_stack = gtk::Stack::new();
        view_stack.add_named(&details_page, Some("details"));
        view_stack.add_named(&icons_scroll, Some("icons"));
        view_stack.add_named(&list_scroll, Some("list"));
        view_stack.set_hexpand(true);
        view_stack.set_vexpand(true);

        // ---------------- Placeholder page ----------------
        let placeholder = gtk::Box::new(Orientation::Vertical, 8);
        placeholder.add_css_class("placeholder");
        placeholder.set_halign(Align::Center);
        placeholder.set_valign(Align::Center);
        placeholder.set_hexpand(true);
        placeholder.set_vexpand(true);
        let placeholder_icon = gtk::Image::from_icon_name("folder-open-symbolic");
        placeholder_icon.set_pixel_size(64);
        let placeholder_label = gtk::Label::new(None);
        placeholder_label.add_css_class("placeholder-label");
        placeholder_label.set_justify(gtk::Justification::Center);
        let placeholder_detail = gtk::Label::new(None);
        placeholder_detail.add_css_class("placeholder-detail");
        placeholder_detail.set_justify(gtk::Justification::Center);
        placeholder_detail.set_wrap(true);
        placeholder.append(&placeholder_icon);
        placeholder.append(&placeholder_label);
        placeholder.append(&placeholder_detail);

        // ---------------- This PC page ----------------
        let thispc_content = gtk::Box::new(Orientation::Vertical, 18);
        thispc_content.add_css_class("thispc-content");
        thispc_content.set_hexpand(true);
        thispc_content.set_halign(Align::Fill);
        thispc_content.set_valign(Align::Start);
        thispc_content.set_margin_top(22);
        thispc_content.set_margin_bottom(28);
        thispc_content.set_margin_start(26);
        thispc_content.set_margin_end(26);
        let thispc_scroll = gtk::ScrolledWindow::new();
        thispc_scroll.add_css_class("view-scroll");
        thispc_scroll.add_css_class("thispc-scroll");
        thispc_scroll.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        thispc_scroll.set_child(Some(&thispc_content));
        thispc_scroll.set_hexpand(true);
        thispc_scroll.set_vexpand(true);

        let file_stack = gtk::Stack::new();
        file_stack.add_named(&view_stack, Some("files"));
        file_stack.add_named(&thispc_scroll, Some("thispc"));
        file_stack.add_named(&placeholder, Some("placeholder"));
        file_stack.set_hexpand(true);
        file_stack.set_vexpand(true);
        file_stack.add_css_class("file-area");

        // Context menus for the empty areas of every view.
        self.attach_background_menu(details_scroll.upcast_ref::<gtk::Widget>());
        self.attach_background_menu(icons_scroll.upcast_ref::<gtk::Widget>());
        self.attach_background_menu(list_scroll.upcast_ref::<gtk::Widget>());
        self.attach_background_menu(placeholder.upcast_ref::<gtk::Widget>());
        self.attach_background_menu(thispc_scroll.upcast_ref::<gtk::Widget>());
        // Left-clicking the empty area of a file view clears the selection.
        self.attach_blank_click(details_view.upcast_ref::<gtk::Widget>());
        self.attach_blank_click(icons_view.upcast_ref::<gtk::Widget>());
        self.attach_blank_click(list_view.upcast_ref::<gtk::Widget>());

        // ---------------- Status bar ----------------
        let status = gtk::Box::new(Orientation::Horizontal, 8);
        status.add_css_class("status-bar");
        let status_spinner = gtk::Spinner::new();
        status_spinner.set_visible(false);
        status_spinner.set_valign(Align::Center);
        let status_left = gtk::Label::new(None);
        status_left.set_xalign(0.0);
        status_left.set_hexpand(true);
        status_left.set_halign(Align::Fill);
        status_left.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let status_right = gtk::Label::new(None);
        status_right.set_xalign(1.0);
        status.append(&status_spinner);
        status.append(&status_left);
        status.append(&status_right);

        // ---------------- Assemble ----------------
        let main = gtk::Box::new(Orientation::Horizontal, 0);
        main.set_vexpand(true);
        main.append(&sidebar_scroll);
        main.append(&file_stack);

        let root = gtk::Box::new(Orientation::Vertical, 0);
        root.add_css_class("explorer-root");
        root.append(&cmd);
        root.append(&nav);
        root.append(&main);
        root.append(&status);
        window.set_child(Some(&root));
        // Apply the reading direction once the whole tree exists so that it
        // propagates to every container (side-by-side layout mirrors in RTL).
        window.set_direction(if lang.is_rtl() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        });

        // Space opens Quick Look for the selected item (unless a text field or
        // button has focus, where Space keeps its usual meaning).
        {
            let app = self.clone();
            let key = gtk::EventControllerKey::new();
            // Capture phase: views must not consume Space (for selection)
            // before Quick Look sees it.
            key.set_propagation_phase(gtk::PropagationPhase::Capture);
            key.connect_key_pressed(move |_, key, _, mods| {
                if key == gdk::Key::space && mods.is_empty() {
                    if app.quicklook.borrow().is_some() {
                        app.close_quick_look();
                        return glib::Propagation::Stop;
                    }
                    let Some(ui) = app.ui.borrow().clone() else {
                        return glib::Propagation::Proceed;
                    };
                    if let Some(f) = gtk::prelude::GtkWindowExt::focus(&ui.window) {
                        let winw: &gtk::Widget = ui.window.upcast_ref();
                        if f.is::<gtk::Text>()
                            || f.is::<gtk::Entry>()
                            || f.is::<gtk::SearchEntry>()
                            || f.is::<gtk::TextView>()
                            || f.is::<gtk::Button>()
                            || f.is::<gtk::CheckButton>()
                            || f.is::<gtk::ListBoxRow>()
                            || has_ancestor_class(&f, winw, "sidebar")
                            || has_ancestor_class(&f, winw, "menu")
                        {
                            return glib::Propagation::Proceed;
                        }
                    }
                    if app.selected_count() == 1
                        && !matches!(app.current_location(), Location::ThisPc)
                    {
                        app.action_quick_look();
                        return glib::Propagation::Stop;
                    }
                }
                glib::Propagation::Proceed
            });
            window.add_controller(key);
        }

        let ui = Rc::new(Ui {
            window: window.clone(),
            tabs_box,
            tabs_scroll,
            add_tab_btn,
            max_btn,
            back_btn,
            forward_btn,
            up_btn,
            refresh_btn,
            new_btn,
            cut_btn,
            copy_btn,
            paste_btn,
            rename_btn,
            delete_btn,
            sort_btn,
            view_btn,
            more_btn,
            crumbs,
            address_stack,
            address_entry,
            search_entry,
            sidebar,
            sidebar_rows: sidebar_rows.clone(),
            file_stack,
            view_stack,
            details_view,
            details_scroll,
            icons_view,
            icons_scroll,
            list_view,
            list_scroll,
            thispc_content,
            placeholder_icon,
            placeholder_label,
            placeholder_detail,
            status_left,
            status_right,
            status_spinner,
            store,
            sorted,
            sorter,
            selection,
            sort_arrows,
        });
        *self.ui.borrow_mut() = Some(ui);
        *self.window.borrow_mut() = Some(window.clone());
        self.syncing.set(false);
        crate::timing_mark("build_window: widgets ready");

        // Persist settings when the window is closed by the user, then exit.
        {
            let app = self.clone();
            window.connect_close_request(move |_| {
                if app.window_gen.get() == gen {
                    app.on_close();
                    app.main_loop.quit();
                }
                glib::Propagation::Proceed
            });
        }

        crate::timing_mark("build_window: presenting window");
        window.connect_map(|_| crate::timing_mark("window: map signal"));
        // After the first frame has been laid out, fill in the folder
        // contents and the drive list from an idle callback. Slow folders,
        // network mounts or a slow `lsblk` therefore never delay the window
        // appearing on screen.
        {
            let app_tick = self.clone();
            let load_gen = gen;
            window.add_tick_callback(move |_, _| {
                crate::timing_mark("window: first frame tick");
                if !app_tick.launch.selftest {
                    let app = app_tick.clone();
                    glib::idle_add_local_once(move || {
                        if app.window_gen.get() != load_gen || app.ui.borrow().is_none() {
                            return;
                        }
                        crate::timing_mark("idle: start initial load");
                        app.refresh_sidebar_if_drives_changed(true);
                        crate::timing_mark("idle: drives loaded");
                        app.load_current(false, None);
                        crate::timing_mark("idle: initial load done");
                    });
                }
                glib::ControlFlow::Break
            });
        }
        // Show the window as early as possible.
        window.present();
        crate::timing_mark("build_window: present() returned");
        if cfg.maximized {
            window.maximize();
        }
        if self.launch.selftest {
            // The self-test inspects the UI immediately after build_window()
            // without first pumping the main loop, so load synchronously.
            self.refresh_sidebar_if_drives_changed(true);
            self.load_current(false, None);
            crate::timing_mark("build_window: sync load done (selftest)");
        }

        // Watch for drives being plugged in, removed, mounted or unmounted.
        {
            let app = self.clone();
            glib::timeout_add_local(std::time::Duration::from_millis(3000), move || {
                if app.window_gen.get() != gen || app.ui.borrow().is_none() {
                    return glib::ControlFlow::Break;
                }
                app.poll_drives();
                glib::ControlFlow::Continue
            });
        }

        // Follow the desktop's dark/light preference while in System theme mode.
        self.setup_system_theme_watchers(gen);
    }

    fn make_header_button(
        self: &Rc<Self>,
        key: SortKey,
        title: &str,
        width: Option<i32>,
        right: bool,
    ) -> (gtk::Button, gtk::Image) {
        let btn = gtk::Button::new();
        btn.add_css_class("header-sort");
        btn.set_focus_on_click(false);
        let row = gtk::Box::new(Orientation::Horizontal, 4);
        row.set_halign(if right { Align::End } else { Align::Start });
        let lbl = gtk::Label::new(Some(title));
        lbl.set_halign(Align::Center);
        lbl.set_xalign(if right { 1.0 } else { 0.0 });
        lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let arrow = gtk::Image::from_icon_name("go-up-symbolic");
        arrow.set_pixel_size(11);
        arrow.set_visible(false);
        row.append(&lbl);
        row.append(&arrow);
        btn.set_child(Some(&row));
        btn.set_halign(Align::Fill);
        match width {
            Some(w) => {
                btn.set_size_request(w, -1);
            }
            None => {
                btn.set_hexpand(true);
            }
        }
        {
            let app = self.clone();
            btn.connect_clicked(move |_| app.set_sort_key(key));
        }
        (btn, arrow)
    }

    // ------------------------------------------------------------------
    // Sidebar
    // ------------------------------------------------------------------

    fn build_sidebar(
        self: &Rc<Self>,
        row_locs: &Rc<RefCell<Vec<(gtk::ListBoxRow, Location)>>>,
    ) -> gtk::ListBox {
        let sidebar = gtk::ListBox::new();
        sidebar.add_css_class("sidebar");
        sidebar.set_selection_mode(gtk::SelectionMode::Single);
        // Build the static entries first; the drive rows are filled in right
        // after the window is on screen so no `lsblk` call delays startup.
        self.populate_sidebar_with_drives(&sidebar, row_locs, &[]);
        {
            let app = self.clone();
            let row_locs = row_locs.clone();
            sidebar.connect_row_selected(move |_, row| {
                if app.syncing.get() {
                    return;
                }
                let Some(row) = row else { return };
                let loc = row_locs
                    .borrow()
                    .iter()
                    .find(|(r, _)| r == row)
                    .map(|(_, l)| l.clone());
                if let Some(loc) = loc {
                    app.sidebar_activate(loc);
                }
            });
        }
        sidebar
    }

    /// Fill the sidebar with Quick access, This PC (with its drives) and the
    /// Recycle Bin using an already-fetched drive list. Called again whenever
    /// the set of drives changes.
    pub(crate) fn populate_sidebar_with_drives(
        self: &Rc<Self>,
        sidebar: &gtk::ListBox,
        row_locs: &Rc<RefCell<Vec<(gtk::ListBoxRow, Location)>>>,
        drives: &[model::DriveInfo],
    ) {
        let lang = self.lang();
        let prev_sync = self.syncing.get();
        self.syncing.set(true);
        while let Some(child) = sidebar.first_child() {
            sidebar.remove(&child);
        }
        row_locs.borrow_mut().clear();

        let mut seen: Vec<PathBuf> = Vec::new();

        let add_header = |text: &str| {
            let lbl = gtk::Label::new(Some(text));
            lbl.add_css_class("sidebar-header");
            lbl.set_xalign(0.0);
            lbl.set_halign(Align::Fill);
            lbl.set_hexpand(true);
            let row = gtk::ListBoxRow::new();
            row.set_activatable(false);
            row.set_selectable(false);
            row.set_focusable(false);
            row.set_child(Some(&lbl));
            sidebar.append(&row);
        };

        let add_item = |icon: &str, label: &str, loc: Location, subtitle: Option<String>| -> gtk::ListBoxRow {
            let row = gtk::ListBoxRow::new();
            let content = gtk::Box::new(Orientation::Vertical, 0);
            content.set_valign(Align::Center);
            let line = gtk::Box::new(Orientation::Horizontal, 10);
            let img = gtk::Image::from_icon_name(icon);
            img.set_pixel_size(16);
            let icon_class = match icon {
                "user-home-symbolic" => "sidebar-icon-home",
                "user-desktop-symbolic" => "sidebar-icon-desktop",
                "folder-documents-symbolic" => "sidebar-icon-documents",
                "folder-download-symbolic" => "sidebar-icon-downloads",
                "folder-pictures-symbolic" => "sidebar-icon-pictures",
                "folder-music-symbolic" => "sidebar-icon-music",
                "folder-videos-symbolic" => "sidebar-icon-videos",
                "computer-symbolic" => "sidebar-icon-pc",
                "user-trash-symbolic" => "sidebar-icon-trash",
                _ => "sidebar-icon-default",
            };
            img.add_css_class(icon_class);
            let lbl = gtk::Label::new(Some(label));
            lbl.set_xalign(0.0);
            lbl.set_halign(Align::Fill);
            lbl.set_hexpand(true);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            line.append(&img);
            line.append(&lbl);
            content.append(&line);
            if let Some(sub) = subtitle {
                let sl = gtk::Label::new(Some(&sub));
                sl.add_css_class("sidebar-space");
                sl.set_xalign(0.0);
                sl.set_halign(Align::Fill);
                sl.set_hexpand(true);
                content.append(&sl);
            }
            row.set_child(Some(&content));
            sidebar.append(&row);
            row_locs.borrow_mut().push((row.clone(), loc));
            row
        };

        add_header(t(lang, Msg::QuickAccess));
        let home = glib::home_dir();
        add_item("user-home-symbolic", t(lang, Msg::Home), Location::Local(home.clone()), None);
        seen.push(home);

        let specials: [(glib::UserDirectory, Msg, &str); 6] = [
            (glib::UserDirectory::Desktop, Msg::Desktop, "user-desktop-symbolic"),
            (glib::UserDirectory::Documents, Msg::Documents, "folder-documents-symbolic"),
            (glib::UserDirectory::Downloads, Msg::Downloads, "folder-download-symbolic"),
            (glib::UserDirectory::Pictures, Msg::Pictures, "folder-pictures-symbolic"),
            (glib::UserDirectory::Music, Msg::Music, "folder-music-symbolic"),
            (glib::UserDirectory::Videos, Msg::Videos, "folder-videos-symbolic"),
        ];
        for (dir, msg, icon) in specials {
            if let Some(path) = model::special_dir_path(dir) {
                if !seen.contains(&path) {
                    seen.push(path.clone());
                    add_item(icon, t(lang, msg), Location::Local(path), None);
                }
            }
        }

        // "This PC" is a real place now: click it to see folders and drives.
        let pc_row = add_item("computer-symbolic", t(lang, Msg::ThisPC), Location::ThisPc, None);
        pc_row.add_css_class("sidebar-thispc");

        for drive in drives {
            let row = gtk::ListBoxRow::new();
            row.add_css_class("sidebar-drive-row");
            if !drive.is_mounted() {
                row.add_css_class("drive-unmounted");
            }
            let content = gtk::Box::new(Orientation::Vertical, 0);
            content.set_valign(Align::Center);
            let line = gtk::Box::new(Orientation::Horizontal, 10);
            // Indent drives beneath This PC, as children in a tree.
            line.set_margin_start(14);
            let img = gtk::Image::from_icon_name(drive.icon_name());
            img.set_pixel_size(16);
            img.add_css_class("sidebar-icon-drive");
            let lbl = gtk::Label::new(Some(&drive.name));
            lbl.add_css_class("sidebar-drive-name");
            lbl.set_xalign(0.0);
            lbl.set_halign(Align::Fill);
            lbl.set_hexpand(true);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            line.append(&img);
            line.append(&lbl);
            content.append(&line);
            let mounting = self.mounting_device.borrow().as_deref() == Some(drive.id.as_str());
            let space_text = if mounting {
                t(lang, Msg::Mounting).to_string()
            } else if drive.is_mounted() {
                match drive.free {
                    Some(free) => i18n::free_of(
                        lang,
                        &model::format_size(free, lang),
                        &model::format_size(drive.size.max(free), lang),
                    ),
                    None => model::format_size(drive.size, lang),
                }
            } else {
                format!(
                    "{} • {}",
                    t(lang, Msg::NotMounted),
                    model::format_size(drive.size, lang)
                )
            };
            if mounting || !drive.is_mounted() || drive.size == 0 {
                let sl = gtk::Label::new(Some(&space_text));
                sl.add_css_class("sidebar-space");
                sl.set_xalign(0.0);
                sl.set_halign(Align::Fill);
                sl.set_hexpand(true);
                sl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                content.append(&sl);
            } else {
                // Mounted drives show a compact usage bar instead of the free-space text.
                let free = drive.free.unwrap_or(0);
                let used = drive.size.saturating_sub(free);
                let bar = gtk::ProgressBar::new();
                bar.add_css_class("sidebar-drive-usage");
                bar.set_show_text(false);
                bar.set_fraction((used as f64 / drive.size as f64).clamp(0.0, 1.0));
                bar.set_halign(Align::Fill);
                bar.set_hexpand(true);
                bar.set_margin_start(14);
                bar.set_margin_end(4);
                bar.set_margin_top(3);
                bar.set_valign(Align::Center);
                content.append(&bar);
            }
            row.set_child(Some(&content));
            let mut tip = match (&drive.device, &drive.mount_point) {
                (Some(dev), Some(mp)) => format!("{dev} — {}", mp.to_string_lossy()),
                (Some(dev), None) => dev.clone(),
                (None, Some(mp)) => mp.to_string_lossy().to_string(),
                _ => drive.name.clone(),
            };
            tip.push('\n');
            tip.push_str(&space_text);
            row.set_tooltip_text(Some(&tip));
            sidebar.append(&row);
            let loc = if let Some(mp) = &drive.mount_point {
                Location::Local(mp.clone())
            } else if let Some(dev) = &drive.device {
                Location::Local(PathBuf::from(dev))
            } else {
                Location::ThisPc
            };
            row_locs.borrow_mut().push((row, loc));
        }

        add_item("user-trash-symbolic", t(lang, Msg::Trash), Location::Trash, None);
        self.syncing.set(prev_sync);
    }

    // ------------------------------------------------------------------
    // Item factories
    // ------------------------------------------------------------------

    fn make_name_factory(self: &Rc<Self>) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        let app = self.clone();
        factory.connect_setup(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let root = gtk::Box::new(Orientation::Horizontal, 8);
            root.add_css_class("file-item");
            root.add_css_class("file-row");
            let img = gtk::Image::new();
            img.set_pixel_size(16);
            img.add_css_class("item-icon");
            let lbl = gtk::Label::new(None);
            lbl.add_css_class("file-name");
            lbl.set_hexpand(true);
            lbl.set_halign(Align::Fill);
            lbl.set_xalign(0.0);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            let edit = make_inline_rename_entry(&app);
            root.append(&img);
            root.append(&lbl);
            root.append(&edit);
            attach_item_menu(&app, &root);
            item.set_child(Some(&root));
        });
        let app = self.clone();
        factory.connect_bind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(boxed) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let entry = boxed.borrow::<Entry>().clone();
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let Some(img) = nth_child::<gtk::Image>(&root, 0) else {
                return;
            };
            let Some(lbl) = nth_child::<gtk::Label>(&root, 1) else {
                return;
            };
            let Some(edit) = nth_child::<gtk::Entry>(&root, 2) else {
                return;
            };
            set_item_icon(&img, &entry);
            let shown = app.display_name(&entry);
            lbl.set_text(&shown);
            lbl.set_tooltip_text(Some(&entry.name));
            let key = crate::app_actions::entry_key(&entry);
            let renaming = app
                .rename_state
                .borrow()
                .as_ref()
                .map(|r| r.key == key)
                .unwrap_or(false);
            lbl.set_visible(!renaming);
            edit.set_visible(renaming);
            if renaming {
                edit.set_text(&entry.name);
            }
            if app.is_cut(&entry) {
                root.add_css_class("cut");
            } else {
                root.remove_css_class("cut");
            }
            let ptr = root.as_ptr() as usize;
            app.item_entries.borrow_mut().insert(ptr, entry);
            app.item_roots
                .borrow_mut()
                .insert(ptr, (key, root.clone().upcast::<gtk::Widget>()));
        });
        let app = self.clone();
        factory.connect_unbind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let ptr = root.as_ptr() as usize;
            app.item_entries.borrow_mut().remove(&ptr);
            app.item_roots.borrow_mut().remove(&ptr);
        });
        factory
    }

    fn make_text_factory<F>(self: &Rc<Self>, right: bool, text_fn: F) -> gtk::SignalListItemFactory
    where
        F: Fn(&Entry, Lang) -> String + 'static,
    {
        let factory = gtk::SignalListItemFactory::new();
        let app = self.clone();
        factory.connect_setup(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let root = gtk::Box::new(Orientation::Horizontal, 0);
            root.add_css_class("file-item");
            let lbl = gtk::Label::new(None);
            lbl.add_css_class("file-meta");
            lbl.set_hexpand(true);
            lbl.set_halign(Align::Fill);
            lbl.set_xalign(if right { 1.0 } else { 0.0 });
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            root.append(&lbl);
            attach_item_menu(&app, &root);
            item.set_child(Some(&root));
        });
        let app = self.clone();
        factory.connect_bind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(boxed) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let entry = boxed.borrow::<Entry>().clone();
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let Some(lbl) = nth_child::<gtk::Label>(&root, 0) else {
                return;
            };
            let lang = app.lang();
            lbl.set_text(&text_fn(&entry, lang));
            lbl.set_tooltip_text(Some(&entry.name));
            if app.is_cut(&entry) {
                root.add_css_class("cut");
            } else {
                root.remove_css_class("cut");
            }
            app.item_entries
                .borrow_mut()
                .insert(root.as_ptr() as usize, entry);
        });
        factory
    }

    fn make_grid_factory(self: &Rc<Self>) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        let app = self.clone();
        factory.connect_setup(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let root = gtk::Box::new(Orientation::Vertical, 6);
            root.add_css_class("grid-item");
            root.add_css_class("file-item");
            root.set_size_request(108, -1);
            root.set_halign(Align::Center);
            let img = gtk::Image::new();
            img.set_pixel_size(48);
            img.set_halign(Align::Center);
            let lbl = gtk::Label::new(None);
            lbl.add_css_class("grid-label");
            lbl.set_halign(Align::Center);
            lbl.set_justify(gtk::Justification::Center);
            lbl.set_wrap(true);
            lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
            lbl.set_lines(2);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(14);
            let edit = make_inline_rename_entry(&app);
            root.append(&img);
            root.append(&lbl);
            root.append(&edit);
            attach_item_menu(&app, &root);
            item.set_child(Some(&root));
        });
        let app = self.clone();
        factory.connect_bind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(boxed) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let entry = boxed.borrow::<Entry>().clone();
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let Some(img) = nth_child::<gtk::Image>(&root, 0) else {
                return;
            };
            let Some(lbl) = nth_child::<gtk::Label>(&root, 1) else {
                return;
            };
            let Some(edit) = nth_child::<gtk::Entry>(&root, 2) else {
                return;
            };
            img.set_from_gicon(&entry.icon);
            let shown = app.display_name(&entry);
            lbl.set_text(&shown);
            let key = crate::app_actions::entry_key(&entry);
            let renaming = app
                .rename_state
                .borrow()
                .as_ref()
                .map(|r| r.key == key)
                .unwrap_or(false);
            lbl.set_visible(!renaming);
            edit.set_visible(renaming);
            if renaming {
                edit.set_text(&entry.name);
            }
            root.set_tooltip_text(Some(&entry.name));
            if app.is_cut(&entry) {
                root.add_css_class("cut");
            } else {
                root.remove_css_class("cut");
            }
            let ptr = root.as_ptr() as usize;
            app.item_entries.borrow_mut().insert(ptr, entry);
            app.item_roots
                .borrow_mut()
                .insert(ptr, (key, root.clone().upcast::<gtk::Widget>()));
        });
        let app = self.clone();
        factory.connect_unbind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let ptr = root.as_ptr() as usize;
            app.item_entries.borrow_mut().remove(&ptr);
            app.item_roots.borrow_mut().remove(&ptr);
        });
        factory
    }

    fn make_list_factory(self: &Rc<Self>) -> gtk::SignalListItemFactory {
        let factory = gtk::SignalListItemFactory::new();
        let app = self.clone();
        factory.connect_setup(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let root = gtk::Box::new(Orientation::Horizontal, 8);
            root.add_css_class("list-row");
            root.add_css_class("file-item");
            let img = gtk::Image::new();
            img.set_pixel_size(16);
            img.add_css_class("item-icon");
            let lbl = gtk::Label::new(None);
            lbl.add_css_class("file-name");
            lbl.set_hexpand(true);
            lbl.set_halign(Align::Fill);
            lbl.set_xalign(0.0);
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            let path_lbl = gtk::Label::new(None);
            path_lbl.add_css_class("list-path");
            path_lbl.set_xalign(1.0);
            path_lbl.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            path_lbl.set_max_width_chars(42);
            path_lbl.set_visible(false);
            let edit = make_inline_rename_entry(&app);
            root.append(&img);
            root.append(&lbl);
            root.append(&path_lbl);
            root.append(&edit);
            attach_item_menu(&app, &root);
            item.set_child(Some(&root));
        });
        let app = self.clone();
        factory.connect_bind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(boxed) = item.item().and_downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let entry = boxed.borrow::<Entry>().clone();
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let Some(img) = nth_child::<gtk::Image>(&root, 0) else {
                return;
            };
            let Some(lbl) = nth_child::<gtk::Label>(&root, 1) else {
                return;
            };
            let Some(path_lbl) = nth_child::<gtk::Label>(&root, 2) else {
                return;
            };
            let Some(edit) = nth_child::<gtk::Entry>(&root, 3) else {
                return;
            };
            set_item_icon(&img, &entry);
            let shown = app.display_name(&entry);
            lbl.set_text(&shown);
            let key = crate::app_actions::entry_key(&entry);
            let renaming = app
                .rename_state
                .borrow()
                .as_ref()
                .map(|r| r.key == key)
                .unwrap_or(false);
            lbl.set_visible(!renaming);
            edit.set_visible(renaming);
            if renaming {
                edit.set_text(&entry.name);
            }
            root.set_tooltip_text(Some(&entry.name));
            let searching = !app.state.borrow().search_query.is_empty();
            if searching {
                let parent = entry
                    .path
                    .as_ref()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_string_lossy().to_string())
                    .or_else(|| entry.orig_path.clone().map(|p| p.to_string_lossy().to_string()))
                    .unwrap_or_default();
                path_lbl.set_text(&parent);
                path_lbl.set_visible(!renaming && !parent.is_empty());
            } else {
                path_lbl.set_visible(false);
            }
            if app.is_cut(&entry) {
                root.add_css_class("cut");
            } else {
                root.remove_css_class("cut");
            }
            let ptr = root.as_ptr() as usize;
            app.item_entries.borrow_mut().insert(ptr, entry);
            app.item_roots
                .borrow_mut()
                .insert(ptr, (key, root.clone().upcast::<gtk::Widget>()));
        });
        let app = self.clone();
        factory.connect_unbind(move |_, obj| {
            let Some(item) = obj.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let Some(root) = item.child().and_downcast::<gtk::Box>() else {
                return;
            };
            let ptr = root.as_ptr() as usize;
            app.item_entries.borrow_mut().remove(&ptr);
            app.item_roots.borrow_mut().remove(&ptr);
        });
        factory
    }

    // ------------------------------------------------------------------
    // Chrome updates (tabs, address bar, sidebar, status, buttons)
    // ------------------------------------------------------------------

    pub fn update_tabs_ui(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        // A rebuild replaces the tab widgets: drop any drag/animation state.
        if self.tab_drag.borrow().is_some() {
            *self.tab_drag.borrow_mut() = None;
        }
        if let Some(id) = self.tab_anim_id.borrow_mut().take() {
            id.remove();
        }
        while let Some(child) = ui.tabs_box.first_child() {
            ui.tabs_box.remove(&child);
        }
        let (lang, active, tabs) = {
            let st = self.state.borrow();
            (st.cfg.lang, st.active, st.tabs.clone())
        };
        for (idx, tab) in tabs.iter().enumerate() {
            let tab_box = gtk::Box::new(Orientation::Horizontal, 0);
            tab_box.add_css_class("tab");
            if idx == active {
                tab_box.add_css_class("active");
            }
            let title = tab.location.display_name(lang);
            let full = match &tab.location {
                Location::Local(p) => p.to_string_lossy().to_string(),
                Location::ThisPc => t(lang, Msg::ThisPC).to_string(),
                Location::Trash => t(lang, Msg::Trash).to_string(),
            };
            let tab_icon = match &tab.location {
                Location::Local(_) => "folder-symbolic",
                Location::ThisPc => "computer-symbolic",
                Location::Trash => "user-trash-symbolic",
            };

            // The tab body is a plain box: presses on it are handled by the tab
            // strip gesture (click to switch, drag to reorder), not a button.
            let tab_main = gtk::Box::new(Orientation::Horizontal, 6);
            tab_main.add_css_class("tab-main");
            tab_main.set_valign(Align::Center);
            let icon = gtk::Image::from_icon_name(tab_icon);
            icon.set_pixel_size(14);
            let lbl = gtk::Label::new(Some(&title));
            lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
            lbl.set_max_width_chars(22);
            lbl.set_xalign(0.0);
            tab_main.append(&icon);
            tab_main.append(&lbl);
            tab_main.set_tooltip_text(Some(&full));

            let close_btn = gtk::Button::new();
            close_btn.add_css_class("tab-close");
            close_btn.set_icon_name("window-close-symbolic");
            close_btn.set_tooltip_text(Some(t(lang, Msg::CloseTab)));
            close_btn.set_focus_on_click(false);
            {
                let app = self.clone();
                close_btn.connect_clicked(move |_| app.close_tab(idx));
            }

            tab_box.append(&tab_main);
            tab_box.append(&close_btn);
            // Right-click: duplicate / close / close others / close to the right / reopen.
            {
                let app = self.clone();
                let area = tab_box.clone();
                let click = gtk::GestureClick::new();
                click.set_button(3);
                click.connect_pressed(move |g, _, x, y| {
                    g.set_state(gtk::EventSequenceState::Claimed);
                    app.show_tab_menu(idx, area.upcast_ref::<gtk::Widget>(), x, y);
                });
                tab_box.add_controller(click);
            }
            // Middle-click closes the tab, as in Windows.
            {
                let app = self.clone();
                let click = gtk::GestureClick::new();
                click.set_button(2);
                click.connect_pressed(move |g, _, _, _| {
                    g.set_state(gtk::EventSequenceState::Claimed);
                    app.close_tab(idx);
                });
                tab_box.add_controller(click);
            }
            // Put children in logical order; tabs.rs positions them.
            ui.tabs_box.put(&tab_box, 0.0, crate::tabs::TAB_TOP);
        }
        ui.tabs_box.put(&ui.add_tab_btn, 0.0, 0.0);
        crate::tabs::layout_static_tabs(&ui);
    }

    pub fn update_address(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let loc = self.current_location();
        let lang = self.lang();
        while let Some(child) = ui.crumbs.first_child() {
            ui.crumbs.remove(&child);
        }
        match &loc {
            Location::Trash => {
                let btn = make_crumb_button(Some("user-trash-symbolic"), &t(lang, Msg::Trash), None);
                ui.crumbs.append(&btn);
                ui.address_entry.set_text("trash:///");
            }
            Location::ThisPc => {
                let btn = make_crumb_button(Some("computer-symbolic"), &t(lang, Msg::ThisPC), None);
                ui.crumbs.append(&btn);
                ui.address_entry.set_text(t(lang, Msg::ThisPC));
            }
            Location::Local(path) => {
                let crumbs = model::breadcrumbs(path);
                for (i, (p, name)) in crumbs.iter().enumerate() {
                    if i > 0 {
                        let sep = gtk::Image::from_icon_name("go-next-symbolic");
                        sep.add_css_class("crumb-sep");
                        sep.set_pixel_size(12);
                        ui.crumbs.append(&sep);
                    }
                    let title = if name.is_empty() {
                        t(lang, Msg::FileSystem).to_string()
                    } else {
                        name.clone()
                    };
                    let icon = if name.is_empty() { Some("drive-harddisk-symbolic") } else { None };
                    let btn = make_crumb_button(icon, &title, Some(&p.to_string_lossy()));
                    {
                        let app = self.clone();
                        let target = Location::Local(p.clone());
                        btn.connect_clicked(move |_| app.navigate(target.clone(), true));
                    }
                    ui.crumbs.append(&btn);
                }
                ui.address_entry.set_text(&path.to_string_lossy());
            }
        }
        if ui.address_stack.visible_child_name().as_deref() != Some("entry") {
            ui.address_stack.set_visible_child_name("crumbs");
        }
    }

    pub fn update_sidebar_selection(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let loc = self.current_location();
        self.syncing.set(true);
        ui.sidebar.unselect_all();
        let row = ui
            .sidebar_rows
            .borrow()
            .iter()
            .find(|(_, l)| *l == loc)
            .map(|(r, _)| r.clone());
        if let Some(row) = row {
            ui.sidebar.select_row(Some(&row));
        }
        self.syncing.set(false);
    }

    pub fn update_sort_indicators(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let (key, asc) = {
            let st = self.state.borrow();
            (st.cfg.sort(), st.cfg.sort_asc)
        };
        for (k, arrow) in &ui.sort_arrows {
            if *k == key {
                arrow.set_visible(true);
                arrow.set_icon_name(Some(if asc { "go-up-symbolic" } else { "go-down-symbolic" }));
            } else {
                arrow.set_visible(false);
            }
        }
    }

    pub fn update_free_space(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let lang = self.lang();
        let text = match self.current_location() {
            Location::Local(p) => model::free_space(&p)
                .map(|(_, free)| i18n::free_short(lang, &model::format_size(free, lang)))
                .unwrap_or_default(),
            Location::ThisPc | Location::Trash => String::new(),
        };
        ui.status_right.set_text(&text);
    }

    pub fn update_status(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let st = self.state.borrow();
        let lang = st.cfg.lang;
        let this_pc = matches!(st.tabs[st.active].location, Location::ThisPc);
        let (sel, _) = selection_stats(&ui.selection);
        let total = st.entries.len() as u64;
        let mut text = if this_pc {
            i18n::items(lang, self.drive_count.get() as u64)
        } else if st.search_loading {
            t(lang, Msg::Searching).to_string()
        } else if sel > 0 {
            i18n::selected_of(lang, sel as u64, total)
        } else if !st.search_query.is_empty() {
            format!(
                "{} — {}",
                t(lang, Msg::SearchResults),
                i18n::items(lang, total)
            )
        } else {
            i18n::items(lang, total)
        };
        if st.search_truncated && !st.search_loading {
            text.push_str(" • ");
            text.push_str(t(lang, Msg::SearchLimit));
        }
        ui.status_left.set_text(&text);
        ui.status_spinner.set_spinning(st.search_loading);
        ui.status_spinner.set_visible(st.search_loading);
    }

    pub fn update_buttons(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let st = self.state.borrow();
        let (sel, all_local) = selection_stats(&ui.selection);
        let tab = &st.tabs[st.active];
        let local_dir = matches!(tab.location, Location::Local(_));
        let this_pc = matches!(tab.location, Location::ThisPc);
        let searching = !st.search_query.is_empty();
        let not_busy = !self.paste_busy.get();

        ui.cut_btn.set_sensitive(sel > 0 && all_local);
        ui.copy_btn.set_sensitive(sel > 0 && all_local);
        ui.rename_btn.set_sensitive(sel == 1 && all_local);
        ui.delete_btn.set_sensitive(sel > 0);
        ui.paste_btn
            .set_sensitive(st.clipboard.is_some() && local_dir && not_busy);
        ui.new_btn.set_sensitive(local_dir);
        ui.back_btn.set_sensitive(tab.hist_idx > 0);
        ui.forward_btn
            .set_sensitive(tab.hist_idx + 1 < tab.history.len());
        // Up from the system drive goes to This PC, so every local path has a parent place.
        let can_up = !matches!(tab.location, Location::ThisPc | Location::Trash);
        ui.up_btn.set_sensitive(can_up);
        ui.refresh_btn.set_sensitive(true);
        ui.sort_btn.set_sensitive(!this_pc);
        ui.view_btn.set_sensitive(!this_pc);
        let _ = (searching, this_pc);
    }

    pub fn refresh_placeholder(&self) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        if matches!(self.current_location(), Location::ThisPc) {
            ui.file_stack.set_visible_child_name("thispc");
            return;
        }
        let (lang, loading, truncated, empty, searching, is_trash) = {
            let st = self.state.borrow();
            (
                st.cfg.lang,
                st.search_loading,
                st.search_truncated,
                st.entries.is_empty(),
                !st.search_query.is_empty(),
                matches!(st.tabs[st.active].location, Location::Trash),
            )
        };
        if loading {
            ui.placeholder_icon.set_icon_name(Some("system-search-symbolic"));
            ui.placeholder_label.set_text(t(lang, Msg::Searching));
            ui.placeholder_detail.set_text("");
            ui.file_stack.set_visible_child_name("placeholder");
        } else if empty {
            if searching {
                ui.placeholder_icon.set_icon_name(Some("system-search-symbolic"));
                ui.placeholder_label.set_text(t(lang, Msg::NoResults));
                ui.placeholder_detail
                    .set_text(if truncated { t(lang, Msg::SearchLimit) } else { "" });
            } else if is_trash {
                ui.placeholder_icon.set_icon_name(Some("user-trash-symbolic"));
                ui.placeholder_label.set_text(t(lang, Msg::TrashEmpty));
                ui.placeholder_detail.set_text("");
            } else {
                ui.placeholder_icon.set_icon_name(Some("folder-open-symbolic"));
                ui.placeholder_label.set_text(t(lang, Msg::EmptyFolder));
                ui.placeholder_detail.set_text("");
            }
            ui.file_stack.set_visible_child_name("placeholder");
        } else {
            ui.file_stack.set_visible_child_name("files");
        }
    }

    pub fn refresh_chrome(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let (view_mode, lang) = {
            let st = self.state.borrow();
            (st.cfg.view_mode(), st.cfg.lang)
        };
        let is_this_pc = matches!(self.current_location(), Location::ThisPc);
        // Searching in This PC isn't meaningful; disable the box there.
        ui.view_stack.set_visible_child_name(view_mode.as_str());
        if is_this_pc {
            self.refresh_thispc_view();
        }
        self.refresh_placeholder();
        ui.search_entry.set_sensitive(!is_this_pc);
        self.update_address();
        self.update_tabs_ui();
        self.update_sidebar_selection();
        self.update_sort_indicators();
        self.update_free_space();
        self.update_status();
        self.update_buttons();
        let title = self.current_location().display_name(lang);
        ui.window.set_title(Some(&title));
    }

    // ------------------------------------------------------------------
    // Address bar edit mode
    // ------------------------------------------------------------------

    pub fn enter_address_mode(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let loc = self.current_location();
        let text = match &loc {
            Location::Local(p) => p.to_string_lossy().to_string(),
            Location::ThisPc => t(self.lang(), Msg::ThisPC).to_string(),
            Location::Trash => "trash:///".to_string(),
        };
        ui.address_entry.set_text(&text);
        ui.address_stack.set_visible_child_name("entry");
        ui.address_entry.grab_focus();
        ui.address_entry.select_region(0, -1);
    }

    pub fn leave_address_mode(self: &Rc<Self>) {
        if let Some(ui) = self.ui.borrow().clone() {
            ui.address_stack.set_visible_child_name("crumbs");
        }
    }

    pub fn leave_address_mode_if_unfocused(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        if ui.address_stack.visible_child_name().as_deref() == Some("entry")
            && !ui.address_entry.has_focus()
        {
            ui.address_stack.set_visible_child_name("crumbs");
        }
    }

    pub fn submit_address(self: &Rc<Self>, text: &str) {
        let text = text.trim().to_string();
        if text.is_empty() {
            self.leave_address_mode();
            return;
        }
        if text == "trash:///" || text == "trash:" {
            self.leave_address_mode();
            self.navigate(Location::Trash, true);
            return;
        }
        let lower = text.to_lowercase();
        if lower == "thispc"
            || lower == "this pc"
            || lower == "this computer"
            || lower == "computer"
            || lower == t(self.lang(), Msg::ThisPC).to_lowercase()
        {
            self.leave_address_mode();
            self.navigate(Location::ThisPc, true);
            return;
        }
        let target = if text == "~" {
            Some(glib::home_dir())
        } else if let Some(rest) = text.strip_prefix("~/") {
            Some(glib::home_dir().join(rest))
        } else if text.starts_with("file://") {
            gio::File::for_uri(&text).path()
        } else {
            let p = PathBuf::from(&text);
            if p.is_absolute() {
                Some(p)
            } else {
                self.current_local_dir().map(|d| d.join(&p))
            }
        };
        let Some(target) = target else {
            self.show_error(Msg::ErrNotFound, Some(text));
            self.leave_address_mode();
            return;
        };
        let target = fsops::normalize(&target);
        self.leave_address_mode();
        match std::fs::metadata(&target) {
            Ok(meta) if meta.is_dir() => self.navigate(Location::Local(target), true),
            Ok(_) => {
                if let Err(detail) = fsops::open_path(&target) {
                    self.show_error(Msg::ErrOpen, if detail.trim().is_empty() { None } else { Some(detail) });
                }
            }
            Err(_) => {
                self.show_error(Msg::ErrNotFound, Some(target.to_string_lossy().to_string()));
            }
        }
    }
}

pub fn selection_stats(selection: &gtk::MultiSelection) -> (usize, bool) {
    let n = selection.n_items();
    let mut count = 0usize;
    let mut all_local = true;
    for i in 0..n {
        if selection.is_selected(i) {
            count += 1;
            if let Some(e) = entry_at(selection, i) {
                if e.path.is_none() {
                    all_local = false;
                }
            }
        }
    }
    (count, all_local)
}

/// Create the hidden inline-rename entry embedded in every file item row.
fn make_inline_rename_entry(app: &Rc<App>) -> gtk::Entry {
    let edit = gtk::Entry::new();
    edit.add_css_class("inline-rename");
    edit.set_visible(false);
    edit.set_hexpand(true);
    edit.set_halign(Align::Fill);
    edit.set_valign(Align::Center);
    edit.set_width_chars(4);
    edit.set_max_width_chars(16);
    {
        let app = app.clone();
        edit.connect_activate(move |e| app.commit_inline_rename(e));
    }
    {
        let app = app.clone();
        let ed = edit.clone();
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        key.connect_key_pressed(move |_, key, _, _| {
            if key == gdk::Key::Escape {
                app.cancel_inline_rename(&ed);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        edit.add_controller(key);
    }
    {
        let app = app.clone();
        let ed = edit.clone();
        let focus = gtk::EventControllerFocus::new();
        focus.connect_leave(move |_| {
            let app = app.clone();
            let ed = ed.clone();
            glib::idle_add_local_once(move || {
                if !gtk::prelude::WidgetExt::is_visible(&ed)
                    || !gtk::prelude::WidgetExt::is_mapped(&ed)
                    || ed.has_focus()
                {
                    return;
                }
                // Commit when focus moved elsewhere while this window is
                // still active (clicking another item, tool button or blank
                // space), but not when the whole window was deactivated
                // (Alt+Tab, window manager focus change).
                let active = app
                    .window
                    .borrow()
                    .as_ref()
                    .map(|w| w.is_active())
                    .unwrap_or(false);
                if active {
                    app.commit_inline_rename(&ed);
                }
            });
        });
        edit.add_controller(focus);
    }
    edit
}

/// Drag the trailing edge of a details-view header button to resize its column.
fn attach_column_resize(
    app: &Rc<App>,
    btn: &gtk::Button,
    col: &gtk::ColumnViewColumn,
    key: SortKey,
) {
    let btn = btn.clone();
    let col = col.clone();
    let active = Rc::new(Cell::new(false));
    let start_width = Rc::new(Cell::new(0i32));
    let drag = gtk::GestureDrag::new();
    drag.set_button(1);

    {
        let app = app.clone();
        let btn = btn.clone();
        let col = col.clone();
        let active = active.clone();
        let start_width = start_width.clone();
        drag.connect_drag_begin(move |gesture, x, _y| {
            let width = btn.width().max(col.fixed_width());
            let rtl = app.lang().is_rtl();
            let near_edge = width > 0
                && if rtl {
                    x <= 7.0
                } else {
                    x >= width as f64 - 7.0
                };
            if near_edge {
                active.set(true);
                start_width.set(col.fixed_width().max(btn.width()));
                let _ = gesture.set_state(gtk::EventSequenceState::Claimed);
            } else {
                active.set(false);
                let _ = gesture.set_state(gtk::EventSequenceState::Denied);
            }
        });
    }
    {
        let app = app.clone();
        let btn = btn.clone();
        let col = col.clone();
        let active = active.clone();
        let start_width = start_width.clone();
        drag.connect_drag_update(move |_gesture, dx, _dy| {
            if !active.get() {
                return;
            }
            let delta = if app.lang().is_rtl() { -dx } else { dx };
            let (min_w, max_w) = match key {
                SortKey::Name => (140, 1400),
                SortKey::DateModified => (100, 700),
                SortKey::Type => (90, 700),
                SortKey::Size => (80, 420),
            };
            let new_w = ((start_width.get() as f64) + delta)
                .round()
                .clamp(min_w as f64, max_w as f64) as i32;
            col.set_fixed_width(new_w);
            btn.set_size_request(new_w, -1);
            let mut st = app.state.borrow_mut();
            match key {
                SortKey::Name => st.cfg.col_name_width = new_w,
                SortKey::DateModified => st.cfg.col_date_width = new_w,
                SortKey::Type => st.cfg.col_type_width = new_w,
                SortKey::Size => st.cfg.col_size_width = new_w,
            }
        });
    }
    {
        let active = active.clone();
        drag.connect_drag_end(move |_gesture, _dx, _dy| {
            active.set(false);
        });
    }

    // Resize cursor near the trailing edge of the header.
    {
        let app = app.clone();
        let btn_motion = btn.clone();
        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(move |_, x, _y| {
            let rtl = app.lang().is_rtl();
            let width = btn_motion.width();
            let near = width > 0
                && if rtl {
                    x <= 7.0
                } else {
                    x >= width as f64 - 7.0
                };
            btn_motion.set_cursor_from_name(if near { Some("col-resize") } else { None });
        });
        let btn_leave = btn.clone();
        motion.connect_leave(move |_| {
            btn_leave.set_cursor_from_name(None);
        });
        btn.add_controller(motion);
    }

    btn.add_controller(drag);
}

fn make_crumb_button(icon: Option<&str>, title: &str, tooltip: Option<&str>) -> gtk::Button {
    let btn = gtk::Button::new();
    btn.add_css_class("crumb");
    btn.set_focus_on_click(false);
    let row = gtk::Box::new(Orientation::Horizontal, 5);
    if let Some(name) = icon {
        let img = gtk::Image::from_icon_name(name);
        img.set_pixel_size(14);
        row.append(&img);
    }
    let lbl = gtk::Label::new(Some(title));
    lbl.set_xalign(0.0);
    lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
    lbl.set_max_width_chars(28);
    row.append(&lbl);
    btn.set_child(Some(&row));
    if let Some(tip) = tooltip {
        btn.set_tooltip_text(Some(tip));
    }
    btn
}

pub fn attach_item_menu<W: IsA<gtk::Widget> + Clone>(app: &Rc<App>, root: &W) {
    let app = app.clone();
    let root_widget: gtk::Widget = root.clone().upcast();
    let area = root_widget.clone();
    let click = gtk::GestureClick::new();
    click.set_button(3);
    click.connect_pressed(move |gesture, _, x, y| {
        gesture.set_state(gtk::EventSequenceState::Claimed);
        let key = area.as_ptr() as usize;
        let entry = app.item_entries.borrow().get(&key).cloned();
        if let Some(entry) = entry {
            app.show_item_menu(entry, &area, x, y);
        }
    });
    root_widget.add_controller(click);
}
