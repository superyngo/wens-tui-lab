//! Modal frame and action row (tui-components `modal-dialog.md`).

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::Modifier,
    text::Span,
    widgets::{Block, Clear, Widget},
};

use crate::{geom::text_width, theme::Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogButton {
    Primary,
    Cancel,
}

impl DialogButton {
    pub fn toggle(self) -> Self {
        match self {
            Self::Primary => Self::Cancel,
            Self::Cancel => Self::Primary,
        }
    }
}

/// Dim everything already drawn so the modal is the only live layer.
pub fn dim(buf: &mut Buffer, area: Rect) {
    buf.set_style(
        area,
        ratatui::style::Style::new().add_modifier(Modifier::DIM),
    );
}

/// Clear + fill + border + title; returns the inner rect.
pub fn frame(buf: &mut Buffer, rect: Rect, title: &str, theme: &Theme) -> Rect {
    Clear.render(rect, buf);
    let block = Block::bordered()
        .title(format!(" {title} "))
        .border_style(theme.accent())
        .style(theme.panel());
    let inner = block.inner(rect);
    block.render(rect, buf);
    inner
}

/// Primary left-aligned, cancel right-aligned; reports each button rect.
pub fn action_row(
    buf: &mut Buffer,
    row: Rect,
    labels: (&str, &str),
    focused: DialogButton,
    destructive: bool,
    theme: &Theme,
    mut push: impl FnMut(Rect, DialogButton),
) {
    let primary = format!(" ↵ {} ", labels.0);
    let cancel = format!(" esc {} ", labels.1);
    let pw = text_width(&primary).min(row.width);
    let cw = text_width(&cancel).min(row.width.saturating_sub(pw + 1));
    let p_rect = Rect::new(row.x, row.y, pw, row.height.min(1));
    let c_rect = Rect::new(row.right().saturating_sub(cw), row.y, cw, row.height.min(1));
    for (rect, text, which) in [
        (p_rect, primary, DialogButton::Primary),
        (c_rect, cancel, DialogButton::Cancel),
    ] {
        let style = match (
            which == focused,
            which == DialogButton::Primary && destructive,
        ) {
            (true, true) => theme.danger_focus(),
            (true, false) => theme.focus(),
            (false, true) => theme.panel().fg(theme.danger),
            (false, false) => theme.panel().patch(theme.muted()),
        };
        Span::styled(text, style).render(rect, buf);
        push(rect, which);
    }
}
