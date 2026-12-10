//! Render: draws from state and returns the frame hit map; never mutates `App` (`ui.pure-render`).

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Widget, Wrap},
};

use crate::{
    app::{App, Mode, Overlay, Target, pane_title},
    desk::{self, WinButton, WinState},
    dialog::{self, DialogButton},
    gallery,
    geom::{centered_rect, fit_width, text_width, truncate_to_width},
    hitmap::HitMap,
    palette::{self, PaletteHit, PaletteState},
    tile::{self, Axis, Preset},
    toast::Level,
    tooltip,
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
    if app.is_mobile() {
        crate::mobile::render(buf, area, app, &mut hits);
        return hits;
    }
    let [work, bar] = Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
    match app.mode {
        Mode::Tile => render_tiles(buf, work, app, &mut hits),
        Mode::Desk => render_desk(buf, work, app, &mut hits),
        Mode::Gallery => crate::gallery::render(buf, work, app, &mut hits),
    }
    render_bar(buf, bar, app, &mut hits);
    // Toasts: above content, below every overlay (toast.md).
    render_toasts(buf, work, app, &mut hits);
    render_tooltip(buf, work, app);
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
        Some(Overlay::Info { scroll }) => render_info(buf, area, app, *scroll, &mut hits),
        Some(Overlay::Palette(state)) => render_palette(buf, area, app, state, &mut hits),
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

fn render_desk(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    buf.set_style(area, Style::new().bg(theme.desktop_bg));
    hits.push(area, Target::Desktop);
    // The snap grid is hidden; it appears only while a window is being dragged.
    if app.win_drag.is_some() {
        for y in desk::grid_lines(area.y, area.height, desk::GRID_ROWS) {
            for x in desk::grid_lines(area.x, area.width, desk::GRID_COLS) {
                if x < area.right() && y < area.bottom() {
                    buf[(x, y)].set_symbol("·").set_style(theme.muted());
                }
            }
        }
    }
    for (z, win) in app.desk.windows.iter().enumerate() {
        if win.state == WinState::Minimized {
            continue;
        }
        let frame = match win.state {
            WinState::Maximized { .. } => area,
            _ => desk::fit(win.rect, area),
        };
        if frame.width < 3 || frame.height < 3 {
            continue;
        }
        let focused = app.desk.focus == Some(win.id);
        let dragging = app.win_drag.is_some_and(|d| d.id == win.id);
        let border = if focused || dragging {
            theme.accent()
        } else {
            theme.muted()
        };
        Clear.render(frame, buf);
        let title_style = if focused {
            theme.focus()
        } else {
            theme.panel()
        };
        let block = Block::bordered()
            .border_type(if focused {
                BorderType::Thick
            } else {
                BorderType::Plain
            })
            .border_style(border)
            .style(theme.panel());
        let inner = block.inner(frame);
        block.render(frame, buf);
        // Container first, then handles, title bar and buttons (contracts C2 push order).
        hits.push(frame, Target::Window(win.id));
        if !matches!(win.state, WinState::Maximized { .. }) {
            for (rect, edges) in desk::handles(frame) {
                hits.push(rect, Target::Edge(win.id, edges));
            }
        }
        let bar = Rect::new(frame.x + 1, frame.y, frame.width - 2, 1);
        hits.push(bar, Target::TitleBar(win.id));
        let buttons = [
            (WinButton::Minimize, " _ "),
            (WinButton::Maximize, " □ "),
            (WinButton::Close, " × "),
        ];
        let show_buttons = bar.width >= 9 + 6;
        let title_w = if show_buttons {
            bar.width - 9
        } else {
            bar.width
        };
        let title = format!(" {} ", win.title);
        Span::styled(truncate_to_width(&title, title_w), title_style)
            .render(Rect::new(bar.x, bar.y, title_w, 1), buf);
        if show_buttons {
            for (i, (button, glyph)) in buttons.into_iter().enumerate() {
                let rect = Rect::new(bar.right() - 9 + 3 * i as u16, bar.y, 3, 1);
                let hovered = app.hover == Some(Target::WinBtn(win.id, button));
                let style = match (button, hovered) {
                    (WinButton::Close, true) => theme.danger_focus(),
                    (_, true) => theme.focus(),
                    _ => border,
                };
                Span::styled(glyph, style).render(rect, buf);
                hits.push(rect, Target::WinBtn(win.id, button));
            }
        }
        let state = match win.state {
            WinState::Maximized { .. } => "maximized",
            _ => "normal",
        };
        let lines = [
            format!("z {} · {state}", z + 1),
            format!("{},{}  {}×{}", frame.x, frame.y, frame.width, frame.height),
            String::new(),
            "drag title: move".into(),
            "drag edge/corner: resize".into(),
            "right-click: menu".into(),
        ];
        let lines: Vec<Line> = lines
            .iter()
            .map(|l| {
                Line::styled(
                    format!(" {}", truncate_to_width(l, inner.width.saturating_sub(1))),
                    theme.panel(),
                )
            })
            .collect();
        Paragraph::new(lines).render(inner, buf);
    }
    if let Some(zone) = app.win_drag.and_then(|d| d.zone) {
        Block::bordered()
            .border_type(BorderType::Double)
            .border_style(theme.accent().add_modifier(Modifier::BOLD))
            .render(zone, buf);
    }
}

fn render_bar(buf: &mut Buffer, bar: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    buf.set_style(bar, theme.panel());
    hits.push(bar, Target::StatusBar);
    let bar_state = crate::hints::bar(app);
    let limit = bar
        .right()
        .saturating_sub(crate::hints::reserved(&bar_state.hints));
    let mut x = bar.x;
    let mut button = |buf: &mut Buffer, text: &str, style, target: Target| {
        let w = crate::geom::text_width(text).min(limit.saturating_sub(x));
        if w == 0 {
            return;
        }
        let rect = Rect::new(x, bar.y, w, 1);
        Span::styled(text.to_string(), style).render(rect, buf);
        hits.push(rect, target);
        x = x.saturating_add(w + 1).min(bar.right());
    };
    for (mode, label) in [
        (Mode::Tile, " F1 tile "),
        (Mode::Desk, " F2 desk "),
        (Mode::Gallery, " F4 gallery "),
    ] {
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
    } else if app.mode == Mode::Desk {
        // Taskbar: one button per window in creation order (stable, unlike z-order).
        let mut ids: Vec<_> = app
            .desk
            .windows
            .iter()
            .map(|w| (w.id, w.title.as_str(), w.state))
            .collect();
        ids.sort_by_key(|(id, ..)| *id);
        for (id, title, state) in ids {
            let style = if app.desk.focus == Some(id) {
                theme.focus()
            } else if state == WinState::Minimized {
                theme.panel().patch(theme.muted())
            } else {
                theme.selection()
            };
            let mark = if state == WinState::Minimized {
                "▫"
            } else {
                "▪"
            };
            button(
                buf,
                &format!(" {mark} {} ", truncate_to_width(title, 12)),
                style,
                Target::TaskButton(id),
            );
        }
    }
    let rest = Rect::new(x, bar.y, bar.right().saturating_sub(x), 1);
    let placed = crate::hints::layout(bar_state.message.as_deref(), &bar_state.hints, rest.width);
    if let Some(message) = &bar_state.message
        && placed.message > 0
    {
        Span::styled(truncate_to_width(message, placed.message), theme.panel())
            .render(Rect::new(rest.x, rest.y, placed.message, 1), buf);
    }
    for (i, dx) in placed.hints {
        let hint = &bar_state.hints[i];
        let rect = Rect::new(rest.x + dx, rest.y, hint.width(), 1);
        let target = hint.press.map(Target::Hint);
        let hovered = target.is_some() && app.hover == target;
        let (key_style, label_style) = if hovered {
            (theme.hover(), theme.hover())
        } else {
            (Style::new(), theme.muted())
        };
        Line::from(vec![
            Span::styled(
                hint.key,
                theme
                    .panel()
                    .patch(theme.accent())
                    .add_modifier(Modifier::BOLD)
                    .patch(key_style),
            ),
            Span::raw(" "),
            Span::styled(hint.label, theme.panel().patch(label_style)),
        ])
        .render(rect, buf);
        if let Some(target) = target {
            hits.push(rect, target);
        }
    }
}

fn render_toasts(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    for (id, rect) in crate::toast::layout(&app.toasts, area) {
        let Some(t) = app.toasts.items.iter().find(|t| t.id == id) else {
            continue;
        };
        let border = match t.level {
            Level::Info => theme.muted(),
            Level::Warning => theme.accent(),
            Level::Error => Style::new().fg(theme.danger).add_modifier(Modifier::BOLD),
        };
        let hovered = app.hover == Some(Target::Toast(id));
        Clear.render(rect, buf);
        let block = Block::bordered()
            .border_type(if hovered {
                BorderType::Thick
            } else {
                BorderType::Plain
            })
            .border_style(border)
            .style(theme.panel());
        let inner = block.inner(rect);
        block.render(rect, buf);
        let text = Rect::new(
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(2),
            inner.height,
        );
        let lines: Vec<Line> = crate::toast::wrap(&crate::toast::label(t), text.width)
            .into_iter()
            .map(Line::raw)
            .collect();
        Paragraph::new(lines).render(text, buf);
        hits.push(rect, Target::Toast(id));
    }
}

/// The hover popup (`tooltip.md`): never in the hit map, so it never blocks a click; drawn
/// only once an overlay is not up and the dwell has armed.
fn render_tooltip(buf: &mut Buffer, area: Rect, app: &App) {
    if app.overlay.is_some() || app.hover_ticks < tooltip::DWELL_TICKS {
        return;
    }
    let Some(target) = &app.hover else { return };
    let Some(text) = gallery::tip_for(target) else {
        return;
    };
    let Some(anchor) = app.hits.rect_of(target) else {
        return;
    };
    let Some(rect) = tooltip::place(anchor, text, area) else {
        return;
    };
    Clear.render(rect, buf);
    let style = app.theme.panel().patch(app.theme.accent());
    Span::styled(fit_width(&format!(" {text} "), rect.width), style).render(rect, buf);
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

/// Info dialog: one "close" button (mapped to Cancel); long content scrolls, the action row
/// stays on its own row.
fn render_info(buf: &mut Buffer, area: Rect, app: &App, scroll: u16, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    dialog::dim(buf, area);
    let Some(rect) = centered_rect(area, 72, 14) else {
        return too_small_fallback(buf, area, app);
    };
    let inner = dialog::frame(buf, rect, "About this page", theme);
    hits.push(rect, Target::DialogBody);
    let [content, _, actions] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner.inner(ratatui::layout::Margin::new(1, 0)));
    let lines: Vec<Line> = (0..crate::gallery::INFO_LINES)
        .map(|i| Line::raw(crate::gallery::info_line(i)))
        .collect();
    let max = (crate::gallery::INFO_LINES as u16).saturating_sub(content.height);
    Paragraph::new(lines)
        .style(theme.panel())
        .scroll((scroll.min(max), 0))
        .render(content, buf);
    let label = " esc close ";
    let w = crate::geom::text_width(label).min(actions.width);
    let button = Rect::new(
        actions.right().saturating_sub(w),
        actions.y,
        w,
        actions.height.min(1),
    );
    Span::styled(label, theme.focus()).render(button, buf);
    hits.push(button, Target::Button(DialogButton::Cancel));
}

fn render_palette(
    buf: &mut Buffer,
    area: Rect,
    app: &App,
    state: &PaletteState,
    hits: &mut HitMap<Target>,
) {
    let theme = &app.theme;
    dialog::dim(buf, area);
    let Some(rect) = centered_rect(area, 56, 12) else {
        return too_small_fallback(buf, area, app);
    };
    let inner = dialog::frame(buf, rect, "palette", theme);
    hits.push(rect, Target::Palette(PaletteHit::Body));
    let [query, _, list] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .areas(inner.inner(ratatui::layout::Margin::new(1, 0)));
    let query_text = format!("> {}", state.query);
    Paragraph::new(query_text)
        .style(theme.panel())
        .render(query, buf);
    let before_cursor: String = state.query.chars().take(state.cursor).collect();
    let cursor_x = query.x + text_width("> ") + text_width(&before_cursor);
    if cursor_x < query.right() {
        buf.set_style(
            Rect::new(cursor_x, query.y, 1, 1),
            Style::new().add_modifier(Modifier::REVERSED),
        );
    }
    let entries = app.palette_entries();
    let matches = palette::filter(&entries, &state.query);
    let visible = usize::from(list.height);
    let first = state.highlighted.saturating_sub(visible.saturating_sub(1));
    for (row, (i, (idx, positions))) in matches
        .iter()
        .enumerate()
        .skip(first)
        .take(visible)
        .enumerate()
    {
        let entry = &entries[*idx];
        let row_rect = Rect::new(list.x, list.y + row as u16, list.width, 1);
        let style = if i == state.highlighted {
            theme.focus()
        } else if entry.enabled {
            theme.panel()
        } else {
            theme.panel().patch(theme.muted())
        };
        let hint_w = text_width(entry.hint);
        let label_w = row_rect.width.saturating_sub(hint_w + 2);
        let fitted = fit_width(&entry.label, label_w);
        let mut spans = vec![Span::raw(" ")];
        for (ci, ch) in fitted.chars().enumerate() {
            let hit = positions.contains(&ci);
            let cs = if hit {
                style.add_modifier(Modifier::BOLD)
            } else {
                style
            };
            spans.push(Span::styled(ch.to_string(), cs));
        }
        if hint_w > 0 && row_rect.width > hint_w + 2 {
            let hint_style = if i == state.highlighted {
                style
            } else {
                style.patch(theme.muted())
            };
            spans.push(Span::styled(format!("{} ", entry.hint), hint_style));
        }
        Line::from(spans).style(style).render(row_rect, buf);
        hits.push(row_rect, Target::Palette(PaletteHit::Row(i)));
    }
}
