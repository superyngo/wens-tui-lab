//! Toast (`toast.md`): short notices stacked in the bottom-right corner of the work area.
//! They never take focus, keys never reach them, and they sit above content but below every
//! overlay. Info and warning expire; an error stays until it is clicked.

use ratatui::layout::Rect;

use crate::geom::{text_width, truncate_to_width};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warning,
    Error,
}

/// Ticks are 100 ms (`main.rs`).
pub const INFO_TICKS: u16 = 30;
pub const WARNING_TICKS: u16 = 50;
pub const MAX_VISIBLE: usize = 3;
pub const MAX_WIDTH: u16 = 40;
/// Narrower than this and no toast is drawn (they stay queued).
pub const MIN_WIDTH: u16 = 12;
pub const MAX_LINES: usize = 2;
/// Columns kept free between the stack and the right edge.
pub const MARGIN: u16 = 1;

impl Level {
    /// `None`: sticky until dismissed.
    pub fn ticks(self) -> Option<u16> {
        match self {
            Level::Info => Some(INFO_TICKS),
            Level::Warning => Some(WARNING_TICKS),
            Level::Error => None,
        }
    }

    /// The level is readable without color.
    pub fn glyph(self) -> &'static str {
        match self {
            Level::Info => "i",
            Level::Warning => "!",
            Level::Error => "✗",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub level: Level,
    pub text: String,
    pub ticks_left: Option<u16>,
}

/// Oldest first; the newest is drawn nearest the corner.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Toasts {
    pub items: Vec<Toast>,
    next_id: u64,
}

impl Toasts {
    pub fn push(&mut self, level: Level, text: impl Into<String>) -> u64 {
        self.next_id += 1;
        self.items.push(Toast {
            id: self.next_id,
            level,
            text: text.into(),
            ticks_left: level.ticks(),
        });
        if self.items.len() > MAX_VISIBLE {
            // Over the cap the oldest goes, but an unread error outlives older notices.
            let at = self
                .items
                .iter()
                .position(|t| t.level != Level::Error)
                .unwrap_or(0);
            self.items.remove(at);
        }
        self.next_id
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|t| t.id != id);
    }

    /// The keyboard path to dismissal (contracts C5): the newest goes first.
    pub fn dismiss_newest(&mut self) {
        self.items.pop();
    }

    /// Count down every timed toast except the one under the pointer (reading pauses it).
    pub fn tick(&mut self, hovered: Option<u64>) {
        for t in &mut self.items {
            if Some(t.id) != hovered
                && let Some(left) = &mut t.ticks_left
            {
                *left = left.saturating_sub(1);
            }
        }
        self.items.retain(|t| t.ticks_left != Some(0));
    }

    /// Ticks are only needed while a timed toast is counting down.
    pub fn wants_tick(&self) -> bool {
        self.items.iter().any(|t| t.ticks_left.is_some())
    }
}

/// The toast's text lines inside `width` columns: wrapped by display width, at most
/// `MAX_LINES`, the last one ending in `…` when the text is longer.
pub fn wrap(text: &str, width: u16) -> Vec<String> {
    let width = usize::from(width);
    if width == 0 {
        return vec![];
    }
    let mut lines = vec![String::new()];
    let mut used = 0;
    for ch in text.chars() {
        let w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + w > width {
            lines.push(String::new());
            used = 0;
        }
        lines.last_mut().unwrap().push(ch);
        used += w;
    }
    if lines.len() > MAX_LINES {
        let rest: String = lines[MAX_LINES - 1..].concat();
        lines.truncate(MAX_LINES - 1);
        // A line breaks only when the next glyph overflows, so `rest` never fits: it gets `…`.
        lines.push(truncate_to_width(&rest, width as u16));
    }
    lines
}

/// The text a toast shows: its level glyph, then the message.
pub fn label(t: &Toast) -> String {
    format!("{} {}", t.level.glyph(), t.text)
}

/// Rects for the toasts that fit in `area`, newest at the bottom-right, older ones stacked
/// above it. A toast that would not fit whole is not drawn, nor is anything older.
pub fn layout(toasts: &Toasts, area: Rect) -> Vec<(u64, Rect)> {
    let max_w = MAX_WIDTH.min(area.width.saturating_sub(MARGIN));
    if max_w < MIN_WIDTH {
        return vec![];
    }
    let mut bottom = area.bottom();
    let mut out = vec![];
    for t in toasts.items.iter().rev() {
        // Border 2 + padding 2 around the text.
        let w = (text_width(&label(t)) + 4).clamp(MIN_WIDTH, max_w);
        let h = wrap(&label(t), w - 4).len() as u16 + 2;
        if bottom < area.y + h {
            break;
        }
        bottom -= h;
        let x = area.right() - MARGIN - w;
        out.push((t.id, Rect::new(x, bottom, w, h)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fourth_toast_drops_the_oldest_but_not_an_error() {
        let mut t = Toasts::default();
        t.push(Level::Error, "e");
        t.push(Level::Info, "a");
        t.push(Level::Info, "b");
        t.push(Level::Info, "c");
        let texts: Vec<&str> = t.items.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(texts, vec!["e", "b", "c"]);
    }

    #[test]
    fn info_and_warning_expire_on_time_and_an_error_never_does() {
        let mut t = Toasts::default();
        t.push(Level::Info, "i");
        t.push(Level::Warning, "w");
        t.push(Level::Error, "e");
        for _ in 0..INFO_TICKS - 1 {
            t.tick(None);
        }
        assert_eq!(t.items.len(), 3);
        t.tick(None);
        assert_eq!(t.items.len(), 2, "info gone after {INFO_TICKS} ticks");
        for _ in INFO_TICKS..WARNING_TICKS {
            t.tick(None);
        }
        assert_eq!(t.items.len(), 1);
        assert_eq!(t.items[0].level, Level::Error);
        assert!(!t.wants_tick(), "only a sticky toast is left");
        for _ in 0..1000 {
            t.tick(None);
        }
        assert_eq!(t.items.len(), 1);
    }

    #[test]
    fn the_hovered_toast_does_not_count_down() {
        let mut t = Toasts::default();
        let id = t.push(Level::Info, "read me");
        for _ in 0..INFO_TICKS * 2 {
            t.tick(Some(id));
        }
        assert_eq!(t.items[0].ticks_left, Some(INFO_TICKS));
    }

    #[test]
    fn newest_sits_in_the_corner_and_older_ones_stack_above() {
        let mut t = Toasts::default();
        let a = t.push(Level::Info, "first");
        let b = t.push(Level::Info, "second");
        let area = Rect::new(0, 0, 80, 23);
        let rects = layout(&t, area);
        assert_eq!(rects[0].0, b);
        assert_eq!(rects[0].1.bottom(), 23);
        assert_eq!(rects[0].1.right(), 80 - MARGIN);
        assert_eq!(rects[1].0, a);
        assert_eq!(rects[1].1.bottom(), rects[0].1.y);
    }

    #[test]
    fn a_short_area_draws_only_the_newest_that_fit_whole() {
        let mut t = Toasts::default();
        t.push(Level::Info, "one");
        let newest = t.push(Level::Info, "two");
        let rects = layout(&t, Rect::new(0, 0, 80, 4));
        assert_eq!(rects.len(), 1);
        assert_eq!(rects[0].0, newest);
        assert!(layout(&t, Rect::new(0, 0, 80, 2)).is_empty());
    }

    #[test]
    fn a_narrow_area_draws_none_and_width_never_exceeds_the_cap() {
        let mut t = Toasts::default();
        t.push(Level::Warning, "x".repeat(200));
        assert!(layout(&t, Rect::new(0, 0, MIN_WIDTH, 20)).is_empty());
        let rects = layout(&t, Rect::new(0, 0, 200, 20));
        assert_eq!(rects[0].1.width, MAX_WIDTH);
        assert_eq!(rects[0].1.height, MAX_LINES as u16 + 2);
    }

    #[test]
    fn wrap_caps_lines_ends_in_an_ellipsis_and_keeps_wide_glyphs_whole() {
        let lines = wrap("abcdefghij", 4);
        assert_eq!(lines, vec!["abcd".to_string(), "efg…".to_string()]);
        assert_eq!(wrap("abcdefgh", 4), vec!["abcd", "efgh"]);
        let wide = wrap("說明說明說明", 5);
        for line in &wide {
            assert!(text_width(line) <= 5, "{line:?}");
        }
        assert_eq!(wide[0], "說明");
        assert!(wide[1].ends_with('…'));
    }
}
