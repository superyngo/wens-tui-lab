//! Tooltip (`tooltip.md`): a one-line hover popup for the mouse, or the focused control's
//! help shown in the status bar for the keyboard. The popup never takes focus and is never
//! in the hit map, so it never blocks a click; it disappears on mouse move-off, any key, any
//! click, or a resize, and dwelling again re-arms it.

use ratatui::layout::Rect;

use crate::geom::{clamp_into, text_width, truncate_to_width};

/// Ticks of hover before the popup appears (`main.rs`: ticks are 100 ms, so ~500 ms).
pub const DWELL_TICKS: u16 = 5;

/// The demo rows: two buttons with a short tip, and one row whose own text is long enough
/// to need truncating — hovering it (or giving it keyboard focus) shows the full text.
pub enum Demo {
    Button(&'static str, &'static str),
    LongText(&'static str),
}

pub const ROWS: [Demo; 3] = [
    Demo::Button("Save", "Write changes to disk"),
    Demo::Button("Export", "Export as JSON, CSV, or Markdown (匯出)"),
    Demo::LongText("design doc: the sections every spec follows, in order"),
];

/// The short name used in the status line.
pub fn label(row: &Demo) -> &'static str {
    match row {
        Demo::Button(label, _) => label,
        Demo::LongText(text) => text,
    }
}

/// The tooltip's own text: the button's help, or the long row's full text.
pub fn tip(row: &Demo) -> &'static str {
    match row {
        Demo::Button(_, tip) => tip,
        Demo::LongText(text) => text,
    }
}

/// What the row draws inside `width` columns.
pub fn text(row: &Demo, width: u16) -> String {
    match row {
        Demo::Button(label, _) => format!("[ {label} ]"),
        Demo::LongText(text) => truncate_to_width(text, width),
    }
}

/// The popup rect: directly under `anchor`, flipped above when only that fits, clamped into
/// `screen` (contracts C6). `None` when there is no room for it at all.
pub fn place(anchor: Rect, text: &str, screen: Rect) -> Option<Rect> {
    if screen.width == 0 || screen.height == 0 {
        return None;
    }
    let width = (text_width(text) + 2).min(screen.width);
    let fits_below = anchor.bottom() < screen.bottom();
    let y = if fits_below {
        anchor.bottom()
    } else if anchor.y > screen.y {
        anchor.y - 1
    } else {
        return None;
    };
    Some(clamp_into(Rect::new(anchor.x, y, width, 1), screen))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_right_below_the_anchor() {
        let screen = Rect::new(0, 0, 40, 20);
        let anchor = Rect::new(5, 5, 8, 1);
        let r = place(anchor, "hello", screen).unwrap();
        assert_eq!((r.x, r.y), (5, 6));
        assert_eq!(r.width, 7); // "hello" (5) + 2 columns of padding
    }

    #[test]
    fn flips_above_when_the_anchor_is_on_the_last_row() {
        let screen = Rect::new(0, 0, 40, 20);
        let anchor = Rect::new(5, 19, 8, 1);
        let r = place(anchor, "hi", screen).unwrap();
        assert_eq!(r.y, 18);
    }

    #[test]
    fn stays_inside_the_screen_when_the_text_is_wide() {
        let screen = Rect::new(0, 0, 10, 20);
        let anchor = Rect::new(8, 5, 2, 1);
        let r = place(anchor, "a much longer tip", screen).unwrap();
        assert!(r.x + r.width <= screen.width);
    }

    #[test]
    fn no_room_anywhere_is_none() {
        assert!(place(Rect::new(0, 0, 1, 1), "x", Rect::new(0, 0, 0, 0)).is_none());
    }
}
