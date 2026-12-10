//! Table (`table.md`): column-aligned rows with a header. The row cursor is the keyboard
//! focus, sticky in a scrolling view; a header click (or `s` / `S`) sorts by that column; a
//! cell too narrow for its text cuts to `…`; too narrow for every column drops the
//! lowest-priority ones first — the first column is never dropped.

use crate::geom::truncate_to_width;

pub struct Column {
    pub title: &'static str,
    pub width: u16,
}

pub const COLUMNS: [Column; 4] = [
    Column {
        title: "Name",
        width: 22,
    },
    Column {
        title: "Owner",
        width: 8,
    },
    Column {
        title: "Status",
        width: 8,
    },
    Column {
        title: "Updated",
        width: 9,
    },
];

/// Dropped first when the table is too narrow, in order; column 0 is never in this list.
pub const DROP_ORDER: [usize; 3] = [3, 2, 1];

/// Demo rows: name, owner, status, updated. Two names carry CJK and need truncating at
/// narrow widths.
pub const ROWS: [[&str; 4]; 6] = [
    ["alpha 專案 project.rs", "Wen", "ok", "2h"],
    ["beta 設計 design.md", "Yin", "warn", "1d"],
    ["charlie 報表 report.csv", "Wen", "ok", "3d"],
    ["delta 說明書 notes.txt", "Sam", "error", "5m"],
    ["echo.log", "Yin", "ok", "30m"],
    ["foxtrot 封存 archive.zip", "Sam", "ok", "2w"],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableState {
    pub cursor: usize,
    pub scroll: usize,
    pub sort_col: usize,
    pub dir: Dir,
    /// Row ids (into `ROWS`), in the current sort order.
    pub order: Vec<usize>,
}

impl Default for TableState {
    fn default() -> Self {
        Self {
            cursor: 0,
            scroll: 0,
            sort_col: 0,
            dir: Dir::Asc,
            order: (0..ROWS.len()).collect(),
        }
    }
}

impl TableState {
    /// ↑ ↓ / PgUp / PgDn / Home / End: clamped, never wraps.
    pub fn step(&mut self, delta: isize) {
        let last = self.order.len().saturating_sub(1);
        self.cursor = (self.cursor as isize + delta).clamp(0, last as isize) as usize;
    }

    pub fn edge(&mut self, last: bool) {
        self.cursor = if last {
            self.order.len().saturating_sub(1)
        } else {
            0
        };
    }

    /// Click a header, or a second `sort_by` on the same column: ascending, then descending.
    pub fn sort_by(&mut self, col: usize) {
        self.dir = if col == self.sort_col && self.dir == Dir::Asc {
            Dir::Desc
        } else {
            Dir::Asc
        };
        self.sort_col = col;
        self.resort();
    }

    /// `s`: the next column, ascending.
    pub fn sort_next(&mut self) {
        self.sort_col = (self.sort_col + 1) % COLUMNS.len();
        self.dir = Dir::Asc;
        self.resort();
    }

    /// `S`: reverse the current column's direction.
    pub fn sort_reverse(&mut self) {
        self.dir = if self.dir == Dir::Asc {
            Dir::Desc
        } else {
            Dir::Asc
        };
        self.resort();
    }

    fn resort(&mut self) {
        self.order
            .sort_by(|&a, &b| ROWS[a][self.sort_col].cmp(ROWS[b][self.sort_col]));
        if self.dir == Dir::Desc {
            self.order.reverse();
        }
        self.cursor = 0;
        self.scroll = 0;
    }
}

/// Keep `cursor` inside a viewport of `height` rows starting at `scroll` (`ui.sticky-cursor`).
pub fn follow(scroll: usize, cursor: usize, height: usize) -> usize {
    if height == 0 || cursor < scroll {
        cursor
    } else if cursor >= scroll + height {
        cursor + 1 - height
    } else {
        scroll
    }
}

/// Columns kept at `width` columns, in their original order: low-priority ones drop first
/// (`DROP_ORDER`), the first column is never dropped.
pub fn visible_columns(width: u16) -> Vec<usize> {
    let total = |kept: &[usize]| -> u16 {
        kept.iter().map(|&i| COLUMNS[i].width).sum::<u16>() + kept.len().saturating_sub(1) as u16
    };
    let mut kept: Vec<usize> = (0..COLUMNS.len()).collect();
    for &drop in &DROP_ORDER {
        if total(&kept) <= width {
            break;
        }
        kept.retain(|&i| i != drop);
    }
    kept
}

/// `(column index, x offset from the area's left edge, width)` for each kept column, laid
/// out left to right with one column of spacing (matches `widgets::Table`'s default).
pub fn column_x(cols: &[usize]) -> Vec<(usize, u16, u16)> {
    let mut x = 0;
    cols.iter()
        .map(|&i| {
            let w = COLUMNS[i].width;
            let at = (i, x, w);
            x += w + 1;
            at
        })
        .collect()
}

/// A cell's text, cut to `width` display columns (contracts C7).
pub fn cell(row: usize, col: usize, width: u16) -> String {
    truncate_to_width(ROWS[row][col], width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_clamps_at_both_ends() {
        let mut s = TableState::default();
        s.step(-1);
        assert_eq!(s.cursor, 0);
        s.step(100);
        assert_eq!(s.cursor, ROWS.len() - 1);
        s.step(1);
        assert_eq!(s.cursor, ROWS.len() - 1);
    }

    #[test]
    fn edge_jumps_to_first_or_last() {
        let mut s = TableState::default();
        s.edge(true);
        assert_eq!(s.cursor, ROWS.len() - 1);
        s.edge(false);
        assert_eq!(s.cursor, 0);
    }

    #[test]
    fn sort_by_toggles_direction_on_the_same_column_and_resets_elsewhere() {
        let mut s = TableState {
            cursor: 3,
            ..TableState::default()
        };
        s.sort_by(1); // Owner, ascending
        assert_eq!((s.sort_col, s.dir), (1, Dir::Asc));
        assert_eq!(s.cursor, 0, "sorting resets the cursor");
        let first_asc = s.order[0];
        s.sort_by(1); // same column again: descending
        assert_eq!(s.dir, Dir::Desc);
        assert_eq!(s.order[s.order.len() - 1], first_asc, "reversed");
        s.sort_by(2); // a different column starts ascending
        assert_eq!((s.sort_col, s.dir), (2, Dir::Asc));
    }

    #[test]
    fn sort_next_cycles_columns_and_sort_reverse_flips_direction() {
        let mut s = TableState::default();
        s.sort_next();
        assert_eq!((s.sort_col, s.dir), (1, Dir::Asc));
        s.sort_reverse();
        assert_eq!((s.sort_col, s.dir), (1, Dir::Desc));
        for _ in 0..COLUMNS.len() - 1 {
            s.sort_next();
        }
        assert_eq!(s.sort_col, 0, "wraps back to the first column");
    }

    #[test]
    fn narrow_widths_drop_low_priority_columns_but_never_the_first() {
        assert_eq!(visible_columns(1000), vec![0, 1, 2, 3]);
        assert_eq!(visible_columns(40), vec![0, 1, 2]);
        assert_eq!(visible_columns(31), vec![0, 1]);
        assert_eq!(visible_columns(0), vec![0]);
    }

    #[test]
    fn column_x_lays_out_left_to_right_with_one_column_of_spacing() {
        let cols = visible_columns(1000);
        let placed = column_x(&cols);
        assert_eq!(placed[0], (0, 0, 22));
        assert_eq!(placed[1], (1, 23, 8));
        assert_eq!(placed[2], (2, 32, 8));
    }
}
