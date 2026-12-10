//! Gallery mode: one page per Specified component, browsed through a sidebar
//! (`sidebar-nav.md`) whose second section is a toggle tree (`toggle-tree.md`). Pages for
//! components that live in another mode say where; the menu-dropdown and modal-dialog pages
//! host the dropdown trigger and the scrolling info dialog the other modes don't have.

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind},
    layout::{Constraint, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Cell, Gauge, Paragraph, Row as TableRow, Table, Widget, Wrap},
};

use crate::{
    app::{Action, App, Mode, Overlay, Target},
    breadcrumb::{self, Seg},
    choice::{self, Choices, Row},
    geom::{fit_width, text_width, truncate_to_width},
    hitmap::HitMap,
    menu::{Menu, MenuAnchor, MenuItem},
    progress::{self, Job},
    sidebar::{self, SidebarState},
    table::{self, TableState},
    tabs::{self, TabsState},
    toast::Level,
    tooltip,
    tree::{self, Status, TreeNode, TreeState},
};

pub struct Page {
    pub name: &'static str,
    pub spec: &'static str,
    pub lab: &'static str,
    pub try_it: &'static str,
}

pub const PAGES: [Page; 17] = [
    Page {
        name: "split panes",
        spec: "split-panes.md",
        lab: "src/tile.rs, src/app.rs",
        try_it: "F1: drag a divider, right-click a pane, L for layouts",
    },
    Page {
        name: "floating windows",
        spec: "floating-windows.md",
        lab: "src/desk.rs, src/desk_input.rs",
        try_it: "F2: drag a title to an edge, resize from a corner",
    },
    Page {
        name: "menu / dropdown",
        spec: "menu-dropdown.md",
        lab: "src/menu.rs; dropdown: this page",
        try_it: "click the trigger below (it sits on the last row, so it opens upward)",
    },
    Page {
        name: "modal dialog",
        spec: "modal-dialog.md",
        lab: "src/dialog.rs; info dialog: this page",
        try_it: "click the button below or press i; F1 x opens a destructive confirm",
    },
    Page {
        name: "sidebar nav",
        spec: "sidebar-nav.md",
        lab: "src/sidebar.rs, src/gallery.rs",
        try_it: "this sidebar: drag its edge, ctrl-b collapses, tab moves between sections",
    },
    Page {
        name: "toggle tree",
        spec: "toggle-tree.md",
        lab: "src/tree.rs, src/gallery.rs",
        try_it: "the sidebar's second section: ← → collapse/expand, click a glyph",
    },
    Page {
        name: "mobile shell",
        spec: "mobile-shell.md",
        lab: "src/mobile.rs",
        try_it: "F3, or a terminal 43 columns wide",
    },
    Page {
        name: "bottom sheet",
        spec: "bottom-sheet.md",
        lab: "src/mobile.rs render_sheet",
        try_it: "F3, then the ⋮ button",
    },
    Page {
        name: "swipe actions",
        spec: "swipe-actions.md",
        lab: "src/mobile.rs push_row, set_reveal",
        try_it: "F3, then ⋯ on a row or ←",
    },
    Page {
        name: "toast",
        spec: "toast.md",
        lab: "src/toast.rs; triggers: this page",
        try_it: "i / w / e or the buttons below; point at a toast to pause it, click to dismiss",
    },
    Page {
        name: "progress / spinner",
        spec: "progress-spinner.md",
        lab: "src/progress.rs; demo job: this page",
        try_it: "↵ starts a job: a spinner while its size is unknown, then a gauge; x cancels",
    },
    Page {
        name: "tabs",
        spec: "tabs.md",
        lab: "src/tabs.rs; demo tabs: this page",
        try_it: "← → or 1–7 switch tabs; narrow the window and the row scrolls between ‹ ›",
    },
    Page {
        name: "checkbox / radio / toggle",
        spec: "choice-controls.md",
        lab: "src/choice.rs; demo form: this page",
        try_it: "↑↓ move, space or ↵ changes the row, ← → pick a radio option; or click",
    },
    Page {
        name: "breadcrumb",
        spec: "breadcrumb.md",
        lab: "src/breadcrumb.rs; path of the tree's focused node: this page",
        try_it: "pick a node in the tree; click a segment or ⌫ to go up, … lists folded ones",
    },
    Page {
        name: "tooltip",
        spec: "tooltip.md",
        lab: "src/tooltip.rs; demo rows: this page",
        try_it: "point at a row and wait, or ↑↓ to it: its tip shows in the status bar",
    },
    Page {
        name: "table",
        spec: "table.md",
        lab: "src/table.rs; demo rows: this page",
        try_it: "↑↓ PgUp/PgDn Home/End or click a row; click a header or s/S to sort",
    },
    Page {
        name: "command palette",
        spec: "command-palette.md",
        lab: "src/palette.rs; registry: App::palette_entries",
        try_it: "ctrl-p anywhere (not just here), or click the button below",
    },
];

pub const MENU_PAGE: usize = 2;
pub const MODAL_PAGE: usize = 3;
pub const SIDEBAR_PAGE: usize = 4;
pub const TOAST_PAGE: usize = 9;
pub const PROGRESS_PAGE: usize = 10;
pub const TABS_PAGE: usize = 11;
pub const CHOICE_PAGE: usize = 12;
pub const CRUMB_PAGE: usize = 13;
pub const TOOLTIP_PAGE: usize = 14;
pub const TABLE_PAGE: usize = 15;
pub const PALETTE_PAGE: usize = 16;

pub const SIZES: [&str; 5] = ["small", "medium", "large", "ＸＬ 特大", "huge (n/a)"];

pub const INFO_LINES: usize = 40;

pub fn info_line(i: usize) -> String {
    format!(
        "{:>2}. info content line — the action row stays put while this scrolls",
        i + 1
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GTarget {
    Page(usize),
    TreeRow(String),
    TreeToggle(String),
    /// Section body, for the wheel.
    Section(usize),
    Rail,
    /// Carries the area it was laid out in, so a drag starts from what the user saw (C2).
    Divider(Rect),
    SectionDivider(Rect),
    Dropdown,
    OpenInfo,
    Toast(Level),
    JobToggle,
    JobCancel,
    Tab(usize),
    /// Overflow marker: `true` = the `›` on the right.
    TabMore(bool),
    /// The whole tab row; its width drives `TabsState::follow`.
    TabBar,
    /// A form row, by index into `choice::ROWS`.
    ChoiceRow(usize),
    /// One option of the radio row.
    ChoiceOption(usize),
    /// Breadcrumb segment at this depth (never the current node).
    Crumb(usize),
    /// The folded middle of the breadcrumb.
    CrumbMore,
    /// The breadcrumb row; its width decides what the `…` menu lists.
    CrumbBar,
    /// One of the tooltip demo rows.
    TipRow(usize),
    /// A table header cell, by column index.
    TableHeader(usize),
    /// A table data row, by its position in `TableState::order` (not the row id).
    TableRow(usize),
    /// The table body, for the wheel.
    TableBody,
    OpenPalette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GAction {
    Pick(usize),
    /// Go to the breadcrumb ancestor at this depth.
    Crumb(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GDrag {
    Width { area: Rect, original: u16 },
    Split { sidebar: Rect, original: f32 },
}

/// What survives a restart (contracts C9). Shown as text round-trips; the lab writes no file.
#[derive(Debug, Clone, PartialEq)]
pub struct Prefs {
    pub width: u16,
    pub split: f32,
    pub collapsed: bool,
    pub tree_collapsed: Vec<String>,
}

impl Prefs {
    pub fn to_text(&self) -> String {
        format!(
            "width={}\nsplit={}\ncollapsed={}\ntree_collapsed={}\n",
            self.width,
            self.split,
            self.collapsed,
            self.tree_collapsed.join(",")
        )
    }

    /// Unknown keys and bad values fall back to defaults.
    pub fn parse(text: &str) -> Self {
        let mut prefs = Prefs {
            width: sidebar::DEFAULT_WIDTH,
            split: sidebar::DEFAULT_SPLIT,
            collapsed: false,
            tree_collapsed: vec![],
        };
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match key.trim() {
                "width" => prefs.width = value.trim().parse().unwrap_or(prefs.width),
                "split" => prefs.split = value.trim().parse().unwrap_or(prefs.split),
                "collapsed" => prefs.collapsed = value.trim() == "true",
                "tree_collapsed" => {
                    prefs.tree_collapsed = value
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect()
                }
                _ => {}
            }
        }
        prefs
    }
}

pub struct Gallery {
    pub sidebar: SidebarState,
    /// The page shown in the main area.
    pub active: usize,
    /// Page-list cursor; meaningful while navigating.
    pub cursor: usize,
    pub page_scroll: usize,
    pub tree: TreeState,
    pub roots: Vec<TreeNode<String>>,
    /// The sidebar has keyboard focus.
    pub navigating: bool,
    pub drag: Option<GDrag>,
    pub choice: Option<usize>,
    /// The progress page's demo job.
    pub job: Job,
    pub tabs: TabsState,
    pub choices: Choices,
    /// The tooltip page's keyboard-focused demo row.
    pub tip_cursor: usize,
    pub table: TableState,
}

fn node(id: &str, status: Status, children: Vec<TreeNode<String>>) -> TreeNode<String> {
    TreeNode {
        id: id.into(),
        label: id.rsplit('/').next().unwrap_or(id).into(),
        status,
        children,
    }
}

pub fn demo_tree() -> Vec<TreeNode<String>> {
    use Status::*;
    vec![
        node(
            "src",
            Idle,
            vec![
                node("src/main.rs", Idle, vec![]),
                node("src/app.rs", Working, vec![]),
                node(
                    "src/widgets",
                    Idle,
                    vec![
                        node("src/widgets/menu.rs", Idle, vec![]),
                        node("src/widgets/dialog.rs", Error, vec![]),
                        node(
                            "src/widgets/表單 forms",
                            Idle,
                            vec![node(
                                "src/widgets/表單 forms/日期選擇器 date_picker.rs",
                                Idle,
                                vec![],
                            )],
                        ),
                    ],
                ),
            ],
        ),
        node(
            "docs",
            Idle,
            vec![
                node("docs/README.md", Idle, vec![]),
                node("docs/ＷＩＤＥ 說明.md", Attention, vec![]),
            ],
        ),
        node("tests", Idle, vec![node("tests/e2e.rs", Idle, vec![])]),
        node("Cargo.toml", Idle, vec![]),
    ]
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            sidebar: SidebarState::default(),
            active: 0,
            cursor: 0,
            page_scroll: 0,
            tree: TreeState {
                focused: Some("src".into()),
                ..TreeState::default()
            },
            roots: demo_tree(),
            navigating: true,
            drag: None,
            choice: None,
            job: Job::default(),
            tabs: TabsState::default(),
            choices: Choices::default(),
            tip_cursor: 0,
            table: TableState::default(),
        }
    }
}

impl Gallery {
    pub fn prefs(&self) -> Prefs {
        Prefs {
            width: self.sidebar.width,
            split: self.sidebar.split,
            collapsed: self.sidebar.collapsed,
            tree_collapsed: self.tree.collapsed_sorted(&self.roots),
        }
    }

    pub fn apply(&mut self, prefs: &Prefs) {
        self.sidebar.width = prefs.width;
        self.sidebar.split = prefs.split.clamp(0.0, 1.0);
        self.sidebar.collapsed = prefs.collapsed;
        self.tree.collapsed = prefs.tree_collapsed.iter().cloned().collect();
    }
}

/// Keep `cursor` inside a viewport of `height` rows starting at `scroll` (`ui.sticky-cursor`).
fn follow(scroll: usize, cursor: usize, height: usize) -> usize {
    if height == 0 || cursor < scroll {
        cursor
    } else if cursor >= scroll + height {
        cursor + 1 - height
    } else {
        scroll
    }
}

fn g(target: GTarget) -> Target {
    Target::Gallery(target)
}

// ------------------------------------------------------------------- input

impl App {
    fn section_rows(&self, section: usize) -> usize {
        self.hits
            .rect_of(&g(GTarget::Section(section)))
            .map_or(0, |r| usize::from(r.height))
    }

    /// Rows available for data, excluding the header (`render_table`'s `visible`).
    fn table_rows(&self) -> usize {
        self.hits
            .rect_of(&g(GTarget::TableBody))
            .map_or(0, |r| usize::from(r.height).saturating_sub(1))
    }

    fn table_follow(&mut self) {
        let rows = self.table_rows().max(1);
        let gal = &mut self.gallery;
        gal.table.scroll = table::follow(gal.table.scroll, gal.table.cursor, rows);
    }

    fn sections(&self) -> usize {
        if self.hits.rect_of(&g(GTarget::Section(1))).is_some() {
            2
        } else {
            1
        }
    }

    pub fn gallery_key(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Char('b') && key.modifiers.contains(KeyModifiers::CONTROL) {
            let gal = &mut self.gallery;
            gal.sidebar.collapsed = !gal.sidebar.collapsed;
            return;
        }
        if !self.gallery.navigating {
            match key.code {
                KeyCode::Tab => {
                    self.gallery.navigating = true;
                    self.gallery.sidebar.focused_section = 0;
                }
                KeyCode::BackTab => {
                    self.gallery.navigating = true;
                    self.gallery.sidebar.focused_section = self.sections() - 1;
                }
                KeyCode::Char('o') if self.gallery.active == MENU_PAGE => self.open_dropdown(),
                KeyCode::Char('i') if self.gallery.active == MODAL_PAGE => self.open_info(),
                KeyCode::Char('p') if self.gallery.active == PALETTE_PAGE => self.open_palette(),
                KeyCode::Char('i') if self.gallery.active == TOAST_PAGE => {
                    self.demo_toast(Level::Info)
                }
                KeyCode::Char('w') if self.gallery.active == TOAST_PAGE => {
                    self.demo_toast(Level::Warning)
                }
                KeyCode::Char('e') if self.gallery.active == TOAST_PAGE => {
                    self.demo_toast(Level::Error)
                }
                KeyCode::Enter if self.gallery.active == PROGRESS_PAGE => self.gallery.job.toggle(),
                KeyCode::Char('x') if self.gallery.active == PROGRESS_PAGE => {
                    self.gallery.job.cancel()
                }
                KeyCode::Left | KeyCode::Char('[') if self.gallery.active == TABS_PAGE => {
                    self.tab_step(-1)
                }
                KeyCode::Right | KeyCode::Char(']') if self.gallery.active == TABS_PAGE => {
                    self.tab_step(1)
                }
                KeyCode::Char(c @ '1'..='9') if self.gallery.active == TABS_PAGE => {
                    self.gallery
                        .tabs
                        .jump(c as usize - '0' as usize, tabs::TITLES.len());
                    self.tab_follow();
                }
                KeyCode::Up | KeyCode::Char('k') if self.gallery.active == CHOICE_PAGE => {
                    self.gallery.choices.step(-1)
                }
                KeyCode::Down | KeyCode::Char('j') if self.gallery.active == CHOICE_PAGE => {
                    self.gallery.choices.step(1)
                }
                KeyCode::Char(' ') | KeyCode::Enter if self.gallery.active == CHOICE_PAGE => {
                    let c = &mut self.gallery.choices;
                    c.cycle(c.row());
                }
                KeyCode::Left | KeyCode::Right
                    if self.gallery.active == CHOICE_PAGE
                        && self.gallery.choices.row() == Row::Theme =>
                {
                    let delta = if key.code == KeyCode::Left { -1 } else { 1 };
                    self.gallery.choices.pick(delta);
                }
                KeyCode::Backspace if self.gallery.active == CRUMB_PAGE => {
                    let path = self.crumb_path();
                    if path.len() >= 2 {
                        self.crumb_go(path.len() - 2);
                    }
                }
                KeyCode::Up | KeyCode::Char('k') if self.gallery.active == TOOLTIP_PAGE => {
                    self.gallery.tip_cursor = self.gallery.tip_cursor.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') if self.gallery.active == TOOLTIP_PAGE => {
                    self.gallery.tip_cursor =
                        (self.gallery.tip_cursor + 1).min(tooltip::ROWS.len() - 1);
                }
                KeyCode::Up | KeyCode::Char('k') if self.gallery.active == TABLE_PAGE => {
                    self.gallery.table.step(-1);
                    self.table_follow();
                }
                KeyCode::Down | KeyCode::Char('j') if self.gallery.active == TABLE_PAGE => {
                    self.gallery.table.step(1);
                    self.table_follow();
                }
                KeyCode::PageUp if self.gallery.active == TABLE_PAGE => {
                    let page = self.table_rows().max(1) as isize;
                    self.gallery.table.step(-page);
                    self.table_follow();
                }
                KeyCode::PageDown if self.gallery.active == TABLE_PAGE => {
                    let page = self.table_rows().max(1) as isize;
                    self.gallery.table.step(page);
                    self.table_follow();
                }
                KeyCode::Home | KeyCode::Char('g') if self.gallery.active == TABLE_PAGE => {
                    self.gallery.table.edge(false);
                    self.table_follow();
                }
                KeyCode::End | KeyCode::Char('G') if self.gallery.active == TABLE_PAGE => {
                    self.gallery.table.edge(true);
                    self.table_follow();
                }
                KeyCode::Char('s') if self.gallery.active == TABLE_PAGE => {
                    self.gallery.table.sort_next()
                }
                KeyCode::Char('S') if self.gallery.active == TABLE_PAGE => {
                    self.gallery.table.sort_reverse()
                }
                KeyCode::Char('r') => self.gallery_reload(),
                _ => {}
            }
            return;
        }
        let sections = self.sections();
        let section = self.gallery.sidebar.focused_section.min(sections - 1);
        let page_rows = self.section_rows(0);
        let tree_page = self.section_rows(1).max(1) as isize;
        let gal = &mut self.gallery;
        match key.code {
            KeyCode::Tab if section + 1 < sections => gal.sidebar.focused_section = section + 1,
            KeyCode::BackTab if section > 0 => gal.sidebar.focused_section = section - 1,
            KeyCode::Tab | KeyCode::BackTab => gal.navigating = false,
            KeyCode::Esc => {
                gal.navigating = false;
                gal.cursor = gal.active;
                gal.page_scroll = follow(gal.page_scroll, gal.cursor, page_rows);
            }
            _ if section == 0 => {
                let last = PAGES.len() - 1;
                let page = page_rows.max(1);
                gal.cursor = match key.code {
                    KeyCode::Up | KeyCode::Char('k') => gal.cursor.saturating_sub(1),
                    KeyCode::Down | KeyCode::Char('j') => (gal.cursor + 1).min(last),
                    KeyCode::Home | KeyCode::Char('g') => 0,
                    KeyCode::End | KeyCode::Char('G') => last,
                    KeyCode::PageUp => gal.cursor.saturating_sub(page),
                    KeyCode::PageDown => (gal.cursor + page).min(last),
                    KeyCode::Enter => {
                        gal.active = gal.cursor;
                        gal.navigating = false;
                        gal.cursor
                    }
                    _ => gal.cursor,
                };
                gal.page_scroll = follow(gal.page_scroll, gal.cursor, page_rows);
            }
            _ => {
                let roots = &gal.roots;
                let state = &mut gal.tree;
                match key.code {
                    KeyCode::Up | KeyCode::Char('k') => state.step(roots, -1),
                    KeyCode::Down | KeyCode::Char('j') => state.step(roots, 1),
                    KeyCode::PageUp => state.step(roots, -tree_page),
                    KeyCode::PageDown => state.step(roots, tree_page),
                    KeyCode::Home | KeyCode::Char('g') => state.edge(roots, false),
                    KeyCode::End | KeyCode::Char('G') => state.edge(roots, true),
                    KeyCode::Right | KeyCode::Char('l') => state.right(roots),
                    KeyCode::Left | KeyCode::Char('h') => state.left(roots),
                    KeyCode::Char(' ') | KeyCode::Enter => {
                        let id = state.focused.clone().unwrap_or_default();
                        match tree::find(roots, &id) {
                            Some(n) if !n.children.is_empty() => state.toggle(&id),
                            Some(_) if key.code == KeyCode::Enter => {
                                self.status = format!("opened {id}");
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
                let height = self.section_rows(1);
                let gal = &mut self.gallery;
                let rows = gal.tree.rows(&gal.roots);
                let at = gal.tree.cursor(&rows).unwrap_or(0);
                gal.tree.scroll = follow(gal.tree.scroll, at, height);
            }
        }
    }

    /// Mouse outside a drag session. Returns false when the event is not the gallery's.
    pub fn gallery_mouse(&mut self, kind: MouseEventKind, target: &GTarget, y: u16) {
        let gal = &mut self.gallery;
        match (kind, target) {
            (MouseEventKind::ScrollUp, GTarget::Section(0) | GTarget::Page(_)) => {
                gal.page_scroll = gal.page_scroll.saturating_sub(1)
            }
            (MouseEventKind::ScrollDown, GTarget::Section(0) | GTarget::Page(_)) => {
                gal.page_scroll = (gal.page_scroll + 1).min(PAGES.len() - 1)
            }
            (MouseEventKind::ScrollUp, GTarget::Section(1) | GTarget::TreeRow(_)) => {
                gal.tree.scroll = gal.tree.scroll.saturating_sub(1)
            }
            (MouseEventKind::ScrollDown, GTarget::Section(1) | GTarget::TreeRow(_)) => {
                let rows = gal.tree.rows(&gal.roots).len();
                gal.tree.scroll = (gal.tree.scroll + 1).min(rows.saturating_sub(1))
            }
            (MouseEventKind::ScrollUp, GTarget::TableBody | GTarget::TableRow(_)) => {
                gal.table.scroll = gal.table.scroll.saturating_sub(1)
            }
            (MouseEventKind::ScrollDown, GTarget::TableBody | GTarget::TableRow(_)) => {
                let last = gal.table.order.len().saturating_sub(1);
                gal.table.scroll = (gal.table.scroll + 1).min(last)
            }
            (MouseEventKind::Down(MouseButton::Left), target) => match target {
                // A single click navigates in a sidebar.
                GTarget::Page(i) => {
                    gal.active = *i;
                    gal.cursor = *i;
                    gal.sidebar.focused_section = 0;
                    gal.navigating = false;
                }
                GTarget::TreeRow(id) => {
                    gal.tree.focused = Some(id.clone());
                    gal.sidebar.focused_section = 1;
                    gal.navigating = true;
                }
                GTarget::TreeToggle(id) => gal.tree.toggle(id),
                GTarget::Rail => gal.sidebar.collapsed = !gal.sidebar.collapsed,
                GTarget::Divider(area) => {
                    gal.drag = Some(GDrag::Width {
                        area: *area,
                        original: gal.sidebar.width,
                    })
                }
                GTarget::SectionDivider(sidebar) => {
                    gal.drag = Some(GDrag::Split {
                        sidebar: *sidebar,
                        original: gal.sidebar.split,
                    });
                    gal.sidebar.split = sidebar::split_at_pointer(*sidebar, y);
                }
                GTarget::Dropdown => self.open_dropdown(),
                GTarget::OpenInfo => self.open_info(),
                GTarget::OpenPalette => self.open_palette(),
                GTarget::Toast(level) => self.demo_toast(*level),
                GTarget::JobToggle => gal.job.toggle(),
                GTarget::JobCancel => gal.job.cancel(),
                GTarget::Tab(i) => {
                    gal.tabs.active = *i;
                    gal.navigating = false;
                    self.tab_follow();
                }
                GTarget::TabMore(right) => {
                    self.gallery.navigating = false;
                    self.tab_step(if *right { 1 } else { -1 });
                }
                GTarget::ChoiceRow(i) => {
                    gal.navigating = false;
                    gal.choices.cursor = *i;
                    gal.choices.cycle(choice::ROWS[*i]);
                }
                GTarget::ChoiceOption(k) => {
                    gal.navigating = false;
                    gal.choices.cursor = choice::ROWS
                        .iter()
                        .position(|r| *r == Row::Theme)
                        .unwrap_or(0);
                    gal.choices.theme = *k;
                }
                GTarget::Crumb(depth) => {
                    gal.navigating = false;
                    self.crumb_go(*depth);
                }
                GTarget::CrumbMore => {
                    gal.navigating = false;
                    self.open_crumb_menu();
                }
                GTarget::TipRow(i) => {
                    gal.navigating = false;
                    gal.tip_cursor = *i;
                }
                GTarget::TableHeader(col) => {
                    gal.navigating = false;
                    gal.table.sort_by(*col);
                }
                GTarget::TableRow(i) => {
                    gal.navigating = false;
                    gal.table.cursor = *i;
                }
                GTarget::Section(_) | GTarget::TabBar | GTarget::CrumbBar | GTarget::TableBody => {}
            },
            _ => {}
        }
    }

    /// A divider drag owns the pointer until release (contracts C11).
    pub fn gallery_drag_mouse(&mut self, drag: GDrag, kind: MouseEventKind, x: u16, y: u16) {
        let gal = &mut self.gallery;
        match kind {
            MouseEventKind::Drag(MouseButton::Left) => match drag {
                GDrag::Width { area, .. } => gal.sidebar.width = sidebar::width_at_pointer(area, x),
                GDrag::Split { sidebar, .. } => {
                    gal.sidebar.split = sidebar::split_at_pointer(sidebar, y)
                }
            },
            MouseEventKind::Up(_) => {
                gal.drag = None;
                self.status = "sidebar saved (prefs round-trip; the lab writes no file)".into();
            }
            _ => {}
        }
    }

    /// Esc mid-drag restores the value at press.
    pub fn cancel_gallery_drag(&mut self) {
        match self.gallery.drag.take() {
            Some(GDrag::Width { original, .. }) => self.gallery.sidebar.width = original,
            Some(GDrag::Split { original, .. }) => self.gallery.sidebar.split = original,
            None => {}
        }
    }

    /// `r`: simulate a data reload (the tree comes back in another order) and a restart
    /// (prefs written to text and read back). Collapsed groups and focus follow ids.
    pub fn gallery_reload(&mut self) {
        let gal = &mut self.gallery;
        let before = gal.tree.rows(&gal.roots);
        gal.roots.reverse();
        gal.tree.reload(&before, &gal.roots);
        let text = gal.prefs().to_text();
        gal.apply(&Prefs::parse(&text));
        self.status = "reloaded: tree reordered, prefs re-read".into();
    }

    pub fn dropdown_items() -> Vec<MenuItem<Action>> {
        SIZES
            .iter()
            .enumerate()
            .map(|(i, s)| {
                MenuItem::new(*s, "", Action::Gallery(GAction::Pick(i)))
                    .enabled(i + 1 < SIZES.len())
            })
            .collect()
    }

    pub fn open_dropdown(&mut self) {
        let Some(trigger) = self.hits.rect_of(&g(GTarget::Dropdown)) else {
            return;
        };
        self.overlay = Menu::open("size", MenuAnchor::Below(trigger), Self::dropdown_items())
            .map(Overlay::Menu);
    }

    pub fn demo_toast(&mut self, level: Level) {
        let text = match level {
            Level::Info => "settings saved",
            Level::Warning => "disk 92% full on /Volumes/Home: clean up soon or builds will fail",
            Level::Error => "build failed: 3 errors in src/ＷＩＤＥ.rs (click to dismiss)",
        };
        self.toasts.push(level, text);
    }

    /// ← → and the markers: neighbouring tab, clamped.
    fn tab_step(&mut self, delta: isize) {
        self.gallery.tabs.step(delta, tabs::TITLES.len());
        self.tab_follow();
    }

    fn tab_follow(&mut self) {
        let width = self
            .hits
            .rect_of(&g(GTarget::TabBar))
            .map_or(0, |r| r.width);
        self.gallery.tabs.follow(&tabs::TITLES, width);
    }

    /// Ids from a root to the tree's focused node.
    fn crumb_path(&self) -> Vec<String> {
        let gal = &self.gallery;
        let focused = gal.tree.focused.clone().unwrap_or_default();
        breadcrumb::path(&gal.roots, &focused)
    }

    /// Focus the ancestor at `depth` in the tree and keep it in the tree's view.
    fn crumb_go(&mut self, depth: usize) {
        let Some(id) = self.crumb_path().get(depth).cloned() else {
            return;
        };
        let height = self.section_rows(1);
        let gal = &mut self.gallery;
        gal.tree.focused = Some(id);
        let rows = gal.tree.rows(&gal.roots);
        let at = gal.tree.cursor(&rows).unwrap_or(0);
        gal.tree.scroll = follow(gal.tree.scroll, at, height);
    }

    /// `…`: a dropdown of the folded segments, outermost first.
    fn open_crumb_menu(&mut self) {
        let Some(trigger) = self.hits.rect_of(&g(GTarget::CrumbMore)) else {
            return;
        };
        let path = self.crumb_path();
        let names = breadcrumb::labels(&self.gallery.roots, &path);
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let width = self
            .hits
            .rect_of(&g(GTarget::CrumbBar))
            .map_or(0, |r| r.width);
        let hidden = breadcrumb::layout(&refs, width)
            .into_iter()
            .find_map(|(seg, _, _)| match seg {
                Seg::More(depths) => Some(depths),
                Seg::Crumb(_) => None,
            })
            .unwrap_or_default();
        let items = hidden
            .into_iter()
            .map(|d| MenuItem::new(names[d].clone(), "", Action::Gallery(GAction::Crumb(d))))
            .collect();
        self.overlay = Menu::open("path", MenuAnchor::Below(trigger), items).map(Overlay::Menu);
    }

    pub fn open_info(&mut self) {
        self.overlay = Some(Overlay::Info { scroll: 0 });
    }

    pub fn open_palette(&mut self) {
        self.overlay = Some(Overlay::Palette(crate::palette::PaletteState::default()));
    }

    pub fn gallery_perform(&mut self, action: GAction) {
        match action {
            GAction::Pick(i) => {
                self.gallery.choice = Some(i);
                self.status = format!("size: {}", SIZES[i]);
            }
            GAction::Crumb(depth) => self.crumb_go(depth),
        }
    }
}

// ------------------------------------------------------------------ render

pub fn render(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let gal = &app.gallery;
    let theme = &app.theme;
    let layout = sidebar::sidebar_layout(area, &gal.sidebar);
    buf.set_style(layout.sidebar, theme.panel());
    let rail = layout.divider.is_empty();
    if rail {
        render_rail(buf, layout.sidebar, app, hits);
    } else {
        let (first, divider, second) = sidebar::section_split(layout.sidebar, gal.sidebar.split);
        render_pages(buf, first, app, hits);
        if let (Some(divider), Some(second)) = (divider, second) {
            let dragging = matches!(gal.drag, Some(GDrag::Split { .. }));
            let style = if dragging {
                theme.accent()
            } else {
                theme.muted()
            };
            for x in divider.left()..divider.right() {
                buf[(x, divider.y)].set_symbol("─").set_style(style);
            }
            hits.push(divider, g(GTarget::SectionDivider(layout.sidebar)));
            render_tree(buf, second, app, hits);
        }
        let dragging = matches!(gal.drag, Some(GDrag::Width { .. }));
        let style = if dragging {
            theme.accent()
        } else {
            theme.muted()
        };
        for y in layout.divider.top()..layout.divider.bottom() {
            buf[(layout.divider.x, y)].set_symbol("│").set_style(style);
        }
        hits.push(layout.divider, g(GTarget::Divider(area)));
    }
    render_page(buf, layout.main, app, hits);
}

/// Row style: cursor (strong) > active (selection) > hover (underline / italic).
pub fn row_style(app: &App, cursor: bool, active: bool, hover: bool) -> Style {
    let theme = &app.theme;
    if cursor {
        theme.focus()
    } else if active {
        theme.selection()
    } else if hover {
        theme.panel().patch(theme.hover())
    } else {
        theme.panel()
    }
}

fn render_rail(buf: &mut Buffer, rail: Rect, app: &App, hits: &mut HitMap<Target>) {
    let gal = &app.gallery;
    if rail.height == 0 || rail.width == 0 {
        return;
    }
    let toggle = Rect::new(rail.x, rail.y, rail.width, 1);
    Span::styled(fit_width(" ›", rail.width), app.theme.accent()).render(toggle, buf);
    hits.push(toggle, g(GTarget::Rail));
    for (i, page) in PAGES.iter().enumerate().take(usize::from(rail.height - 1)) {
        let row = Rect::new(rail.x, rail.y + 1 + i as u16, rail.width, 1);
        let initial: String = page.name.chars().take(1).collect();
        let hover = app.hover == Some(g(GTarget::Page(i)));
        let cursor = gal.navigating && gal.sidebar.focused_section == 0 && gal.cursor == i;
        let style = row_style(app, cursor, gal.active == i, hover);
        Span::styled(fit_width(&format!(" {initial}"), rail.width), style).render(row, buf);
        hits.push(row, g(GTarget::Page(i)));
    }
}

fn header(buf: &mut Buffer, area: Rect, title: &str, app: &App) {
    let row = Rect::new(area.x, area.y, area.width, 1.min(area.height));
    Span::styled(
        fit_width(&format!(" {title}"), area.width),
        app.theme.panel().patch(app.theme.muted()),
    )
    .render(row, buf);
}

fn body(area: Rect) -> Rect {
    Rect::new(
        area.x,
        area.y + 1.min(area.height),
        area.width,
        area.height.saturating_sub(1),
    )
}

fn render_pages(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let gal = &app.gallery;
    header(buf, area, &format!("Components {}", PAGES.len()), app);
    let list = body(area);
    hits.push(list, g(GTarget::Section(0)));
    let focused = gal.navigating && gal.sidebar.focused_section == 0;
    let first = gal.page_scroll.min(PAGES.len().saturating_sub(1));
    for (row, (i, page)) in PAGES
        .iter()
        .enumerate()
        .skip(first)
        .take(usize::from(list.height))
        .enumerate()
    {
        let rect = Rect::new(list.x, list.y + row as u16, list.width, 1);
        let hover = app.hover == Some(g(GTarget::Page(i)));
        let style = row_style(app, focused && gal.cursor == i, gal.active == i, hover);
        Span::styled(fit_width(&format!(" {}", page.name), list.width), style).render(rect, buf);
        hits.push(rect, g(GTarget::Page(i)));
    }
}

fn render_tree(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let gal = &app.gallery;
    let theme = &app.theme;
    header(buf, area, "Tree", app);
    let list = body(area);
    hits.push(list, g(GTarget::Section(1)));
    let focused = gal.navigating && gal.sidebar.focused_section == 1;
    let rows = gal.tree.rows(&gal.roots);
    let first = gal.tree.scroll.min(rows.len().saturating_sub(1));
    for (n, row) in rows
        .iter()
        .skip(first)
        .take(usize::from(list.height))
        .enumerate()
    {
        let Some(node) = tree::find(&gal.roots, &row.id) else {
            continue;
        };
        let rect = Rect::new(list.x, list.y + n as u16, list.width, 1);
        let cursor = focused && gal.tree.focused.as_ref() == Some(&row.id);
        let hover = matches!(&app.hover, Some(Target::Gallery(GTarget::TreeRow(id)) | Target::Gallery(GTarget::TreeToggle(id))) if *id == row.id);
        let style = row_style(app, cursor, false, hover);
        // Indent capped at half the width so labels stay on screen.
        let indent = (row.depth * 2).min(list.width / 2);
        let glyph = match (row.has_children, row.expanded) {
            (false, _) => " ",
            (true, true) => "▾",
            (true, false) => "▸",
        };
        let status = if row.has_children && !row.expanded {
            tree::rollup(node)
        } else {
            node.status
        };
        let status_style = match status {
            Status::Error => style.fg(theme.danger),
            Status::Idle => style,
            _ => style.patch(theme.accent()),
        };
        buf.set_style(rect, style);
        let x = rect.x + 1 + indent;
        let glyph_rect = Rect::new(x, rect.y, 1.min(rect.right().saturating_sub(x)), 1);
        Span::styled(glyph, style.patch(theme.accent())).render(glyph_rect, buf);
        let label_x = x + 2;
        let status_w = 2;
        let label_w = rect.right().saturating_sub(label_x + status_w);
        Span::styled(truncate_to_width(&node.label, label_w), style).render(
            Rect::new(label_x.min(rect.right()), rect.y, label_w, 1),
            buf,
        );
        let sx = rect.right().saturating_sub(status_w);
        Span::styled(status.glyph(), status_style).render(Rect::new(sx, rect.y, 1, 1), buf);
        hits.push(rect, g(GTarget::TreeRow(row.id.clone())));
        if row.has_children {
            hits.push(glyph_rect, g(GTarget::TreeToggle(row.id.clone())));
        }
    }
}

fn render_page(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    let gal = &app.gallery;
    let page = &PAGES[gal.active];
    let block = Block::bordered()
        .title(format!(" {} ", page.name))
        .border_style(if gal.navigating {
            theme.muted()
        } else {
            theme.accent()
        });
    let inner = block.inner(area);
    block.render(area, buf);
    let mut lines = vec![
        Line::from(vec![
            Span::styled("spec  ", theme.muted()),
            Span::raw(page.spec),
        ]),
        Line::from(vec![
            Span::styled("lab   ", theme.muted()),
            Span::raw(page.lab),
        ]),
        Line::from(vec![
            Span::styled("try   ", theme.muted()),
            Span::raw(page.try_it),
        ]),
        Line::raw(""),
        Line::styled(
            "tab sidebar · ↑↓ move · ↵ open · esc back · ctrl-b rail · r reload",
            theme.muted(),
        ),
    ];
    if gal.active == SIDEBAR_PAGE {
        let prefs = gal.prefs().to_text().replace('\n', "  ");
        lines.push(Line::styled(format!("prefs: {prefs}"), theme.muted()));
    }
    if gal.active == MENU_PAGE {
        let picked = gal.choice.map_or("none", |i| SIZES[i]);
        lines.push(Line::raw(format!("picked: {picked}")));
    }
    Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .render(inner, buf);
    // The page's live controls sit on its last inner row.
    if inner.height == 0 {
        return;
    }
    if gal.active == PROGRESS_PAGE && inner.height >= 3 {
        render_job(
            buf,
            Rect::new(inner.x, inner.bottom() - 3, inner.width, 2),
            app,
        );
    }
    if gal.active == TABS_PAGE && inner.height >= 4 {
        render_tabs(
            buf,
            Rect::new(inner.x, inner.bottom() - 4, inner.width, 3),
            app,
            hits,
        );
    }
    let rows = choice::ROWS.len() as u16;
    if gal.active == CHOICE_PAGE && inner.height > rows {
        render_choices(
            buf,
            Rect::new(inner.x, inner.bottom() - rows - 1, inner.width, rows),
            app,
            hits,
        );
    }
    if gal.active == CRUMB_PAGE {
        render_crumbs(
            buf,
            Rect::new(inner.x, inner.bottom() - 1, inner.width, 1),
            app,
            hits,
        );
    }
    let tip_rows = tooltip::ROWS.len() as u16;
    if gal.active == TOOLTIP_PAGE && inner.height > tip_rows {
        render_tooltip_rows(
            buf,
            Rect::new(
                inner.x,
                inner.bottom() - tip_rows - 1,
                inner.width,
                tip_rows,
            ),
            app,
            hits,
        );
    }
    let table_top = inner.y + 6;
    if gal.active == TABLE_PAGE && inner.bottom() > table_top + 1 {
        let height = inner.bottom() - 1 - table_top;
        render_table(
            buf,
            Rect::new(inner.x, table_top, inner.width, height),
            app,
            hits,
        );
    }
    let mut x = inner.x;
    for (label, target) in controls(gal) {
        let w = text_width(label).min(inner.right().saturating_sub(x));
        if w == 0 {
            break;
        }
        let rect = Rect::new(x, inner.bottom() - 1, w, 1);
        // A control that does nothing now is muted and not clickable.
        let style = match target {
            Some(_) => theme.panel().patch(theme.accent()),
            None => theme.panel().patch(theme.muted()),
        };
        Span::styled(label, style).render(rect, buf);
        if let Some(target) = target {
            hits.push(rect, g(target));
        }
        x += w + 1;
    }
}

/// Tab row, a rule under it, then the active tab's pane.
fn render_tabs(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    let gal = &app.gallery;
    let state = &gal.tabs;
    let bar = Rect::new(area.x, area.y, area.width, 1);
    buf.set_style(area, theme.panel());
    hits.push(bar, g(GTarget::TabBar));
    let placed = tabs::layout(&tabs::TITLES, state.active, state.first, bar.width);
    for (i, x, w) in &placed.tabs {
        let rect = Rect::new(bar.x + x, bar.y, *w, 1);
        let hover = app.hover == Some(g(GTarget::Tab(*i)));
        // The active tab is the page's cursor while the page has focus (`ui.focus-visible`).
        let active = *i == state.active;
        let style = row_style(app, active && !gal.navigating, active, hover);
        let text = truncate_to_width(&tabs::label(tabs::TITLES[*i]), *w);
        Span::styled(fit_width(&text, *w), style).render(rect, buf);
        hits.push(rect, g(GTarget::Tab(*i)));
    }
    for (shown, right, glyph, x) in [
        (placed.left, false, "‹", bar.x),
        (placed.right, true, "›", bar.right().saturating_sub(1)),
    ] {
        if shown {
            let rect = Rect::new(x, bar.y, 1, 1);
            Span::styled(glyph, theme.accent()).render(rect, buf);
            hits.push(rect, g(GTarget::TabMore(right)));
        }
    }
    if area.height >= 2 {
        let rule = Rect::new(area.x, area.y + 1, area.width, 1);
        Span::styled("─".repeat(usize::from(area.width)), theme.muted()).render(rule, buf);
    }
    if area.height >= 3 {
        let pane = Rect::new(area.x, area.y + 2, area.width, area.height - 2);
        let title = tabs::TITLES[state.active];
        let text = format!(" pane {}/{}: {title}", state.active + 1, tabs::TITLES.len());
        Paragraph::new(truncate_to_width(&text, pane.width)).render(pane, buf);
    }
}

/// One row per `choice::ROWS` entry: glyph then label; the radio row lists its options.
fn render_choices(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    let gal = &app.gallery;
    let c = &gal.choices;
    for (i, row) in choice::ROWS.iter().enumerate() {
        let rect = Rect::new(area.x, area.y + i as u16, area.width, 1);
        let enabled = choice::enabled(*row);
        let hover = app.hover == Some(g(GTarget::ChoiceRow(i)));
        let mut style = row_style(
            app,
            !gal.navigating && c.cursor == i,
            false,
            hover && enabled,
        );
        if !enabled {
            style = style.patch(theme.muted());
        }
        buf.set_style(rect, style);
        let text = match row {
            Row::All => format!(" {} all options", choice::tri_glyph(c.all())),
            Row::Item(k) => format!("   {} {}", choice::check(c.items[*k]), choice::ITEMS[*k]),
            Row::Theme => " theme".to_string(),
            Row::Sync => format!(" {} sync", choice::switch(c.sync)),
            Row::Telemetry => " [ ] telemetry (set by policy)".to_string(),
        };
        Span::styled(truncate_to_width(&text, rect.width), style).render(rect, buf);
        if enabled {
            hits.push(rect, g(GTarget::ChoiceRow(i)));
        }
        if *row == Row::Theme {
            let mut x = rect.x + 8;
            for (k, name) in choice::THEMES.iter().enumerate() {
                let label = format!("{} {name}", choice::radio(c.theme == k));
                let w = text_width(&label);
                // An option is shown whole or not at all; `…` says more exist (keys reach them).
                if x + w > rect.right() {
                    if x < rect.right() {
                        Span::styled("…", style).render(Rect::new(x, rect.y, 1, 1), buf);
                    }
                    break;
                }
                let at = Rect::new(x, rect.y, w, 1);
                Span::styled(label, style).render(at, buf);
                hits.push(at, g(GTarget::ChoiceOption(k)));
                x += w + 2;
            }
        }
    }
}

/// One row: links to the ancestors, `…` for folded ones, the current node last (not a link).
fn render_crumbs(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    let gal = &app.gallery;
    buf.set_style(area, theme.panel());
    hits.push(area, g(GTarget::CrumbBar));
    let focused = gal.tree.focused.clone().unwrap_or_default();
    let path = breadcrumb::path(&gal.roots, &focused);
    let names = breadcrumb::labels(&gal.roots, &path);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let placed = breadcrumb::layout(&refs, area.width);
    let last = placed.len().saturating_sub(1);
    for (n, (seg, x, w)) in placed.iter().enumerate() {
        if *w == 0 {
            break;
        }
        let rect = Rect::new(area.x + x, area.y, *w, 1);
        let (text, target) = match seg {
            Seg::Crumb(d) if n == last => (names[*d].clone(), None),
            Seg::Crumb(d) => (names[*d].clone(), Some(GTarget::Crumb(*d))),
            Seg::More(_) => (breadcrumb::MORE.to_string(), Some(GTarget::CrumbMore)),
        };
        let hover = target.is_some() && app.hover == target.clone().map(g);
        let style = match target {
            None => theme.panel().add_modifier(ratatui::style::Modifier::BOLD),
            Some(_) if hover => theme.panel().patch(theme.accent()).patch(theme.hover()),
            Some(_) => theme.panel().patch(theme.accent()),
        };
        Span::styled(truncate_to_width(&text, *w), style).render(rect, buf);
        if let Some(target) = target {
            hits.push(rect, g(target));
        }
        if n < last {
            let sx = rect.right();
            let sw = text_width(breadcrumb::SEP).min(area.right().saturating_sub(sx));
            Span::styled(breadcrumb::SEP, theme.muted()).render(Rect::new(sx, area.y, sw, 1), buf);
        }
    }
}

/// The tooltip demo rows: two buttons, then a row too long for its width.
fn render_tooltip_rows(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let gal = &app.gallery;
    for (i, row) in tooltip::ROWS.iter().enumerate() {
        let rect = Rect::new(area.x, area.y + i as u16, area.width, 1);
        let hover = app.hover == Some(g(GTarget::TipRow(i)));
        let style = row_style(app, !gal.navigating && gal.tip_cursor == i, false, hover);
        let text = tooltip::text(row, rect.width);
        Span::styled(text, style).render(rect, buf);
        hits.push(rect, g(GTarget::TipRow(i)));
    }
}

/// The demo table: a built-in `Table`, with the row cursor, hover and hit rects managed by
/// hand (`table.md`). Columns too wide for `area` drop, low priority first (never the
/// first); rows beyond `area`'s height scroll, the cursor sticky in view.
fn render_table(buf: &mut Buffer, area: Rect, app: &App, hits: &mut HitMap<Target>) {
    let theme = &app.theme;
    let gal = &app.gallery;
    let t = &gal.table;
    if area.height == 0 {
        return;
    }
    hits.push(area, g(GTarget::TableBody));
    let cols = table::visible_columns(area.width);
    let placed = table::column_x(&cols);
    let visible = usize::from(area.height.saturating_sub(1));
    let window: Vec<(usize, usize)> = t
        .order
        .iter()
        .enumerate()
        .skip(t.scroll)
        .take(visible)
        .map(|(pos, &rid)| (pos, rid))
        .collect();
    let header = TableRow::new(
        placed
            .iter()
            .map(|&(ci, _, _)| Cell::from(table::COLUMNS[ci].title)),
    )
    .style(theme.muted());
    let rows: Vec<TableRow> = window
        .iter()
        .map(|&(pos, rid)| {
            let hover = app.hover == Some(g(GTarget::TableRow(pos)));
            let style = row_style(app, !gal.navigating && pos == t.cursor, false, hover);
            TableRow::new(
                placed
                    .iter()
                    .map(|&(ci, _, w)| Cell::from(table::cell(rid, ci, w))),
            )
            .style(style)
        })
        .collect();
    let widths: Vec<Constraint> = placed
        .iter()
        .map(|&(_, _, w)| Constraint::Length(w))
        .collect();
    Table::new(rows, widths).header(header).render(area, buf);
    for &(ci, x, w) in &placed {
        hits.push(
            Rect::new(area.x + x, area.y, w, 1),
            g(GTarget::TableHeader(ci)),
        );
    }
    for (row_i, &(pos, _)) in window.iter().enumerate() {
        let y = area.y + 1 + row_i as u16;
        hits.push(
            Rect::new(area.x, y, area.width, 1),
            g(GTarget::TableRow(pos)),
        );
    }
}

/// The hover popup's text for a target, when it has one (`tooltip.md`).
pub fn tip_for(target: &Target) -> Option<&'static str> {
    match target {
        Target::Gallery(GTarget::TipRow(i)) => tooltip::ROWS.get(*i).map(tooltip::tip),
        _ => None,
    }
}

/// The keyboard path (`tooltip.md`): the tooltip page's focused row, shown in the status
/// line instead of a popup.
pub fn tip_status(app: &App) -> Option<String> {
    let gal = &app.gallery;
    if app.mode != Mode::Gallery || gal.active != TOOLTIP_PAGE || gal.navigating {
        return None;
    }
    let row = &tooltip::ROWS[gal.tip_cursor];
    Some(format!("{}: {}", tooltip::label(row), tooltip::tip(row)))
}

/// Two rows: state line (spinner or still mark, word, count), then the gauge — drawn only
/// once the size is known.
fn render_job(buf: &mut Buffer, area: Rect, app: &App) {
    let theme = &app.theme;
    let job = &app.gallery.job;
    let count = job
        .done()
        .map(|d| format!("  {d}/{}", progress::TOTAL))
        .unwrap_or_default();
    let line = Line::from(vec![
        Span::styled(job.glyph(), theme.accent()),
        Span::raw(format!(" {}", job.word())),
        Span::styled(count, theme.muted()),
    ]);
    Paragraph::new(line).render(Rect::new(area.x, area.y, area.width, 1), buf);
    let Some(ratio) = job.ratio() else {
        return;
    };
    let bar = Rect::new(area.x, area.y + 1, area.width, 1);
    // A stopped job keeps its bar, muted, so the user sees where it stopped.
    let style = if job.running() || job.state == progress::JobState::Done {
        theme.accent()
    } else {
        theme.muted()
    };
    let mut gauge = Gauge::default()
        .ratio(ratio)
        .use_unicode(true)
        .gauge_style(style)
        .label("");
    if let Some(label) = progress::gauge_label(ratio, bar.width) {
        gauge = gauge.label(label);
    }
    gauge.render(bar, buf);
}

/// Live controls of a page (`None` = shown but not valid now); most pages point to another
/// mode and have none.
fn controls(gal: &Gallery) -> Vec<(&'static str, Option<GTarget>)> {
    match gal.active {
        MENU_PAGE => vec![(" ▾ pick a size (o) ", Some(GTarget::Dropdown))],
        MODAL_PAGE => vec![(" open info dialog (i) ", Some(GTarget::OpenInfo))],
        PALETTE_PAGE => vec![(" open palette (p) ", Some(GTarget::OpenPalette))],
        TOAST_PAGE => vec![
            (" info (i) ", Some(GTarget::Toast(Level::Info))),
            (" warning (w) ", Some(GTarget::Toast(Level::Warning))),
            (" error (e) ", Some(GTarget::Toast(Level::Error))),
        ],
        PROGRESS_PAGE => vec![
            (
                match gal.job.toggle_label() {
                    "pause" => " pause (↵) ",
                    "resume" => " resume (↵) ",
                    _ => " start (↵) ",
                },
                Some(GTarget::JobToggle),
            ),
            (
                " cancel (x) ",
                gal.job.can_cancel().then_some(GTarget::JobCancel),
            ),
        ],
        _ => vec![],
    }
}
