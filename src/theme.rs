//! Theme roles (tui-components contracts C8). Components never use literal colors.

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub panel_bg: Color,
    pub selection_bg: Color,
    pub danger: Color,
    pub desktop_bg: Color,
    pub no_color: bool,
}

impl Theme {
    pub fn from_env() -> Self {
        if std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty()) {
            Self::mono()
        } else {
            Self::dark()
        }
    }

    pub fn dark() -> Self {
        Self {
            text: Color::Rgb(220, 223, 228),
            muted: Color::Rgb(110, 118, 129),
            accent: Color::Rgb(97, 175, 239),
            accent_fg: Color::Rgb(20, 24, 30),
            panel_bg: Color::Rgb(33, 37, 43),
            selection_bg: Color::Rgb(52, 61, 75),
            danger: Color::Rgb(224, 108, 117),
            desktop_bg: Color::Rgb(24, 52, 72),
            no_color: false,
        }
    }

    pub fn mono() -> Self {
        Self {
            text: Color::Reset,
            muted: Color::Reset,
            accent: Color::Reset,
            accent_fg: Color::Reset,
            panel_bg: Color::Reset,
            selection_bg: Color::Reset,
            danger: Color::Reset,
            desktop_bg: Color::Reset,
            no_color: true,
        }
    }

    pub fn text(&self) -> Style {
        Style::new().fg(self.text)
    }

    pub fn muted(&self) -> Style {
        let s = Style::new().fg(self.muted);
        if self.no_color {
            s.add_modifier(Modifier::DIM)
        } else {
            s
        }
    }

    pub fn accent(&self) -> Style {
        let s = Style::new().fg(self.accent);
        if self.no_color {
            s.add_modifier(Modifier::BOLD)
        } else {
            s
        }
    }

    pub fn panel(&self) -> Style {
        Style::new().fg(self.text).bg(self.panel_bg)
    }

    /// The one strong focus treatment (`ui.focus-visible`).
    pub fn focus(&self) -> Style {
        if self.no_color {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::new()
                .fg(self.accent_fg)
                .bg(self.accent)
                .add_modifier(Modifier::BOLD)
        }
    }

    pub fn danger_focus(&self) -> Style {
        if self.no_color {
            self.focus()
        } else {
            Style::new()
                .fg(self.accent_fg)
                .bg(self.danger)
                .add_modifier(Modifier::BOLD)
        }
    }

    /// Pointer-over treatment: never the focus or selection style (sidebar-nav.md).
    pub fn hover(&self) -> Style {
        if self.no_color {
            Style::new().add_modifier(Modifier::ITALIC)
        } else {
            Style::new().add_modifier(Modifier::UNDERLINED)
        }
    }

    pub fn selection(&self) -> Style {
        if self.no_color {
            Style::new().add_modifier(Modifier::UNDERLINED)
        } else {
            Style::new().fg(self.text).bg(self.selection_bg)
        }
    }
}
