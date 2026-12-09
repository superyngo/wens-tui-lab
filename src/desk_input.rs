//! Desktop-mode input: window drag sessions (contracts C11), keyboard paths, context menus.

use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind},
    layout::Rect,
};

use crate::{
    app::{Action, App, Target},
    desk::{self, Edges, GRID_COLS, GRID_ROWS, WinButton, WinId, WinState},
    menu::MenuItem,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeskAction {
    Button(WinId, WinButton),
    Raise(WinId),
    SnapLeft(WinId),
    SnapRight(WinId),
    NewWindow,
    TileAll,
    Cascade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinDragKind {
    /// Pointer offset inside the window at press.
    Move {
        grab: (u16, u16),
    },
    Resize {
        edges: Edges,
    },
}

/// A window drag session: the window rect and desk area come from the frame the user pressed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinDrag {
    pub id: WinId,
    pub kind: WinDragKind,
    pub original: Rect,
    /// Restore state at press, so Esc can undo a "drag restores a maximized window".
    pub original_state: WinState,
    pub desk: Rect,
    /// Edge-snap target shown as a preview while moving; applied on release.
    pub zone: Option<Rect>,
}

impl App {
    fn desk_area(&self) -> Rect {
        self.hits.rect_of(&Target::Desktop).unwrap_or_default()
    }

    /// Frame rect as drawn (already clamped into the desk).
    fn drawn_rect(&self, id: WinId) -> Option<Rect> {
        self.hits.rect_of(&Target::Window(id))
    }

    pub fn desk_mouse(&mut self, kind: MouseEventKind, target: Target, x: u16, y: u16) {
        if kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        let desk = self.desk_area();
        match target {
            Target::WinBtn(id, button) => self.desk_perform(DeskAction::Button(id, button)),
            Target::TitleBar(id) => {
                self.desk.raise(id);
                let Some(drawn) = self.drawn_rect(id) else {
                    return;
                };
                let Some(win) = self.desk.get_mut(id) else {
                    return;
                };
                let original_state = win.state;
                let (original, grab) = match win.state {
                    // Dragging a maximized window restores its size under the pointer.
                    WinState::Maximized { restore } => {
                        win.state = WinState::Normal;
                        let grab = (x.saturating_sub(drawn.x).min(restore.width / 2), 0);
                        win.rect = desk::fit(
                            Rect::new(
                                x.saturating_sub(grab.0),
                                drawn.y,
                                restore.width,
                                restore.height,
                            ),
                            desk,
                        );
                        (drawn, grab)
                    }
                    _ => (drawn, (x - drawn.x, y - drawn.y)),
                };
                self.win_drag = Some(WinDrag {
                    id,
                    kind: WinDragKind::Move { grab },
                    original,
                    original_state,
                    desk,
                    zone: None,
                });
            }
            Target::Edge(id, edges) => {
                self.desk.raise(id);
                let maximized = matches!(
                    self.desk.get(id).map(|w| w.state),
                    Some(WinState::Maximized { .. })
                );
                if let (Some(original), false) = (self.drawn_rect(id), maximized) {
                    self.win_drag = Some(WinDrag {
                        id,
                        kind: WinDragKind::Resize { edges },
                        original,
                        original_state: WinState::Normal,
                        desk,
                        zone: None,
                    });
                }
            }
            Target::Window(id) => self.desk.raise(id),
            Target::TaskButton(id) => {
                let Some(win) = self.desk.get(id) else { return };
                let on_top = self.desk.focus == Some(id) && self.desk.top_visible() == Some(id);
                if win.state != WinState::Minimized && on_top {
                    // Second click on the active window's button minimizes it (`ui.toggle-close`).
                    self.desk.minimize(id);
                } else {
                    self.desk.raise(id);
                }
            }
            Target::Desktop => self.desk.focus = None,
            _ => {}
        }
    }

    /// Feed one mouse event to an active session; `None` ends it.
    pub fn continue_win_drag(
        &mut self,
        mut drag: WinDrag,
        kind: MouseEventKind,
        x: u16,
        y: u16,
    ) -> Option<WinDrag> {
        match kind {
            MouseEventKind::Drag(MouseButton::Left) => {
                let current = self.desk.get(drag.id)?.rect;
                let rect = match drag.kind {
                    WinDragKind::Move { grab } => {
                        drag.zone = desk::snap_zone((x, y), drag.desk);
                        desk::moved(current, grab, (x, y), drag.desk)
                    }
                    WinDragKind::Resize { edges } => {
                        desk::resized(drag.original, edges, (x, y), drag.desk)
                    }
                };
                self.desk.get_mut(drag.id)?.rect = rect;
                Some(drag)
            }
            MouseEventKind::Up(_) => {
                if let (Some(zone), Some(win)) = (drag.zone, self.desk.get_mut(drag.id)) {
                    // Restoring later returns to the size the window had while being dragged.
                    let restore = win.rect;
                    win.rect = zone;
                    win.state = if zone == drag.desk {
                        WinState::Maximized { restore }
                    } else {
                        WinState::Normal
                    };
                }
                None
            }
            _ => Some(drag),
        }
    }

    pub fn cancel_win_drag(&mut self, drag: WinDrag) {
        if let Some(win) = self.desk.get_mut(drag.id) {
            win.rect = drag.original;
            win.state = drag.original_state;
        }
        self.status = "move cancelled".into();
    }

    pub fn desk_key(&mut self, key: KeyEvent) {
        let desk = self.desk_area();
        let visible: Vec<WinId> = self
            .desk
            .windows
            .iter()
            .filter(|w| w.state != WinState::Minimized)
            .map(|w| w.id)
            .collect();
        let focus = self.desk.focus;
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            // Tab raises the bottom-most window, so repeated Tab cycles the whole stack.
            KeyCode::Tab => {
                if let Some(&id) = visible.first() {
                    self.desk.raise(id);
                }
            }
            KeyCode::BackTab => {
                if visible.len() > 1 {
                    let top = visible[visible.len() - 1];
                    let i = self
                        .desk
                        .windows
                        .iter()
                        .position(|w| w.id == top)
                        .unwrap_or(0);
                    let w = self.desk.windows.remove(i);
                    self.desk.windows.insert(0, w);
                    self.desk.focus = self.desk.top_visible();
                }
            }
            KeyCode::Char('n') => self.desk_perform(DeskAction::NewWindow),
            KeyCode::Char('t') => self.desk_perform(DeskAction::TileAll),
            KeyCode::Char('c') => self.desk_perform(DeskAction::Cascade),
            KeyCode::Char('m') | KeyCode::Menu => {
                if let Some(rect) = focus.and_then(|id| self.drawn_rect(id)) {
                    self.open_context(
                        Target::Window(focus.unwrap_or_default()),
                        rect.x + 1,
                        rect.y + 1,
                    );
                } else {
                    self.open_context(Target::Desktop, desk.x + 1, desk.y + 1);
                }
            }
            _ => {
                let Some(id) = focus else { return };
                match key.code {
                    KeyCode::Char('x') => {
                        self.desk_perform(DeskAction::Button(id, WinButton::Close))
                    }
                    KeyCode::Char('-') | KeyCode::Char('_') => {
                        self.desk_perform(DeskAction::Button(id, WinButton::Minimize))
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Enter => {
                        self.desk_perform(DeskAction::Button(id, WinButton::Maximize))
                    }
                    KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down => {
                        self.step_window(id, key.code, shift, desk)
                    }
                    _ => {}
                }
            }
        }
    }

    /// Keyboard path for move (arrows) and resize (Shift+arrows), one grid cell per press.
    fn step_window(&mut self, id: WinId, code: KeyCode, resize: bool, desk: Rect) {
        let Some(r) = self.drawn_rect(id) else { return };
        let dx = (desk.width / GRID_COLS).max(1);
        let dy = (desk.height / GRID_ROWS).max(1);
        let next = match (code, resize) {
            (KeyCode::Left, false) => Rect {
                x: r.x.saturating_sub(dx),
                ..r
            },
            (KeyCode::Right, false) => Rect { x: r.x + dx, ..r },
            (KeyCode::Up, false) => Rect {
                y: r.y.saturating_sub(dy),
                ..r
            },
            (KeyCode::Down, false) => Rect { y: r.y + dy, ..r },
            (KeyCode::Left, true) => Rect {
                width: r.width.saturating_sub(dx),
                ..r
            },
            (KeyCode::Right, true) => Rect {
                width: r.width + dx,
                ..r
            },
            (KeyCode::Up, true) => Rect {
                height: r.height.saturating_sub(dy),
                ..r
            },
            (KeyCode::Down, true) => Rect {
                height: r.height + dy,
                ..r
            },
            _ => r,
        };
        if let Some(w) = self.desk.get_mut(id) {
            w.state = WinState::Normal;
            w.rect = desk::fit(next, desk);
        }
    }

    pub fn desk_perform(&mut self, action: DeskAction) {
        let desk = self.desk_area();
        match action {
            DeskAction::Button(id, WinButton::Minimize) => self.desk.minimize(id),
            DeskAction::Button(id, WinButton::Maximize) => self.desk.toggle_maximize(id, desk),
            DeskAction::Button(id, WinButton::Close) => {
                let title = self
                    .desk
                    .get(id)
                    .map(|w| w.title.clone())
                    .unwrap_or_default();
                self.desk.close(id);
                self.status = format!("closed {title}");
            }
            DeskAction::SnapLeft(id) | DeskAction::SnapRight(id) => {
                let half = desk.width / 2;
                let rect = if matches!(action, DeskAction::SnapLeft(_)) {
                    Rect::new(desk.x, desk.y, half, desk.height)
                } else {
                    Rect::new(desk.x + half, desk.y, desk.width - half, desk.height)
                };
                self.desk.raise(id);
                if let Some(w) = self.desk.get_mut(id) {
                    w.state = WinState::Normal;
                    w.rect = rect;
                }
            }
            DeskAction::Raise(id) => self.desk.raise(id),
            DeskAction::NewWindow => {
                self.desk.open(desk);
            }
            DeskAction::TileAll => self.desk.tile_all(desk),
            DeskAction::Cascade => self.desk.cascade(desk),
        }
    }

    pub fn desk_context(&self, target: &Target) -> Option<(String, Vec<MenuItem<Action>>)> {
        let a = |d| Action::Desk(d);
        match target {
            Target::Window(id)
            | Target::TitleBar(id)
            | Target::Edge(id, _)
            | Target::WinBtn(id, _) => {
                let w = self.desk.get(*id)?;
                let max = matches!(w.state, WinState::Maximized { .. });
                Some((
                    w.title.clone(),
                    vec![
                        MenuItem::new(
                            if max { "Restore" } else { "Maximize" },
                            "+",
                            a(DeskAction::Button(*id, WinButton::Maximize)),
                        ),
                        MenuItem::new(
                            "Minimize",
                            "-",
                            a(DeskAction::Button(*id, WinButton::Minimize)),
                        ),
                        MenuItem::new("Snap left half", "", a(DeskAction::SnapLeft(*id))),
                        MenuItem::new("Snap right half", "", a(DeskAction::SnapRight(*id))),
                        MenuItem::new("Close", "x", a(DeskAction::Button(*id, WinButton::Close))),
                    ],
                ))
            }
            Target::TaskButton(id) => {
                let w = self.desk.get(*id)?;
                let min = w.state == WinState::Minimized;
                Some((
                    w.title.clone(),
                    vec![
                        if min {
                            MenuItem::new("Restore", "", a(DeskAction::Raise(*id)))
                        } else {
                            MenuItem::new(
                                "Minimize",
                                "-",
                                a(DeskAction::Button(*id, WinButton::Minimize)),
                            )
                        },
                        MenuItem::new(
                            "Close window",
                            "x",
                            a(DeskAction::Button(*id, WinButton::Close)),
                        ),
                    ],
                ))
            }
            Target::Desktop => {
                let any = self
                    .desk
                    .windows
                    .iter()
                    .any(|w| w.state != WinState::Minimized);
                Some((
                    "desktop".into(),
                    vec![
                        MenuItem::new("New window", "n", a(DeskAction::NewWindow)),
                        MenuItem::new("Tile windows", "t", a(DeskAction::TileAll)).enabled(any),
                        MenuItem::new("Cascade windows", "c", a(DeskAction::Cascade)).enabled(any),
                    ],
                ))
            }
            _ => None,
        }
    }
}
