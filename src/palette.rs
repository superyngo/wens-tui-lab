//! Command palette (`command-palette.md`): `ctrl-p` opens a fuzzy-filtered list of every
//! action valid in the current mode, each with its key (the same registry as the status-bar
//! context menu, `app.rs`'s `palette_entries`). The query is edited with a baseline set of
//! keys only (`←→`, Home/End, `ctrl-a/e`, Backspace/Delete, `ctrl-u`, `ctrl-w`): no selection,
//! clipboard or undo — a gap against `ui.text-editing` this spec records on purpose.

use crate::menu::MenuItem;

/// What a click landed on inside the palette overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteHit {
    Body,
    Row(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaletteState {
    pub query: String,
    /// Char index (not byte) into `query`.
    pub cursor: usize,
    /// Index into the current filtered list, not into the full entry list.
    pub highlighted: usize,
}

fn byte_at(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map_or(s.len(), |(b, _)| b)
}

impl PaletteState {
    pub fn len(&self) -> usize {
        self.query.chars().count()
    }

    pub fn insert(&mut self, c: char) {
        let at = byte_at(&self.query, self.cursor);
        self.query.insert(at, c);
        self.cursor += 1;
        self.highlighted = 0;
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let end = byte_at(&self.query, self.cursor);
        let start = byte_at(&self.query, self.cursor - 1);
        self.query.replace_range(start..end, "");
        self.cursor -= 1;
        self.highlighted = 0;
    }

    pub fn delete(&mut self) {
        if self.cursor >= self.len() {
            return;
        }
        let start = byte_at(&self.query, self.cursor);
        let end = byte_at(&self.query, self.cursor + 1);
        self.query.replace_range(start..end, "");
        self.highlighted = 0;
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.len());
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.len();
    }

    /// `ctrl-u`: clear from the start of the query to the cursor.
    pub fn clear_to_start(&mut self) {
        let at = byte_at(&self.query, self.cursor);
        self.query.replace_range(0..at, "");
        self.cursor = 0;
        self.highlighted = 0;
    }

    /// `ctrl-w`: delete the word behind the cursor.
    pub fn delete_word_back(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let chars: Vec<char> = self.query.chars().collect();
        let mut at = self.cursor;
        while at > 0 && chars[at - 1] == ' ' {
            at -= 1;
        }
        while at > 0 && chars[at - 1] != ' ' {
            at -= 1;
        }
        let start = byte_at(&self.query, at);
        let end = byte_at(&self.query, self.cursor);
        self.query.replace_range(start..end, "");
        self.cursor = at;
        self.highlighted = 0;
    }

    /// `↑` `↓`: the next enabled match, clamped (never wraps).
    pub fn step<A>(
        &mut self,
        delta: isize,
        matches: &[(usize, Vec<usize>)],
        entries: &[MenuItem<A>],
    ) {
        let len = matches.len() as isize;
        if len == 0 {
            return;
        }
        let mut at = self.highlighted as isize;
        loop {
            at += delta.signum();
            if at < 0 || at >= len {
                return;
            }
            if entries[matches[at as usize].0].enabled {
                self.highlighted = at as usize;
                return;
            }
        }
    }
}

/// `query` as a subsequence of `text` (case-insensitive): the matched char positions in
/// `text`, and a score where lower is better (a contiguous run and an earlier start win).
/// `None` when `query` does not occur in order. An empty query matches everything.
pub fn score(text: &str, query: &str) -> Option<(i32, Vec<usize>)> {
    if query.is_empty() {
        return Some((0, vec![]));
    }
    let hay: Vec<char> = text.to_lowercase().chars().collect();
    let needle: Vec<char> = query.to_lowercase().chars().collect();
    let mut positions = Vec::with_capacity(needle.len());
    let mut at = 0usize;
    for &n in &needle {
        let found = hay[at..].iter().position(|&h| h == n)?;
        at += found;
        positions.push(at);
        at += 1;
    }
    let span = positions.last().unwrap() - positions[0] + 1;
    let gaps = (span - needle.len()) as i32;
    let score = gaps * 10 + positions[0] as i32;
    Some((score, positions))
}

/// Entries that match `query`, best first; ties keep the registry's order. Each result is
/// `(index into entries, matched char positions in its label)`.
pub fn filter<A>(entries: &[MenuItem<A>], query: &str) -> Vec<(usize, Vec<usize>)> {
    let mut scored: Vec<(i32, usize, Vec<usize>)> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| score(&e.label, query).map(|(s, pos)| (s, i, pos)))
        .collect();
    scored.sort_by_key(|(s, i, _)| (*s, *i));
    scored.into_iter().map(|(_, i, pos)| (i, pos)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(label: &'static str, enabled: bool) -> MenuItem<()> {
        MenuItem::new(label, "", ()).enabled(enabled)
    }

    #[test]
    fn subsequence_matches_in_order_and_misses_out_of_order() {
        assert!(score("split right", "spr").is_some());
        assert!(score("split right", "rps").is_none());
        assert!(score("Split Right", "SPR").is_some(), "case-insensitive");
        assert!(score("tile", "xyz").is_none());
    }

    #[test]
    fn empty_query_matches_everything_with_equal_score() {
        let (s1, p1) = score("alpha", "").unwrap();
        let (s2, p2) = score("zzz", "").unwrap();
        assert_eq!((s1, p1), (0, vec![]));
        assert_eq!((s2, p2), (0, vec![]));
    }

    #[test]
    fn contiguous_and_earlier_matches_sort_first() {
        let entries = vec![e("zz desk", true), e("desktop", true)];
        let order = filter(&entries, "desk");
        assert_eq!(
            order[0].0, 1,
            "contiguous prefix beats a later, split match"
        );
    }

    #[test]
    fn ties_keep_registry_order() {
        let entries = vec![e("aaa", true), e("aab", true)];
        let order = filter(&entries, "a");
        assert_eq!(order.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn step_skips_disabled_and_clamps() {
        let entries = vec![e("a", true), e("b", false), e("c", true)];
        let matches: Vec<(usize, Vec<usize>)> = (0..3).map(|i| (i, vec![])).collect();
        let mut s = PaletteState::default();
        s.step(1, &matches, &entries);
        assert_eq!(s.highlighted, 2, "row 1 is disabled, skipped");
        s.step(1, &matches, &entries);
        assert_eq!(s.highlighted, 2, "clamped at the end");
        s.step(-1, &matches, &entries);
        assert_eq!(s.highlighted, 0);
        s.step(-1, &matches, &entries);
        assert_eq!(s.highlighted, 0, "clamped at the start");
    }

    #[test]
    fn editing_baseline_keys() {
        let mut s = PaletteState::default();
        for c in "hello".chars() {
            s.insert(c);
        }
        assert_eq!((s.query.as_str(), s.cursor), ("hello", 5));
        s.left();
        s.left();
        assert_eq!(s.cursor, 3);
        s.backspace();
        assert_eq!((s.query.as_str(), s.cursor), ("helo", 2));
        s.delete();
        assert_eq!((s.query.as_str(), s.cursor), ("heo", 2));
        s.home();
        assert_eq!(s.cursor, 0);
        s.end();
        assert_eq!(s.cursor, 3);
        s.insert(' ');
        s.insert('w');
        assert_eq!(s.query.as_str(), "heo w");
        s.delete_word_back();
        assert_eq!((s.query.as_str(), s.cursor), ("heo ", 4));
        s.clear_to_start();
        assert_eq!((s.query.as_str(), s.cursor), ("", 0));
    }
}
