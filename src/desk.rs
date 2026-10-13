//! Desktop mode: overlapping windows in z-order, moved and resized against a hidden snap grid.
//! Pure data + pure geometry.

use ratatui::layout::Rect;

use crate::geom::clamp_into;

pub type WinId = u32;

pub const MIN_W: u16 = 16;
pub const MIN_H: u16 = 5;
/// Hidden grid: the desk is divided into this many columns / rows; edges snap to the lines.
pub const GRID_COLS: u16 = 12;
pub const GRID_ROWS: u16 = 6;
/// Distance in cells within which an edge snaps to a grid line.
pub const SNAP: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinState {
    Normal,
    Minimized,
    Maximized { restore: Rect },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    pub id: WinId,
    pub title: String,
    /// Absolute screen rect; render clamps it into the current desk area.
    pub rect: Rect,
    pub state: WinState,
}

/// Which borders a resize handle moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinButton {
    Minimize,
    Maximize,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Desk {
    /// Z-order: index 0 is the bottom, the last window is on top.
    pub windows: Vec<Window>,
    pub focus: Option<WinId>,
    pub next_id: WinId,
}

impl Desk {
    pub fn demo() -> Self {
        let mk = |id, title: &str, rect| Window {
            id,
            title: title.into(),
            rect,
            state: WinState::Normal,
        };
        Self {
            windows: vec![
                mk(1, "notes", Rect::new(3, 2, 34, 12)),
                mk(2, "ＷＩＤＥ viewer", Rect::new(22, 6, 38, 12)),
                mk(3, "settings", Rect::new(46, 3, 30, 10)),
            ],
            focus: Some(3),
            next_id: 4,
        }
    }

    pub fn get(&self, id: WinId) -> Option<&Window> {
        self.windows.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: WinId) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// Bring to the top of the z-order and focus (un-minimizing it).
    pub fn raise(&mut self, id: WinId) {
        if let Some(i) = self.windows.iter().position(|w| w.id == id) {
            let mut w = self.windows.remove(i);
            if w.state == WinState::Minimized {
                w.state = WinState::Normal;
            }
            self.windows.push(w);
            self.focus = Some(id);
        }
    }

    /// Topmost visible window; focus falls back to it when the focused one goes away.
    pub fn top_visible(&self) -> Option<WinId> {
        self.windows
            .iter()
            .rev()
            .find(|w| w.state != WinState::Minimized)
            .map(|w| w.id)
    }

    pub fn minimize(&mut self, id: WinId) {
        if let Some(w) = self.get_mut(id) {
            w.state = WinState::Minimized;
        }
        if self.focus == Some(id) {
            self.focus = self.top_visible();
        }
    }

    pub fn toggle_maximize(&mut self, id: WinId, desk: Rect) {
        if let Some(w) = self.get_mut(id) {
            match w.state {
                WinState::Maximized { restore } => {
                    w.state = WinState::Normal;
                    w.rect = restore;
                }
                _ => {
                    w.state = WinState::Maximized { restore: w.rect };
                    w.rect = desk;
                }
            }
        }
        self.raise(id);
    }

    pub fn close(&mut self, id: WinId) {
        self.windows.retain(|w| w.id != id);
        if self.focus == Some(id) {
            self.focus = self.top_visible();
        }
    }

    pub fn open(&mut self, desk: Rect) -> WinId {
        let id = self.next_id;
        self.next_id += 1;
        let n = self.windows.len() as u16;
        let want = Rect::new(desk.x + 2 + 3 * (n % 6), desk.y + 1 + 2 * (n % 6), 32, 10);
        self.windows.push(Window {
            id,
            title: format!("window #{id}"),
            rect: fit(want, desk),
            state: WinState::Normal,
        });
        self.focus = Some(id);
        id
    }

    /// Arrange visible windows in a grid (Windows "tile windows").
    pub fn tile_all(&mut self, desk: Rect) {
        let ids: Vec<WinId> = self
            .windows
            .iter()
            .filter(|w| w.state != WinState::Minimized)
            .map(|w| w.id)
            .collect();
        let n = ids.len() as u16;
        if n == 0 {
            return;
        }
        let cols = (1..=n).find(|c| c * c >= n).unwrap_or(1);
        let rows = n.div_ceil(cols);
        for (i, id) in ids.into_iter().enumerate() {
            let (c, r) = (i as u16 % cols, i as u16 / cols);
            let x0 = desk.x + desk.width * c / cols;
            let x1 = desk.x + desk.width * (c + 1) / cols;
            let y0 = desk.y + desk.height * r / rows;
            let y1 = desk.y + desk.height * (r + 1) / rows;
            if let Some(w) = self.get_mut(id) {
                w.state = WinState::Normal;
                w.rect = Rect::new(x0, y0, x1 - x0, y1 - y0);
            }
        }
    }

    /// Restack visible windows diagonally at their current sizes.
    pub fn cascade(&mut self, desk: Rect) {
        let visible = self
            .windows
            .iter_mut()
            .filter(|w| w.state != WinState::Minimized);
        for (step, w) in visible.enumerate() {
            let step = (step % 8) as u16;
            w.state = WinState::Normal;
            let want = Rect::new(
                desk.x + 2 + 3 * step,
                desk.y + 1 + 2 * step,
                w.rect.width,
                w.rect.height,
            );
            w.rect = fit(want, desk);
        }
    }
}

/// Keep a window inside the desk: shrink to the desk, enforce minimums when they fit, shift in.
pub fn fit(want: Rect, desk: Rect) -> Rect {
    let w = want.width.max(MIN_W.min(desk.width));
    let h = want.height.max(MIN_H.min(desk.height));
    clamp_into(Rect::new(want.x, want.y, w, h), desk)
}

/// Grid line positions along one axis, absolute.
pub fn grid_lines(origin: u16, extent: u16, divisions: u16) -> Vec<u16> {
    (0..=divisions)
        .map(|i| origin + (u32::from(extent) * u32::from(i) / u32::from(divisions)) as u16)
        .collect()
}

/// Snap `v` to the nearest line within `SNAP` cells; otherwise unchanged.
pub fn snap(v: u16, lines: &[u16]) -> u16 {
    lines
        .iter()
        .copied()
        .filter(|l| l.abs_diff(v) <= SNAP)
        .min_by_key(|l| l.abs_diff(v))
        .unwrap_or(v)
}

/// Move: the grab offset keeps the cell under the pointer fixed. The left edge snaps to a grid
/// line; if it doesn't, the right edge may.
pub fn moved(original: Rect, grab: (u16, u16), pointer: (u16, u16), desk: Rect) -> Rect {
    let x = pointer.0.saturating_sub(grab.0);
    let y = pointer.1.saturating_sub(grab.1);
    let xs = grid_lines(desk.x, desk.width, GRID_COLS);
    let ys = grid_lines(desk.y, desk.height, GRID_ROWS);
    let sx = snap(x, &xs);
    let x = if sx != x {
        sx
    } else {
        snap(x + original.width, &xs).saturating_sub(original.width)
    };
    let sy = snap(y, &ys);
    let y = if sy != y {
        sy
    } else {
        snap(y + original.height, &ys).saturating_sub(original.height)
    };
    clamp_into(Rect::new(x, y, original.width, original.height), desk)
}

/// Resize: the moving edges follow the pointer, snap to the grid, and stop at the minimum size
/// and at the desk border. Opposite edges stay fixed.
pub fn resized(original: Rect, edges: Edges, pointer: (u16, u16), desk: Rect) -> Rect {
    let xs = grid_lines(desk.x, desk.width, GRID_COLS);
    let ys = grid_lines(desk.y, desk.height, GRID_ROWS);
    let (mut l, mut t, mut r, mut b) =
        (original.x, original.y, original.right(), original.bottom());
    if edges.left {
        l = snap(pointer.0, &xs).clamp(desk.x, r.saturating_sub(MIN_W).max(desk.x));
    }
    if edges.right {
        r = snap(pointer.0 + 1, &xs).clamp((l + MIN_W).min(desk.right()), desk.right());
    }
    if edges.top {
        t = snap(pointer.1, &ys).clamp(desk.y, b.saturating_sub(MIN_H).max(desk.y));
    }
    if edges.bottom {
        b = snap(pointer.1 + 1, &ys).clamp((t + MIN_H).min(desk.bottom()), desk.bottom());
    }
    Rect::new(l, t, r.saturating_sub(l), b.saturating_sub(t))
}

/// Edge snapping while moving (Aero snap): pointer on the left/right desk edge → that half;
/// on the top edge → the whole desk.
pub fn snap_zone(pointer: (u16, u16), desk: Rect) -> Option<Rect> {
    let half = desk.width / 2;
    if pointer.1 == desk.y {
        Some(desk)
    } else if pointer.0 == desk.x {
        Some(Rect::new(desk.x, desk.y, half, desk.height))
    } else if pointer.0 + 1 >= desk.right() {
        Some(Rect::new(
            desk.x + half,
            desk.y,
            desk.width - half,
            desk.height,
        ))
    } else {
        None
    }
}

/// Resize handles of a window frame: left/right columns, bottom row, and the four corners.
/// The top row is the title bar (move), except its two corner cells.
pub fn handles(frame: Rect) -> Vec<(Rect, Edges)> {
    if frame.width < 3 || frame.height < 3 {
        return Vec::new();
    }
    let (x, y, r, b) = (frame.x, frame.y, frame.right() - 1, frame.bottom() - 1);
    let h = frame.height - 2;
    let e = |left, right, top, bottom| Edges {
        left,
        right,
        top,
        bottom,
    };
    vec![
        (Rect::new(x, y + 1, 1, h), e(true, false, false, false)),
        (Rect::new(r, y + 1, 1, h), e(false, true, false, false)),
        (
            Rect::new(x + 1, b, frame.width - 2, 1),
            e(false, false, false, true),
        ),
        (Rect::new(x, y, 1, 1), e(true, false, true, false)),
        (Rect::new(r, y, 1, 1), e(false, true, true, false)),
        (Rect::new(x, b, 1, 1), e(true, false, false, true)),
        (Rect::new(r, b, 1, 1), e(false, true, false, true)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: Rect = Rect {
        x: 0,
        y: 0,
        width: 96,
        height: 30,
    };

    #[test]
    fn raise_moves_to_top_and_unminimizes() {
        let mut d = Desk::demo();
        d.minimize(1);
        assert_eq!(d.focus, Some(3));
        d.raise(1);
        assert_eq!(d.windows.last().unwrap().id, 1);
        assert_eq!(d.get(1).unwrap().state, WinState::Normal);
        d.close(1);
        assert_eq!(d.focus, Some(3));
    }

    #[test]
    fn move_snaps_left_edge_to_grid_and_stays_inside() {
        let w = Rect::new(10, 5, 20, 8);
        // Grid columns every 8 cells: x = 17 → 16.
        assert_eq!(moved(w, (0, 0), (17, 5), DESK).x, 16);
        // Not near a line on the left, but the right edge (x + 20) is: 45 + 20 = 65 → 64.
        assert_eq!(moved(w, (0, 0), (45, 5), DESK).x, 44);
        let far = moved(w, (0, 0), (500, 500), DESK);
        assert_eq!((far.right(), far.bottom()), (DESK.right(), DESK.bottom()));
    }

    #[test]
    fn resize_respects_minimum_and_desk() {
        let w = Rect::new(10, 5, 20, 8);
        let right = Edges {
            right: true,
            ..Edges::default()
        };
        assert_eq!(resized(w, right, (0, 5), DESK).width, MIN_W);
        assert_eq!(resized(w, right, (200, 5), DESK).right(), DESK.right());
        let tl = Edges {
            left: true,
            top: true,
            ..Edges::default()
        };
        let r = resized(w, tl, (31, 12), DESK);
        assert_eq!(
            (r.right(), r.bottom()),
            (w.right(), w.bottom()),
            "opposite edges fixed"
        );
        assert_eq!((r.width, r.height), (MIN_W, MIN_H));
        let r = resized(w, tl, (0, 0), DESK);
        assert_eq!((r.x, r.y), (0, 0));
    }

    #[test]
    fn tiny_desk_never_panics() {
        for desk in [
            Rect::new(0, 0, 0, 0),
            Rect::new(0, 0, 3, 2),
            Rect::new(0, 0, 10, 4),
        ] {
            let w = fit(Rect::new(5, 5, 40, 20), desk);
            assert!(w.right() <= desk.right() && w.bottom() <= desk.bottom());
            let _ = moved(w, (1, 1), (9, 9), desk);
            let _ = resized(
                w,
                Edges {
                    left: true,
                    top: true,
                    right: false,
                    bottom: false,
                },
                (0, 0),
                desk,
            );
            let _ = handles(w);
            let mut d = Desk::demo();
            d.tile_all(desk);
            d.cascade(desk);
        }
    }

    #[test]
    fn edge_snap_zones() {
        assert_eq!(snap_zone((0, 10), DESK), Some(Rect::new(0, 0, 48, 30)));
        assert_eq!(snap_zone((95, 10), DESK), Some(Rect::new(48, 0, 48, 30)));
        assert_eq!(snap_zone((40, 0), DESK), Some(DESK));
        assert_eq!(snap_zone((40, 10), DESK), None);
    }
}
