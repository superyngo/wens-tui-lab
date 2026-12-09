//! Menu / context menu (tui-components `menu-dropdown.md`).

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Clear, Widget},
};

use crate::{
    geom::{clamp_into, fit_width, text_width},
    theme::Theme,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAnchor {
    /// Context menu: top-left corner at the pointer cell.
    Pointer { x: u16, y: u16 },
    /// Dropdown: under the trigger, flipped above it when only that fits.
    Below(Rect),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuItem<A> {
    pub label: String,
    pub hint: &'static str,
    pub action: A,
    pub enabled: bool,
}

impl<A> MenuItem<A> {
    pub fn new(label: impl Into<String>, hint: &'static str, action: A) -> Self {
        Self {
            label: label.into(),
            hint,
            action,
            enabled: true,
        }
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu<A> {
    pub title: String,
    pub anchor: MenuAnchor,
    pub items: Vec<MenuItem<A>>,
    pub highlighted: usize,
}

impl<A: Clone> Menu<A> {
    /// Open with the first enabled item highlighted; `None` when nothing is enabled.
    pub fn open(
        title: impl Into<String>,
        anchor: MenuAnchor,
        items: Vec<MenuItem<A>>,
    ) -> Option<Self> {
        let first = items.iter().position(|item| item.enabled)?;
        Some(Self {
            title: title.into(),
            anchor,
            items,
            highlighted: first,
        })
    }

    /// Move by `delta`, wrapping, skipping disabled items.
    pub fn step(&mut self, delta: isize) {
        let len = self.items.len() as isize;
        let mut index = self.highlighted as isize;
        for _ in 0..len {
            index = (index + delta).rem_euclid(len);
            if self.items[index as usize].enabled {
                self.highlighted = index as usize;
                return;
            }
        }
    }

    pub fn edge(&mut self, last: bool) {
        let found = if last {
            self.items.iter().rposition(|i| i.enabled)
        } else {
            self.items.iter().position(|i| i.enabled)
        };
        if let Some(i) = found {
            self.highlighted = i;
        }
    }

    /// The action at `index` when it is enabled.
    pub fn action(&self, index: usize) -> Option<A> {
        self.items
            .get(index)
            .filter(|i| i.enabled)
            .map(|i| i.action.clone())
    }

    pub fn rect(&self, screen: Rect) -> Option<Rect> {
        if screen.width < 3 || screen.height < 3 || self.items.is_empty() {
            return None;
        }
        let label = self
            .items
            .iter()
            .map(|i| text_width(&i.label) + gap(i.hint))
            .max()
            .unwrap_or(0);
        let width = label
            .max(text_width(&self.title) + 2)
            .saturating_add(4)
            .max(14);
        let height = u16::try_from(self.items.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2);
        let want = match self.anchor {
            MenuAnchor::Pointer { x, y } => Rect::new(x, y, width, height),
            MenuAnchor::Below(trigger) => {
                let fits_below = trigger.bottom().saturating_add(height) <= screen.bottom();
                let fits_above = trigger.y.saturating_sub(screen.y) >= height;
                let y = if !fits_below && fits_above {
                    trigger.y - height
                } else {
                    trigger.bottom()
                };
                Rect::new(trigger.x, y, width, height)
            }
        };
        Some(clamp_into(want, screen))
    }

    /// Draw and report hits: `Body` for the whole rect, then `Row(i)` per visible row.
    pub fn render(
        &self,
        screen: Rect,
        buf: &mut Buffer,
        theme: &Theme,
        mut push: impl FnMut(Rect, MenuHit),
    ) {
        let Some(rect) = self.rect(screen) else {
            return;
        };
        Clear.render(rect, buf);
        let block = Block::bordered()
            .title(format!(" {} ", self.title))
            .border_style(theme.accent())
            .style(theme.panel());
        let inner = block.inner(rect);
        block.render(rect, buf);
        // Body first: the hit map is last-wins, so rows pushed after it shadow it and the
        // border cells still resolve to the menu (consumed, never passed through).
        push(rect, MenuHit::Body);
        // Sticky cursor when the screen is shorter than the menu (`ui.sticky-cursor`).
        let visible = usize::from(inner.height);
        let first = self.highlighted.saturating_sub(visible.saturating_sub(1));
        for (row, (index, item)) in self
            .items
            .iter()
            .enumerate()
            .skip(first)
            .take(visible)
            .enumerate()
        {
            let row_rect = Rect::new(inner.x, inner.y + row as u16, inner.width, 1);
            let hint_w = text_width(item.hint);
            let label_w = inner.width.saturating_sub(hint_w + 2);
            let style = if index == self.highlighted {
                theme.focus()
            } else if item.enabled {
                theme.panel()
            } else {
                theme.panel().patch(theme.muted())
            };
            let hint_style = if index == self.highlighted {
                style
            } else {
                style.patch(theme.muted())
            };
            let mut spans = vec![Span::styled(
                format!(" {}", fit_width(&item.label, label_w)),
                style,
            )];
            if hint_w > 0 && inner.width > hint_w + 2 {
                spans.push(Span::styled(format!("{} ", item.hint), hint_style));
            }
            Line::from(spans).style(style).render(row_rect, buf);
            push(row_rect, MenuHit::Row(index));
        }
    }
}

fn gap(hint: &str) -> u16 {
    if hint.is_empty() {
        0
    } else {
        text_width(hint) + 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHit {
    Row(usize),
    Body,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<MenuItem<u8>> {
        vec![
            MenuItem::new("one", "", 1).enabled(false),
            MenuItem::new("two", "", 2),
            MenuItem::new("ＷＩＤＥ", "x", 3),
        ]
    }

    #[test]
    fn opens_on_first_enabled_and_wraps_skipping_disabled() {
        let mut m = Menu::open("t", MenuAnchor::Pointer { x: 0, y: 0 }, items()).unwrap();
        assert_eq!(m.highlighted, 1);
        m.step(1);
        assert_eq!(m.highlighted, 2);
        m.step(1);
        assert_eq!(m.highlighted, 1);
        m.step(-1);
        assert_eq!(m.highlighted, 2);
        assert!(
            Menu::open(
                "t",
                MenuAnchor::Pointer { x: 0, y: 0 },
                vec![MenuItem::new("x", "", 0).enabled(false)]
            )
            .is_none()
        );
    }

    #[test]
    fn bottom_right_pointer_stays_on_screen() {
        let screen = Rect::new(0, 0, 40, 10);
        let m = Menu::open("t", MenuAnchor::Pointer { x: 39, y: 9 }, items()).unwrap();
        let r = m.rect(screen).unwrap();
        assert!(r.right() <= screen.right() && r.bottom() <= screen.bottom());
        assert_eq!(r.height, 5);
        assert!(m.rect(Rect::new(0, 0, 2, 2)).is_none());
    }
}
