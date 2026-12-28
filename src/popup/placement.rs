//! Taskbar-aware placement (`NativeMethods.cs` PositionWindowAboveTaskbar, PopupWindow sub-popup/slide).

use crate::config::{PositionMetrics, PopupView};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

/// The monitor under the click: full and work rectangles (px), DPI scale and taskbar state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorGeo {
    pub monitor: IRect,
    pub work: IRect,
    pub scale: f32,
    pub auto_hide: bool,
    /// `ABM_GETTASKBARPOS` edge, used when the work area equals the monitor.
    pub appbar_edge: Edge,
}

impl MonitorGeo {
    pub fn work_equals_monitor(&self) -> bool {
        self.work == self.monitor
    }

    /// Edge the work area is cut from (AppBar edge when nothing is cut).
    pub fn taskbar_edge(&self) -> Edge {
        let (w, m) = (self.work, self.monitor);
        if self.work_equals_monitor() {
            self.appbar_edge
        } else if w.top > m.top {
            Edge::Top
        } else if w.bottom < m.bottom {
            Edge::Bottom
        } else if w.left > m.left {
            Edge::Left
        } else {
            Edge::Right
        }
    }

    /// Edge with a visible (non-hidden) taskbar cutting the work area, if any.
    pub fn cut_edge(&self) -> Option<Edge> {
        (!self.work_equals_monitor()).then(|| self.taskbar_edge())
    }

    fn px(&self, dip: u32) -> i32 {
        (dip as f32 * self.scale).round() as i32
    }
}

pub fn cursor_on_taskbar(cursor: (i32, i32), g: &MonitorGeo, edge: Edge) -> bool {
    match edge {
        Edge::Top => cursor.1 < g.work.top,
        Edge::Bottom => cursor.1 >= g.work.bottom,
        Edge::Left => cursor.0 < g.work.left,
        Edge::Right => cursor.0 >= g.work.right,
    }
}

/// AppGroup's IsLaunchedFromTaskbar: auto-hide counts as taskbar; side bars use a 60 px band.
pub fn launched_from_taskbar(cursor: (i32, i32), g: &MonitorGeo, v: &PopupView) -> bool {
    let (w, m, band) = (g.work, g.monitor, v.taskbar_thickness as i32);
    if g.work_equals_monitor() {
        return g.auto_hide;
    }
    if w.bottom < m.bottom {
        cursor.1 >= w.bottom && cursor.1 <= m.bottom
    } else if w.top > m.top {
        cursor.1 < w.top + band
    } else if w.left > m.left {
        cursor.0 < w.left + band
    } else {
        cursor.0 > w.right - band
    }
}

fn spacing(cursor: (i32, i32), g: &MonitorGeo, edge: Edge, p: &PositionMetrics) -> i32 {
    if g.auto_hide {
        let dip = if cursor_on_taskbar(cursor, g, edge) { p.spacing_autohide } else { p.spacing_autohide_alt };
        return g.px(dip);
    }
    g.px(if edge == Edge::Top { p.spacing_top } else { p.spacing })
}

/// Top-left of a `size` popup for a click at `cursor`.
pub fn place(cursor: (i32, i32), size: (i32, i32), g: &MonitorGeo, p: &PositionMetrics) -> (i32, i32) {
    let (w, h) = size;
    let edge = g.taskbar_edge();
    let gap = spacing(cursor, g, edge, p);
    let work = g.work;
    let clamp_y = |y: i32| y.max(work.top + gap).min(work.bottom - h - gap);
    let (mut x, y) = match edge {
        Edge::Top | Edge::Bottom if cursor_on_taskbar(cursor, g, edge) => {
            let y = if edge == Edge::Top { work.top + gap } else { work.bottom - h - gap };
            (cursor.0 - w / 2, y)
        }
        Edge::Top | Edge::Bottom => (cursor.0 - w / 2, (cursor.1 - h - gap).max(work.top + gap)),
        Edge::Left => (work.left + gap, clamp_y(cursor.1 - h / 2)),
        Edge::Right => (work.right - w - gap, clamp_y(cursor.1 - h / 2)),
    };
    x = x.min(work.right - w).max(work.left);
    (x, y)
}

/// The middle of the work area (popups opened by a shortcut key).
pub fn place_centered((w, h): (i32, i32), g: &MonitorGeo) -> (i32, i32) {
    let work = g.work;
    let x = work.left + (work.right - work.left - w) / 2;
    let y = work.top + (work.bottom - work.top - h) / 2;
    (x.max(work.left), y.max(work.top))
}

/// Sub-popup next to the click, `sub_popup_offset` px away from the taskbar side, clamped to the work area.
pub fn place_sub(cursor: (i32, i32), size: (i32, i32), g: &MonitorGeo, p: &PositionMetrics) -> (i32, i32) {
    let ((w, h), off, work) = (size, p.sub_popup_offset as i32, g.work);
    let (cx, cy) = cursor;
    let (x, y) = match g.cut_edge() {
        Some(Edge::Left) => (if cx + off + w > work.right { cx - w - off } else { cx + off }, cy - h / 2),
        Some(Edge::Right) => (if cx - w - off < work.left { cx + off } else { cx - w - off }, cy - h / 2),
        Some(Edge::Top) => (cx - w / 2, (cy + off).min(work.bottom - h)),
        _ => (cx - w / 2, (cy - h - off).max(work.top)),
    };
    (x.min(work.right - w).max(work.left), y.min(work.bottom - h).max(work.top))
}

/// Where the slide-in starts (and slide-out ends): one window size beyond the final spot, away from the work area.
pub fn slide_origin(fin: (i32, i32), size: (i32, i32), g: &MonitorGeo, v: &PopupView) -> (i32, i32) {
    let extra = v.slide_extra_offset as i32;
    match g.cut_edge() {
        Some(Edge::Left) => (fin.0 - size.0, fin.1),
        Some(Edge::Right) => (fin.0 + size.0, fin.1),
        Some(Edge::Top) => (fin.0, fin.1 - size.1),
        _ => (fin.0, fin.1 + size.1 + extra),
    }
}

/// Content entrance translate: (horizontal?, start offset in DIPs). Not-from-taskbar root popups rise from below.
pub fn content_slide(g: &MonitorGeo, from_taskbar_or_sub: bool, distance: f32) -> (bool, f32) {
    if !from_taskbar_or_sub {
        return (false, distance);
    }
    match g.cut_edge() {
        Some(Edge::Left) => (true, -distance),
        Some(Edge::Right) => (true, distance),
        Some(Edge::Top) => (false, -distance),
        _ => (false, distance),
    }
}
