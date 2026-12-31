//! Modal dialogs (confirmations, prompts, progress and messages).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gtk::prelude::*;
use gtk::{gio, glib};

use crate::i18n::{about_version, t, Lang, Msg};

pub fn style_window(window: &gtk::Window, lang: Lang, dark: bool) {
    window.add_css_class("dialog-window");
    if dark {
        window.add_css_class("dark");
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

pub fn confirm<F>(
    parent: &gtk::Window,
    lang: Lang,
    title: &str,
    message: &str,
    detail: Option<&str>,
    ok_label: &str,
    on_ok: F,
) where
    F: FnOnce() + 'static,
{
    let detail_text = match detail {
        Some(d) if !d.trim().is_empty() => format!("{message}\n\n{d}"),
        _ => message.to_string(),
    };
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(title)
        .detail(detail_text)
        .buttons(vec![t(lang, Msg::Cancel), ok_label])
        .cancel_button(0)
        .default_button(1)
        .build();
    let keep_alive = dialog.clone();
    dialog.choose(
        Some(parent),
        None::<&gio::Cancellable>,
        move |result| {
            let _ = &keep_alive;
            if matches!(result, Ok(1)) {
                on_ok();
            }
        },
    );
}

pub fn message(parent: &gtk::Window, lang: Lang, title: &str, body: &str) {
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(title)
        .detail(body)
        .buttons(vec![t(lang, Msg::OK)])
        .cancel_button(0)
        .default_button(0)
        .build();
    dialog.show(Some(parent));
}

pub fn about(parent: &gtk::Window, lang: Lang) {
    let detail = format!(
        "{}\n\n{}\n\nGTK {}",
        t(lang, Msg::AboutText),
        about_version(lang, env!("CARGO_PKG_VERSION")),
        gtk::major_version() * 10000 + gtk::minor_version() * 100 + gtk::micro_version()
    );
    let dialog = gtk::AlertDialog::builder()
        .modal(true)
        .message(t(lang, Msg::AppName))
        .detail(detail)
        .buttons(vec![t(lang, Msg::OK)])
        .cancel_button(0)
        .default_button(0)
        .build();
    dialog.show(Some(parent));
}

/// Text prompt used for renaming and folder creation.
pub fn prompt<F>(
    parent: &gtk::Window,
    lang: Lang,
    dark: bool,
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
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .default_width(430)
        .title(title)
        .build();
    style_window(&window, lang, dark);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 10);
    card.add_css_class("dialog-card");
    card.set_margin_top(12);
    card.set_margin_bottom(12);
    card.set_margin_start(12);
    card.set_margin_end(12);

    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("dialog-title");
    title_label.set_xalign(0.0);
    card.append(&title_label);

    let field = gtk::Label::new(Some(field_label));
    field.add_css_class("dialog-text");
    field.set_xalign(0.0);
    card.append(&field);

    let entry = gtk::Entry::new();
    entry.set_text(initial);
    entry.set_activates_default(true);
    entry.set_margin_top(2);
    card.append(&entry);

    let error_label = gtk::Label::new(None);
    error_label.add_css_class("dialog-error");
    error_label.set_xalign(0.0);
    error_label.set_wrap(true);
    error_label.set_visible(false);
    card.append(&error_label);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    buttons.set_margin_top(6);
    let cancel_btn = gtk::Button::with_label(t(lang, Msg::Cancel));
    cancel_btn.add_css_class("dialog-btn");
    let ok_btn = gtk::Button::with_label(ok_label);
    ok_btn.add_css_class("dialog-btn");
    ok_btn.add_css_class("suggested-action");
    buttons.append(&cancel_btn);
    buttons.append(&ok_btn);
    card.append(&buttons);
    window.set_child(Some(&card));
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
        let window = window.clone();
        cancel_btn.connect_clicked(move |_| window.close());
    }
    {
        let win = window.clone();
        let key = gtk::EventControllerKey::new();
        key.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                win.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        window.add_controller(key);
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
    title: &str,
) -> ProgressDialog {
    let window = gtk::Window::builder()
        .transient_for(parent)
        .modal(true)
        .resizable(false)
        .default_width(440)
        .title(title)
        .build();
    style_window(&window, lang, dark);

    let card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    card.add_css_class("dialog-card");
    card.set_margin_top(12);
    card.set_margin_bottom(12);
    card.set_margin_start(12);
    card.set_margin_end(12);

    let title_label = gtk::Label::new(Some(title));
    title_label.add_css_class("dialog-title");
    title_label.set_xalign(0.0);
    card.append(&title_label);

    let label = gtk::Label::new(Some(t(lang, Msg::Preparing)));
    label.add_css_class("dialog-text");
    label.set_xalign(0.0);
    label.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    card.append(&label);

    let bar = gtk::ProgressBar::new();
    bar.add_css_class("progress-bar");
    bar.set_show_text(false);
    bar.set_pulse_step(0.08);
    card.append(&bar);

    let percent = gtk::Label::new(Some("0%"));
    percent.add_css_class("progress-percent");
    percent.set_halign(gtk::Align::End);
    percent.set_xalign(1.0);
    card.append(&percent);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel_btn = gtk::Button::with_label(t(lang, Msg::Cancel));
    cancel_btn.add_css_class("cancel-op");
    buttons.append(&cancel_btn);
    card.append(&buttons);

    window.set_child(Some(&card));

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
