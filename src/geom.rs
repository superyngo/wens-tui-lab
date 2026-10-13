//! Geometry and text-width helpers (tui-components contracts C6, C7).

use ratatui::layout::Rect;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Clamp `want` into `screen`: shrink to fit, then shift inside.
pub fn clamp_into(want: Rect, screen: Rect) -> Rect {
    let width = want.width.min(screen.width);
    let height = want.height.min(screen.height);
    let max_x = screen.right().saturating_sub(width);
    let max_y = screen.bottom().saturating_sub(height);
    Rect::new(
        want.x.clamp(screen.x, max_x),
        want.y.clamp(screen.y, max_y),
        width,
        height,
    )
}

/// Centered rect with a 2-column side margin and 1-row top/bottom margin;
/// `None` when the result would be smaller than 4×4.
pub fn centered_rect(area: Rect, width: u16, height: u16) -> Option<Rect> {
    let width = width.min(area.width.saturating_sub(4));
    let height = height.min(area.height.saturating_sub(2));
    if width < 4 || height < 4 {
        return None;
    }
    Some(Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    ))
}

/// Truncate to at most `max` display columns, appending `…` when cut.
pub fn truncate_to_width(text: &str, max: u16) -> String {
    let max = usize::from(max);
    if text.width() <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    let budget = max - 1;
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = ch.width().unwrap_or(0);
        if used + w > budget {
            break;
        }
        used += w;
        out.push(ch);
    }
    out.push('…');
    out
}

/// Pad (or truncate) to exactly `width` display columns.
pub fn fit_width(text: &str, width: u16) -> String {
    let mut s = truncate_to_width(text, width);
    let pad = usize::from(width).saturating_sub(s.width());
    s.extend(std::iter::repeat_n(' ', pad));
    s
}

pub fn text_width(text: &str) -> u16 {
    u16::try_from(text.width()).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_shifts_then_shrinks() {
        let screen = Rect::new(0, 0, 20, 10);
        assert_eq!(
            clamp_into(Rect::new(18, 9, 6, 4), screen),
            Rect::new(14, 6, 6, 4)
        );
        assert_eq!(clamp_into(Rect::new(0, 0, 30, 30), screen), screen);
        assert_eq!(
            clamp_into(Rect::new(5, 5, 3, 3), Rect::default()),
            Rect::new(0, 0, 0, 0)
        );
    }

    #[test]
    fn truncate_by_display_width() {
        assert_eq!(truncate_to_width("ＡＢab", 6), "ＡＢab");
        assert_eq!(truncate_to_width("ＡＢab", 4), "Ａ…");
        // A wide glyph that would straddle the edge is dropped, not split.
        assert_eq!(truncate_to_width("ＡＢ", 3), "Ａ…");
        assert_eq!(truncate_to_width("abc", 0), "");
        assert_eq!(fit_width("Ａ", 4), "Ａ  ");
    }

    #[test]
    fn centered_rect_rejects_tiny_areas() {
        assert_eq!(centered_rect(Rect::new(0, 0, 0, 0), 10, 10), None);
        assert_eq!(centered_rect(Rect::new(0, 0, 7, 5), 10, 10), None);
        assert_eq!(
            centered_rect(Rect::new(0, 0, 80, 24), 40, 10),
            Some(Rect::new(20, 7, 40, 10))
        );
    }
}
