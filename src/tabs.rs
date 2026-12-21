//! Tab strip layout and Chrome-style live drag reordering.
//!
//! Tabs live in a `GtkFixed` so every tab can be positioned freely:
//!
//! * A primary-button press on a tab body is claimed by the strip gesture
//!   (capture phase), so the header bar's window-move gesture never starts.
//! * A plain click switches tabs on release.
//! * Once the pointer moves past a small threshold, the dragged tab lifts
//!   (raised above its siblings, with an elevated style) and follows the
//!   pointer horizontally. The other tabs slide smoothly to open a gap where
//!   the dragged tab will land; the gap moves as the pointer crosses other
//!   tabs (works left-to-right and right-to-left).
//! * On release the dragged tab glides into the gap; when the motion settles
//!   the tab order is committed and the strip is rebuilt in its settled
//!   position, so there is no visual jump.

use std::rc::Rc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{glib, Orientation};

use crate::app::{App, Ui};

/// Distance from the top of the header bar to the top of the tabs.
pub(crate) const TAB_TOP: f64 = 6.0;
/// Space between adjacent tabs.
const GAP: f64 = 2.0;
/// Space between the tabs and the "+" button.
const ADD_GAP: f64 = 2.0;
/// Pointer travel (px) before a press becomes a tab drag.
const DRAG_THRESHOLD: f64 = 6.0;
/// Exponential time constant (seconds) for sliding tabs into place.
const SLIDE_TAU: f64 = 0.04;
/// Below this distance (px) a moving tab snaps to its target slot.
const SNAP_EPS: f64 = 0.35;

#[derive(Clone, Debug)]
pub(crate) struct StripLayout {
    /// Left edge of each tab, indexed by logical tab index.
    pub tab_x: Vec<f64>,
    pub add_x: f64,
    pub total_w: f64,
}

/// Visual left-to-right logical order for tabs in their natural state.
pub(crate) fn base_visual_order(n: usize, rtl: bool) -> Vec<usize> {
    if rtl {
        (0..n).rev().collect()
    } else {
        (0..n).collect()
    }
}

/// Lay out `visual_order` (logical indices, left to right) starting at x = 0.
/// In RTL the "+" button sits to the left of the tabs; in LTR to the right.
pub(crate) fn layout_strip(
    visual_order: &[usize],
    widths: &[f64],
    add_w: f64,
    rtl: bool,
) -> StripLayout {
    let n = widths.len();
    let mut tab_x = vec![0.0; n];
    if rtl {
        let add_x = 0.0;
        let mut x = add_w + ADD_GAP;
        let mut total = add_w;
        for &idx in visual_order {
            if idx < n {
                tab_x[idx] = x;
                total = total.max(x + widths[idx]);
                x += widths[idx] + GAP;
            }
        }
        StripLayout {
            tab_x,
            add_x,
            total_w: total,
        }
    } else {
        let mut x = 0.0;
        for &idx in visual_order {
            if idx < n {
                tab_x[idx] = x;
                x += widths[idx] + GAP;
            }
        }
        let add_x = x + ADD_GAP;
        StripLayout {
            tab_x,
            add_x,
            total_w: add_x + add_w,
        }
    }
}

/// Number of (visual-order) other-tab centres to the left of `center_x`.
pub(crate) fn insert_index_for(others_centers: &[f64], center_x: f64) -> usize {
    others_centers.iter().filter(|c| **c < center_x).count()
}

/// Insert `from` into the other tabs' visual order at `insert_index`.
pub(crate) fn visual_order_with(
    others_visual: &[usize],
    from: usize,
    insert_index: usize,
) -> Vec<usize> {
    let mut out = others_visual.to_vec();
    let pos = insert_index.min(out.len());
    out.insert(pos, from);
    out
}

/// Convert a left-to-right visual order of old logical indices into the new
/// logical order (the order the tabs should have in the state array).
pub(crate) fn logical_order_from_visual(visual_order: &[usize], rtl: bool) -> Vec<usize> {
    if rtl {
        visual_order.iter().rev().cloned().collect()
    } else {
        visual_order.to_vec()
    }
}

/// Logical index that `from` should be moved to so the state order matches
/// `visual_order`.
pub(crate) fn logical_move_target(visual_order: &[usize], from: usize, rtl: bool) -> usize {
    logical_order_from_visual(visual_order, rtl)
        .iter()
        .position(|k| *k == from)
        .unwrap_or(from)
}

/// State while the primary button is held on a tab.
#[derive(Clone, Debug)]
pub struct TabDragState {
    pub from: usize,
    pub start_x: f64,
    pub start_y: f64,
    pub pointer_x: f64,
    pub pointer_y: f64,
    pub dragging: bool,
    /// Pointer offset inside the dragged tab when the press started.
    pub grab_offset: f64,
    /// Geometry and animation data once the drag threshold has been passed.
    pub active: Option<TabMotion>,
}

/// Live layout/animation data for a tab drag.
#[derive(Clone, Debug)]
pub struct TabMotion {
    pub rtl: bool,
    pub origin_x: f64,
    pub widths: Vec<f64>,
    pub add_w: f64,
    pub tab_y: f64,
    pub add_y: f64,
    pub widgets: Vec<gtk::Widget>,
    /// Visual order of all tabs except the dragged one (never changes).
    pub others_visual: Vec<usize>,
    /// Compact centres of the other tabs (visual order), used for hit testing.
    pub others_centers: Vec<f64>,
    pub insert_index: usize,
    pub visual_order: Vec<usize>,
    /// Current animated x of each logical tab (ignored for the floating tab).
    pub cur_x: Vec<f64>,
    /// Target x of each logical tab's slot.
    pub target_x: Vec<f64>,
    pub cur_add_x: f64,
    pub target_add_x: f64,
    /// x of the floating dragged tab (follows the pointer).
    pub ghost_x: f64,
    pub ghost_min_x: f64,
    pub ghost_max_x: f64,
    /// Slot the dragged tab is settling into after release.
    pub ghost_target_x: f64,
    pub settling: bool,
    /// Logical index to move the dragged tab to on commit.
    pub to_index: usize,
}

/// Measure the tab widgets currently in `ui.tabs_box` and place them (and the
/// "+" button) for the settled, non-dragging state. Also handles RTL by
/// keeping the strip at the right edge when it is narrower than the viewport.
pub(crate) fn layout_static_tabs(ui: &Ui) {
    let mut widgets: Vec<gtk::Widget> = Vec::new();
    let mut child = ui.tabs_box.first_child();
    while let Some(w) = child {
        if w.has_css_class("tab") {
            widgets.push(w.clone());
        }
        child = w.next_sibling();
    }
    let n = widgets.len();
    if n == 0 {
        return;
    }
    let mut widths = Vec::with_capacity(n);
    let mut tab_h = 32.0f64;
    for w in &widgets {
        let (_, nat_w, _, _) = w.measure(Orientation::Horizontal, -1);
        let wpx = nat_w.max(48);
        let (_, nat_h, _, _) = w.measure(Orientation::Vertical, wpx);
        widths.push(wpx as f64);
        tab_h = tab_h.max(nat_h.max(32) as f64);
    }
    for (i, w) in widgets.iter().enumerate() {
        w.set_size_request(widths[i] as i32, tab_h as i32);
    }
    let (_, nat_aw, _, _) = ui.add_tab_btn.measure(Orientation::Horizontal, -1);
    let add_w = nat_aw.max(28) as f64;
    let (_, nat_ah, _, _) = ui
        .add_tab_btn
        .measure(Orientation::Vertical, add_w as i32);
    let add_h = nat_ah.max(28) as f64;
    ui.add_tab_btn
        .set_size_request(add_w as i32, add_h as i32);

    let rtl = ui.tabs_box.direction() == gtk::TextDirection::Rtl;
    let visual = base_visual_order(n, rtl);
    let layout = layout_strip(&visual, &widths, add_w, rtl);
    let strip_h = TAB_TOP + tab_h;

    // Make the strip at least as wide as the visible viewport so the
    // right-aligned RTL layout stays at the right edge; wider strips scroll.
    let page = ui.tabs_scroll.hadjustment().page_size().max(0.0);
    let total_req = layout.total_w.max(page);
    let offset = if rtl {
        (total_req - layout.total_w).max(0.0)
    } else {
        0.0
    };
    for (i, w) in widgets.iter().enumerate() {
        ui.tabs_box.move_(w, offset + layout.tab_x[i], TAB_TOP);
    }
    let add_y = ((TAB_TOP + tab_h - add_h) / 2.0).max(0.0);
    ui.tabs_box
        .move_(&ui.add_tab_btn, offset + layout.add_x, add_y);
    ui.tabs_box
        .set_size_request(total_req.ceil() as i32, strip_h.ceil() as i32);
}

impl App {
    /// Recompute the settled tab layout, e.g. after the title bar was resized.
    pub(crate) fn relayout_static_tabs(self: &Rc<Self>) {
        if self.tab_drag.borrow().is_some() {
            return;
        }
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        layout_static_tabs(&ui);
    }

    /// Primary button pressed at `(x, y)` in tab-strip coordinates. Returns
    /// true when the press is on a tab body and the strip should claim the
    /// pointer sequence (so the window doesn't start moving instead). Returns
    /// false for close buttons and anything outside the tabs.
    pub(crate) fn tab_press_at(self: &Rc<Self>, x: f64, y: f64) -> bool {
        if self.tab_drag.borrow().is_some() {
            return false;
        }
        let Some(ui) = self.ui.borrow().clone() else {
            return false;
        };
        let mut hit: Option<(usize, bool)> = None;
        let mut k = 0usize;
        let mut child = ui.tabs_box.first_child();
        while let Some(w) = child {
            if w.has_css_class("tab") {
                if let Some(b) = w.compute_bounds(&ui.tabs_box) {
                    let (bx, by, bw, bh) = (
                        b.x() as f64,
                        b.y() as f64,
                        b.width() as f64,
                        b.height() as f64,
                    );
                    if x >= bx && x <= bx + bw && y >= by && y <= by + bh {
                        let mut on_close = false;
                        let mut cc = w.first_child();
                        while let Some(cw) = cc {
                            if cw.has_css_class("tab-close") {
                                if let Some(cb) = cw.compute_bounds(&ui.tabs_box) {
                                    let (cx, cy, cw2, ch2) = (
                                        cb.x() as f64,
                                        cb.y() as f64,
                                        cb.width() as f64,
                                        cb.height() as f64,
                                    );
                                    if x >= cx && x <= cx + cw2 && y >= cy && y <= cy + ch2 {
                                        on_close = true;
                                    }
                                }
                            }
                            cc = cw.next_sibling();
                        }
                        hit = Some((k, on_close));
                    }
                }
                k += 1;
            }
            child = w.next_sibling();
        }
        let Some((idx, on_close)) = hit else {
            return false;
        };
        if on_close {
            // Let the close button handle its own click.
            return false;
        }
        *self.tab_drag.borrow_mut() = Some(TabDragState {
            from: idx,
            start_x: x,
            start_y: y,
            pointer_x: x,
            pointer_y: y,
            dragging: false,
            grab_offset: 0.0,
            active: None,
        });
        true
    }

    /// Pointer motion in window coordinates while a tab press may be active.
    pub(crate) fn tab_window_pointer_moved(self: &Rc<Self>, wx: f64, wy: f64) {
        if self.tab_drag.borrow().is_none() {
            return;
        }
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let Some(bounds) = ui.tabs_box.compute_bounds(&ui.window) else {
            return;
        };
        let lx = wx - bounds.x() as f64;
        let ly = wy - bounds.y() as f64;
        self.tab_pointer_moved(lx, ly);
    }

    /// Pointer motion in tab-strip coordinates.
    pub(crate) fn tab_pointer_moved(self: &Rc<Self>, x: f64, y: f64) {
        let (start_x, start_y, dragging) = {
            let mut b = self.tab_drag.borrow_mut();
            let Some(st) = b.as_mut() else {
                return;
            };
            // Once the button is released the tab settles on its own; pointer
            // movement during the short settle animation must not disturb it.
            if st.active.as_ref().map(|m| m.settling).unwrap_or(false) {
                return;
            }
            st.pointer_x = x;
            st.pointer_y = y;
            (st.start_x, st.start_y, st.dragging)
        };
        if !dragging {
            let (dx, dy) = (x - start_x, y - start_y);
            if dx * dx + dy * dy < DRAG_THRESHOLD * DRAG_THRESHOLD {
                return;
            }
            if !self.tab_begin_drag(x, y) {
                return;
            }
        }
        self.tab_update_drag_geometry();
    }

    /// Lift the pressed tab: capture the strip geometry, raise the dragged tab
    /// above its siblings and start the slide animation.
    fn tab_begin_drag(self: &Rc<Self>, pointer_x: f64, pointer_y: f64) -> bool {
        let Some(ui) = self.ui.borrow().clone() else {
            return false;
        };
        let Some((from, start_x)) = self
            .tab_drag
            .borrow()
            .as_ref()
            .map(|d| (d.from, d.start_x))
        else {
            return false;
        };
        // Children are in logical order in the settled state.
        let mut widgets: Vec<gtk::Widget> = Vec::new();
        let mut xs: Vec<f64> = Vec::new();
        let mut widths: Vec<f64> = Vec::new();
        let mut tab_y = TAB_TOP;
        let mut child = ui.tabs_box.first_child();
        while let Some(w) = child {
            if w.has_css_class("tab") {
                let Some(b) = w.compute_bounds(&ui.tabs_box) else {
                    return false;
                };
                if widgets.is_empty() {
                    tab_y = b.y() as f64;
                }
                widgets.push(w.clone());
                xs.push(b.x() as f64);
                widths.push(b.width() as f64);
            }
            child = w.next_sibling();
        }
        let n = widgets.len();
        if n == 0 || from >= n {
            return false;
        }
        let Some(add_b) = ui.add_tab_btn.compute_bounds(&ui.tabs_box) else {
            return false;
        };
        let add_w = add_b.width() as f64;
        let add_x = add_b.x() as f64;
        let add_y = add_b.y() as f64;
        let rtl = ui.tabs_box.direction() == gtk::TextDirection::Rtl;

        let origin_x = xs.iter().cloned().fold(add_x, f64::min);
        let base_visual = base_visual_order(n, rtl);
        let others_visual: Vec<usize> = base_visual.into_iter().filter(|i| *i != from).collect();
        let compact = layout_strip(&others_visual, &widths, add_w, rtl);
        let others_centers: Vec<f64> = others_visual
            .iter()
            .map(|&i| origin_x + compact.tab_x[i] + widths[i] / 2.0)
            .collect();

        // The tab follows the pointer from the point where it was grabbed.
        let grab_offset = start_x - xs[from];
        let raw_ghost = pointer_x - grab_offset;
        let tabs_left = origin_x + if rtl { add_w + ADD_GAP } else { 0.0 };
        let tabs_span = widths.iter().sum::<f64>() + GAP * (n as f64 - 1.0);
        let ghost_min_x = tabs_left;
        let ghost_max_x = (tabs_left + tabs_span - widths[from]).max(ghost_min_x);
        let ghost_x = raw_ghost.clamp(ghost_min_x, ghost_max_x);

        // Use the unclamped centre for hit testing: when the pointer is past
        // the first/last tab the floating tab is clamped to the strip edge,
        // but it must still be able to land in the first/last slot.
        let raw_center = raw_ghost + widths[from] / 2.0;
        let insert_index = insert_index_for(&others_centers, raw_center);
        let visual_order = visual_order_with(&others_visual, from, insert_index);
        let layout = layout_strip(&visual_order, &widths, add_w, rtl);
        let target_x: Vec<f64> = layout.tab_x.iter().map(|x| x + origin_x).collect();
        let target_add_x = layout.add_x + origin_x;
        let to_index = logical_move_target(&visual_order, from, rtl);

        // Move all other tabs to their current (un-animated) positions, then
        // raise the dragged tab above them at the pointer.
        for i in 0..n {
            if i != from {
                ui.tabs_box.move_(&widgets[i], xs[i], tab_y);
            }
        }
        let drag_w = widgets[from].clone();
        ui.tabs_box.remove(&drag_w);
        ui.tabs_box.put(&drag_w, ghost_x, tab_y);
        drag_w.add_css_class("dragging");

        let mut cur_x = xs.clone();
        cur_x[from] = target_x[from];
        let motion = TabMotion {
            rtl,
            origin_x,
            widths,
            add_w,
            tab_y,
            add_y,
            widgets,
            others_visual,
            others_centers,
            insert_index,
            visual_order,
            cur_x,
            target_x,
            cur_add_x: add_x,
            target_add_x,
            ghost_x,
            ghost_min_x,
            ghost_max_x,
            ghost_target_x: ghost_x,
            settling: false,
            to_index,
        };
        {
            let mut b = self.tab_drag.borrow_mut();
            let Some(st) = b.as_mut() else {
                return false;
            };
            st.dragging = true;
            st.grab_offset = grab_offset;
            st.pointer_x = pointer_x;
            st.pointer_y = pointer_y;
            st.active = Some(motion);
        }
        self.ensure_tab_anim();
        true
    }

    /// Recompute the floating tab position, insertion slot and target slots
    /// from the latest pointer position.
    fn tab_update_drag_geometry(self: &Rc<Self>) {
        let Some(ui) = self.ui.borrow().clone() else {
            return;
        };
        let mut b = self.tab_drag.borrow_mut();
        let Some(st) = b.as_mut() else {
            return;
        };
        if !st.dragging {
            return;
        }
        let from = st.from;
        let Some(m) = st.active.as_mut() else {
            return;
        };
        let raw_ghost = st.pointer_x - st.grab_offset;
        let ghost_x = raw_ghost.clamp(m.ghost_min_x, m.ghost_max_x);
        m.ghost_x = ghost_x;
        ui.tabs_box.move_(&m.widgets[from], ghost_x, m.tab_y);

        let center = raw_ghost + m.widths[from] / 2.0;
        let k = insert_index_for(&m.others_centers, center);
        if k != m.insert_index {
            m.insert_index = k;
            m.visual_order = visual_order_with(&m.others_visual, from, k);
            let layout = layout_strip(&m.visual_order, &m.widths, m.add_w, m.rtl);
            m.target_x = layout.tab_x.iter().map(|x| x + m.origin_x).collect();
            m.target_add_x = layout.add_x + m.origin_x;
            m.cur_x[from] = m.target_x[from];
            m.to_index = logical_move_target(&m.visual_order, from, m.rtl);
        }
    }

    /// Primary button released at `(x, y)` in tab-strip coordinates: a plain
    /// press switches tabs, a drag starts settling the tab into its new slot.
    pub(crate) fn tab_release_at(self: &Rc<Self>, x: f64, _y: f64) {
        let (from, dragging) = {
            let mut b = self.tab_drag.borrow_mut();
            let Some(st) = b.as_mut() else {
                return;
            };
            st.pointer_x = x;
            (st.from, st.dragging)
        };
        if !dragging {
            self.tab_drag.borrow_mut().take();
            self.switch_tab(from);
            return;
        }
        self.tab_update_drag_geometry();
        {
            let mut b = self.tab_drag.borrow_mut();
            let Some(st) = b.as_mut() else {
                return;
            };
            let from = st.from;
            let Some(m) = st.active.as_mut() else {
                return;
            };
            m.settling = true;
            m.ghost_target_x = m.target_x[from];
        }
        self.ensure_tab_anim();
    }

    /// Pointer sequence was cancelled (e.g. Escape or a grab change).
    pub(crate) fn tab_cancel_drag(self: &Rc<Self>) {
        let had = self.tab_drag.borrow_mut().take();
        if let Some(id) = self.tab_anim_id.borrow_mut().take() {
            id.remove();
        }
        if let Some(st) = had {
            if st.dragging {
                // Rebuild the strip in its original state.
                self.refresh_chrome();
            }
        }
    }

    fn ensure_tab_anim(self: &Rc<Self>) {
        if self.tab_anim_id.borrow().is_some() {
            return;
        }
        let app = self.clone();
        let mut last = std::time::Instant::now();
        let id = glib::timeout_add_local(Duration::from_millis(16), move || {
            let now = std::time::Instant::now();
            let dt = (now - last).as_secs_f64().clamp(0.001, 0.05);
            last = now;
            if app.tab_anim_step(dt) {
                glib::ControlFlow::Continue
            } else {
                glib::ControlFlow::Break
            }
        });
        *self.tab_anim_id.borrow_mut() = Some(id);
    }

    fn stop_tab_anim_id(&self) {
        *self.tab_anim_id.borrow_mut() = None;
    }

    /// One animation frame. Returns true while the animation should continue.
    fn tab_anim_step(self: &Rc<Self>, dt: f64) -> bool {
        let Some(ui) = self.ui.borrow().clone() else {
            self.tab_drag.borrow_mut().take();
            self.stop_tab_anim_id();
            return false;
        };
        let factor = 1.0 - (-dt / SLIDE_TAU).exp();
        let mut finalize: Option<(usize, usize, gtk::Widget)> = None;
        {
            let mut b = self.tab_drag.borrow_mut();
            let Some(st) = b.as_mut() else {
                self.stop_tab_anim_id();
                return false;
            };
            if !st.dragging {
                self.stop_tab_anim_id();
                return false;
            }
            let from = st.from;
            let Some(m) = st.active.as_mut() else {
                self.stop_tab_anim_id();
                return false;
            };
            let n = m.widgets.len();
            let mut all_done = true;
            for i in 0..n {
                if i == from {
                    continue;
                }
                let diff = m.target_x[i] - m.cur_x[i];
                if diff.abs() > SNAP_EPS {
                    m.cur_x[i] += diff * factor;
                    all_done = false;
                } else {
                    m.cur_x[i] = m.target_x[i];
                }
                ui.tabs_box.move_(&m.widgets[i], m.cur_x[i], m.tab_y);
            }
            let add_diff = m.target_add_x - m.cur_add_x;
            if add_diff.abs() > SNAP_EPS {
                m.cur_add_x += add_diff * factor;
                all_done = false;
            } else {
                m.cur_add_x = m.target_add_x;
            }
            ui.tabs_box.move_(&ui.add_tab_btn, m.cur_add_x, m.add_y);

            if m.settling {
                let gdiff = m.ghost_target_x - m.ghost_x;
                if gdiff.abs() > SNAP_EPS {
                    m.ghost_x += gdiff * factor;
                    all_done = false;
                } else {
                    m.ghost_x = m.ghost_target_x;
                }
                ui.tabs_box.move_(&m.widgets[from], m.ghost_x, m.tab_y);
                if all_done && gdiff.abs() <= SNAP_EPS {
                    finalize = Some((from, m.to_index, m.widgets[from].clone()));
                }
            }
        }
        if let Some((from, to, drag_w)) = finalize {
            drag_w.remove_css_class("dragging");
            self.tab_drag.borrow_mut().take();
            self.stop_tab_anim_id();
            if to != from {
                self.move_tab(from, to);
            } else {
                self.refresh_chrome();
            }
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_ltr_and_rtl() {
        let widths = [100.0, 80.0, 60.0];
        let ltr = layout_strip(&[0, 1, 2], &widths, 30.0, false);
        assert_eq!(ltr.tab_x, vec![0.0, 102.0, 184.0]);
        assert_eq!(ltr.add_x, 184.0 + 60.0 + 2.0 + 2.0);
        assert_eq!(ltr.total_w, ltr.add_x + 30.0);

        // RTL: + sits at the far left, tab 0 is rightmost.
        let rtl = layout_strip(&[2, 1, 0], &widths, 30.0, true);
        assert_eq!(rtl.add_x, 0.0);
        assert_eq!(rtl.tab_x[2], 30.0 + 2.0);
        assert_eq!(rtl.tab_x[1], 32.0 + 60.0 + 2.0);
        assert_eq!(rtl.tab_x[0], 94.0 + 80.0 + 2.0);
        assert_eq!(rtl.total_w, rtl.tab_x[0] + 100.0);
    }

    #[test]
    fn drag_insertion_ltr() {
        let widths = [100.0, 100.0, 100.0];
        let add_w = 30.0;
        // Compacting the other tabs [0, 1] while tab 2 is dragged.
        let compact = layout_strip(&[0, 1], &widths, add_w, false);
        let centers: Vec<f64> = [0usize, 1]
            .iter()
            .map(|&i| compact.tab_x[i] + widths[i] / 2.0)
            .collect();
        assert_eq!(centers, vec![50.0, 152.0]);
        assert_eq!(insert_index_for(&centers, 20.0), 0);
        assert_eq!(insert_index_for(&centers, 90.0), 1);
        assert_eq!(insert_index_for(&centers, 200.0), 2);

        let order = visual_order_with(&[0, 1], 2, 0);
        assert_eq!(order, vec![2, 0, 1]);
        assert_eq!(logical_order_from_visual(&order, false), vec![2, 0, 1]);
        assert_eq!(logical_move_target(&order, 2, false), 0);
        // Dropping the dragged tab where it already is changes nothing.
        let same = visual_order_with(&[0, 1], 2, 2);
        assert_eq!(logical_move_target(&same, 2, false), 2);
    }

    #[test]
    fn drag_insertion_rtl() {
        let widths = [100.0, 100.0, 100.0];
        let add_w = 30.0;
        // RTL visual order: [2, 1, 0]; drag tab 2 (leftmost on screen).
        let others = vec![1usize, 0];
        let compact = layout_strip(&others, &widths, add_w, true);
        let centers: Vec<f64> = others
            .iter()
            .map(|&i| compact.tab_x[i] + widths[i] / 2.0)
            .collect();
        // Tab 1 is nearer the + button (left), tab 0 is rightmost.
        assert!(centers[0] < centers[1], "{centers:?}");

        // Dropping at the far left (before tab 1) keeps tab 2 leftmost.
        let order_left = visual_order_with(&others, 2, 0);
        assert_eq!(order_left, vec![2, 1, 0]);
        assert_eq!(logical_order_from_visual(&order_left, true), vec![0, 1, 2]);
        assert_eq!(logical_move_target(&order_left, 2, true), 2);

        // Dropping at the far right makes tab 2 rightmost on screen, which is
        // logical index 0 in RTL.
        let order_right = visual_order_with(&others, 2, 2);
        assert_eq!(order_right, vec![1, 0, 2]);
        assert_eq!(logical_order_from_visual(&order_right, true), vec![2, 0, 1]);
        assert_eq!(logical_move_target(&order_right, 2, true), 0);
    }
}
