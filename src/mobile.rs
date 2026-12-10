//! Mobile view: a phone-terminal shell for narrow screens (tui-components `mobile-shell.md`,
//! `bottom-sheet.md`, `swipe-actions.md`).
//!
//! Touch arrives as mouse events. In Termux a tap is press + release on the exact cell and a
//! swipe is a burst of ~15 wheel events. Termux never sends motion, right-click or long-press.
//! So every action here has a tap target and a key. A real drag (desktop mouse) only adds
//! drag-to-reveal on list rows.

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind},
    layout::Rect,
    style::{Modifier, Style},
};

use crate::{
    app::{App, Mode, Target, pane_title},
    desk::{WinId, WinState, Window},
    dialog,
    geom::{fit_width, text_width},
    hitmap::HitMap,
    tile::{Node, PaneId},
};

/// Widths at or below this use the mobile view (same idea as herdr's `mobile_width_threshold`).
pub const MOBILE_MAX_W: u16 = 64;
/// Wheel events per scrolled row: one Termux swipe sends ~15, undamped lists fly past.
pub const WHEEL_PER_ROW: i16 = 3;
/// Wheel-up events past the top of a list that trigger pull-to-refresh.
pub const PULL_TRIGGER: u8 = 6;
/// List rows are two lines tall: title + subtitle, comfortable for a thumb.
pub const ROW_H: u16 = 2;
/// Minimum tap target: 2 rows tall (a fingertip), 5 cols wide (cells are ~half as wide as tall).
pub const TOUCH_H: u16 = 2;
pub const TOUCH_W: u16 = 5;
/// App bar + tab bar rows.
const CHROME_H: u16 = 2 * TOUCH_H;
/// Width of one revealed row action.
pub const ACTION_W: u16 = 7;
/// Cells per animation tick when a row's actions slide in or out.
pub const REVEAL_STEP: u16 = 4;
/// Ticks are 100 ms; a snackbar stays 5 s.
pub const SNACK_TICKS: u16 = 50;
pub const REFRESH_TICKS: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Pane(PaneId),
    Win(WinId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MAction {
    Open(Item),
    SplitRight(PaneId),
    SplitDown(PaneId),
    ClosePane(PaneId),
    ToggleMin(WinId),
    CloseWin(WinId),
    New,
    Refresh,
    Undo,
    /// Leave the forced mobile view (only offered when it was forced).
    Desktop,
}

impl MAction {
    pub fn destructive(self) -> bool {
        matches!(self, Self::ClosePane(_) | Self::CloseWin(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetHit {
    Scrim,
    Body,
    Grabber,
    Item(usize),
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MTarget {
    Back,
    Overflow,
    Tab(Mode),
    Content,
    Row(Item),
    RowMore(Item),
    RowAction(MAction),
    Fab,
    Button(MAction),
    Snack,
    SnackUndo,
    Sheet(SheetHit),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SheetItem {
    pub label: String,
    pub action: MAction,
}

/// Bottom sheet: the mobile replacement for context menus.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub title: String,
    pub items: Vec<SheetItem>,
    pub highlighted: usize,
    /// Two detents: half height (false) or full height (true). Tap the grabber to toggle.
    pub expanded: bool,
    pub scroll: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Undo {
    Pane {
        root: Node,
        focus: PaneId,
    },
    Win {
        win: Window,
        index: usize,
        focus: Option<WinId>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Snack {
    pub text: String,
    pub undo: Option<Undo>,
    pub ticks: u16,
}

/// Row actions revealed at the right edge. `shown` animates toward `target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reveal {
    pub item: Item,
    pub shown: u16,
    pub target: u16,
}

/// A press waiting for its release. Taps act on release over the same target, so sliding a
/// finger off a button cancels it. `dragging` is only ever set by real motion events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Press {
    pub target: MTarget,
    pub x: u16,
    pub base: u16,
    pub dragging: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mobile {
    /// Forced by `mobile` CLI arg / F3 regardless of width.
    pub force: bool,
    /// Pushed detail screen; `None` is the list. Back pops it.
    pub detail: Option<Item>,
    pub selected: usize,
    pub detail_sel: usize,
    pub scroll: usize,
    pub wheel: i16,
    pub pull: u8,
    pub refreshing: u8,
    pub sheet: Option<Sheet>,
    pub snack: Option<Snack>,
    pub reveal: Option<Reveal>,
    pub press: Option<Press>,
}

fn row_actions(app: &App, item: Item) -> Vec<(&'static str, MAction)> {
    match item {
        Item::Pane(id) => vec![
            ("Split", MAction::SplitRight(id)),
            ("Close", MAction::ClosePane(id)),
        ],
        Item::Win(id) => {
            let min = app
                .desk
                .get(id)
                .is_some_and(|w| w.state == WinState::Minimized);
            vec![
                (if min { "Show" } else { "Hide" }, MAction::ToggleMin(id)),
                ("Close", MAction::CloseWin(id)),
            ]
        }
    }
}

fn strip_width(app: &App, item: Item) -> u16 {
    row_actions(app, item).len() as u16 * ACTION_W
}

impl App {
    pub fn is_mobile(&self) -> bool {
        self.mobile.force || self.size.0 <= MOBILE_MAX_W
    }

    pub fn items(&self) -> Vec<Item> {
        match self.mode {
            Mode::Tile | Mode::Gallery => self.root.leaves().into_iter().map(Item::Pane).collect(),
            Mode::Desk => {
                let mut ids: Vec<WinId> = self.desk.windows.iter().map(|w| w.id).collect();
                ids.sort_unstable();
                ids.into_iter().map(Item::Win).collect()
            }
        }
    }

    fn item_title(&self, item: Item) -> String {
        match item {
            Item::Pane(id) => pane_title(id),
            Item::Win(id) => self
                .desk
                .get(id)
                .map(|w| w.title.clone())
                .unwrap_or_default(),
        }
    }

    fn item_subtitle(&self, item: Item) -> String {
        match item {
            Item::Pane(id) if id == self.focus => "pane · focused".into(),
            Item::Pane(_) => "pane".into(),
            Item::Win(id) => match self.desk.get(id).map(|w| w.state) {
                Some(WinState::Minimized) => "window · hidden".into(),
                Some(WinState::Maximized { .. }) => "window · maximized".into(),
                _ if self.desk.focus == Some(id) => "window · on top".into(),
                _ => "window".into(),
            },
        }
    }

    /// List rows that fit between the app bar and the tab bar.
    fn visible_rows(&self) -> usize {
        usize::from((self.size.1.saturating_sub(CHROME_H) / ROW_H).max(1))
    }

    fn keep_selected_visible(&mut self) {
        let m = &mut self.mobile;
        let visible = usize::from((self.size.1.saturating_sub(CHROME_H) / ROW_H).max(1));
        if m.selected < m.scroll {
            m.scroll = m.selected;
        } else if m.selected >= m.scroll + visible {
            m.scroll = m.selected + 1 - visible;
        }
    }

    /// Something is animating or timing out, so the loop should tick instead of blocking.
    pub fn wants_tick(&self) -> bool {
        let m = &self.mobile;
        // Toasts only show (and so only count down) in the desktop view.
        self.gallery.job.running()
            || (!self.is_mobile() && self.toasts.wants_tick())
            || (!self.is_mobile()
                && self.hover_ticks < crate::tooltip::DWELL_TICKS
                && self
                    .hover
                    .as_ref()
                    .is_some_and(|t| crate::gallery::tip_for(t).is_some()))
            || self.is_mobile()
                && (m.snack.is_some()
                    || m.refreshing > 0
                    || m.reveal.is_some_and(|r| r.shown != r.target))
    }

    pub fn tick(&mut self) {
        if !self.is_mobile() {
            let hovered = match self.hover {
                Some(Target::Toast(id)) => Some(id),
                _ => None,
            };
            self.toasts.tick(hovered);
            // The popup arms after a dwell and stays put; the status-line tip needs no tick.
            if self
                .hover
                .as_ref()
                .is_some_and(|t| crate::gallery::tip_for(t).is_some())
            {
                self.hover_ticks = (self.hover_ticks + 1).min(crate::tooltip::DWELL_TICKS);
            }
        }
        // The demo job is work, not decoration: it runs whatever is on screen.
        if self.gallery.job.tick() {
            self.toasts
                .push(crate::toast::Level::Info, "copy finished: 40 files");
        }
        let m = &mut self.mobile;
        if let Some(snack) = &mut m.snack {
            snack.ticks = snack.ticks.saturating_sub(1);
            if snack.ticks == 0 {
                m.snack = None;
            }
        }
        if m.refreshing > 0 {
            m.refreshing -= 1;
            if m.refreshing == 0 {
                self.status = "refreshed".into();
            }
        }
        if let Some(r) = &mut m.reveal {
            r.shown = if r.shown < r.target {
                (r.shown + REVEAL_STEP).min(r.target)
            } else {
                r.shown.saturating_sub(REVEAL_STEP).max(r.target)
            };
            if r.shown == 0 && r.target == 0 {
                m.reveal = None;
            }
        }
    }

    fn set_reveal(&mut self, item: Item, open: bool) {
        let target = if open { strip_width(self, item) } else { 0 };
        let shown = match self.mobile.reveal {
            Some(r) if r.item == item => r.shown,
            _ => 0,
        };
        self.mobile.reveal = Some(Reveal {
            item,
            shown,
            target,
        });
    }

    fn snack(&mut self, text: String, undo: Option<Undo>) {
        self.mobile.snack = Some(Snack {
            text,
            undo,
            ticks: SNACK_TICKS,
        });
    }

    fn sheet_items(&self, item: Item) -> Vec<SheetItem> {
        let it = |label: &str, action| SheetItem {
            label: label.into(),
            action,
        };
        let mut items = vec![it("Open", MAction::Open(item))];
        match item {
            Item::Pane(id) => {
                items.push(it("Split right", MAction::SplitRight(id)));
                items.push(it("Split down", MAction::SplitDown(id)));
                items.push(it("Close pane", MAction::ClosePane(id)));
            }
            Item::Win(id) => {
                let min = self
                    .desk
                    .get(id)
                    .is_some_and(|w| w.state == WinState::Minimized);
                items.push(it(
                    if min { "Show window" } else { "Hide window" },
                    MAction::ToggleMin(id),
                ));
                items.push(it("Close window", MAction::CloseWin(id)));
            }
        }
        items
    }

    pub fn open_sheet(&mut self, title: String, items: Vec<SheetItem>) {
        self.mobile.reveal = None;
        self.mobile.sheet = Some(Sheet {
            title,
            items,
            highlighted: 0,
            expanded: false,
            scroll: 0,
        });
    }

    fn open_item_sheet(&mut self, item: Item) {
        let items = self.sheet_items(item);
        self.open_sheet(self.item_title(item), items);
    }

    fn open_overflow(&mut self) {
        let it = |label: &str, action| SheetItem {
            label: label.into(),
            action,
        };
        let mut items = vec![
            it(
                if self.mode != Mode::Desk {
                    "New pane"
                } else {
                    "New window"
                },
                MAction::New,
            ),
            it("Refresh", MAction::Refresh),
        ];
        if self.mobile.force && self.size.0 > MOBILE_MAX_W {
            items.push(it("Desktop layout", MAction::Desktop));
        }
        let title = if self.mode != Mode::Desk {
            "Panes"
        } else {
            "Windows"
        };
        self.open_sheet(title.into(), items);
    }

    fn item_exists(&self, item: Item) -> bool {
        self.items().contains(&item)
    }

    // --------------------------------------------------------------- actions

    pub fn mobile_perform(&mut self, action: MAction) {
        self.mobile.sheet = None;
        self.mobile.reveal = None;
        match action {
            MAction::Open(item) => {
                match item {
                    Item::Pane(id) => self.focus = id,
                    Item::Win(id) => self.desk.raise(id),
                }
                self.mobile.detail = Some(item);
                self.mobile.detail_sel = 0;
            }
            MAction::SplitRight(id) | MAction::SplitDown(id) => {
                self.perform(if matches!(action, MAction::SplitRight(_)) {
                    crate::app::Action::SplitRight(id)
                } else {
                    crate::app::Action::SplitDown(id)
                });
                self.snack(format!("added {}", pane_title(self.focus)), None);
            }
            MAction::ClosePane(id) => {
                if self.root.leaves().len() <= 1 {
                    self.snack("can't close the last pane".into(), None);
                    return;
                }
                // No confirm dialog on mobile: act now, offer undo (mobile-shell.md).
                let undo = Undo::Pane {
                    root: self.root.clone(),
                    focus: self.focus,
                };
                self.close_pane(id);
                self.snack(format!("closed {}", pane_title(id)), Some(undo));
            }
            MAction::ToggleMin(id) => {
                if self
                    .desk
                    .get(id)
                    .is_some_and(|w| w.state == WinState::Minimized)
                {
                    self.desk.raise(id);
                } else {
                    self.desk.minimize(id);
                }
            }
            MAction::CloseWin(id) => {
                let Some(index) = self.desk.windows.iter().position(|w| w.id == id) else {
                    return;
                };
                let undo = Undo::Win {
                    win: self.desk.windows[index].clone(),
                    index,
                    focus: self.desk.focus,
                };
                let title = self.item_title(Item::Win(id));
                self.desk.close(id);
                self.snack(format!("closed {title}"), Some(undo));
            }
            MAction::New => match self.mode {
                Mode::Tile | Mode::Gallery => self.mobile_perform(MAction::SplitRight(self.focus)),
                Mode::Desk => {
                    let desk = Rect::new(0, 0, self.size.0, self.size.1.saturating_sub(1));
                    let id = self.desk.open(desk);
                    self.snack(format!("opened {}", self.item_title(Item::Win(id))), None);
                }
            },
            MAction::Refresh => self.mobile.refreshing = REFRESH_TICKS,
            MAction::Undo => {
                if let Some(Snack {
                    undo: Some(undo), ..
                }) = self.mobile.snack.take()
                {
                    match undo {
                        Undo::Pane { root, focus } => {
                            self.root = root;
                            self.focus = focus;
                        }
                        Undo::Win { win, index, focus } => {
                            let index = index.min(self.desk.windows.len());
                            self.desk.windows.insert(index, win);
                            self.desk.focus = focus;
                        }
                    }
                    self.status = "undone".into();
                }
            }
            MAction::Desktop => self.mobile.force = false,
        }
        // A pushed screen whose item is gone pops itself (`ui.focus-visible`: never show a dead target).
        if let Some(item) = self.mobile.detail
            && !self.item_exists(item)
        {
            self.mobile.detail = None;
        }
        let len = self.items().len();
        self.mobile.selected = self.mobile.selected.min(len.saturating_sub(1));
    }

    fn switch_tab(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.mobile.detail = None;
            self.mobile.reveal = None;
            self.mobile.selected = 0;
            self.mobile.scroll = 0;
        }
    }

    fn back(&mut self) -> bool {
        let m = &mut self.mobile;
        if m.sheet.take().is_some() {
            return true;
        }
        if m.reveal.is_some_and(|r| r.target > 0) {
            let item = m.reveal.unwrap().item;
            self.set_reveal(item, false);
            return true;
        }
        m.detail.take().is_some()
    }

    fn activate(&mut self, target: MTarget) {
        match target {
            MTarget::Back => {
                self.back();
            }
            MTarget::Overflow => self.open_overflow(),
            MTarget::Tab(mode) => self.switch_tab(mode),
            MTarget::Content | MTarget::Snack => {
                // Tapping elsewhere closes an open row strip, like iOS.
                if let Some(r) = self.mobile.reveal {
                    self.set_reveal(r.item, false);
                }
            }
            MTarget::Row(item) => {
                if let Some(r) = self.mobile.reveal
                    && r.target > 0
                {
                    // First tap on another row only closes the open strip.
                    self.set_reveal(r.item, false);
                    return;
                }
                if let Some(i) = self.items().iter().position(|it| *it == item) {
                    self.mobile.selected = i;
                }
                self.mobile_perform(MAction::Open(item));
            }
            MTarget::RowMore(item) => {
                // The tap path for swipe-to-reveal: `⋯` toggles the strip.
                let open = !self
                    .mobile
                    .reveal
                    .is_some_and(|r| r.item == item && r.target > 0);
                self.set_reveal(item, open);
            }
            MTarget::RowAction(action) | MTarget::Button(action) => self.mobile_perform(action),
            MTarget::Fab => self.mobile_perform(MAction::New),
            MTarget::SnackUndo => self.mobile_perform(MAction::Undo),
            MTarget::Sheet(hit) => self.sheet_activate(hit),
        }
    }

    fn sheet_activate(&mut self, hit: SheetHit) {
        let Some(sheet) = &mut self.mobile.sheet else {
            return;
        };
        match hit {
            SheetHit::Scrim | SheetHit::Cancel => self.mobile.sheet = None,
            SheetHit::Body => {}
            SheetHit::Grabber => {
                sheet.expanded = !sheet.expanded;
                sheet.scroll = 0;
            }
            SheetHit::Item(i) => {
                let action = sheet.items[i].action;
                self.mobile_perform(action);
            }
        }
    }

    // ----------------------------------------------------------------- input

    pub fn mobile_mouse(&mut self, m: MouseEvent) {
        let (x, y) = (m.column, m.row);
        let hit = match self.hits.hit(x, y) {
            Some(Target::Mobile(t)) => Some(t),
            _ => None,
        };
        match m.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let base = match (hit, self.mobile.reveal) {
                    (Some(MTarget::Row(item)), Some(r)) if r.item == item => r.target,
                    _ => 0,
                };
                self.mobile.press = hit.map(|target| Press {
                    target,
                    x,
                    base,
                    dragging: false,
                });
            }
            // Desktop-mouse enhancement: a real horizontal drag on a row slides its actions.
            MouseEventKind::Drag(MouseButton::Left) => {
                let Some(press) = &mut self.mobile.press else {
                    return;
                };
                let MTarget::Row(item) = press.target else {
                    return;
                };
                let pulled = i32::from(press.base) + i32::from(press.x) - i32::from(x);
                if !press.dragging && (i32::from(press.x) - i32::from(x)).abs() < 2 {
                    return;
                }
                press.dragging = true;
                let full = strip_width(self, item);
                let shown = pulled.clamp(0, i32::from(full)) as u16;
                self.mobile.reveal = Some(Reveal {
                    item,
                    shown,
                    target: shown,
                });
            }
            MouseEventKind::Up(_) => {
                let Some(press) = self.mobile.press.take() else {
                    return;
                };
                if press.dragging {
                    if let (MTarget::Row(item), Some(r)) = (press.target, self.mobile.reveal) {
                        // Settle: past half open → open, otherwise close.
                        self.set_reveal(item, r.shown * 2 >= strip_width(self, item));
                    }
                } else if hit == Some(press.target) {
                    self.activate(press.target);
                }
            }
            // Desktop convenience; Termux never sends right-click.
            MouseEventKind::Down(MouseButton::Right) => {
                if let Some(MTarget::Row(item) | MTarget::RowMore(item)) = hit {
                    self.open_item_sheet(item);
                }
            }
            MouseEventKind::ScrollDown => self.wheel(1, hit),
            MouseEventKind::ScrollUp => self.wheel(-1, hit),
            _ => {}
        }
    }

    fn wheel(&mut self, dir: i16, hit: Option<MTarget>) {
        let rows = self.visible_rows();
        let len = self.items().len();
        let m = &mut self.mobile;
        if let Some(sheet) = &mut m.sheet {
            if matches!(
                hit,
                Some(MTarget::Sheet(SheetHit::Item(_) | SheetHit::Body))
            ) {
                m.wheel += dir;
                if m.wheel.abs() >= WHEEL_PER_ROW {
                    sheet.scroll = if m.wheel > 0 {
                        (sheet.scroll + 1).min(sheet.items.len().saturating_sub(1))
                    } else {
                        sheet.scroll.saturating_sub(1)
                    };
                    m.wheel = 0;
                }
            }
            return;
        }
        if m.detail.is_some() {
            return;
        }
        if dir < 0 && m.scroll == 0 && m.refreshing == 0 {
            // Overscroll at the top: pull-to-refresh. No release event exists for a swipe,
            // so it triggers at a threshold instead of on finger-up.
            m.pull += 1;
            if m.pull >= PULL_TRIGGER {
                m.pull = 0;
                m.refreshing = REFRESH_TICKS;
            }
            return;
        }
        m.pull = 0;
        if m.wheel.signum() != dir {
            m.wheel = 0;
        }
        m.wheel += dir;
        if m.wheel.abs() >= WHEEL_PER_ROW {
            m.wheel = 0;
            let max = len.saturating_sub(rows);
            m.scroll = if dir > 0 {
                (m.scroll + 1).min(max)
            } else {
                m.scroll.saturating_sub(1)
            };
        }
    }

    pub fn mobile_key(&mut self, key: KeyEvent) {
        if let Some(sheet) = &mut self.mobile.sheet {
            let n = sheet.items.len();
            match key.code {
                KeyCode::Esc => self.mobile.sheet = None,
                KeyCode::Down | KeyCode::Char('j') if n > 0 => {
                    sheet.highlighted = (sheet.highlighted + 1) % n
                }
                KeyCode::Up | KeyCode::Char('k') if n > 0 => {
                    sheet.highlighted = (sheet.highlighted + n - 1) % n
                }
                KeyCode::Char(' ') => sheet.expanded = !sheet.expanded,
                KeyCode::Enter => {
                    if let Some(item) = sheet.items.get(sheet.highlighted) {
                        let action = item.action;
                        self.mobile_perform(action);
                    }
                }
                _ => {}
            }
            if let Some(sheet) = &mut self.mobile.sheet
                && sheet.highlighted < sheet.scroll
            {
                sheet.scroll = sheet.highlighted;
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc | KeyCode::Backspace => {
                self.back();
            }
            KeyCode::F(1) => self.switch_tab(Mode::Tile),
            KeyCode::F(2) => self.switch_tab(Mode::Desk),
            KeyCode::F(3) => self.mobile.force = !self.mobile.force,
            KeyCode::Tab | KeyCode::BackTab => self.switch_tab(match self.mode {
                Mode::Desk => Mode::Tile,
                Mode::Tile | Mode::Gallery => Mode::Desk,
            }),
            KeyCode::Char('n') => self.mobile_perform(MAction::New),
            KeyCode::Char('u') => self.mobile_perform(MAction::Undo),
            KeyCode::Char('r') => self.mobile_perform(MAction::Refresh),
            _ if self.mobile.detail.is_some() => self.detail_key(key),
            _ => self.list_key(key),
        }
    }

    fn list_key(&mut self, key: KeyEvent) {
        let items = self.items();
        if items.is_empty() {
            return;
        }
        let sel = self.mobile.selected.min(items.len() - 1);
        let item = items[sel];
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                self.mobile.selected = (sel + 1).min(items.len() - 1)
            }
            KeyCode::Up | KeyCode::Char('k') => self.mobile.selected = sel.saturating_sub(1),
            KeyCode::Enter => self.mobile_perform(MAction::Open(item)),
            // Keyboard path for swipe-to-reveal.
            KeyCode::Left | KeyCode::Char('h') => self.set_reveal(item, true),
            KeyCode::Right | KeyCode::Char('l') => self.set_reveal(item, false),
            KeyCode::Char('m') | KeyCode::Char('.') | KeyCode::Menu => self.open_item_sheet(item),
            KeyCode::Char('x') | KeyCode::Delete => self.mobile_perform(match item {
                Item::Pane(id) => MAction::ClosePane(id),
                Item::Win(id) => MAction::CloseWin(id),
            }),
            _ => {}
        }
        if self
            .mobile
            .reveal
            .is_some_and(|r| r.item != items[self.mobile.selected.min(items.len() - 1)])
        {
            self.mobile.reveal = None;
        }
        self.keep_selected_visible();
    }

    fn detail_key(&mut self, key: KeyEvent) {
        let Some(item) = self.mobile.detail else {
            return;
        };
        let actions = row_actions(self, item);
        let sel = &mut self.mobile.detail_sel;
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => *sel = (*sel + 1).min(actions.len() - 1),
            KeyCode::Up | KeyCode::Char('k') => *sel = sel.saturating_sub(1),
            KeyCode::Enter => {
                let action = actions[(*sel).min(actions.len() - 1)].1;
                self.mobile_perform(action);
            }
            KeyCode::Char('m') | KeyCode::Char('.') | KeyCode::Menu => self.open_item_sheet(item),
            _ => {}
        }
    }
}

// -------------------------------------------------------------------- render

fn put(buf: &mut Buffer, x: u16, y: u16, w: u16, text: &str, style: Style) {
    if w > 0 {
        buf.set_stringn(x, y, fit_width(text, w), usize::from(w), style);
    }
}

pub fn render(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let t = &app.theme;
    let m = &app.mobile;
    let push = |hits: &mut HitMap<Target>, r: Rect, mt| hits.push(r, Target::Mobile(mt));
    buf.set_style(area, t.text());

    // App bar (2 rows: title + rule): back, title, overflow.
    let bar = Rect::new(area.x, area.y, area.width, TOUCH_H.min(area.height));
    buf.set_style(bar, t.panel());
    if area.height > 1 {
        put(
            buf,
            area.x,
            area.y + 1,
            area.width,
            &"─".repeat(usize::from(area.width)),
            t.muted().bg(t.panel_bg),
        );
    }
    let mut title_x = area.x + 1;
    if m.detail.is_some() {
        let back = Rect::new(area.x, area.y, TOUCH_W, bar.height);
        put(buf, back.x, back.y, TOUCH_W, "  ‹  ", t.accent());
        push(hits, back, MTarget::Back);
        title_x = area.x + TOUCH_W + 1;
    }
    let title = match m.detail {
        Some(item) => app.item_title(item),
        None if app.mode != Mode::Desk => "Panes".into(),
        None => "Windows".into(),
    };
    let more = Rect::new(
        area.right().saturating_sub(TOUCH_W),
        area.y,
        TOUCH_W,
        bar.height,
    );
    put(
        buf,
        title_x,
        area.y,
        more.x.saturating_sub(title_x),
        &title,
        t.panel().add_modifier(Modifier::BOLD),
    );
    put(buf, more.x, more.y, TOUCH_W, "  ⋮  ", t.accent());
    push(hits, more, MTarget::Overflow);

    // Tab bar (2 rows: icon over label): replaces F1/F2 on touch.
    let th = TOUCH_H.min(area.height);
    let tabs = Rect::new(area.x, area.bottom() - th, area.width, th);
    let half = area.width / 2;
    for (i, (mode, icon, label)) in [(Mode::Tile, "▦", "Panes"), (Mode::Desk, "❐", "Windows")]
        .into_iter()
        .enumerate()
    {
        let x = tabs.x + i as u16 * half;
        let w = if i == 0 { half } else { area.width - half };
        let r = Rect::new(x, tabs.y, w, th);
        let style = if (app.mode == Mode::Desk) == (mode == Mode::Desk) {
            t.focus()
        } else {
            t.selection()
        };
        buf.set_style(r, style);
        let lines: &[&str] = if th > 1 { &[icon, label] } else { &[label] };
        for (dy, text) in lines.iter().enumerate() {
            let pad = w.saturating_sub(text_width(text)) / 2;
            put(
                buf,
                x,
                tabs.y + dy as u16,
                w,
                &format!("{}{text}", " ".repeat(usize::from(pad))),
                style,
            );
        }
        push(hits, r, MTarget::Tab(mode));
    }

    let body = Rect::new(
        area.x,
        area.y + TOUCH_H.min(area.height),
        area.width,
        area.height.saturating_sub(CHROME_H),
    );
    push(hits, body, MTarget::Content);
    match m.detail {
        Some(item) => render_detail(buf, body, app, item, hits),
        None => render_list(buf, body, app, hits),
    }

    // Snackbar sits just above the tab bar; the FAB moves up to make room (render_list).
    if let Some(snack) = &m.snack
        && body.height >= TOUCH_H
    {
        let r = Rect::new(area.x, body.bottom() - TOUCH_H, area.width, TOUCH_H);
        let style = Style::new().fg(t.panel_bg).bg(t.text);
        let style = if t.no_color {
            Style::new().add_modifier(Modifier::REVERSED)
        } else {
            style
        };
        buf.set_style(r, style);
        put(buf, r.x, r.y, r.width, &format!(" {}", snack.text), style);
        push(hits, r, MTarget::Snack);
        if snack.undo.is_some() && r.width > 12 {
            let undo = Rect::new(r.right() - 7, r.y, 7, TOUCH_H);
            put(
                buf,
                undo.x,
                undo.y,
                7,
                " UNDO ",
                t.accent().add_modifier(Modifier::BOLD),
            );
            push(hits, undo, MTarget::SnackUndo);
        }
    }

    if let Some(sheet) = &m.sheet {
        render_sheet(buf, area, app, sheet, hits);
    }
}

fn render_list(buf: &mut Buffer, body: Rect, app: &App, hits: &mut HitMap<Target>) {
    let t = &app.theme;
    let m = &app.mobile;
    let mut rows = body;
    if m.pull > 0 || m.refreshing > 0 {
        let text = if m.refreshing > 0 {
            "↻ refreshing…".to_string()
        } else {
            format!("↓ pull to refresh {}", "·".repeat(usize::from(m.pull)))
        };
        let pad = body.width.saturating_sub(text_width(&text)) / 2;
        put(
            buf,
            body.x,
            body.y,
            body.width,
            &format!("{}{text}", " ".repeat(usize::from(pad))),
            t.muted(),
        );
        rows.y += 1;
        rows.height = rows.height.saturating_sub(1);
    }
    let items = app.items();
    if items.is_empty() {
        put(
            buf,
            rows.x + 1,
            rows.y + 1,
            rows.width.saturating_sub(2),
            "Nothing here — tap + to add",
            t.muted(),
        );
    }
    let visible = usize::from(rows.height / ROW_H);
    let scroll = m.scroll.min(items.len().saturating_sub(visible.max(1)));
    for (slot, (i, item)) in items
        .iter()
        .enumerate()
        .skip(scroll)
        .take(visible)
        .enumerate()
    {
        let r = Rect::new(rows.x, rows.y + slot as u16 * ROW_H, rows.width, ROW_H);
        let selected = i == m.selected;
        let base = if selected { t.selection() } else { t.text() };
        buf.set_style(r, base);
        push_row(buf, r, app, *item, base, hits);
    }

    // FAB: bottom-right, above the snackbar when one is showing.
    let lift = if m.snack.is_some() { TOUCH_H } else { 0 };
    if body.height >= 3 + lift && body.width >= 9 {
        let fab = Rect::new(body.right() - 8, body.bottom() - 3 - lift, 7, 3);
        ratatui::widgets::Widget::render(ratatui::widgets::Clear, fab, buf);
        let block = ratatui::widgets::Block::bordered()
            .border_type(ratatui::widgets::BorderType::Rounded)
            .border_style(t.accent())
            .style(t.focus());
        let inner = block.inner(fab);
        ratatui::widgets::Widget::render(block, fab, buf);
        put(buf, inner.x, inner.y, inner.width, "  +  ", t.focus());
        hits.push(fab, Target::Mobile(MTarget::Fab));
    }
}

fn push_row(
    buf: &mut Buffer,
    r: Rect,
    app: &App,
    item: Item,
    base: Style,
    hits: &mut HitMap<Target>,
) {
    let t = &app.theme;
    let shown = match app.mobile.reveal {
        Some(rv) if rv.item == item => rv.shown.min(r.width),
        _ => 0,
    };
    // Content shifts left by the revealed width; container pushed first (C2).
    hits.push(r, Target::Mobile(MTarget::Row(item)));
    let content_w = r.width.saturating_sub(shown);
    let text_w = content_w.saturating_sub(TOUCH_W + 1);
    put(
        buf,
        r.x + 1,
        r.y,
        text_w,
        &app.item_title(item),
        base.add_modifier(Modifier::BOLD),
    );
    put(
        buf,
        r.x + 1,
        r.y + 1,
        text_w,
        &app.item_subtitle(item),
        base.patch(t.muted()).bg(base.bg.unwrap_or(t.panel_bg)),
    );
    if shown == 0 || content_w >= TOUCH_W {
        let more = Rect::new(r.x + content_w.saturating_sub(TOUCH_W), r.y, TOUCH_W, ROW_H);
        put(buf, more.x, more.y, TOUCH_W, "  ⋯  ", t.accent());
        hits.push(more, Target::Mobile(MTarget::RowMore(item)));
    }
    // Action strip slides in from the right edge.
    let strip_x = r.right() - shown;
    for (i, (label, action)) in row_actions(app, item).into_iter().enumerate() {
        let x = strip_x + i as u16 * ACTION_W;
        if x >= r.right() {
            break;
        }
        let w = ACTION_W.min(r.right() - x);
        let cell = Rect::new(x, r.y, w, ROW_H);
        let style = if action.destructive() {
            t.danger_focus()
        } else {
            t.focus()
        };
        buf.set_style(cell, style);
        put(buf, x, r.y, w, &format!(" {label}"), style);
        hits.push(cell, Target::Mobile(MTarget::RowAction(action)));
    }
}

fn render_detail(buf: &mut Buffer, body: Rect, app: &App, item: Item, hits: &mut HitMap<Target>) {
    let t = &app.theme;
    put(
        buf,
        body.x + 1,
        body.y + 1,
        body.width.saturating_sub(2),
        &app.item_subtitle(item),
        t.muted(),
    );
    let mut y = body.y + 3;
    // Full-width 2-row buttons: thumb-sized, destructive in danger style.
    for (i, (label, action)) in row_actions(app, item).into_iter().enumerate() {
        if y + 2 > body.bottom() {
            break;
        }
        let r = Rect::new(body.x + 1, y, body.width.saturating_sub(2), 2);
        let focused = i == app.mobile.detail_sel;
        let style = match (action.destructive(), focused) {
            (true, true) => t.danger_focus(),
            (true, false) => Style::new().fg(t.danger).bg(t.panel_bg),
            (false, true) => t.focus(),
            (false, false) => t.selection(),
        };
        buf.set_style(r, style);
        put(
            buf,
            r.x + 2,
            r.y,
            r.width.saturating_sub(2),
            label,
            style.add_modifier(Modifier::BOLD),
        );
        hits.push(r, Target::Mobile(MTarget::Button(action)));
        y += 3;
    }
}

fn render_sheet(buf: &mut Buffer, area: Rect, app: &App, sheet: &Sheet, hits: &mut HitMap<Target>) {
    let t = &app.theme;
    // Scrim: everything behind dims and a tap there dismisses.
    dialog::dim(buf, area);
    hits.push(area, Target::Mobile(MTarget::Sheet(SheetHit::Scrim)));
    let row_h = |_: &SheetItem| TOUCH_H;
    let content: u16 = sheet.items.iter().map(row_h).sum();
    let max = if sheet.expanded {
        area.height.saturating_sub(1)
    } else {
        // Half detent: 2/3 so a 2-row-item action sheet fits with the keyboard open.
        (area.height * 2 / 3).max(7)
    };
    // Grabber (2) + title (1) + items + Cancel (2).
    let h = (content + 2 * TOUCH_H + 1).min(max).min(area.height);
    if h < 2 * TOUCH_H + 1 {
        return;
    }
    let r = Rect::new(area.x, area.bottom() - h, area.width, h);
    ratatui::widgets::Widget::render(ratatui::widgets::Clear, r, buf);
    buf.set_style(r, t.panel());
    hits.push(r, Target::Mobile(MTarget::Sheet(SheetHit::Body)));
    // Grabber row: the handle shows the sheet can grow; tapping it toggles the detent.
    let grab = Rect::new(r.x, r.y, r.width, TOUCH_H);
    put(
        buf,
        r.x,
        r.y,
        r.width,
        &"─".repeat(usize::from(r.width)),
        t.muted(),
    );
    let hw = 7.min(r.width);
    put(
        buf,
        r.x + (r.width - hw) / 2,
        r.y,
        hw,
        &"━".repeat(usize::from(hw)),
        t.accent(),
    );
    hits.push(grab, Target::Mobile(MTarget::Sheet(SheetHit::Grabber)));
    put(
        buf,
        r.x + 1,
        r.y + TOUCH_H,
        r.width.saturating_sub(2),
        &sheet.title,
        t.muted().bg(t.panel_bg),
    );
    let mut y = r.y + TOUCH_H + 1;
    let end = r.bottom() - TOUCH_H;
    for (i, item) in sheet.items.iter().enumerate().skip(sheet.scroll) {
        let ih = row_h(item);
        if y + ih > end {
            break;
        }
        let row = Rect::new(r.x, y, r.width, ih);
        let style = match (item.action.destructive(), i == sheet.highlighted) {
            (true, true) => t.danger_focus(),
            (true, false) => Style::new().fg(t.danger).bg(t.panel_bg),
            (false, true) => t.focus(),
            (false, false) => t.panel(),
        };
        buf.set_style(row, style);
        put(
            buf,
            r.x + 2,
            y,
            r.width.saturating_sub(3),
            &item.label,
            style,
        );
        hits.push(row, Target::Mobile(MTarget::Sheet(SheetHit::Item(i))));
        y += ih;
    }
    let cancel = Rect::new(r.x, end, r.width, TOUCH_H);
    let pad = r.width.saturating_sub(6) / 2;
    put(
        buf,
        r.x,
        end,
        r.width,
        &format!("{}Cancel", " ".repeat(usize::from(pad))),
        t.accent().bg(t.panel_bg),
    );
    hits.push(cancel, Target::Mobile(MTarget::Sheet(SheetHit::Cancel)));
}
