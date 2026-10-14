//! Frame hit map (tui-components contracts C2): render records rect → target, input
//! resolves clicks against the frame the user actually saw.

use ratatui::layout::{Position, Rect};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitMap<T> {
    entries: Vec<(Rect, T)>,
}

impl<T> Default for HitMap<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<T: Clone> HitMap<T> {
    pub fn push(&mut self, rect: Rect, target: T) {
        if !rect.is_empty() {
            self.entries.push((rect, target));
        }
    }

    /// Last pushed wins, so overlays pushed after the base layer shadow it.
    pub fn hit(&self, column: u16, row: u16) -> Option<T> {
        let point = Position::new(column, row);
        self.entries
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(point))
            .map(|(_, target)| target.clone())
    }

    #[cfg(test)]
    pub fn entries(&self) -> &[(Rect, T)] {
        &self.entries
    }

    pub fn rect_of(&self, target: &T) -> Option<Rect>
    where
        T: PartialEq,
    {
        self.entries
            .iter()
            .find(|(_, t)| t == target)
            .map(|(r, _)| *r)
    }
}
