//! This PC: the folders + drives overview, drive cards, mounting and
//! unmounting drives, drive context menus and drive properties.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, Align, Orientation};

use crate::app::App;
use crate::dialogs;
use crate::i18n::{self, t, Msg};
use crate::model::{self, DriveInfo, Location};
use crate::popup::Popup;

fn parse_mount_output(stdout: &str) -> Option<PathBuf> {
    for line in stdout.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Mounted ") {
            if let Some((_, path)) = rest.split_once(" at ") {
                let p = path.trim();
                if p.starts_with('/') {
                    return Some(PathBuf::from(p));
                }
            }
        }
    }
    None
}

impl App {
    // ------------------------------------------------------------------
    // Drive state synchronisation
    // ------------------------------------------------------------------

    /// Rebuild the sidebar rows (Quick access, This PC with its drives, Trash)
    /// from an already-fetched drive list, recording its signature.
    fn set_sidebar_drives(self: &Rc<Self>, drives: &[DriveInfo]) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        *self.last_drive_sig.borrow_mut() = model::drives_signature(drives);
        self.drive_count.set(drives.len());
        let prev = self.syncing.get();
        self.syncing.set(true);
        self.populate_sidebar_with_drives(&ui.sidebar, &ui.sidebar_rows, drives);
        self.syncing.set(prev);
    }

    /// Fetch the drive list once and rebuild the sidebar only when the set
    /// of drives (or the "Show unmounted drives" filter) changed. `force`
    /// rebuilds even when the signature is unchanged (initial load).
    pub(crate) fn refresh_sidebar_if_drives_changed(self: &Rc<Self>, force: bool) {
        if self.ui.borrow().is_none() {
            return;
        }
        let drives = model::list_drives(self.lang(), self.show_unmounted());
        let sig = model::drives_signature(&drives);
        if !force && *self.last_drive_sig.borrow() == sig {
            return;
        }
        self.set_sidebar_drives(&drives);
    }

    /// Toggle the "Show unmounted drives" option and refresh the UI.
    pub fn set_show_unmounted_drives(self: &Rc<Self>, on: bool) {
        if self.show_unmounted() == on {
            return;
        }
        self.state.borrow_mut().cfg.show_unmounted_drives = on;
        self.refresh_sidebar_if_drives_changed(false);
        self.refresh_chrome();
    }

    /// Called periodically: notices drives being plugged in, removed or
    /// mounted/unmounted by other programs.
    pub(crate) fn poll_drives(self: &Rc<Self>) {
        if self.ui.borrow().is_none() {
            return;
        }
        let drives = model::list_drives(self.lang(), self.show_unmounted());
        let sig = model::drives_signature(&drives);
        if *self.last_drive_sig.borrow() == sig {
            return;
        }
        self.set_sidebar_drives(&drives);
        if let Location::Local(p) = self.current_location() {
            if !p.exists() {
                // The open folder was on a drive that went away.
                self.navigate(Location::ThisPc, true);
                return;
            }
        }
        self.refresh_chrome();
    }

    /// Activate a sidebar row: directories open, unmounted drives mount first.
    pub fn sidebar_activate(self: &Rc<Self>, loc: Location) {
        match loc {
            Location::Local(p) => {
                if p.is_dir() {
                    self.navigate(Location::Local(p), true);
                    return;
                }
                // Rows for unmounted drives carry their device path.
                let dev = p.to_string_lossy().to_string();
                let drive = model::list_drives(self.lang(), true)
                    .into_iter()
                    .find(|d| d.device.as_deref() == Some(dev.as_str()));
                if let Some(d) = drive {
                    self.open_drive(d);
                } else {
                    self.show_error(Msg::ErrNotFound, Some(dev));
                }
            }
            other => self.navigate(other, true),
        }
    }

    // ------------------------------------------------------------------
    // This PC page
    // ------------------------------------------------------------------

    /// Rebuild the contents of the This PC page (folder tiles + drive cards).
    pub(crate) fn refresh_thispc_view(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let lang = self.lang();
        let drives = model::list_drives(lang, self.show_unmounted());
        self.drive_count.set(drives.len());
        while let Some(child) = ui.thispc_content.first_child() {
            ui.thispc_content.remove(&child);
        }
        self.fill_thispc_content(&ui.thispc_content, &drives);
    }

    fn fill_thispc_content(self: &Rc<Self>, content: &gtk::Box, drives: &[DriveInfo]) {
        let lang = self.lang();

        // ---------------- Folders (home folder tiles) ----------------
        let specials: [(glib::UserDirectory, Msg); 6] = [
            (glib::UserDirectory::Desktop, Msg::Desktop),
            (glib::UserDirectory::Documents, Msg::Documents),
            (glib::UserDirectory::Downloads, Msg::Downloads),
            (glib::UserDirectory::Music, Msg::Music),
            (glib::UserDirectory::Pictures, Msg::Pictures),
            (glib::UserDirectory::Videos, Msg::Videos),
        ];
        let mut folders: Vec<(PathBuf, Msg)> = Vec::new();
        for (dir, msg) in specials {
            if let Some(path) = model::special_dir_path(dir) {
                if !folders.iter().any(|(p, _)| *p == path) {
                    folders.push((path, msg));
                }
            }
        }
        if !folders.is_empty() {
            let section = gtk::Box::new(Orientation::Vertical, 10);
            let title = gtk::Label::new(Some(t(lang, Msg::Folders)));
            title.add_css_class("pc-section-title");
            title.set_xalign(0.0);
            title.set_halign(Align::Start);
            section.append(&title);
            let grid = gtk::Grid::new();
            grid.add_css_class("pc-folder-grid");
            grid.set_column_homogeneous(true);
            grid.set_column_spacing(10);
            grid.set_row_spacing(10);
            for (i, (path, msg)) in folders.iter().enumerate() {
                let tile = gtk::Button::new();
                tile.add_css_class("pc-folder-tile");
                tile.add_css_class("pc-item");
                tile.set_hexpand(true);
                tile.set_focus_on_click(false);
                let row = gtk::Box::new(Orientation::Horizontal, 12);
                row.set_valign(Align::Center);
                let img = gtk::Image::from_icon_name("folder-symbolic");
                img.set_pixel_size(32);
                img.add_css_class("pc-folder-icon");
                let lbl = gtk::Label::new(Some(t(lang, *msg)));
                lbl.add_css_class("pc-folder-label");
                lbl.set_xalign(0.0);
                lbl.set_hexpand(true);
                lbl.set_halign(Align::Fill);
                lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
                row.append(&img);
                row.append(&lbl);
                tile.set_child(Some(&row));
                tile.set_tooltip_text(Some(&path.to_string_lossy()));
                {
                    let app = self.clone();
                    let target = Location::Local(path.clone());
                    tile.connect_clicked(move |_| {
                        app.navigate(target.clone(), true);
                    });
                }
                grid.attach(&tile, (i % 3) as i32, (i / 3) as i32, 1, 1);
            }
            section.append(&grid);
            content.append(&section);
        }

        // ---------------- Drives ----------------
        let section = gtk::Box::new(Orientation::Vertical, 10);
        let head = gtk::Box::new(Orientation::Horizontal, 10);
        let title = gtk::Label::new(Some(t(lang, Msg::Drives)));
        title.add_css_class("pc-section-title");
        title.set_xalign(0.0);
        title.set_hexpand(true);
        title.set_halign(Align::Fill);
        // The requested checkbox: show drives that are connected but unmounted.
        let check = gtk::CheckButton::with_label(t(lang, Msg::ShowUnmountedDrives));
        check.add_css_class("pc-check");
        check.set_valign(Align::Center);
        check.set_active(self.show_unmounted());
        check.set_tooltip_text(Some(t(lang, Msg::ShowUnmountedDrives)));
        {
            let app = self.clone();
            check.connect_toggled(move |c| {
                let on = c.is_active();
                if app.show_unmounted() != on {
                    app.set_show_unmounted_drives(on);
                }
            });
        }
        head.append(&title);
        head.append(&check);
        section.append(&head);

        let grid = gtk::Grid::new();
        grid.add_css_class("drive-grid");
        grid.set_column_homogeneous(true);
        grid.set_column_spacing(12);
        grid.set_row_spacing(12);
        for (i, drive) in drives.iter().enumerate() {
            let holder = self.build_drive_card(drive);
            grid.attach(&holder, (i % 2) as i32, (i / 2) as i32, 1, 1);
        }
        section.append(&grid);
        content.append(&section);
    }

    fn build_drive_card(self: &Rc<Self>, drive: &DriveInfo) -> gtk::Widget {
        let lang = self.lang();
        let btn = gtk::Button::new();
        btn.add_css_class("drive-card");
        btn.add_css_class("pc-item");
        btn.set_hexpand(true);
        btn.set_focus_on_click(false);
        if !drive.is_mounted() {
            btn.add_css_class("drive-unmounted");
        }

        let row = gtk::Box::new(Orientation::Horizontal, 14);
        row.set_valign(Align::Center);
        let img = gtk::Image::from_icon_name(drive.icon_name());
        img.set_pixel_size(40);
        img.add_css_class("drive-icon");
        img.set_valign(Align::Center);
        row.append(&img);

        let texts = gtk::Box::new(Orientation::Vertical, 6);
        texts.set_hexpand(true);
        texts.set_valign(Align::Center);

        let name_row = gtk::Box::new(Orientation::Horizontal, 8);
        let name_lbl = gtk::Label::new(Some(&drive.name));
        name_lbl.add_css_class("drive-name");
        name_lbl.set_xalign(0.0);
        name_lbl.set_hexpand(true);
        name_lbl.set_halign(Align::Fill);
        name_lbl.set_ellipsize(gtk::pango::EllipsizeMode::End);
        name_row.append(&name_lbl);
        if let Some(chip) = drive.chip {
            let c = gtk::Label::new(Some(t(lang, chip)));
            c.add_css_class("drive-chip");
            c.set_valign(Align::Center);
            c.set_hexpand(false);
            name_row.append(&c);
        }
        texts.append(&name_row);

        if let Some(usage) = drive.usage() {
            let bar = gtk::ProgressBar::new();
            bar.add_css_class("drive-usage");
            bar.set_show_text(false);
            bar.set_fraction(usage.clamp(0.0, 1.0));
            bar.set_hexpand(true);
            bar.set_valign(Align::Center);
            if usage >= 0.9 {
                bar.add_css_class("drive-full");
            }
            texts.append(&bar);
        }

        let mounting = {
            let m = self.mounting_device.borrow();
            match m.as_deref() {
                Some(dev) => drive.id == dev || drive.device.as_deref() == Some(dev),
                None => false,
            }
        };
        let subtitle_text = if mounting {
            t(lang, Msg::Mounting).to_string()
        } else {
            drive.subtitle(lang)
        };
        let sub = gtk::Label::new(Some(&subtitle_text));
        sub.add_css_class("drive-subtitle");
        sub.set_xalign(0.0);
        sub.set_halign(Align::Fill);
        sub.set_hexpand(true);
        sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
        texts.append(&sub);
        row.append(&texts);
        btn.set_child(Some(&row));
        btn.set_tooltip_text(Some(&subtitle_text));

        {
            let app = self.clone();
            let d = drive.clone();
            btn.connect_clicked(move |_| app.open_drive(d.clone()));
        }
        {
            let app = self.clone();
            let d = drive.clone();
            let area = btn.clone();
            let click = gtk::GestureClick::new();
            click.set_button(3);
            click.connect_pressed(move |g, _, x, y| {
                g.set_state(gtk::EventSequenceState::Claimed);
                app.show_drive_menu(d.clone(), area.upcast_ref::<gtk::Widget>(), x, y);
            });
            btn.add_controller(click);
        }

        if drive.can_unmount() {
            let (Some(device), Some(mp)) = (drive.device.clone(), drive.mount_point.clone()) else {
                return btn.upcast();
            };
            // Keep text clear of the eject button on the trailing edge.
            row.set_margin_end(44);
            let wrapper = gtk::Overlay::new();
            wrapper.set_hexpand(true);
            wrapper.set_child(Some(&btn));
            let eject = gtk::Button::new();
            eject.add_css_class("drive-eject");
            eject.set_icon_name("media-eject-symbolic");
            eject.set_halign(Align::End);
            eject.set_valign(Align::Center);
            eject.set_margin_end(10);
            eject.set_focus_on_click(false);
            let tip = if drive.removable {
                i18n::eject_drive(lang, &drive.name)
            } else {
                t(lang, Msg::Unmount).to_string()
            };
            eject.set_tooltip_text(Some(&tip));
            {
                let app = self.clone();
                let dev = device.clone();
                let name = drive.name.clone();
                let mp = mp.clone();
                let removable = drive.removable;
                eject.connect_clicked(move |_| {
                    app.action_unmount_drive(dev.clone(), name.clone(), mp.clone(), removable)
                });
            }
            wrapper.add_overlay(&eject);
            return wrapper.upcast();
        }
        btn.upcast()
    }

    // ------------------------------------------------------------------
    // Opening, mounting and unmounting drives
    // ------------------------------------------------------------------

    pub fn open_drive(self: &Rc<Self>, drive: DriveInfo) {
        if let Some(mp) = &drive.mount_point {
            if mp.is_dir() {
                self.navigate(Location::Local(mp.clone()), true);
                return;
            }
        }
        if let Some(device) = drive.device.clone() {
            self.action_mount_drive(device, drive.name.clone(), true);
        } else {
            self.show_error(Msg::ErrUnsupported, None);
        }
    }

    /// Mount a block device with `udisksctl mount` on a worker thread, then
    /// refresh the UI and optionally open the mount point.
    pub fn action_mount_drive(self: &Rc<Self>, device: String, name: String, open_after: bool) {
        if self.mounting_device.borrow().is_some() {
            return;
        }
        if !device.starts_with('/') || device.contains('\0') {
            return;
        }
        *self.mounting_device.borrow_mut() = Some(device.clone());
        if matches!(self.current_location(), Location::ThisPc) {
            self.refresh_thispc_view();
            self.update_status();
        }
        let slot: Arc<Mutex<Option<Result<String, String>>>> = Arc::new(Mutex::new(None));
        let slot2 = slot.clone();
        let dev2 = device.clone();
        std::thread::spawn(move || {
            let out = std::process::Command::new("udisksctl")
                .arg("mount")
                .arg("-b")
                .arg(&dev2)
                .output();
            let res = match out {
                Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).to_string()),
                Ok(o) => {
                    let mut detail = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !stdout.is_empty() {
                        if !detail.is_empty() {
                            detail.push('\n');
                        }
                        detail.push_str(&stdout);
                    }
                    if detail.is_empty() {
                        detail = format!("udisksctl mount exited with {}", o.status);
                    }
                    Err(detail)
                }
                Err(e) => Err(e.to_string()),
            };
            if let Ok(mut g) = slot2.lock() {
                *g = Some(res);
            }
        });
        let app = self.clone();
        let device3 = device.clone();
        let name3 = name.clone();
        let _ = name3;
        glib::timeout_add_local(Duration::from_millis(120), move || {
            let taken = slot.lock().ok().and_then(|mut g| g.take());
            let Some(res) = taken else {
                return glib::ControlFlow::Continue;
            };
            *app.mounting_device.borrow_mut() = None;
            match res {
                Ok(stdout) => {
                    let mp = parse_mount_output(&stdout).or_else(|| {
                        model::list_drives(app.lang(), true)
                            .into_iter()
                            .find(|d| d.device.as_deref() == Some(device3.as_str()))
                            .and_then(|d| d.mount_point)
                    });
                    if let Some(mp) = mp {
                        app.refresh_sidebar_if_drives_changed(false);
                        app.refresh_chrome();
                        if open_after {
                            app.navigate(Location::Local(mp), true);
                        }
                    } else {
                        let lang = app.lang();
                        app.error_message(t(lang, Msg::ErrTitle), t(lang, Msg::ErrMount));
                        app.refresh_sidebar_if_drives_changed(false);
                        app.refresh_chrome();
                    }
                }
                Err(detail) => {
                    let lang = app.lang();
                    let mut body = t(lang, Msg::ErrMount).to_string();
                    if !detail.trim().is_empty() {
                        body.push('\n');
                        body.push_str(detail.trim());
                    }
                    app.error_message(&t(lang, Msg::ErrTitle), &body);
                    app.refresh_sidebar_if_drives_changed(false);
                    app.refresh_chrome();
                }
            }
            if matches!(app.current_location(), Location::ThisPc) {
                app.update_status();
            }
            glib::ControlFlow::Break
        });
    }

    /// Unmount (and, for removable media, power off) a drive.
    pub fn action_unmount_drive(
        self: &Rc<Self>,
        device: String,
        _name: String,
        mount_point: PathBuf,
        eject: bool,
    ) {
        if !device.starts_with('/') || device.contains('\0') {
            return;
        }
        let slot: Arc<Mutex<Option<Result<(), String>>>> = Arc::new(Mutex::new(None));
        let slot2 = slot.clone();
        let dev2 = device.clone();
        std::thread::spawn(move || {
            let out = std::process::Command::new("udisksctl")
                .arg("unmount")
                .arg("-b")
                .arg(&dev2)
                .output();
            let res = match out {
                Ok(o) if o.status.success() => {
                    if eject {
                        // Best effort: detach removable media after unmounting.
                        let _ = std::process::Command::new("udisksctl")
                            .arg("power-off")
                            .arg("-b")
                            .arg(&dev2)
                            .output();
                    }
                    Ok(())
                }
                Ok(o) => {
                    let mut detail = String::from_utf8_lossy(&o.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !stdout.is_empty() {
                        if !detail.is_empty() {
                            detail.push('\n');
                        }
                        detail.push_str(&stdout);
                    }
                    if detail.is_empty() {
                        detail = format!("udisksctl unmount exited with {}", o.status);
                    }
                    Err(detail)
                }
                Err(e) => Err(e.to_string()),
            };
            if let Ok(mut g) = slot2.lock() {
                *g = Some(res);
            }
        });
        let app = self.clone();
        glib::timeout_add_local(Duration::from_millis(120), move || {
            let taken = slot.lock().ok().and_then(|mut g| g.take());
            let Some(res) = taken else {
                return glib::ControlFlow::Continue;
            };
            match res {
                Ok(()) => {
                    let inside = match app.current_location() {
                        Location::Local(p) => p.starts_with(&mount_point),
                        _ => false,
                    };
                    if inside {
                        app.navigate(Location::ThisPc, true);
                    } else if matches!(app.current_location(), Location::ThisPc) {
                        app.refresh_sidebar_if_drives_changed(false);
                        app.refresh_chrome();
                        app.update_status();
                    } else {
                        app.refresh_sidebar_if_drives_changed(false);
                        app.refresh_chrome();
                        app.refresh_current(false, None);
                    }
                }
                Err(detail) => {
                    let lang = app.lang();
                    let mut body = t(lang, Msg::ErrUnmount).to_string();
                    if !detail.trim().is_empty() {
                        body.push('\n');
                        body.push_str(detail.trim());
                    }
                    app.error_message(&t(lang, Msg::ErrTitle), &body);
                    app.refresh_sidebar_if_drives_changed(false);
                    app.refresh_chrome();
                }
            }
            glib::ControlFlow::Break
        });
    }

    // ------------------------------------------------------------------
    // Drive context menu and properties
    // ------------------------------------------------------------------

    pub fn show_drive_menu(
        self: &Rc<Self>,
        drive: DriveInfo,
        anchor: &gtk::Widget,
        x: f64,
        y: f64,
    ) {
        let lang = self.lang();
        let p = Popup::new();
        {
            let app = self.clone();
            let d = drive.clone();
            p.item(
                t(lang, Msg::Open),
                Some("document-open-symbolic"),
                Some("Enter"),
                false,
                true,
                move || app.open_drive(d.clone()),
            );
        }
        if !drive.is_mounted() {
            if let Some(device) = drive.device.clone() {
                p.separator();
                let app = self.clone();
                let name = drive.name.clone();
                p.item(
                    t(lang, Msg::Mount),
                    Some("drive-harddisk-symbolic"),
                    None,
                    false,
                    self.mounting_device.borrow().is_none(),
                    move || app.action_mount_drive(device.clone(), name.clone(), false),
                );
            }
        }
        if drive.can_unmount() {
            if let (Some(device), Some(mp)) = (drive.device.clone(), drive.mount_point.clone()) {
                p.separator();
                let app = self.clone();
                let name = drive.name.clone();
                let label = if drive.removable {
                    t(lang, Msg::Eject)
                } else {
                    t(lang, Msg::Unmount)
                };
                let removable = drive.removable;
                p.item(
                    label,
                    Some("media-eject-symbolic"),
                    None,
                    false,
                    true,
                    move || app.action_unmount_drive(device.clone(), name.clone(), mp.clone(), removable),
                );
            }
        }
        p.separator();
        {
            let app = self.clone();
            let d = drive.clone();
            p.item(
                t(lang, Msg::Properties),
                Some("document-properties-symbolic"),
                Some("Alt+Enter"),
                false,
                true,
                move || {
                    app.open_drive_properties(&d);
                },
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

    /// Background context menu for the This PC page.
    pub(crate) fn show_computer_menu(self: &Rc<Self>, anchor: &gtk::Widget, x: f64, y: f64) {
        let lang = self.lang();
        let p = Popup::new();
        {
            let app = self.clone();
            p.item(
                t(lang, Msg::ShowUnmountedDrives),
                None,
                None,
                self.show_unmounted(),
                true,
                move || app.set_show_unmounted_drives(!app.show_unmounted()),
            );
        }
        p.separator();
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
        self.remember_popup(&p);
        p.show_at(anchor, x, y);
    }

    pub fn open_drive_properties(self: &Rc<Self>, drive: &DriveInfo) -> Option<gtk::Window> {
        let parent = self.parent_win()?;
        let lang = self.lang();
        let dark = self.dark();
        let window = gtk::Window::builder()
            .transient_for(&parent)
            .modal(false)
            .resizable(false)
            .default_width(460)
            .title(i18n::properties_of(lang, &drive.name))
            .build();
        dialogs::style_window(&window, lang, dark, self.amoled());

        let card = gtk::Box::new(Orientation::Vertical, 8);
        card.add_css_class("dialog-card");
        card.set_margin_top(12);
        card.set_margin_bottom(12);
        card.set_margin_start(12);
        card.set_margin_end(12);

        let header = gtk::Box::new(Orientation::Horizontal, 10);
        let icon = gtk::Image::from_icon_name(drive.icon_name());
        icon.set_pixel_size(40);
        icon.add_css_class("prop-icon");
        icon.add_css_class("drive-icon");
        let name_lbl = gtk::Label::new(Some(&drive.name));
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
        let add_row = |key: &str, value: &str| {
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
        };

        add_row(t(lang, Msg::Type), drive.type_label(lang));
        add_row(
            t(lang, Msg::Device),
            drive.device.as_deref().unwrap_or("—"),
        );
        let fs_text = if drive.fstype.trim().is_empty() {
            "—".to_string()
        } else {
            drive.fstype.to_uppercase()
        };
        add_row(t(lang, Msg::FileSystemType), &fs_text);
        let cap_text = if drive.size > 0 {
            model::format_size(drive.size, lang)
        } else {
            "—".to_string()
        };
        add_row(t(lang, Msg::Capacity), &cap_text);
        if drive.is_mounted() {
            let free_text = match drive.free {
                Some(free) => i18n::free_of(
                    lang,
                    &model::format_size(free, lang),
                    &model::format_size(drive.size.max(free), lang),
                ),
                None => "—".to_string(),
            };
            add_row(t(lang, Msg::FreeSpace), &free_text);
        }
        let location_text = match &drive.mount_point {
            Some(mp) => mp.to_string_lossy().to_string(),
            None => t(lang, Msg::NotMounted).to_string(),
        };
        add_row(t(lang, Msg::Location), &location_text);
        if let Some(model) = &drive.model {
            if !model.trim().is_empty() {
                add_row(t(lang, Msg::Model), model.trim());
            }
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
