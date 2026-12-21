//! Lightweight Windows 11–style popup menus.
//!
//! Built from plain widgets so that labels, icons, shortcuts and check
//! marks are fully localised and mirror correctly in right-to-left layouts.
//!
//! Submenus open both on hover (after a short delay, like Windows) and on
//! click, as a nested popover anchored beside the parent row. The flyout is
//! placed on the trailing side of the layout: to the right in LTR and to the
//! left in RTL.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;

type Origin = (gtk::Widget, Option<(f64, f64)>);

type OriginCell = Rc<RefCell<Option<Origin>>>;

type SubmenuBuilder = Rc<dyn Fn(&Rc<Popup>)>;

/// Hover time before a submenu opens (milliseconds).
const SUBMENU_HOVER_DELAY_MS: u64 = 140;

pub struct Popup {
    pub popover: gtk::Popover,
    pub list: gtk::Box,
    origin: OriginCell,
    /// Currently open child submenu: (row id, child popup).
    active: RefCell<Option<(u64, Rc<Popup>)>>,
    next_sub_id: Cell<u64>,
    /// Generation counter used to cancel pending hover-open timers.
    hover_gen: Cell<u64>,
    /// When true, closing this submenu must not close its parent menu (the
    /// parent is switching rows or closing the whole chain itself).
    suppress_close: Cell<bool>,
    /// Root popups hold a strong self-reference while open so the state
    /// captured weakly by row handlers stays alive; cleared when closed.
    keep_alive: RefCell<Option<Rc<Popup>>>,
}

impl Popup {
    fn make_popover(list: &gtk::Box, submenu: bool) -> gtk::Popover {
        let popover = gtk::Popover::new();
        popover.add_css_class("menu");
        if submenu {
            popover.add_css_class("menu-submenu");
        }
        popover.set_has_arrow(false);
        popover.set_autohide(true);
        popover.set_child(Some(list));
        popover
    }

    pub fn new() -> Rc<Popup> {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let popover = Self::make_popover(&list, false);
        let popup = Rc::new(Popup {
            popover: popover.clone(),
            list,
            origin: Rc::new(RefCell::new(None)),
            active: RefCell::new(None),
            next_sub_id: Cell::new(0),
            hover_gen: Cell::new(0),
            suppress_close: Cell::new(false),
            keep_alive: RefCell::new(None),
        });
        *popup.keep_alive.borrow_mut() = Some(popup.clone());
        let weak = Rc::downgrade(&popup);
        popover.connect_closed(move |pop| {
            if let Some(me) = weak.upgrade() {
                me.close_active_silently();
                // Break the self-reference cycle so the menu can be freed.
                me.keep_alive.borrow_mut().take();
            }
            pop.unparent();
        });
        popup
    }

    /// Create a submenu column owned by `parent`. Closing it (by clicking
    /// one of its items, pressing Esc or clicking outside) also closes the
    /// parent menu unless the parent suppressed it while switching rows.
    fn new_child(parent: &Rc<Popup>) -> Rc<Popup> {
        let list = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let popover = Self::make_popover(&list, true);
        let popup = Rc::new(Popup {
            popover: popover.clone(),
            list,
            origin: Rc::new(RefCell::new(None)),
            active: RefCell::new(None),
            next_sub_id: Cell::new(0),
            hover_gen: Cell::new(0),
            suppress_close: Cell::new(false),
            keep_alive: RefCell::new(None),
        });
        let weak_self = Rc::downgrade(&popup);
        let weak_parent = Rc::downgrade(parent);
        popover.connect_closed(move |pop| {
            if let Some(me) = weak_self.upgrade() {
                me.close_active_silently();
                if !me.suppress_close.get() {
                    if let Some(par) = weak_parent.upgrade() {
                        par.clear_active_if(&me);
                        par.popover.popdown();
                    }
                }
            }
            pop.unparent();
        });
        popup
    }

    pub fn item<F: FnOnce() + 'static>(
        self: &Rc<Self>,
        label: &str,
        icon: Option<&str>,
        accel: Option<&str>,
        checked: bool,
        enabled: bool,
        f: F,
    ) {
        let btn = gtk::Button::new();
        btn.add_css_class("menu-item");
        btn.set_sensitive(enabled);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let check = gtk::Label::new(Some(if checked { "✓" } else { "" }));
        check.add_css_class("menu-check");
        check.set_size_request(14, -1);
        row.append(&check);
        if let Some(name) = icon {
            let img = gtk::Image::from_icon_name(name);
            img.add_css_class("menu-icon");
            img.set_pixel_size(16);
            row.append(&img);
        }
        let lbl = gtk::Label::new(Some(label));
        lbl.set_hexpand(true);
        lbl.set_xalign(0.0);
        row.append(&lbl);
        if let Some(a) = accel {
            let al = gtk::Label::new(Some(a));
            al.add_css_class("menu-accel");
            row.append(&al);
        }
        btn.set_child(Some(&row));

        let weak_pop = self.popover.downgrade();
        let weak_self = Rc::downgrade(self);
        let f = RefCell::new(Some(f));
        btn.connect_clicked(move |_| {
            if let Some(me) = weak_self.upgrade() {
                me.close_active_silently();
            }
            if let Some(pop) = weak_pop.upgrade() {
                pop.popdown();
            }
            if let Some(func) = f.borrow_mut().take() {
                func();
            }
        });

        // Hovering a regular row dismisses any open submenu on this level and
        // cancels a pending submenu open from a sibling row.
        let weak_hover = Rc::downgrade(self);
        let motion = gtk::EventControllerMotion::new();
        motion.connect_enter(move |_, _, _| {
            if let Some(me) = weak_hover.upgrade() {
                me.cancel_pending_hover();
                me.close_active_silently();
            }
        });
        btn.add_controller(motion);
        self.list.append(&btn);
    }

    pub fn header(&self, text: &str) {
        let lbl = gtk::Label::new(Some(text));
        lbl.add_css_class("menu-header");
        lbl.set_xalign(0.0);
        lbl.set_halign(gtk::Align::Start);
        self.list.append(&lbl);
    }

    pub fn separator(&self) {
        let sep = gtk::Separator::new(gtk::Orientation::Horizontal);
        sep.add_css_class("menu-sep");
        self.list.append(&sep);
    }

    pub fn submenu<F: Fn(&Rc<Popup>) + 'static>(
        self: &Rc<Self>,
        label: &str,
        icon: Option<&str>,
        build: F,
    ) {
        let btn = gtk::Button::new();
        btn.add_css_class("menu-item");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let check = gtk::Label::new(Some(""));
        check.set_size_request(14, -1);
        row.append(&check);
        if let Some(name) = icon {
            let img = gtk::Image::from_icon_name(name);
            img.add_css_class("menu-icon");
            img.set_pixel_size(16);
            row.append(&img);
        }
        let lbl = gtk::Label::new(Some(label));
        lbl.set_hexpand(true);
        lbl.set_xalign(0.0);
        row.append(&lbl);
        let arrow = gtk::Image::from_icon_name("go-next-symbolic");
        arrow.add_css_class("menu-arrow");
        arrow.set_pixel_size(12);
        row.append(&arrow);
        btn.set_child(Some(&row));

        let sub_id = self.next_sub_id.get();
        self.next_sub_id.set(sub_id + 1);
        let build: SubmenuBuilder = Rc::new(build);

        // Clicking the row opens the submenu immediately (no longer closes
        // the whole menu and re-opens it elsewhere).
        {
            let weak_self = Rc::downgrade(self);
            let build = build.clone();
            btn.connect_clicked(move |btn| {
                if let Some(me) = weak_self.upgrade() {
                    me.open_submenu(sub_id, btn, &build);
                }
            });
        }

        // Hovering the row opens the submenu after a short delay.
        {
            let weak_self = Rc::downgrade(self);
            let build = build.clone();
            let row_weak = btn.downgrade();
            let motion = gtk::EventControllerMotion::new();
            motion.connect_enter(move |_, _, _| {
                let Some(me) = weak_self.upgrade() else {
                    return;
                };
                let Some(row) = row_weak.upgrade() else {
                    return;
                };
                me.schedule_submenu(sub_id, &row, &build);
            });
            let weak_leave = Rc::downgrade(self);
            motion.connect_leave(move |_| {
                if let Some(me) = weak_leave.upgrade() {
                    // Cancel a pending hover-open, but leave an already-open
                    // submenu alone so the pointer can travel into it.
                    me.cancel_pending_hover();
                }
            });
            btn.add_controller(motion);
        }
        self.list.append(&btn);
    }

    fn cancel_pending_hover(&self) {
        self.hover_gen.set(self.hover_gen.get().wrapping_add(1));
    }

    fn is_submenu_active(&self, sub_id: u64) -> bool {
        self.active
            .borrow()
            .as_ref()
            .is_some_and(|(id, _)| *id == sub_id)
    }

    /// Close the open child submenu (if any) without closing this menu.
    fn close_active_silently(&self) {
        let active = self.active.borrow_mut().take();
        if let Some((_, child)) = active {
            child.suppress_close.set(true);
            child.close_active_silently();
            child.popover.popdown();
        }
    }

    fn clear_active_if(&self, child: &Rc<Popup>) {
        let mut slot = self.active.borrow_mut();
        if slot
            .as_ref()
            .is_some_and(|(_, current)| Rc::ptr_eq(current, child))
        {
            *slot = None;
        }
    }

    fn schedule_submenu(self: &Rc<Self>, sub_id: u64, row: &gtk::Button, build: &SubmenuBuilder) {
        if self.is_submenu_active(sub_id) {
            // Already showing this submenu; keep it open.
            self.cancel_pending_hover();
            return;
        }
        let gen = self.hover_gen.get().wrapping_add(1);
        self.hover_gen.set(gen);
        let weak = Rc::downgrade(self);
        let row_weak = row.downgrade();
        let build = build.clone();
        glib::timeout_add_local_once(Duration::from_millis(SUBMENU_HOVER_DELAY_MS), move || {
            let Some(me) = weak.upgrade() else {
                return;
            };
            if me.hover_gen.get() != gen || !me.popover.is_visible() {
                return;
            }
            let Some(row) = row_weak.upgrade() else {
                return;
            };
            if !row.is_mapped() {
                return;
            }
            me.open_submenu(sub_id, &row, &build);
        });
    }

    fn open_submenu(self: &Rc<Self>, sub_id: u64, row: &gtk::Button, build: &SubmenuBuilder) {
        self.cancel_pending_hover();
        if self.is_submenu_active(sub_id) {
            return;
        }
        self.close_active_silently();
        let child = Popup::new_child(self);
        build(&child);
        *self.active.borrow_mut() = Some((sub_id, child.clone()));
        child.show_beside(row);
    }

    /// The currently open child submenu, if any (used by the self-test).
    pub fn active_child(&self) -> Option<Rc<Popup>> {
        self.active.borrow().as_ref().map(|(_, c)| c.clone())
    }

    /// Find a direct row button by its label text (used by the self-test).
    pub fn row_button(&self, label: &str) -> Option<gtk::Button> {
        let mut child = self.list.first_child();
        while let Some(widget) = child {
            if let Some(btn) = widget.downcast_ref::<gtk::Button>() {
                if button_has_label(btn, label) {
                    return Some(btn.clone());
                }
            }
            child = widget.next_sibling();
        }
        None
    }

    /// Drop the menu down right below `anchor`.
    pub fn show_below<W: IsA<gtk::Widget> + Clone>(self: &Rc<Self>, anchor: &W) {
        let anchor_widget: gtk::Widget = anchor.clone().upcast();
        self.popover.set_parent(&anchor_widget);
        self.popover.set_position(gtk::PositionType::Bottom);
        self.popover.set_offset(0, 2);
        self.popover.set_pointing_to(None);
        *self.origin.borrow_mut() = Some((anchor_widget, None));
        self.popover.popup();
    }

    /// Show the menu at a pointer position relative to `anchor`.
    pub fn show_at<W: IsA<gtk::Widget> + Clone>(
        self: &Rc<Self>,
        anchor: &W,
        x: f64,
        y: f64,
    ) {
        let anchor_widget: gtk::Widget = anchor.clone().upcast();
        self.show_origin(&(anchor_widget, Some((x, y))));
    }

    fn show_origin(self: &Rc<Self>, origin: &Origin) {
        let (anchor_widget, point) = origin;
        if self.popover.parent().is_some() {
            self.popover.unparent();
        }
        self.popover.set_parent(anchor_widget);
        self.popover.set_position(gtk::PositionType::Bottom);
        self.popover.set_offset(0, 2);
        match point {
            Some((x, y)) => {
                let rect = gdk::Rectangle::new(x.round() as i32, y.round() as i32, 1, 1);
                self.popover.set_pointing_to(Some(&rect));
            }
            None => self.popover.set_pointing_to(None),
        }
        *self.origin.borrow_mut() = Some(origin.clone());
        self.popover.popup();
    }

    /// Show a submenu flyout beside its parent row (right in LTR, left in RTL).
    fn show_beside(self: &Rc<Self>, row: &gtk::Button) {
        if self.popover.parent().is_some() {
            self.popover.unparent();
        }
        self.popover.set_parent(row);
        let rtl = row.direction() == gtk::TextDirection::Rtl;
        self.popover.set_position(if rtl {
            gtk::PositionType::Left
        } else {
            gtk::PositionType::Right
        });
        self.popover.set_offset(0, 0);
        self.popover.set_pointing_to(None);
        *self.origin.borrow_mut() = Some((row.clone().upcast(), None));
        self.popover.popup();
    }

    /// Remember a previously-shown origin so submenus reopen in place.
    pub fn set_origin(&self, anchor: &gtk::Widget, point: Option<(f64, f64)>) {
        *self.origin.borrow_mut() = Some((anchor.clone(), point));
    }
}

fn button_has_label(btn: &gtk::Button, text: &str) -> bool {
    fn walk(widget: &gtk::Widget, text: &str) -> bool {
        if let Some(lbl) = widget.downcast_ref::<gtk::Label>() {
            if lbl.text() == text {
                return true;
            }
        }
        let mut child = widget.first_child();
        while let Some(c) = child {
            if walk(&c, text) {
                return true;
            }
            child = c.next_sibling();
        }
        false
    }
    match btn.child() {
        Some(child) => walk(child.upcast_ref::<gtk::Widget>(), text),
        None => false,
    }
}
