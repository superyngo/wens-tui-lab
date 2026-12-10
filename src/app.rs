//! App state and input (the State + Input parts of contracts C1).

use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};

use crate::{
    desk::{Desk, Edges, WinButton, WinId},
    desk_input::{DeskAction, WinDrag},
    dialog::DialogButton,
    gallery::{GAction, GTarget, Gallery},
    hitmap::HitMap,
    menu::{Menu, MenuAnchor, MenuHit, MenuItem},
    mobile::{MTarget, Mobile},
    palette::{PaletteHit, PaletteState},
    theme::Theme,
    tile::{self, Axis, Divider, Node, PaneId, Preset, SplitPath},
    toast::Toasts,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Tile,
    Desk,
    Gallery,
}

/// Everything clickable in a frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Pane(PaneId),
    /// Carries the divider geometry of the frame it was drawn in, so a drag starts from
    /// what the user saw (contracts C2).
    Divider(Divider),
    ModeTab(Mode),
    LayoutButton,
    StatusBar,
    Menu(MenuHit),
    LayoutRow(usize),
    Button(DialogButton),
    DialogBody,
    Desktop,
    Window(WinId),
    TitleBar(WinId),
    WinBtn(WinId, WinButton),
    Edge(WinId, Edges),
    TaskButton(WinId),
    Mobile(MTarget),
    Gallery(GTarget),
    /// A key-hint; a click sends its key (key-hint-bar.md).
    Hint(KeyEvent),
    Toast(u64),
    Palette(PaletteHit),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    SplitRight(PaneId),
    SplitDown(PaneId),
    Close(PaneId),
    OpenLayout,
    Reset(SplitPath),
    Flip(SplitPath),
    Swap(SplitPath),
    Mode(Mode),
    Desk(DeskAction),
    Gallery(GAction),
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Overlay {
    Menu(Menu<Action>),
    Layout {
        highlighted: usize,
        focused: DialogButton,
    },
    ConfirmClose {
        pane: PaneId,
        focused: DialogButton,
    },
    /// Info dialog (one 'close' button, mapped to Cancel) with scrolling content.
    Info {
        scroll: u16,
    },
    Palette(PaletteState),
}

/// A divider drag session: geometry is captured at press and owns the pointer until release.
#[derive(Debug, Clone, PartialEq)]
pub struct DividerDrag {
    pub divider: Divider,
    pub original: f32,
}

pub struct App {
    pub mode: Mode,
    pub root: Node,
    pub focus: PaneId,
    pub next_id: PaneId,
    pub overlay: Option<Overlay>,
    pub drag: Option<DividerDrag>,
    pub desk: Desk,
    pub win_drag: Option<WinDrag>,
    pub mobile: Mobile,
    pub gallery: Gallery,
    pub toasts: Toasts,
    /// Terminal size of the last frame; picks the mobile view (`mobile.rs`).
    pub size: (u16, u16),
    pub hover: Option<Target>,
    /// Ticks the pointer has sat on `hover` (`tooltip.md`): a popup appears at
    /// `tooltip::DWELL_TICKS`.
    pub hover_ticks: u16,
    pub hits: HitMap<Target>,
    pub theme: Theme,
    pub status: String,
    pub quit: bool,
}

const TITLES: [&str; 5] = ["editor", "terminal", "ＷＩＤＥ files", "logs", "preview"];

pub fn pane_title(id: PaneId) -> String {
    format!(
        "{} #{id}",
        TITLES[(id as usize).saturating_sub(1) % TITLES.len()]
    )
}

impl App {
    pub fn new(mode: Mode, theme: Theme) -> Self {
        Self {
            mode,
            root: Preset::MainStack.build(&[1, 2, 3]),
            focus: 1,
            next_id: 4,
            overlay: None,
            drag: None,
            desk: Desk::demo(),
            win_drag: None,
            mobile: Mobile::default(),
            gallery: Gallery::default(),
            toasts: Toasts::default(),
            size: (80, 24),
            hover: None,
            hover_ticks: 0,
            hits: HitMap::default(),
            theme,
            status: String::new(),
            quit: false,
        }
    }

    fn mint(&mut self) -> PaneId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn on_resize(&mut self) {
        // A resize closes anchored popups and ends drags (contracts C3, C6).
        if matches!(self.overlay, Some(Overlay::Menu(_))) {
            self.overlay = None;
        }
        self.drag = None;
        self.win_drag = None;
        self.gallery.drag = None;
        self.mobile.press = None;
        self.hover_ticks = 0;
    }

    // ---------------------------------------------------------------- keyboard

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.quit = true;
            return;
        }
        // Any key dismisses a tooltip popup (`tooltip.md`); dwelling again re-arms it.
        self.hover_ticks = 0;
        if self.is_mobile() && self.drag.is_none() && self.win_drag.is_none() {
            // Overlays from the desktop view don't carry over into the mobile shell.
            self.overlay = None;
            self.mobile_key(key);
            return;
        }
        // A result message lasts until the next key or click (key-hint-bar.md).
        self.status.clear();
        if let Some(drag) = self.drag.take() {
            // Esc cancels the drag and restores; any other key ends it where it is.
            if key.code == KeyCode::Esc {
                self.root.set_ratio(&drag.divider.path, drag.original);
                self.status = "resize cancelled".into();
            }
            return;
        }
        if let Some(drag) = self.win_drag.take() {
            if key.code == KeyCode::Esc {
                self.cancel_win_drag(drag);
            }
            return;
        }
        if self.gallery.drag.is_some() {
            if key.code == KeyCode::Esc {
                self.cancel_gallery_drag();
            } else {
                self.gallery.drag = None;
            }
            return;
        }
        if let Some(overlay) = self.overlay.take() {
            self.overlay_key(overlay, key);
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::F(1) => self.mode = Mode::Tile,
            KeyCode::F(2) => self.mode = Mode::Desk,
            KeyCode::F(3) => self.mobile.force = true,
            KeyCode::F(4) => self.mode = Mode::Gallery,
            // Toasts never take focus, so they get one global key instead (toast.md).
            KeyCode::Char('x') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.toasts.dismiss_newest()
            }
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.overlay = Some(Overlay::Palette(PaletteState::default()));
            }
            _ if self.mode == Mode::Tile => self.tile_key(key),
            _ if self.mode == Mode::Gallery => self.gallery_key(key),
            _ => self.desk_key(key),
        }
    }

    fn tile_key(&mut self, key: KeyEvent) {
        let leaves = self.root.leaves();
        let at = leaves.iter().position(|id| *id == self.focus).unwrap_or(0);
        match key.code {
            KeyCode::Tab => self.focus = leaves[(at + 1) % leaves.len()],
            KeyCode::BackTab => self.focus = leaves[(at + leaves.len() - 1) % leaves.len()],
            KeyCode::Char('|') | KeyCode::Char('v') => self.perform(Action::SplitRight(self.focus)),
            KeyCode::Char('-') | KeyCode::Char('s') => self.perform(Action::SplitDown(self.focus)),
            KeyCode::Char('x') => self.perform(Action::Close(self.focus)),
            KeyCode::Char('L') | KeyCode::Char('l') => self.perform(Action::OpenLayout),
            KeyCode::Char('[') => self.nudge(-0.05),
            KeyCode::Char(']') => self.nudge(0.05),
            // Keyboard path to the right-click menu (`ui.overflow-scrolls`).
            KeyCode::Char('m') | KeyCode::Menu => {
                if let Some(rect) = self.hits.rect_of(&Target::Pane(self.focus)) {
                    self.open_context(Target::Pane(self.focus), rect.x + 1, rect.y + 1);
                }
            }
            _ => {}
        }
    }

    /// Move the split that directly contains the focused pane.
    fn nudge(&mut self, delta: f32) {
        let Some(mut path) = self.root.path_to(self.focus) else {
            return;
        };
        if path.pop().is_none() {
            return;
        }
        if let Some(r) = self.root.ratio(&path) {
            self.root.set_ratio(&path, (r + delta).clamp(0.1, 0.9));
        }
    }

    fn overlay_key(&mut self, overlay: Overlay, key: KeyEvent) {
        self.overlay = match overlay {
            Overlay::Menu(mut menu) => match key.code {
                KeyCode::Esc => None,
                KeyCode::Up | KeyCode::Char('k') => {
                    menu.step(-1);
                    Some(Overlay::Menu(menu))
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    menu.step(1);
                    Some(Overlay::Menu(menu))
                }
                KeyCode::Home | KeyCode::Char('g') => {
                    menu.edge(false);
                    Some(Overlay::Menu(menu))
                }
                KeyCode::End | KeyCode::Char('G') => {
                    menu.edge(true);
                    Some(Overlay::Menu(menu))
                }
                KeyCode::Enter => {
                    self.overlay = None;
                    if let Some(action) = menu.action(menu.highlighted) {
                        self.perform(action);
                    }
                    return;
                }
                _ => Some(Overlay::Menu(menu)),
            },
            Overlay::Layout {
                mut highlighted,
                mut focused,
            } => {
                let last = Preset::ALL.len() - 1;
                match key.code {
                    KeyCode::Esc => return,
                    KeyCode::Enter if focused == DialogButton::Cancel => return,
                    KeyCode::Enter => {
                        self.apply_preset(Preset::ALL[highlighted]);
                        return;
                    }
                    KeyCode::Up | KeyCode::Char('k') => highlighted = highlighted.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => highlighted = (highlighted + 1).min(last),
                    KeyCode::Home | KeyCode::Char('g') => highlighted = 0,
                    KeyCode::End | KeyCode::Char('G') => highlighted = last,
                    KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                        focused = focused.toggle()
                    }
                    _ => {}
                }
                Some(Overlay::Layout {
                    highlighted,
                    focused,
                })
            }
            Overlay::ConfirmClose { pane, mut focused } => match key.code {
                KeyCode::Esc | KeyCode::Char('n') => None,
                KeyCode::Char('y') => {
                    self.close_pane(pane);
                    None
                }
                KeyCode::Enter => {
                    if focused == DialogButton::Primary {
                        self.close_pane(pane);
                    }
                    None
                }
                KeyCode::Tab | KeyCode::BackTab | KeyCode::Left | KeyCode::Right => {
                    focused = focused.toggle();
                    Some(Overlay::ConfirmClose { pane, focused })
                }
                _ => Some(Overlay::ConfirmClose { pane, focused }),
            },
            Overlay::Info { scroll } => {
                let last = crate::gallery::INFO_LINES as u16 - 1;
                let scroll = match key.code {
                    KeyCode::Esc | KeyCode::Enter => return,
                    KeyCode::Up | KeyCode::Char('k') => scroll.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => (scroll + 1).min(last),
                    KeyCode::PageUp => scroll.saturating_sub(10),
                    KeyCode::PageDown => (scroll + 10).min(last),
                    KeyCode::Home => 0,
                    KeyCode::End => last,
                    _ => scroll,
                };
                Some(Overlay::Info { scroll })
            }
            Overlay::Palette(mut state) => {
                let entries = self.palette_entries();
                let matches = crate::palette::filter(&entries, &state.query);
                match key.code {
                    KeyCode::Esc if state.query.is_empty() => return,
                    KeyCode::Esc => {
                        state.query.clear();
                        state.cursor = 0;
                        state.highlighted = 0;
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Enter => {
                        if let Some(&(idx, _)) = matches.get(state.highlighted) {
                            let entry = &entries[idx];
                            if entry.enabled {
                                let action = entry.action.clone();
                                self.perform(action);
                            }
                        }
                        return;
                    }
                    KeyCode::Up => {
                        state.step(-1, &matches, &entries);
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Down => {
                        state.step(1, &matches, &entries);
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Left => {
                        state.left();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Right => {
                        state.right();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Home => {
                        state.home();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::End => {
                        state.end();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Backspace => {
                        state.backspace();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Delete => {
                        state.delete();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Char('a') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        state.home();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Char('e') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        state.end();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        state.clear_to_start();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        state.delete_word_back();
                        Some(Overlay::Palette(state))
                    }
                    KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                        state.insert(c);
                        Some(Overlay::Palette(state))
                    }
                    _ => Some(Overlay::Palette(state)),
                }
            }
        };
    }

    // ------------------------------------------------------------------- mouse

    pub fn on_mouse(&mut self, m: MouseEvent) {
        let (x, y) = (m.column, m.row);
        if self.is_mobile() && self.drag.is_none() && self.win_drag.is_none() {
            self.overlay = None;
            self.mobile_mouse(m);
            return;
        }
        // A drag session owns every mouse event until release (contracts C11).
        if let Some(drag) = &self.drag {
            match m.kind {
                MouseEventKind::Drag(MouseButton::Left) => {
                    let ratio = tile::ratio_at_pointer(&drag.divider, x, y);
                    let path = drag.divider.path.clone();
                    self.root.set_ratio(&path, ratio);
                }
                MouseEventKind::Up(_) => self.drag = None,
                _ => {}
            }
            return;
        }
        if let Some(drag) = self.win_drag.take() {
            self.win_drag = self.continue_win_drag(drag, m.kind, x, y);
            return;
        }
        if let Some(drag) = self.gallery.drag {
            self.gallery_drag_mouse(drag, m.kind, x, y);
            return;
        }
        let hit = self.hits.hit(x, y);
        if let (MouseEventKind::Down(MouseButton::Left), Some(Target::Hint(press))) = (m.kind, &hit)
        {
            // Even over a modal: the bar lists only keys valid now, so a click is that key.
            let press = *press;
            self.on_key(press);
            return;
        }
        if matches!(m.kind, MouseEventKind::Down(_)) {
            self.status.clear();
            self.hover_ticks = 0;
        }
        if m.kind == MouseEventKind::Moved {
            if let (Some(Overlay::Menu(menu)), Some(Target::Menu(MenuHit::Row(i)))) =
                (&mut self.overlay, &hit)
                && menu.items[*i].enabled
            {
                menu.highlighted = *i;
            }
            if let (Some(Overlay::Layout { highlighted, .. }), Some(Target::LayoutRow(i))) =
                (&mut self.overlay, &hit)
            {
                *highlighted = *i;
            }
            if self.hover != hit {
                self.hover_ticks = 0;
            }
            self.hover = hit;
            return;
        }
        if let Some(overlay) = self.overlay.take() {
            self.overlay_mouse(overlay, m.kind, hit, x, y);
            return;
        }
        match (m.kind, hit) {
            (MouseEventKind::Down(MouseButton::Left), Some(Target::Pane(id))) => self.focus = id,
            // A click dismisses a toast; nothing else about it is interactive (toast.md).
            (MouseEventKind::Down(MouseButton::Left), Some(Target::Toast(id))) => {
                self.toasts.dismiss(id)
            }
            (MouseEventKind::Down(MouseButton::Left), Some(Target::Divider(divider))) => {
                let original = self.root.ratio(&divider.path).unwrap_or(0.5);
                self.drag = Some(DividerDrag { divider, original });
            }
            (MouseEventKind::Down(MouseButton::Left), Some(Target::ModeTab(mode))) => {
                self.mode = mode
            }
            (MouseEventKind::Down(MouseButton::Left), Some(Target::LayoutButton)) => {
                self.perform(Action::OpenLayout)
            }
            (MouseEventKind::Down(MouseButton::Right), Some(target)) => {
                self.open_context(target, x, y)
            }
            (kind, Some(target)) if self.mode == Mode::Desk => self.desk_mouse(kind, target, x, y),
            (kind, Some(Target::Gallery(target))) => self.gallery_mouse(kind, &target, y),
            _ => {}
        }
    }

    fn overlay_mouse(
        &mut self,
        overlay: Overlay,
        kind: MouseEventKind,
        hit: Option<Target>,
        x: u16,
        y: u16,
    ) {
        let left = kind == MouseEventKind::Down(MouseButton::Left);
        let right = kind == MouseEventKind::Down(MouseButton::Right);
        self.overlay = match overlay {
            Overlay::Menu(mut menu) => match (kind, hit) {
                // Second click on the trigger closes (`ui.toggle-close`).
                (_, Some(Target::Gallery(GTarget::Dropdown | GTarget::CrumbMore))) if left => None,
                (MouseEventKind::ScrollUp, Some(Target::Menu(_))) => {
                    menu.step(-1);
                    Some(Overlay::Menu(menu))
                }
                (MouseEventKind::ScrollDown, Some(Target::Menu(_))) => {
                    menu.step(1);
                    Some(Overlay::Menu(menu))
                }
                (_, Some(Target::Menu(MenuHit::Row(i)))) if left => match menu.action(i) {
                    Some(action) => {
                        self.overlay = None;
                        self.perform(action);
                        return;
                    }
                    None => Some(Overlay::Menu(menu)),
                },
                (_, Some(Target::Menu(_))) => Some(Overlay::Menu(menu)),
                // Right click elsewhere retargets: close this menu, open the new target's.
                (_, Some(target)) if right => {
                    self.open_context(target, x, y);
                    return;
                }
                // Click outside closes; the click is consumed (contracts C3).
                _ if left || right => None,
                _ => Some(Overlay::Menu(menu)),
            },
            Overlay::Layout {
                mut highlighted,
                focused,
            } => {
                let last = Preset::ALL.len() - 1;
                match (kind, hit) {
                    (MouseEventKind::ScrollUp, _) => highlighted = highlighted.saturating_sub(1),
                    (MouseEventKind::ScrollDown, _) => highlighted = (highlighted + 1).min(last),
                    (_, Some(Target::LayoutRow(i))) if left => {
                        // Second click on the selected row applies it (`ui.toggle-close`).
                        if i == highlighted {
                            self.apply_preset(Preset::ALL[i]);
                            return;
                        }
                        highlighted = i;
                    }
                    (_, Some(Target::Button(DialogButton::Primary))) if left => {
                        self.apply_preset(Preset::ALL[highlighted]);
                        return;
                    }
                    (_, Some(Target::Button(DialogButton::Cancel))) if left => return,
                    _ => {}
                }
                Some(Overlay::Layout {
                    highlighted,
                    focused,
                })
            }
            Overlay::ConfirmClose { pane, focused } => match hit {
                Some(Target::Button(DialogButton::Primary)) if left => {
                    self.close_pane(pane);
                    None
                }
                Some(Target::Button(DialogButton::Cancel)) if left => None,
                // Click outside a confirm does nothing (modal-dialog spec).
                _ => Some(Overlay::ConfirmClose { pane, focused }),
            },
            Overlay::Info { scroll } => match hit {
                Some(Target::Button(DialogButton::Cancel)) if left => None,
                Some(Target::DialogBody) => Some(Overlay::Info { scroll }),
                // Click outside an info dialog closes it (modal-dialog spec).
                _ if left || right => None,
                _ => Some(Overlay::Info { scroll }),
            },
            Overlay::Palette(state) => {
                let entries = self.palette_entries();
                let matches = crate::palette::filter(&entries, &state.query);
                match hit {
                    Some(Target::Palette(PaletteHit::Row(i))) if left => {
                        if let Some(&(idx, _)) = matches.get(i) {
                            let entry = &entries[idx];
                            if entry.enabled {
                                let action = entry.action.clone();
                                self.perform(action);
                            }
                        }
                        return;
                    }
                    Some(Target::Palette(_)) => Some(Overlay::Palette(state)),
                    // Click outside the palette closes it without acting.
                    _ if left || right => None,
                    _ => Some(Overlay::Palette(state)),
                }
            }
        };
    }

    // ----------------------------------------------------------------- actions

    /// Context menu items are derived from the target each time it opens.
    pub fn context_items(&self, target: &Target) -> Option<(String, Vec<MenuItem<Action>>)> {
        let many = self.root.leaves().len() > 1;
        Some(match target {
            Target::Pane(id) => (
                pane_title(*id),
                vec![
                    MenuItem::new("Split right", "|", Action::SplitRight(*id)),
                    MenuItem::new("Split down", "-", Action::SplitDown(*id)),
                    MenuItem::new("Close pane…", "x", Action::Close(*id)).enabled(many),
                    MenuItem::new("Layout…", "L", Action::OpenLayout),
                ],
            ),
            Target::Divider(Divider { path, .. }) => {
                let axis = match self.root.at(path) {
                    Some(Node::Split {
                        axis: Axis::Cols, ..
                    }) => "columns",
                    _ => "rows",
                };
                (
                    format!("divider ({axis})"),
                    vec![
                        MenuItem::new("Reset to 50 / 50", "", Action::Reset(path.clone())),
                        MenuItem::new("Flip orientation", "", Action::Flip(path.clone())),
                        MenuItem::new("Swap sides", "", Action::Swap(path.clone())),
                    ],
                )
            }
            Target::StatusBar | Target::LayoutButton | Target::ModeTab(_) | Target::Hint(_) => (
                "wens-tui-lab".into(),
                vec![
                    MenuItem::new("Tiling workspace", "F1", Action::Mode(Mode::Tile))
                        .enabled(self.mode != Mode::Tile),
                    MenuItem::new("Desktop", "F2", Action::Mode(Mode::Desk))
                        .enabled(self.mode != Mode::Desk),
                    MenuItem::new("Gallery", "F4", Action::Mode(Mode::Gallery))
                        .enabled(self.mode != Mode::Gallery),
                    MenuItem::new("Layout…", "L", Action::OpenLayout)
                        .enabled(self.mode == Mode::Tile),
                    MenuItem::new("Quit", "q", Action::Quit),
                ],
            ),
            other => return self.desk_context(other),
        })
    }

    /// Command palette entries (`command-palette.md`): the status-bar context menu's items,
    /// plus the desktop context menu's when in `Mode::Desk`, inserted before "Quit".
    pub fn palette_entries(&self) -> Vec<MenuItem<Action>> {
        let mut items = self
            .context_items(&Target::StatusBar)
            .map(|(_, items)| items)
            .unwrap_or_default();
        if self.mode == Mode::Desk
            && let Some((_, desk_items)) = self.desk_context(&Target::Desktop)
        {
            let quit = items.pop();
            items.extend(desk_items);
            items.extend(quit);
        }
        items
    }

    pub fn open_context(&mut self, target: Target, x: u16, y: u16) {
        match target {
            Target::Pane(id) => self.focus = id,
            Target::Window(id) | Target::TitleBar(id) | Target::Edge(id, _) => self.desk.raise(id),
            _ => {}
        }
        self.overlay = self
            .context_items(&target)
            .and_then(|(title, items)| Menu::open(title, MenuAnchor::Pointer { x, y }, items))
            .map(Overlay::Menu);
    }

    pub fn perform(&mut self, action: Action) {
        match action {
            Action::SplitRight(id) | Action::SplitDown(id) => {
                let axis = if matches!(action, Action::SplitRight(_)) {
                    Axis::Cols
                } else {
                    Axis::Rows
                };
                let new = self.mint();
                if self.root.split(id, axis, new) {
                    self.focus = new;
                }
            }
            Action::Close(id) => {
                if self.root.leaves().len() > 1 {
                    self.overlay = Some(Overlay::ConfirmClose {
                        pane: id,
                        focused: DialogButton::Cancel,
                    });
                }
            }
            Action::OpenLayout => {
                if self.mode == Mode::Tile {
                    self.overlay = Some(Overlay::Layout {
                        highlighted: 0,
                        focused: DialogButton::Primary,
                    });
                }
            }
            Action::Reset(path) => self.root.set_ratio(&path, 0.5),
            Action::Flip(path) => self.root.flip(&path),
            Action::Swap(path) => self.root.swap(&path),
            Action::Mode(mode) => self.mode = mode,
            Action::Desk(action) => self.desk_perform(action),
            Action::Gallery(action) => self.gallery_perform(action),
            Action::Quit => self.quit = true,
        }
    }

    pub(crate) fn close_pane(&mut self, id: PaneId) {
        if self.root.remove(id) && self.focus == id {
            self.focus = self.root.leaves()[0];
        }
        self.status = format!("closed {}", pane_title(id));
    }

    /// Re-tile keeping pane identity: existing panes fill slots in order, extras are minted.
    pub fn apply_preset(&mut self, preset: Preset) {
        let mut ids = self.root.leaves();
        // The focused pane goes first so it lands in the main slot and survives.
        ids.retain(|id| *id != self.focus);
        ids.insert(0, self.focus);
        while ids.len() < preset.slots() {
            let id = self.mint();
            ids.push(id);
        }
        let dropped = ids.len() - preset.slots();
        ids.truncate(preset.slots());
        self.root = preset.build(&ids);
        self.status = match dropped {
            0 => format!("layout: {}", preset.label()),
            n => format!(
                "layout: {} (closed {n} pane{})",
                preset.label(),
                if n == 1 { "" } else { "s" }
            ),
        };
    }

    /// Panes a preset would close; shown as a warning in the layout dialog.
    pub fn preset_drops(&self, preset: Preset) -> usize {
        self.root.leaves().len().saturating_sub(preset.slots())
    }
}
