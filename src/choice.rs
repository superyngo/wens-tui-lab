//! Checkbox, radio group and switch (`choice-controls.md`). Every control picks one value from
//! a small closed set, so Space advances it (`ui.space-cycles`); a radio group is one row and
//! ← → pick an option directly. A tri-state "all" checkbox summarizes its children.

pub const ITEMS: [&str; 3] = ["wrap lines", "show hidden 隱藏檔", "line numbers"];
pub const THEMES: [&str; 3] = ["dark", "light", "auto"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Tri-state parent of `ITEMS`.
    All,
    Item(usize),
    Theme,
    Sync,
    /// Disabled: shown muted, skipped by the cursor, not clickable.
    Telemetry,
}

pub const ROWS: [Row; 7] = [
    Row::All,
    Row::Item(0),
    Row::Item(1),
    Row::Item(2),
    Row::Theme,
    Row::Sync,
    Row::Telemetry,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tri {
    Off,
    Mixed,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub items: [bool; 3],
    pub theme: usize,
    pub sync: bool,
    /// Index into `ROWS`; never a disabled row.
    pub cursor: usize,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            items: [true, false, false],
            theme: 0,
            sync: true,
            cursor: 0,
        }
    }
}

pub fn enabled(row: Row) -> bool {
    row != Row::Telemetry
}

pub fn check(on: bool) -> &'static str {
    if on { "[x]" } else { "[ ]" }
}

pub fn tri_glyph(tri: Tri) -> &'static str {
    match tri {
        Tri::Off => "[ ]",
        Tri::Mixed => "[-]",
        Tri::On => "[x]",
    }
}

pub fn radio(on: bool) -> &'static str {
    if on { "(•)" } else { "( )" }
}

/// A switch reads as a word, not only a position, so it works without color.
pub fn switch(on: bool) -> &'static str {
    if on { "[on ]" } else { "[off]" }
}

impl Choices {
    pub fn all(&self) -> Tri {
        match self.items.iter().filter(|on| **on).count() {
            0 => Tri::Off,
            n if n == self.items.len() => Tri::On,
            _ => Tri::Mixed,
        }
    }

    pub fn row(&self) -> Row {
        ROWS[self.cursor]
    }

    /// ↑ ↓: next enabled row, clamped.
    pub fn step(&mut self, delta: isize) {
        let mut at = self.cursor as isize;
        loop {
            at += delta.signum();
            if at < 0 || at >= ROWS.len() as isize {
                return;
            }
            if enabled(ROWS[at as usize]) {
                self.cursor = at as usize;
                return;
            }
        }
    }

    /// Space / Enter / click: advance the row's value. "All" on `[ ]` or `[-]` checks every
    /// child; on `[x]` it clears them.
    pub fn cycle(&mut self, row: Row) {
        match row {
            Row::All => {
                let on = self.all() != Tri::On;
                self.items = [on; 3];
            }
            Row::Item(i) => self.items[i] = !self.items[i],
            Row::Theme => self.theme = (self.theme + 1) % THEMES.len(),
            Row::Sync => self.sync = !self.sync,
            Row::Telemetry => {}
        }
    }

    /// ← → on the radio row: pick the neighbouring option, clamped.
    pub fn pick(&mut self, delta: isize) {
        self.theme = (self.theme as isize + delta).clamp(0, THEMES.len() as isize - 1) as usize;
    }
}
