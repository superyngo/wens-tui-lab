//! Key-hint bar (`key-hint-bar.md`, `wens-dev-principles ui.global-keys`): the keys valid
//! right now, derived from state on every frame and laid out by priority, so a narrow bar
//! drops whole hints and never shows half of one. A click on a hint sends its key.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    app::{App, Mode, Overlay},
    gallery::{self},
    geom::text_width,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    pub key: &'static str,
    pub label: &'static str,
    /// The key a click sends; `None` when the hint names a key family (`↑↓`, `arrows`).
    pub press: Option<KeyEvent>,
    /// 0 stays longest; higher numbers are dropped first.
    pub priority: u8,
}

impl Hint {
    pub fn width(&self) -> u16 {
        text_width(self.key) + 1 + text_width(self.label)
    }
}

/// Columns between two hints, and between the message and the first hint.
pub const GAP: u16 = 2;

/// What the bar shows: an optional message (drag state, last result) and the hints.
#[derive(Debug, Clone, PartialEq)]
pub struct Bar {
    pub message: Option<String>,
    pub hints: Vec<Hint>,
}

/// Where things go inside a bar `width` columns wide, as offsets from its left edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// Columns given to the message (0 = not shown).
    pub message: u16,
    /// Kept hints in their original order: (index into `hints`, x offset).
    pub hints: Vec<(usize, u16)>,
}

fn h(key: &'static str, label: &'static str, code: Option<KeyCode>, priority: u8) -> Hint {
    Hint {
        key,
        label,
        press: code.map(|c| KeyEvent::new(c, KeyModifiers::NONE)),
        priority,
    }
}

const ESC: Option<KeyCode> = Some(KeyCode::Esc);
const ENTER: Option<KeyCode> = Some(KeyCode::Enter);
const TAB: Option<KeyCode> = Some(KeyCode::Tab);

fn ch(c: char) -> Option<KeyCode> {
    Some(KeyCode::Char(c))
}

/// Hints for the current state. The checks mirror the key handlers' own branches, so a
/// hint is shown exactly when its key does something.
pub fn bar(app: &App) -> Bar {
    if let Some(drag) = &app.win_drag {
        let message = match (drag.kind, drag.zone) {
            (_, Some(_)) => "release to snap",
            (crate::desk_input::WinDragKind::Move { .. }, None) => "moving · edges snap to grid",
            _ => "resizing · edges snap to grid",
        };
        return Bar {
            message: Some(message.into()),
            hints: vec![h("esc", "restore", ESC, 0)],
        };
    }
    if let Some(drag) = &app.drag {
        let ratio = app.root.ratio(&drag.divider.path).unwrap_or(0.5);
        return Bar {
            message: Some(format!("resizing {:.0}%", ratio * 100.0)),
            hints: vec![h("esc", "restore", ESC, 0), h("release", "keep", None, 1)],
        };
    }
    if app.gallery.drag.is_some() {
        return Bar {
            message: Some("resizing the sidebar".into()),
            hints: vec![h("esc", "restore", ESC, 0), h("release", "keep", None, 1)],
        };
    }
    let message = (!app.status.is_empty())
        .then(|| app.status.clone())
        .or_else(|| gallery::tip_status(app));
    let mut hints = match &app.overlay {
        Some(Overlay::Menu(_)) => vec![
            h("esc", "close", ESC, 0),
            h("↵", "choose", ENTER, 1),
            h("↑↓", "move", None, 2),
        ],
        Some(Overlay::Layout { .. }) => vec![
            h("esc", "cancel", ESC, 0),
            h("↵", "apply", ENTER, 1),
            h("↑↓", "preset", None, 2),
            h("tab", "button", TAB, 3),
        ],
        Some(Overlay::ConfirmClose { .. }) => vec![
            h("esc", "cancel", ESC, 0),
            h("y", "close", ch('y'), 1),
            h("tab", "button", TAB, 2),
        ],
        Some(Overlay::Info { .. }) => vec![
            h("esc", "close", ESC, 0),
            h("↑↓", "scroll", None, 1),
            h("pgdn", "page", Some(KeyCode::PageDown), 2),
        ],
        Some(Overlay::Palette(_)) => vec![
            h("esc", "close", ESC, 0),
            h("↵", "run", ENTER, 1),
            h("↑↓", "move", None, 2),
            h("type", "filter", None, 3),
        ],
        None => match app.mode {
            Mode::Tile => vec![
                h("q", "quit", ch('q'), 0),
                h("tab", "focus", TAB, 1),
                h("|", "split right", ch('|'), 2),
                h("-", "split down", ch('-'), 2),
                h("x", "close", ch('x'), 2),
                h("m", "menu", ch('m'), 3),
                h("L", "layout", ch('L'), 3),
                h("[ ]", "resize", None, 4),
            ],
            Mode::Desk => desk_hints(app),
            Mode::Gallery => gallery_hints(app),
        },
    };
    if app.overlay.is_none() && !app.toasts.items.is_empty() {
        hints.push(Hint {
            key: "ctrl-x",
            label: "dismiss toast",
            press: Some(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL)),
            priority: 2,
        });
    }
    if app.overlay.is_none() && !app.is_mobile() {
        hints.push(Hint {
            key: "ctrl-p",
            label: "palette",
            press: Some(KeyEvent::new(KeyCode::Char('p'), KeyModifiers::CONTROL)),
            priority: 3,
        });
    }
    Bar { message, hints }
}

fn desk_hints(app: &App) -> Vec<Hint> {
    let mut hints = vec![
        h("q", "quit", ch('q'), 0),
        h("tab", "cycle", TAB, 1),
        h("n", "new", ch('n'), 2),
    ];
    // Window keys act on the focused window; with none focused they are not valid.
    if app.desk.focus.is_some() {
        hints.extend([
            h("x", "close", ch('x'), 2),
            h("+", "max", ch('+'), 3),
            h("-", "min", ch('-'), 3),
            h("arrows", "move", None, 4),
            h("⇧arrows", "size", None, 5),
        ]);
    }
    hints.extend([h("m", "menu", ch('m'), 3), h("t", "tile", ch('t'), 5)]);
    hints
}

fn gallery_hints(app: &App) -> Vec<Hint> {
    let gal = &app.gallery;
    let mut hints = vec![h("q", "quit", ch('q'), 0)];
    if gal.navigating {
        hints.extend([
            h("esc", "back", ESC, 0),
            h("↵", "open", ENTER, 1),
            h("↑↓", "move", None, 2),
            h("tab", "section", TAB, 2),
        ]);
        if gal.sidebar.focused_section == 1 {
            hints.push(h("←→", "fold", None, 3));
        }
    } else {
        hints.push(h("tab", "sidebar", TAB, 1));
        match gal.active {
            gallery::MENU_PAGE => hints.push(h("o", "pick a size", ch('o'), 1)),
            gallery::MODAL_PAGE => hints.push(h("i", "info dialog", ch('i'), 1)),
            gallery::PROGRESS_PAGE => {
                hints.push(h("↵", gal.job.toggle_label(), ENTER, 1));
                if gal.job.can_cancel() {
                    hints.push(h("x", "cancel", ch('x'), 1));
                }
            }
            gallery::TABS_PAGE => {
                let last = crate::tabs::TITLES.len() - 1;
                let tab = gal.tabs.active;
                if tab > 0 {
                    hints.push(h("←", "prev tab", Some(KeyCode::Left), 1));
                }
                if tab < last {
                    hints.push(h("→", "next tab", Some(KeyCode::Right), 1));
                }
                hints.push(h("1-7", "jump", None, 2));
            }
            gallery::CHOICE_PAGE => {
                use crate::choice::Row;
                let row = gal.choices.row();
                let word = match row {
                    Row::Theme => "next",
                    _ => "toggle",
                };
                hints.push(h("space", word, ch(' '), 1));
                if row == Row::Theme {
                    hints.push(h("←→", "pick", None, 2));
                }
                hints.push(h("↑↓", "move", None, 2));
            }
            gallery::CRUMB_PAGE => {
                let focused = gal.tree.focused.clone().unwrap_or_default();
                if crate::breadcrumb::path(&gal.roots, &focused).len() >= 2 {
                    hints.push(h("⌫", "up", Some(KeyCode::Backspace), 1));
                }
            }
            gallery::TOOLTIP_PAGE => hints.push(h("↑↓", "move", None, 1)),
            gallery::TABLE_PAGE => hints.extend([
                h("↑↓", "move", None, 1),
                h("s", "sort", ch('s'), 2),
                h("S", "reverse", ch('S'), 2),
            ]),
            gallery::PALETTE_PAGE => hints.push(h("p", "open palette", ch('p'), 1)),
            gallery::TOAST_PAGE => hints.extend([
                h("i", "info", ch('i'), 1),
                h("w", "warning", ch('w'), 1),
                h("e", "error", ch('e'), 1),
            ]),
            _ => {}
        }
    }
    hints.extend([
        Hint {
            key: "ctrl-b",
            label: "rail",
            press: Some(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL)),
            priority: 4,
        },
        h("r", "reload", ch('r'), 5),
    ]);
    hints
}

/// Columns the priority-0 hints need, gap included. The bar's other contents (mode tabs,
/// taskbar) stop short of this, so `q quit` / `esc` can never be pushed out.
pub fn reserved(hints: &[Hint]) -> u16 {
    hints
        .iter()
        .filter(|h| h.priority == 0)
        .map(|h| h.width() + GAP)
        .sum()
}

/// Lay out the message and hints in `width` columns. Hints are kept in priority order
/// (ties: listed order) until the next one does not fit; then the rest are dropped, so a
/// lower-priority hint never shows while a higher one is hidden. The message gets what is
/// left after the priority-0 hints and is truncated, never the hints.
pub fn layout(message: Option<&str>, hints: &[Hint], width: u16) -> Placed {
    let mut order: Vec<usize> = (0..hints.len()).collect();
    order.sort_by_key(|&i| hints[i].priority);
    let fit = |avail: u16, only_top: bool| -> Vec<usize> {
        let mut used = 0u16;
        let mut kept = vec![];
        for &i in &order {
            if only_top && hints[i].priority > 0 {
                break;
            }
            let need = hints[i].width() + if kept.is_empty() { 0 } else { GAP };
            if used + need > avail {
                break;
            }
            used += need;
            kept.push(i);
        }
        kept
    };
    let width_of = |kept: &[usize]| -> u16 {
        kept.iter().map(|&i| hints[i].width()).sum::<u16>()
            + GAP * (kept.len() as u16).saturating_sub(1)
    };
    let reserved = width_of(&fit(width, true));
    let message_w = message.map_or(0, |m| {
        let room = width.saturating_sub(reserved + if reserved > 0 { GAP } else { 0 });
        text_width(m).min(room)
    });
    let start = if message_w > 0 { message_w + GAP } else { 0 };
    let mut kept = fit(width.saturating_sub(start), false);
    kept.sort_unstable();
    let mut x = start;
    let hints = kept
        .into_iter()
        .map(|i| {
            let at = (i, x);
            x += hints[i].width() + GAP;
            at
        })
        .collect();
    Placed {
        message: message_w,
        hints,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Hint> {
        vec![
            h("q", "quit", ch('q'), 0),
            h("tab", "focus", TAB, 1),
            h("x", "close", ch('x'), 2),
            h("m", "menu", ch('m'), 3),
        ]
    }

    #[test]
    fn wide_bar_keeps_every_hint_in_listed_order() {
        let hints = sample();
        let placed = layout(None, &hints, 80);
        let ids: Vec<usize> = placed.hints.iter().map(|(i, _)| *i).collect();
        assert_eq!(ids, vec![0, 1, 2, 3]);
        // Offsets follow widths and gaps: "q quit" = 6, then 2 columns.
        assert_eq!(placed.hints[1].1, 8);
    }

    #[test]
    fn narrow_bar_drops_lowest_priority_whole_hints_first() {
        let hints = sample();
        // "q quit  tab focus" = 6 + 2 + 9 = 17; "x close" needs 2 + 7 more.
        let placed = layout(None, &hints, 20);
        let ids: Vec<usize> = placed.hints.iter().map(|(i, _)| *i).collect();
        assert_eq!(ids, vec![0, 1]);
        let end = placed
            .hints
            .iter()
            .map(|(i, x)| x + hints[*i].width())
            .max()
            .unwrap();
        assert!(end <= 20);
    }

    #[test]
    fn a_lower_priority_hint_never_shows_while_a_higher_one_is_hidden() {
        let hints = vec![
            h("q", "quit", ch('q'), 0),
            h("tab", "a very long label", TAB, 1),
            h("m", "menu", ch('m'), 2),
        ];
        // "m menu" would fit after "q quit", but the priority-1 hint did not.
        let placed = layout(None, &hints, 16);
        let ids: Vec<usize> = placed.hints.iter().map(|(i, _)| *i).collect();
        assert_eq!(ids, vec![0]);
    }

    #[test]
    fn the_message_is_truncated_before_a_priority_zero_hint_is_dropped() {
        let hints = sample();
        let placed = layout(
            Some("a long result message from the last action"),
            &hints,
            20,
        );
        assert_eq!(placed.hints.first().map(|(i, _)| *i), Some(0));
        assert_eq!(placed.message, 20 - 6 - GAP);
    }

    #[test]
    fn too_narrow_for_the_top_hint_shows_no_hint_at_all() {
        let hints = sample();
        assert!(layout(None, &hints, 5).hints.is_empty());
        assert!(layout(None, &hints, 0).hints.is_empty());
    }

    #[test]
    fn wide_glyph_keys_and_labels_are_measured_in_columns() {
        let hints = vec![h("ＱＱ", "結束", ch('q'), 0)];
        assert_eq!(hints[0].width(), 4 + 1 + 4);
        assert_eq!(layout(None, &hints, 8).hints.len(), 0);
        assert_eq!(layout(None, &hints, 9).hints.len(), 1);
    }
}
