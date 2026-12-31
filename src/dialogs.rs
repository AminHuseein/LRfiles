//! Modal dialogs (confirmations, prompts, progress, messages and About).
//!
//! Every dialog is a custom themed GTK window (Compact Native style) so the
//! light, dark and AMOLED themes, RTL Arabic and proper semantic buttons work
//! consistently. No native `GtkAlertDialog` is used.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gtk::prelude::*;
use gtk::{gio, glib, Align, Orientation};

use crate::i18n::{about_version, t, Lang, Msg};

/// The application icon, embedded so the About dialog also has it when running
/// from the source tree or in an isolated self-test environment.
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/org.lrfiles.LRfiles-128.png");

pub fn style_window(window: &gtk::Window, lang: Lang, dark: bool, amoled: bool) {
    window.add_css_class("dialog-window");
    if dark {
        window.add_css_class("dark");
    }
    if amoled {
        window.add_css_class("amoled");
    }
    if lang.is_rtl() {
        window.add_css_class("rtl");
        gtk::Widget::set_default_direction(gtk::TextDirection::Rtl);
        window.set_direction(gtk::TextDirection::Rtl);
    } else {
        gtk::Widget::set_default_direction(gtk::TextDirection::Ltr);
        window.set_direction(gtk::TextDirection::Ltr);
    }
}

fn dialog_window(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    title: &str,
    width: i32,
) -> (gtk::Window, gtk::Box) {
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .default_width(width)
        .title(title)
        .build();
    style_window(&window, lang, dark, amoled);
    let card = gtk::Box::new(Orientation::Vertical, 12);
    card.add_css_class("dialog-card");
    window.set_child(Some(&card));
    (window, card)
}

fn icon_tile(icon_name: &str, variant: &str) -> gtk::Box {
    let tile = gtk::Box::new(Orientation::Horizontal, 0);
    tile.add_css_class("dialog-icon-tile");
    if !variant.is_empty() {
        tile.add_css_class(variant);
    }
    tile.set_size_request(36, 36);
    tile.set_halign(Align::Center);
    tile.set_valign(Align::Center);
    let img = gtk::Image::from_icon_name(icon_name);
    img.set_pixel_size(20);
    tile.append(&img);
    tile
}

fn app_icon_tile() -> gtk::Box {
    let tile = gtk::Box::new(Orientation::Horizontal, 0);
    tile.add_css_class("dialog-icon-tile");
    tile.add_css_class("app");
    tile.set_size_request(42, 42);
    tile.set_halign(Align::Center);
    tile.set_valign(Align::Center);
    let bytes = glib::Bytes::from_static(APP_ICON_PNG);
    if let Ok(texture) = gtk::gdk::Texture::from_bytes(&bytes) {
        let pic = gtk::Picture::for_paintable(&texture);
        pic.set_content_fit(gtk::ContentFit::Contain);
        pic.set_can_shrink(true);
        pic.set_size_request(42, 42);
        pic.add_css_class("dialog-app-icon");
        tile.append(&pic);
    } else {
        let img = gtk::Image::from_icon_name("folder-symbolic");
        img.set_pixel_size(36);
        tile.append(&img);
    }
    tile
}

fn dialog_head(tile: gtk::Widget, title: &str, subtitle: Option<&str>) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 12);
    row.add_css_class("dialog-head");
    row.set_valign(Align::Start);
    row.append(&tile);
    let col = gtk::Box::new(Orientation::Vertical, 2);
    col.set_valign(Align::Center);
    col.set_hexpand(true);
    let title_lbl = gtk::Label::new(Some(title));
    title_lbl.add_css_class("dialog-title");
    title_lbl.set_xalign(0.0);
    title_lbl.set_halign(Align::Fill);
    title_lbl.set_hexpand(true);
    title_lbl.set_wrap(true);
    col.append(&title_lbl);
    if let Some(sub) = subtitle {
        if !sub.is_empty() {
            let sub_lbl = gtk::Label::new(Some(sub));
            sub_lbl.add_css_class("dialog-subtitle");
            sub_lbl.set_xalign(0.0);
            sub_lbl.set_halign(Align::Fill);
            sub_lbl.set_hexpand(true);
            sub_lbl.set_wrap(true);
            col.append(&sub_lbl);
        }
    }
    row.append(&col);
    row
}

fn dialog_button(label: &str, kind: &str) -> gtk::Button {
    let btn = gtk::Button::with_label(label);
    btn.add_css_class("dialog-btn");
    match kind {
        "primary" => {
            btn.add_css_class("primary");
        }
        "danger" => {
            btn.add_css_class("danger");
        }
        _ => {}
    }
    btn
}

fn actions_row() -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 6);
    row.add_css_class("dialog-actions");
    row.set_halign(Align::End);
    row.set_margin_top(2);
    row
}

fn attach_escape(window: &gtk::Window, f: impl Fn() + 'static) {
    let f = Rc::new(f);
    let key = gtk::EventControllerKey::new();
    key.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            f();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(key);
}

fn warning_box(lang: Lang, text: &str) -> gtk::Box {
    let _ = lang;
    let row = gtk::Box::new(Orientation::Horizontal, 8);
    row.add_css_class("dialog-warning-box");
    let icon = gtk::Image::from_icon_name("dialog-warning-symbolic");
    icon.set_pixel_size(15);
    icon.set_valign(Align::Start);
    icon.set_margin_top(1);
    row.append(&icon);
    let lbl = gtk::Label::new(Some(text));
    lbl.set_xalign(0.0);
    lbl.set_halign(Align::Fill);
    lbl.set_hexpand(true);
    lbl.set_wrap(true);
    lbl.set_lines(3);
    row.append(&lbl);
    row
}

fn chips_row(names: &[String], total: u64) -> Option<gtk::Box> {
    if names.is_empty() {
        return None;
    }
    let row = gtk::Box::new(Orientation::Horizontal, 5);
    row.add_css_class("dialog-chips");
    row.set_halign(Align::Start);
    for name in names.iter().take(3) {
        let chip = gtk::Label::new(Some(name));
        chip.add_css_class("dialog-chip");
        chip.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
        chip.set_max_width_chars(18);
        row.append(&chip);
    }
    if total > 3 {
        let more = gtk::Label::new(Some(&format!("+{}", total - 3)));
        more.add_css_class("dialog-chip");
        row.append(&more);
    }
    Some(row)
}

fn body_label(text: &str, class: &str) -> gtk::Label {
    let lbl = gtk::Label::new(Some(text));
    lbl.add_css_class(class);
    lbl.set_xalign(0.0);
    lbl.set_halign(Align::Fill);
    lbl.set_hexpand(true);
    lbl.set_wrap(true);
    lbl
}

/// Single-surface dialog intro: icon tile beside the main message and an
/// optional supporting note (the window title bar already carries the title).
fn summary_head(tile: gtk::Widget, message: &str, note: Option<&str>) -> gtk::Box {
    let row = gtk::Box::new(Orientation::Horizontal, 12);
    row.add_css_class("dialog-head");
    row.set_valign(Align::Start);
    row.append(&tile);
    let col = gtk::Box::new(Orientation::Vertical, 3);
    col.set_valign(Align::Center);
    col.set_hexpand(true);
    col.append(&body_label(message, "dialog-message"));
    if let Some(n) = note {
        if !n.is_empty() {
            col.append(&body_label(n, "dialog-note"));
        }
    }
    row.append(&col);
    row
}

/// Outcome helper: guarantees the callback runs exactly once, with `cancel` if
/// the window is closed via Escape/close button.
fn wire_choice<F: FnOnce(usize) + 'static>(
    window: &gtk::Window,
    cancel_index: usize,
    on_choice: F,
) -> Rc<dyn Fn(usize)> {
    struct State<F> {
        cb: RefCell<Option<F>>,
        chosen: Cell<bool>,
    }
    let state = Rc::new(State {
        cb: RefCell::new(Some(on_choice)),
        chosen: Cell::new(false),
    });
    let st = state.clone();
    window.connect_close_request(move |_| {
        if !st.chosen.replace(true) {
            if let Some(f) = st.cb.borrow_mut().take() {
                f(cancel_index);
            }
        }
        glib::Propagation::Proceed
    });
    let win = window.clone();
    Rc::new(move |idx: usize| {
        if state.chosen.replace(true) {
            return;
        }
        win.close();
        if let Some(f) = state.cb.borrow_mut().take() {
            f(idx);
        }
    })
}

/// Move selected items to the Recycle Bin (reversible; primary action).
/// Returns the dialog window (useful for tests).
pub fn confirm_move_to_trash<F: FnOnce() + 'static>(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    n: u64,
    on_ok: F,
) -> gtk::Window {
    let title = t(lang, Msg::ConfirmDeleteTitle);
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 388);
    card.append(&summary_head(
        icon_tile("user-trash-symbolic", "warn").upcast(),
        &crate::i18n::confirm_move_to_trash(lang, n),
        Some(t(lang, Msg::RestoreLaterHint)),
    ));

    let buttons = actions_row();
    let cancel_btn = dialog_button(t(lang, Msg::Cancel), "");
    let ok_btn = dialog_button(t(lang, Msg::MoveToRecycleBin), "primary");
    buttons.append(&cancel_btn);
    buttons.append(&ok_btn);
    card.append(&buttons);

    let finish = wire_choice(&window, 0, move |choice| {
        if choice == 1 {
            on_ok();
        }
    });
    {
        let finish = finish.clone();
        cancel_btn.connect_clicked(move |_| finish(0));
    }
    {
        let finish = finish.clone();
        ok_btn.connect_clicked(move |_| finish(1));
    }
    {
        let finish = finish.clone();
        attach_escape(&window, move || finish(0));
    }
    window.set_default_widget(Some(&ok_btn));
    window.present();
    window
}

/// Permanent deletion: destructive icon/button, explicit "cannot be undone"
/// warning and item chips. The default button is Cancel.
pub fn confirm_permanent_delete<F: FnOnce() + 'static>(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    names: &[String],
    n: u64,
    on_ok: F,
) -> gtk::Window {
    let title = t(lang, Msg::ConfirmPermanentDeleteTitle);
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 396);
    card.append(&summary_head(
        icon_tile("dialog-warning-symbolic", "danger").upcast(),
        &crate::i18n::confirm_permanent_delete(lang, n),
        None,
    ));

    let body = gtk::Box::new(Orientation::Vertical, 8);
    body.append(&warning_box(lang, t(lang, Msg::CannotUndoWarning)));
    if let Some(chips) = chips_row(names, n) {
        body.append(&chips);
    }
    card.append(&body);

    let buttons = actions_row();
    let cancel_btn = dialog_button(t(lang, Msg::Cancel), "");
    let ok_btn = dialog_button(t(lang, Msg::DeletePermanent), "danger");
    buttons.append(&cancel_btn);
    buttons.append(&ok_btn);
    card.append(&buttons);

    let finish = wire_choice(&window, 0, move |choice| {
        if choice == 1 {
            on_ok();
        }
    });
    {
        let finish = finish.clone();
        cancel_btn.connect_clicked(move |_| finish(0));
    }
    {
        let finish = finish.clone();
        ok_btn.connect_clicked(move |_| finish(1));
    }
    {
        let finish = finish.clone();
        attach_escape(&window, move || finish(0));
    }
    // Enter on the destructive dialog cancels by default.
    window.set_default_widget(Some(&cancel_btn));
    window.present();
    window
}

/// Confirmation for emptying the Recycle Bin (permanent).
pub fn confirm_empty_trash<F: FnOnce() + 'static>(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    on_ok: F,
) -> gtk::Window {
    let title = t(lang, Msg::EmptyTrashTitle);
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 390);
    card.append(&summary_head(
        icon_tile("dialog-warning-symbolic", "danger").upcast(),
        t(lang, Msg::EmptyTrashQ),
        None,
    ));

    let body = gtk::Box::new(Orientation::Vertical, 8);
    body.append(&warning_box(lang, t(lang, Msg::CannotUndo)));
    card.append(&body);

    let buttons = actions_row();
    let cancel_btn = dialog_button(t(lang, Msg::Cancel), "");
    let ok_btn = dialog_button(t(lang, Msg::EmptyTrash), "danger");
    buttons.append(&cancel_btn);
    buttons.append(&ok_btn);
    card.append(&buttons);

    let finish = wire_choice(&window, 0, move |choice| {
        if choice == 1 {
            on_ok();
        }
    });
    {
        let finish = finish.clone();
        cancel_btn.connect_clicked(move |_| finish(0));
    }
    {
        let finish = finish.clone();
        ok_btn.connect_clicked(move |_| finish(1));
    }
    {
        let finish = finish.clone();
        attach_escape(&window, move || finish(0));
    }
    window.set_default_widget(Some(&cancel_btn));
    window.present();
    window
}

/// File conflict dialog with Cancel / Skip / Keep both / Replace.
/// The callback receives 0=Cancel, 1=Skip, 2=Keep both, 3=Replace.
pub fn conflict_choice<F: FnOnce(usize) + 'static>(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    name: &str,
    on_choice: F,
) -> gtk::Window {
    let title = t(lang, Msg::ConflictTitle);
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 432);
    card.append(&summary_head(
        icon_tile("dialog-warning-symbolic", "warn").upcast(),
        name,
        Some(&crate::i18n::conflict_message(lang, 1)),
    ));

    let buttons = actions_row();
    let cancel_btn = dialog_button(t(lang, Msg::Cancel), "");
    let skip_btn = dialog_button(t(lang, Msg::Skip), "");
    let keep_btn = dialog_button(t(lang, Msg::KeepBoth), "primary");
    let replace_btn = dialog_button(t(lang, Msg::Replace), "danger");
    buttons.append(&cancel_btn);
    buttons.append(&skip_btn);
    buttons.append(&keep_btn);
    buttons.append(&replace_btn);
    card.append(&buttons);

    let finish = wire_choice(&window, 0, on_choice);
    for (btn, idx) in [
        (&cancel_btn, 0usize),
        (&skip_btn, 1),
        (&keep_btn, 2),
        (&replace_btn, 3),
    ] {
        let finish = finish.clone();
        btn.connect_clicked(move |_| finish(idx));
    }
    {
        let finish = finish.clone();
        attach_escape(&window, move || finish(0));
    }
    window.set_default_widget(Some(&keep_btn));
    window.present();
    window
}

/// Informational / error message dialog.
pub fn message(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    title: &str,
    body: &str,
) -> gtk::Window {
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 388);
    card.append(&summary_head(
        icon_tile("dialog-information-symbolic", "").upcast(),
        body,
        None,
    ));

    let buttons = actions_row();
    let ok_btn = dialog_button(t(lang, Msg::OK), "primary");
    buttons.append(&ok_btn);
    card.append(&buttons);

    {
        let win = window.clone();
        ok_btn.connect_clicked(move |_| win.close());
    }
    {
        let win = window.clone();
        attach_escape(&window, move || win.close());
    }
    window.set_default_widget(Some(&ok_btn));
    window.present();
    window
}

/// About LRfiles — Compact Native dialog.
pub fn about(parent: &gtk::Window, lang: Lang, dark: bool, amoled: bool) -> gtk::Window {
    let version = about_version(lang, env!("CARGO_PKG_VERSION"));
    let title = t(lang, Msg::AboutTitle);
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 392);
    card.append(&dialog_head(
        app_icon_tile().upcast(),
        t(lang, Msg::AppName),
        Some(&version),
    ));

    let body = gtk::Box::new(Orientation::Vertical, 8);
    body.append(&body_label(t(lang, Msg::AboutText), "dialog-text"));
    let meta = gtk::Label::new(None);
    meta.add_css_class("dialog-meta");
    meta.set_markup(
        "Rust + GTK 4 · MIT License · <a href=\"https://github.com/AminHuseein/LRfiles\">github.com/AminHuseein/LRfiles</a>",
    );
    meta.set_direction(gtk::TextDirection::Ltr);
    meta.set_xalign(0.0);
    meta.set_halign(Align::Fill);
    meta.set_hexpand(true);
    meta.set_wrap(true);
    meta.connect_activate_link(|_, uri| {
        let _ = gio::AppInfo::launch_default_for_uri(uri, None::<&gio::AppLaunchContext>);
        glib::Propagation::Stop
    });
    body.append(&meta);
    card.append(&body);

    let buttons = actions_row();
    let ok_btn = dialog_button(t(lang, Msg::OK), "primary");
    buttons.append(&ok_btn);
    card.append(&buttons);

    {
        let win = window.clone();
        ok_btn.connect_clicked(move |_| win.close());
    }
    {
        let win = window.clone();
        attach_escape(&window, move || win.close());
    }
    window.set_default_widget(Some(&ok_btn));
    window.present();
    window
}

/// Text prompt used for renaming and folder creation.
pub fn prompt<F>(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    title: &str,
    field_label: &str,
    initial: &str,
    ok_label: &str,
    select_stem: bool,
    validate: impl Fn(&str) -> Result<(), String> + 'static,
    on_ok: F,
) where
    F: FnOnce(String) + 'static,
{
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 420);

    let field = gtk::Label::new(Some(field_label));
    field.add_css_class("dialog-text");
    field.set_xalign(0.0);
    field.set_halign(Align::Fill);
    card.append(&field);

    let entry = gtk::Entry::new();
    entry.set_text(initial);
    entry.set_activates_default(true);
    entry.set_margin_top(2);
    card.append(&entry);

    let error_label = gtk::Label::new(None);
    error_label.add_css_class("dialog-error");
    error_label.set_xalign(0.0);
    error_label.set_halign(Align::Fill);
    error_label.set_wrap(true);
    error_label.set_visible(false);
    card.append(&error_label);

    let buttons = actions_row();
    let cancel_btn = dialog_button(t(lang, Msg::Cancel), "");
    let ok_btn = dialog_button(ok_label, "primary");
    buttons.append(&cancel_btn);
    buttons.append(&ok_btn);
    card.append(&buttons);
    window.set_default_widget(Some(&ok_btn));

    let validate = Rc::new(validate);
    let on_ok = Rc::new(RefCell::new(Some(on_ok)));

    let submit = {
        let window = window.clone();
        let entry = entry.clone();
        let error_label = error_label.clone();
        let validate = validate.clone();
        let on_ok = on_ok.clone();
        Rc::new(move || {
            let text = entry.text().to_string();
            match validate(&text) {
                Ok(()) => {
                    window.close();
                    if let Some(cb) = on_ok.borrow_mut().take() {
                        cb(text);
                    }
                }
                Err(msg) => {
                    error_label.set_text(&msg);
                    error_label.set_visible(true);
                }
            }
        })
    };

    {
        let submit = submit.clone();
        ok_btn.connect_clicked(move |_| submit());
    }
    {
        let submit = submit.clone();
        entry.connect_activate(move |_| submit());
    }
    entry.connect_changed(move |_| {
        error_label.set_visible(false);
    });
    {
        let win = window.clone();
        cancel_btn.connect_clicked(move |_| win.close());
    }
    {
        let win = window.clone();
        attach_escape(&window, move || win.close());
    }

    window.present();
    entry.grab_focus();
    if select_stem {
        let name = entry.text().to_string();
        let stem_len = match name.rfind('.') {
            Some(idx) if idx > 0 => idx,
            _ => name.chars().count(),
        };
        let byte_len = name
            .char_indices()
            .nth(stem_len)
            .map(|(i, _)| i)
            .unwrap_or(name.len());
        entry.select_region(0, byte_len as i32);
    } else {
        entry.select_region(0, -1);
    }
}

pub struct ProgressDialog {
    pub window: gtk::Window,
    pub bar: gtk::ProgressBar,
    pub percent: gtk::Label,
    pub label: gtk::Label,
    pub cancel: Arc<AtomicBool>,
}

impl ProgressDialog {
    pub fn close(&self) {
        self.window.close();
    }
}

pub fn progress(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
    amoled: bool,
    title: &str,
) -> ProgressDialog {
    let (window, card) = dialog_window(parent, lang, dark, amoled, title, 436);

    let label = gtk::Label::new(Some(t(lang, Msg::Preparing)));
    label.add_css_class("dialog-text");
    label.set_xalign(0.0);
    label.set_halign(Align::Fill);
    label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    card.append(&label);

    let bar = gtk::ProgressBar::new();
    bar.add_css_class("progress-bar");
    bar.set_show_text(false);
    bar.set_pulse_step(0.08);
    card.append(&bar);

    let percent = gtk::Label::new(Some("0%"));
    percent.add_css_class("progress-percent");
    percent.set_halign(Align::End);
    percent.set_xalign(1.0);
    card.append(&percent);

    let buttons = actions_row();
    let cancel_btn = dialog_button(t(lang, Msg::Cancel), "");
    buttons.append(&cancel_btn);
    card.append(&buttons);

    let cancel = Arc::new(AtomicBool::new(false));
    {
        let cancel = cancel.clone();
        let bar = bar.clone();
        let label = label.clone();
        let percent = percent.clone();
        cancel_btn.connect_clicked(move |btn| {
            cancel.store(true, Ordering::Relaxed);
            btn.set_sensitive(false);
            label.set_text("…");
            percent.set_text("0%");
            bar.set_fraction(0.0);
        });
    }
    {
        // Closing the progress window with its title-bar button also cancels.
        let cancel = cancel.clone();
        window.connect_close_request(move |_| {
            cancel.store(true, Ordering::Relaxed);
            glib::Propagation::Proceed
        });
    }

    window.present();
    ProgressDialog {
        window,
        bar,
        percent,
        label,
        cancel,
    }
}
