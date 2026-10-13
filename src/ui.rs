//! Render: draws from state and returns the frame hit map; never mutates `App` (`ui 16`).

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Paragraph, Widget, Wrap},
};

use crate::{
    app::{App, Mode, Overlay, Target, pane_title},
    dialog::{self, DialogButton},
    geom::{centered_rect, fit_width, truncate_to_width},
    hitmap::HitMap,
    tile::{self, Axis, Preset},
};

pub const MIN_W: u16 = 24;
pub const MIN_H: u16 = 6;

pub fn render(frame: &mut Frame, app: &App) -> HitMap<Target> {
    let area = frame.area();
    let buf = frame.buffer_mut();
    let mut hits = HitMap::default();
    if area.width < MIN_W || area.height < MIN_H {
        let msg = format!(
            "terminal too small ({}×{}, need {MIN_W}×{MIN_H}) — q quits",
            area.width, area.height
        );
        Paragraph::new(msg)
            .wrap(Wrap { trim: true })
            .style(app.theme.muted())
            .render(area, buf);
        return hits;
    }
    let [work, bar] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    match app.mode {
        Mode::Tile => render_tiles(buf, work, app, &mut hits),
        Mode::Desk => render_desk_placeholder(buf, work, app),
    }
    render_bar(buf, bar, app, &mut hits);
    match &app.overlay {
        None => {}
        Some(Overlay::Menu(menu)) => {
            menu.render(area, buf, &app.theme, |r, h| hits.push(r, Target::Menu(h)))
        }
        Some(Overlay::Layout {
            highlighted,
            focused,
        }) => render_layout_dialog(buf, area, app, *highlighted, *focused, &mut hits),
        Some(Overlay::ConfirmClose { pane, focused }) => {
            render_confirm(buf, area, app, *pane, *focused, &mut hits)
        }
    }
    hits
}

fn render_tiles(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    let tiles = tile::layout(&app.root, area);
    for (id, rect) in &tiles.panes {
        let focused = *id == app.focus;
        buf.set_style(*rect, theme.text());
        let [head, body] =
            Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(*rect);
        let head_style = if focused {
            theme.focus()
        } else {
            theme.selection()
        };
        let marker = if focused { "● " } else { "  " };
        Span::styled(
            fit_width(&format!("{marker}{}", pane_title(*id)), head.width),
            head_style,
        )
        .render(head, buf);
        let lines = vec![
            Line::styled(format!("{}×{}", rect.width, rect.height), theme.muted()),
            Line::raw(""),
            Line::raw("(no real content)"),
            Line::styled("right-click for actions", theme.muted()),
        ];
        let lines: Vec<Line> = lines
            .into_iter()
            .map(|l| {
                let text: String = l.spans.iter().map(|s| s.content.as_ref()).collect();
                Line::styled(
                    format!(
                        " {}",
                        truncate_to_width(&text, body.width.saturating_sub(1))
                    ),
                    l.style,
                )
            })
            .collect();
        Paragraph::new(lines).render(body, buf);
        hits.push(*rect, Target::Pane(*id));
    }
    for d in &tiles.dividers {
        let active = app.drag.as_ref().is_some_and(|g| g.divider.path == d.path)
            || matches!(&app.hover, Some(Target::Divider(h)) if h.path == d.path);
        let style = if active {
            theme.accent().add_modifier(Modifier::BOLD)
        } else {
            theme.muted()
        };
        let glyph = match (d.axis, active) {
            (Axis::Cols, false) => "│",
            (Axis::Cols, true) => "┃",
            (Axis::Rows, false) => "─",
            (Axis::Rows, true) => "━",
        };
        for y in d.rect.top()..d.rect.bottom() {
            for x in d.rect.left()..d.rect.right() {
                buf[(x, y)].set_symbol(glyph).set_style(style);
            }
        }
        hits.push(d.rect, Target::Divider(d.clone()));
    }
}

fn render_desk_placeholder(buf: &mut Buffer, area: Rect, app: &App) {
    buf.set_style(area, ratatui::style::Style::new().bg(app.theme.desktop_bg));
    Paragraph::new("Desktop mode — coming in stage c. F1 returns to the tiling workspace.")
        .style(app.theme.text())
        .wrap(Wrap { trim: true })
        .render(area.inner(ratatui::layout::Margin::new(2, 1)), buf);
}

fn render_bar(buf: &mut Buffer, bar: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    buf.set_style(bar, theme.panel());
    hits.push(bar, Target::StatusBar);
    let mut x = bar.x;
    let mut button = |buf: &mut Buffer, text: &str, style, target: Target| {
        let w = crate::geom::text_width(text).min(bar.right().saturating_sub(x));
        let rect = Rect::new(x, bar.y, w, 1);
        Span::styled(text.to_string(), style).render(rect, buf);
        hits.push(rect, target);
        x = x.saturating_add(w + 1).min(bar.right());
    };
    for (mode, label) in [(Mode::Tile, " F1 tile "), (Mode::Desk, " F2 desk ")] {
        let style = if app.mode == mode {
            theme.focus()
        } else {
            theme.panel().patch(theme.muted())
        };
        button(buf, label, style, Target::ModeTab(mode));
    }
    if app.mode == Mode::Tile {
        button(
            buf,
            " L layout ",
            theme.panel().patch(theme.accent()),
            Target::LayoutButton,
        );
    }
    let hint = if let Some(drag) = &app.drag {
        let ratio = app.root.ratio(&drag.divider.path).unwrap_or(0.5);
        format!(
            "resizing {:.0}% · release to keep · esc restores",
            ratio * 100.0
        )
    } else if app.overlay.is_some() {
        "↑↓ move · ↵ choose · esc close".to_string()
    } else if !app.status.is_empty() {
        app.status.clone()
    } else {
        "tab focus · | - split · x close · [ ] resize · m menu · q quit".to_string()
    };
    let rest = Rect::new(x, bar.y, bar.right().saturating_sub(x), 1);
    Span::styled(
        truncate_to_width(&hint, rest.width),
        theme.panel().patch(theme.muted()),
    )
    .render(rest, buf);
}

fn render_layout_dialog(
    buf: &mut Buffer,
    area: Rect,
    app: &App,
    highlighted: usize,
    focused: DialogButton,
    hits: &mut HitMap<Target>,
) {
    let theme = &app.theme;
    dialog::dim(buf, area);
    // Below 30×8 the list, footer and action row cannot all show: fall back instead.
    let Some(rect) = centered_rect(area, 56, 14).filter(|r| r.width >= 30 && r.height >= 8) else {
        return too_small_fallback(buf, area, app);
    };
    let inner = dialog::frame(buf, rect, "Layout", theme);
    hits.push(rect, Target::DialogBody);
    let [main, _, footer, actions] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner.inner(ratatui::layout::Margin::new(1, 0)));
    let [list, _, preview] = Layout::horizontal([
        Constraint::Length(18),
        Constraint::Length(2),
        Constraint::Min(0),
    ])
    .areas(main);
    for (i, preset) in Preset::ALL
        .iter()
        .enumerate()
        .take(usize::from(list.height))
    {
        let row = Rect::new(list.x, list.y + i as u16, list.width, 1);
        let style = if i == highlighted {
            theme.focus()
        } else {
            theme.panel()
        };
        let marker = if i == highlighted { "▸ " } else { "  " };
        Span::styled(
            fit_width(&format!("{marker}{}", preset.label()), row.width),
            style,
        )
        .render(row, buf);
        hits.push(row, Target::LayoutRow(i));
    }
    // Live preview of the highlighted preset, drawn with the real layout function.
    let preset = Preset::ALL[highlighted];
    let ids: Vec<u32> = (1..=preset.slots() as u32).collect();
    let tiles = tile::layout(&preset.build(&ids), preview);
    for (id, r) in &tiles.panes {
        buf.set_style(*r, theme.selection());
        if r.width > 0 && r.height > 0 {
            Span::styled(format!("{id}"), theme.selection())
                .render(Rect::new(r.x + r.width / 2, r.y + r.height / 2, 1, 1), buf);
        }
    }
    for d in &tiles.dividers {
        let glyph = if d.axis == Axis::Cols { "│" } else { "─" };
        for y in d.rect.top()..d.rect.bottom() {
            for x in d.rect.left()..d.rect.right() {
                buf[(x, y)]
                    .set_symbol(glyph)
                    .set_style(theme.panel().patch(theme.accent()));
            }
        }
    }
    let drops = app.preset_drops(preset);
    let (text, style) = if drops > 0 {
        (
            format!("applying closes {drops} pane(s)"),
            theme.panel().fg(theme.danger),
        )
    } else {
        (
            "click again or ↵ to apply · tab buttons".to_string(),
            theme.panel().patch(theme.muted()),
        )
    };
    Span::styled(truncate_to_width(&text, footer.width), style).render(footer, buf);
    dialog::action_row(
        buf,
        actions,
        ("apply", "cancel"),
        focused,
        drops > 0,
        theme,
        |r, b| hits.push(r, Target::Button(b)),
    );
}

fn render_confirm(
    buf: &mut Buffer,
    area: Rect,
    app: &App,
    pane: u32,
    focused: DialogButton,
    hits: &mut HitMap<Target>,
) {
    let theme = &app.theme;
    dialog::dim(buf, area);
    let Some(rect) = centered_rect(area, 44, 7) else {
        return too_small_fallback(buf, area, app);
    };
    let inner = dialog::frame(buf, rect, "Close pane", theme);
    hits.push(rect, Target::DialogBody);
    let [msg, _, actions] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner.inner(ratatui::layout::Margin::new(1, 0)));
    Paragraph::new(format!(
        "Close {}? Its sibling takes the space.",
        pane_title(pane)
    ))
    .wrap(Wrap { trim: true })
    .style(theme.panel())
    .render(msg, buf);
    dialog::action_row(
        buf,
        actions,
        ("close", "cancel"),
        focused,
        true,
        theme,
        |r, b| hits.push(r, Target::Button(b)),
    );
}

fn too_small_fallback(buf: &mut Buffer, area: Rect, app: &App) {
    let row = Rect::new(area.x, area.bottom().saturating_sub(1), area.width, 1);
    Span::styled(
        fit_width("terminal too small — esc to cancel", row.width),
        app.theme.focus(),
    )
    .render(row, buf);
}
