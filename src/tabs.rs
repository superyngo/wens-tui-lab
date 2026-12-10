//! Tabs (`tabs.md`): one row of titles, one active. When the titles overflow, the row scrolls
//! between `‹` / `›` markers and the active tab is always in view. Layout is a pure function
//! of (titles, active, remembered first tab, width); the remembered first tab only moves when
//! the active tab would leave the view (`ui.sticky-cursor`).

use crate::geom::text_width;

pub const TITLES: [&str; 7] = [
    "overview",
    "設定 settings",
    "logs",
    "permissions",
    "network",
    "ＷＩＤＥ 寬字",
    "about",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TabsState {
    pub active: usize,
    /// First tab shown when the row overflows.
    pub first: usize,
}

/// A title as drawn: one space of padding each side.
pub fn label(title: &str) -> String {
    format!(" {title} ")
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Layout {
    /// (tab index, x offset from the row start, width); the last one may be truncated.
    pub tabs: Vec<(usize, u16, u16)>,
    /// More tabs to the left / right; each marker takes one column at its edge.
    pub left: bool,
    pub right: bool,
    /// First tab shown; store it back so the view stays put.
    pub first: usize,
}

pub fn layout(titles: &[&str], active: usize, first: usize, width: u16) -> Layout {
    let widths: Vec<u16> = titles.iter().map(|t| text_width(&label(t))).collect();
    if titles.is_empty() || width == 0 {
        return Layout::default();
    }
    let active = active.min(titles.len() - 1);
    let total: u16 = widths.iter().sum();
    if total <= width {
        let mut x = 0;
        let tabs = widths
            .iter()
            .enumerate()
            .map(|(i, &w)| {
                let at = x;
                x += w;
                (i, at, w)
            })
            .collect();
        return Layout {
            tabs,
            first: 0,
            ..Layout::default()
        };
    }
    // Overflow: one column each side is kept for the markers.
    let avail = width.saturating_sub(2);
    let mut first = first.min(active);
    while first < active && widths[first..=active].iter().sum::<u16>() > avail {
        first += 1;
    }
    let mut tabs = vec![];
    let mut x = 0u16;
    let mut last = first;
    for (i, &w) in widths.iter().enumerate().skip(first) {
        if x >= avail {
            break;
        }
        let shown = w.min(avail - x);
        // A partly shown tab only at the end, and only when it is not the active one.
        if shown < w && i != first && i != active {
            break;
        }
        tabs.push((i, 1 + x, shown));
        x += shown;
        last = i;
    }
    Layout {
        tabs,
        left: first > 0,
        right: last + 1 < titles.len(),
        first,
    }
}

impl TabsState {
    /// ← → and the markers: clamped at the ends.
    pub fn step(&mut self, delta: isize, len: usize) {
        if len == 0 {
            return;
        }
        self.active = (self.active as isize + delta).clamp(0, len as isize - 1) as usize;
    }

    /// 1–9: jump to tab `n` (1-based) when it exists.
    pub fn jump(&mut self, n: usize, len: usize) {
        if (1..=len).contains(&n) {
            self.active = n - 1;
        }
    }

    /// After a change, remember the first tab the last frame's width would show.
    pub fn follow(&mut self, titles: &[&str], width: u16) {
        self.first = layout(titles, self.active, self.first, width).first;
    }
}
