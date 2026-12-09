//! Sidebar list navigation: state and geometry (tui-components `sidebar-nav.md`).

use ratatui::layout::Rect;

pub const RAIL_WIDTH: u16 = 3;
pub const MIN_SIDEBAR: u16 = 12;
pub const MIN_MAIN: u16 = 20;
pub const DEFAULT_WIDTH: u16 = 26;
pub const DEFAULT_SPLIT: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct SidebarState {
    /// Expanded width in columns, persisted (contracts C9).
    pub width: u16,
    /// Collapsed to the rail.
    pub collapsed: bool,
    /// Fraction of the height given to the first section, persisted.
    pub split: f32,
    /// Which section has keyboard focus.
    pub focused_section: usize,
}

impl Default for SidebarState {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            collapsed: false,
            split: DEFAULT_SPLIT,
            focused_section: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SidebarLayout {
    pub sidebar: Rect,
    /// One-column drag handle between sidebar and main; empty when collapsed.
    pub divider: Rect,
    pub main: Rect,
}

/// Left sidebar. Width is clamped so the main area keeps `MIN_MAIN` columns; on screens too
/// narrow for both, the sidebar degrades to the rail. The stored width is never rewritten here.
pub fn sidebar_layout(area: Rect, state: &SidebarState) -> SidebarLayout {
    let fits_expanded = area.width >= MIN_SIDEBAR + 1 + MIN_MAIN;
    if state.collapsed || !fits_expanded {
        let rail = RAIL_WIDTH.min(area.width);
        return SidebarLayout {
            sidebar: Rect::new(area.x, area.y, rail, area.height),
            divider: Rect::default(),
            main: Rect::new(area.x + rail, area.y, area.width - rail, area.height),
        };
    }
    let max = area.width - 1 - MIN_MAIN;
    let width = state.width.clamp(MIN_SIDEBAR, max);
    SidebarLayout {
        sidebar: Rect::new(area.x, area.y, width, area.height),
        divider: Rect::new(area.x + width, area.y, 1, area.height),
        main: Rect::new(
            area.x + width + 1,
            area.y,
            area.width - width - 1,
            area.height,
        ),
    }
}

/// Split the sidebar into two sections with a one-row divider between them. Below 7 rows,
/// the second section is dropped rather than squeezed to nothing.
pub fn section_split(sidebar: Rect, split: f32) -> (Rect, Option<Rect>, Option<Rect>) {
    if sidebar.height < 7 {
        return (sidebar, None, None);
    }
    let usable = sidebar.height - 1;
    let first = ((f32::from(usable) * split.clamp(0.0, 1.0)).round() as u16).clamp(3, usable - 3);
    let divider = Rect::new(sidebar.x, sidebar.y + first, sidebar.width, 1);
    let second = Rect::new(
        sidebar.x,
        sidebar.y + first + 1,
        sidebar.width,
        usable - first,
    );
    (
        Rect::new(sidebar.x, sidebar.y, sidebar.width, first),
        Some(divider),
        Some(second),
    )
}

/// Width for a divider dragged to column `x`: the column left of the pointer becomes the last
/// sidebar column. Clamped like the layout, so a drag past either end stops there.
pub fn width_at_pointer(area: Rect, x: u16) -> u16 {
    let max = area.width.saturating_sub(1 + MIN_MAIN).max(MIN_SIDEBAR);
    x.saturating_sub(area.x).clamp(MIN_SIDEBAR, max)
}

/// Split fraction for a section divider dragged to row `y`.
pub fn split_at_pointer(sidebar: Rect, y: u16) -> f32 {
    let usable = sidebar.height.saturating_sub(1).max(1);
    (f32::from(y.saturating_sub(sidebar.y)) / f32::from(usable)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_columns_is_the_rail_and_main_keeps_twenty() {
        let l = sidebar_layout(Rect::new(0, 0, 30, 10), &SidebarState::default());
        assert_eq!(l.sidebar.width, RAIL_WIDTH);
        assert!(l.divider.is_empty());
        assert!(l.main.width >= MIN_MAIN);
    }

    #[test]
    fn stored_width_is_clamped_at_layout_time_not_rewritten() {
        let state = SidebarState {
            width: 500,
            ..SidebarState::default()
        };
        let area = Rect::new(0, 0, 80, 10);
        let l = sidebar_layout(area, &state);
        assert_eq!(l.sidebar.width, area.width - 1 - MIN_MAIN);
        assert_eq!(state.width, 500);
        assert_eq!(width_at_pointer(area, 79), area.width - 1 - MIN_MAIN);
        assert_eq!(width_at_pointer(area, 0), MIN_SIDEBAR);
    }

    #[test]
    fn six_rows_drops_the_second_section() {
        let (first, divider, second) = section_split(Rect::new(0, 0, 20, 6), 0.5);
        assert_eq!(first.height, 6);
        assert!(divider.is_none() && second.is_none());
        let (first, divider, second) = section_split(Rect::new(0, 0, 20, 7), 0.0);
        assert_eq!(first.height, 3);
        assert_eq!(divider.unwrap().y, 3);
        assert_eq!(second.unwrap().height, 3);
    }
}
