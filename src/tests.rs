//! Whole-frame tests: render with TestBackend, then click centers of hit-map rects (C10).

use ratatui::{
    Terminal,
    backend::TestBackend,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::Rect,
};

use crate::{
    app::{App, Mode, Overlay, Target},
    desk::{Edges, WinButton, WinState},
    dialog::DialogButton,
    menu::MenuHit,
    theme::Theme,
    tile::{Axis, Node},
    ui,
};

fn draw(app: &mut App, w: u16, h: u16) -> Terminal<TestBackend> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    app.size = (w, h);
    let mut hits = Default::default();
    term.draw(|f| hits = ui::render(f, app)).unwrap();
    app.hits = hits;
    term
}

fn app() -> App {
    let mut app = App::new(Mode::Tile, Theme::dark());
    draw(&mut app, 80, 24);
    app
}

fn center(app: &App, target: &Target) -> (u16, u16) {
    let r: Rect = app
        .hits
        .rect_of(target)
        .unwrap_or_else(|| panic!("{target:?} not in hit map"));
    (r.x + r.width / 2, r.y + r.height / 2)
}

fn mouse(app: &mut App, kind: MouseEventKind, (x, y): (u16, u16)) {
    app.on_mouse(MouseEvent {
        kind,
        column: x,
        row: y,
        modifiers: KeyModifiers::NONE,
    });
    let (w, h) = app.size;
    draw(app, w, h);
}

fn key(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    let (w, h) = app.size;
    draw(app, w, h);
}

const LEFT: MouseEventKind = MouseEventKind::Down(MouseButton::Left);
const RIGHT: MouseEventKind = MouseEventKind::Down(MouseButton::Right);

#[test]
fn right_click_pane_opens_its_menu_and_row_click_activates() {
    let mut app = app();
    let p2 = center(&app, &Target::Pane(2));
    mouse(&mut app, RIGHT, p2);
    assert_eq!(app.focus, 2);
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("no menu")
    };
    assert!(menu.title.starts_with("terminal"));
    let row0 = center(&app, &Target::Menu(MenuHit::Row(0)));
    mouse(&mut app, LEFT, row0);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves(), vec![1, 2, 4, 3]);
    assert_eq!(app.focus, 4);
}

#[test]
fn menu_border_click_is_consumed_and_outside_click_does_not_act() {
    let mut app = app();
    let p1 = center(&app, &Target::Pane(1));
    mouse(&mut app, RIGHT, p1);
    let body = app.hits.rect_of(&Target::Menu(MenuHit::Body)).unwrap();
    // Top border cell belongs to the body, not a row: menu stays open.
    assert_eq!(
        app.hits.hit(body.x, body.y),
        Some(Target::Menu(MenuHit::Body))
    );
    mouse(&mut app, LEFT, (body.x, body.y));
    assert!(app.overlay.is_some());
    // Outside click closes and does not focus the pane underneath.
    let p3 = center(&app, &Target::Pane(3));
    mouse(&mut app, LEFT, p3);
    assert!(app.overlay.is_none());
    assert_eq!(app.focus, 1);
}

#[test]
fn right_click_elsewhere_retargets_menu() {
    let mut app = app();
    let p1 = center(&app, &Target::Pane(1));
    mouse(&mut app, RIGHT, p1);
    let div = app
        .hits
        .rect_of(&Target::Pane(1))
        .map(|r| (r.right(), r.y + 3))
        .unwrap();
    mouse(&mut app, RIGHT, div);
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("no menu")
    };
    assert!(menu.title.starts_with("divider"), "{}", menu.title);
}

#[test]
fn divider_drag_resizes_and_esc_restores() {
    let mut app = app();
    let Some(Target::Divider(d)) = app
        .hits
        .hit(app.hits.rect_of(&Target::Pane(1)).unwrap().right(), 5)
    else {
        panic!("no divider")
    };
    assert_eq!(d.axis, Axis::Cols);
    let start = (d.rect.x, 5);
    mouse(&mut app, LEFT, start);
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), (20, 5));
    let w = app.hits.rect_of(&Target::Pane(1)).unwrap().width;
    assert_eq!(w, 20);
    // Dragging far past the edge clamps to the minimum pane size.
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), (0, 5));
    assert_eq!(
        app.hits.rect_of(&Target::Pane(1)).unwrap().width,
        crate::tile::MIN_PANE
    );
    key(&mut app, KeyCode::Esc);
    assert!(app.drag.is_none());
    assert_eq!(app.root.ratio(&[]), Some(0.6));
    // A full press-drag-release keeps the new ratio.
    mouse(&mut app, LEFT, start);
    mouse(&mut app, MouseEventKind::Drag(MouseButton::Left), (30, 5));
    mouse(&mut app, MouseEventKind::Up(MouseButton::Left), (30, 5));
    assert!(app.drag.is_none());
    assert_eq!(app.hits.rect_of(&Target::Pane(1)).unwrap().width, 30);
}

#[test]
fn layout_dialog_second_click_applies_and_keeps_identity() {
    let mut app = app();
    key(&mut app, KeyCode::Char('L'));
    let grid = center(&app, &Target::LayoutRow(4));
    mouse(&mut app, LEFT, grid);
    assert!(matches!(
        app.overlay,
        Some(Overlay::Layout { highlighted: 4, .. })
    ));
    mouse(&mut app, LEFT, grid);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves(), vec![1, 2, 3, 4]);
    // Back to a single pane keeps the focused one.
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::Char('L'));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.root, Node::Leaf(2));
}

#[test]
fn modal_swallows_keys_and_outside_clicks() {
    let mut app = app();
    key(&mut app, KeyCode::Char('L'));
    key(&mut app, KeyCode::Char('x'));
    assert!(matches!(app.overlay, Some(Overlay::Layout { .. })));
    mouse(&mut app, LEFT, (0, 0));
    assert!(matches!(app.overlay, Some(Overlay::Layout { .. })));
    assert_eq!(app.root.leaves().len(), 3);
    key(&mut app, KeyCode::Esc);
    assert!(app.overlay.is_none());
}

#[test]
fn destructive_confirm_ignores_reflex_enter() {
    let mut app = app();
    key(&mut app, KeyCode::Char('x'));
    assert!(matches!(
        app.overlay,
        Some(Overlay::ConfirmClose {
            focused: DialogButton::Cancel,
            ..
        })
    ));
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.root.leaves().len(), 3);
    key(&mut app, KeyCode::Char('x'));
    let close = center(&app, &Target::Button(DialogButton::Primary));
    mouse(&mut app, LEFT, close);
    assert_eq!(app.root.leaves(), vec![2, 3]);
    assert_eq!(app.focus, 2);
}

#[test]
fn tiny_and_zero_screens_do_not_panic() {
    for (w, h) in [(0, 0), (1, 1), (3, 3), (23, 5), (24, 6), (30, 8)] {
        let mut app = App::new(Mode::Tile, Theme::mono());
        draw(&mut app, w, h);
        app.overlay = Some(Overlay::Layout {
            highlighted: 0,
            focused: DialogButton::Primary,
        });
        draw(&mut app, w, h);
        app.open_context(Target::StatusBar, w.saturating_sub(1), h.saturating_sub(1));
        draw(&mut app, w, h);
    }
}

#[test]
fn wide_title_renders_without_splitting_glyph() {
    let mut app = app();
    let term = draw(&mut app, 80, 24);
    let r = app.hits.rect_of(&Target::Pane(3)).unwrap();
    // Collect visible glyphs, skipping the continuation cell each wide glyph occupies.
    let buf = term.backend().buffer();
    let (mut row, mut x) = (String::new(), r.x);
    while x < r.right() {
        let sym = buf[(x, r.y)].symbol();
        row.push_str(sym);
        x += unicode_width::UnicodeWidthStr::width(sym).max(1) as u16;
    }
    assert!(row.contains("ＷＩＤＥ"), "{row:?}");
}

// ------------------------------------------------------------------ desktop

fn desk_app() -> App {
    let mut app = App::new(Mode::Desk, Theme::dark());
    draw(&mut app, 80, 24);
    app
}

fn frame_of(app: &App, id: u32) -> Rect {
    app.hits.rect_of(&Target::Window(id)).unwrap()
}

const DRAG: MouseEventKind = MouseEventKind::Drag(MouseButton::Left);
const UP: MouseEventKind = MouseEventKind::Up(MouseButton::Left);

#[test]
fn overlapping_windows_hit_the_top_one_and_click_raises() {
    let mut app = desk_app();
    assert_eq!(app.hits.hit(50, 9), Some(Target::Window(3)));
    // Click a part of window 2 that 3 does not cover: it rises above 3.
    mouse(&mut app, LEFT, (30, 12));
    assert_eq!(app.desk.focus, Some(2));
    assert_eq!(app.desk.windows.last().unwrap().id, 2);
    assert_eq!(app.hits.hit(50, 9), Some(Target::Window(2)));
}

#[test]
fn title_drag_moves_with_grab_offset_and_esc_restores() {
    let mut app = desk_app();
    let before = frame_of(&app, 1);
    let grab = (before.x + 5, before.y);
    assert_eq!(app.hits.hit(grab.0, grab.1), Some(Target::TitleBar(1)));
    mouse(&mut app, LEFT, grab);
    assert!(app.win_drag.is_some());
    // The grid dots appear only during a drag.
    mouse(&mut app, DRAG, (grab.0 + 11, grab.1 + 4));
    let moved = frame_of(&app, 1);
    // x 3 + 11 = 14 → snaps to the grid line at 13 (80 / 12 * 2).
    assert_eq!((moved.x, moved.width), (13, before.width));
    key(&mut app, KeyCode::Esc);
    assert!(app.win_drag.is_none());
    assert_eq!(frame_of(&app, 1), before);
}

#[test]
fn corner_resize_keeps_opposite_corner_and_minimum() {
    let mut app = desk_app();
    key(&mut app, KeyCode::Tab); // raise window 1 so its corner is not covered
    let f = frame_of(&app, 1);
    let corner = (f.right() - 1, f.bottom() - 1);
    assert_eq!(
        app.hits.hit(corner.0, corner.1),
        Some(Target::Edge(
            1,
            Edges {
                right: true,
                bottom: true,
                ..Edges::default()
            }
        ))
    );
    mouse(&mut app, LEFT, corner);
    mouse(&mut app, DRAG, (0, 0));
    mouse(&mut app, UP, (0, 0));
    let r = frame_of(&app, 1);
    assert_eq!(
        (r.x, r.y, r.width, r.height),
        (f.x, f.y, crate::desk::MIN_W, crate::desk::MIN_H)
    );
}

#[test]
fn drag_to_left_edge_snaps_to_half_and_restores_on_drag() {
    let mut app = desk_app();
    let f = frame_of(&app, 3);
    mouse(&mut app, LEFT, (f.x + 4, f.y));
    mouse(&mut app, DRAG, (0, 10));
    assert!(app.win_drag.unwrap().zone.is_some());
    mouse(&mut app, UP, (0, 10));
    assert_eq!(frame_of(&app, 3), Rect::new(0, 0, 40, 23));
    // Maximize, then drag the title: the window returns to a normal size under the pointer.
    let max = center(&app, &Target::WinBtn(3, WinButton::Maximize));
    mouse(&mut app, LEFT, max);
    assert_eq!(frame_of(&app, 3), Rect::new(0, 0, 80, 23));
    assert!(
        app.hits
            .rect_of(&Target::Edge(
                3,
                Edges {
                    left: true,
                    ..Edges::default()
                }
            ))
            .is_none()
    );
    mouse(&mut app, LEFT, (30, 0));
    mouse(&mut app, DRAG, (30, 8));
    mouse(&mut app, UP, (30, 8));
    assert_eq!(app.desk.get(3).unwrap().state, WinState::Normal);
    assert_eq!(frame_of(&app, 3).width, 40);
}

#[test]
fn right_click_menus_follow_the_target() {
    let mut app = desk_app();
    let f = frame_of(&app, 1);
    mouse(&mut app, RIGHT, (f.x + 3, f.y));
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("no menu")
    };
    assert_eq!(menu.title, "notes");
    assert_eq!(app.desk.focus, Some(1), "right-click raises");
    mouse(&mut app, RIGHT, (78, 20));
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("no menu")
    };
    assert_eq!(menu.title, "desktop");
    let new = center(&app, &Target::Menu(MenuHit::Row(0)));
    mouse(&mut app, LEFT, new);
    assert_eq!(app.desk.windows.len(), 4);
    assert_eq!(app.desk.focus, Some(4));
}

#[test]
fn taskbar_button_minimizes_active_then_restores() {
    let mut app = desk_app();
    let b3 = center(&app, &Target::TaskButton(3));
    mouse(&mut app, LEFT, b3);
    assert_eq!(app.desk.get(3).unwrap().state, WinState::Minimized);
    assert!(app.hits.rect_of(&Target::Window(3)).is_none());
    assert_eq!(app.desk.focus, Some(2));
    mouse(&mut app, LEFT, b3);
    assert_eq!(app.desk.get(3).unwrap().state, WinState::Normal);
    assert_eq!(app.desk.focus, Some(3));
}

#[test]
fn desk_keyboard_paths() {
    let mut app = desk_app();
    let f = frame_of(&app, 3);
    key(&mut app, KeyCode::Left);
    assert_eq!(frame_of(&app, 3).x, f.x - 6);
    app.on_key(KeyEvent::new(KeyCode::Right, KeyModifiers::SHIFT));
    draw(&mut app, 80, 24);
    assert_eq!(frame_of(&app, 3).width, f.width + 6);
    key(&mut app, KeyCode::Char('x'));
    assert!(app.desk.get(3).is_none());
    key(&mut app, KeyCode::Char('t'));
    assert_eq!(frame_of(&app, 1), Rect::new(0, 0, 40, 23));
}

#[test]
fn desk_tiny_screens_do_not_panic() {
    for (w, h) in [(0, 0), (1, 1), (24, 6), (30, 8), (40, 10)] {
        let mut app = App::new(Mode::Desk, Theme::mono());
        draw(&mut app, w, h);
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        draw(&mut app, w, h);
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE));
        draw(&mut app, w, h);
    }
}

// ------------------------------------------------------------------ mobile

use crate::mobile::{Item, MTarget, SheetHit};

fn phone(w: u16, h: u16) -> App {
    let mut app = App::new(Mode::Tile, Theme::dark());
    draw(&mut app, w, h);
    app
}

fn m(target: MTarget) -> Target {
    Target::Mobile(target)
}

/// A Termux tap: press + release on the same cell, then the next frame.
fn tap(app: &mut App, target: MTarget) {
    let at = center(app, &m(target));
    mouse(app, LEFT, at);
    mouse(app, UP, at);
    let (w, h) = app.size;
    draw(app, w, h);
}

fn settle(app: &mut App) {
    for _ in 0..10 {
        if app.mobile.reveal.is_some_and(|r| r.shown != r.target) {
            app.tick();
        }
    }
    let (w, h) = app.size;
    draw(app, w, h);
}

#[test]
fn narrow_width_or_force_selects_mobile_view() {
    let app = phone(43, 39);
    assert!(app.hits.rect_of(&m(MTarget::Fab)).is_some());
    let mut wide = phone(80, 24);
    assert!(wide.hits.rect_of(&m(MTarget::Fab)).is_none());
    wide.mobile.force = true;
    draw(&mut wide, 80, 24);
    assert!(wide.hits.rect_of(&m(MTarget::Fab)).is_some());
}

#[test]
fn tap_more_reveals_actions_and_close_offers_undo() {
    let mut app = phone(43, 21);
    tap(&mut app, MTarget::RowMore(Item::Pane(2)));
    settle(&mut app);
    let close = MTarget::RowAction(crate::mobile::MAction::ClosePane(2));
    assert!(app.hits.rect_of(&m(close)).is_some());
    tap(&mut app, close);
    assert!(!app.root.leaves().contains(&2));
    assert!(app.hits.rect_of(&m(MTarget::SnackUndo)).is_some());
    tap(&mut app, MTarget::SnackUndo);
    assert!(app.root.leaves().contains(&2));
    assert!(app.mobile.snack.is_none());
}

#[test]
fn release_off_target_cancels_tap() {
    let mut app = phone(43, 21);
    let fab = center(&app, &m(MTarget::Fab));
    mouse(&mut app, LEFT, fab);
    mouse(&mut app, UP, (1, 1));
    assert_eq!(app.root.leaves().len(), 3);
}

#[test]
fn wheel_is_damped_and_overscroll_refreshes() {
    let mut app = phone(43, 10);
    for _ in 0..5 {
        tap(&mut app, MTarget::Fab);
    }
    let at = center(&app, &m(MTarget::Row(Item::Pane(1))));
    for _ in 0..5 {
        mouse(&mut app, MouseEventKind::ScrollDown, at);
    }
    assert_eq!(app.mobile.scroll, 1, "5 wheel events = 1 row");
    for _ in 0..30 {
        mouse(&mut app, MouseEventKind::ScrollDown, at);
    }
    // 10 rows - 4 chrome = 6 → 3 visible rows.
    assert_eq!(app.mobile.scroll, 8 - 3, "clamped to the last page");
    for _ in 0..30 {
        mouse(&mut app, MouseEventKind::ScrollUp, at);
    }
    assert_eq!(app.mobile.scroll, 0);
    assert!(app.mobile.refreshing > 0, "overscroll at top refreshes");
}

#[test]
fn sheet_scrim_grabber_and_items() {
    let mut app = phone(43, 21);
    tap(&mut app, MTarget::Overflow);
    let body = app
        .hits
        .rect_of(&m(MTarget::Sheet(SheetHit::Body)))
        .unwrap();
    assert_eq!(body.bottom(), 21, "anchored to the bottom");
    tap(&mut app, MTarget::Sheet(SheetHit::Grabber));
    assert!(app.mobile.sheet.as_ref().unwrap().expanded);
    mouse(&mut app, LEFT, (1, 0));
    mouse(&mut app, UP, (1, 0));
    assert!(app.mobile.sheet.is_none(), "scrim tap dismisses");
    tap(&mut app, MTarget::Overflow);
    tap(&mut app, MTarget::Sheet(SheetHit::Item(0)));
    assert_eq!(app.root.leaves().len(), 4, "New pane");
}

#[test]
fn real_drag_reveals_and_settles() {
    let mut app = phone(43, 21);
    let row = app.hits.rect_of(&m(MTarget::Row(Item::Pane(1)))).unwrap();
    let y = row.y;
    mouse(&mut app, LEFT, (30, y));
    mouse(&mut app, DRAG, (22, y));
    assert_eq!(app.mobile.reveal.unwrap().shown, 8);
    mouse(&mut app, UP, (22, y));
    assert_eq!(
        app.mobile.reveal.unwrap().target,
        14,
        "past half settles open"
    );
    assert!(app.mobile.detail.is_none(), "a drag is not a tap");
}

#[test]
fn row_tap_pushes_detail_and_back_pops() {
    let mut app = phone(43, 21);
    app.mode = Mode::Desk;
    draw(&mut app, 43, 21);
    tap(&mut app, MTarget::Row(Item::Win(2)));
    assert_eq!(app.mobile.detail, Some(Item::Win(2)));
    tap(
        &mut app,
        MTarget::Button(crate::mobile::MAction::CloseWin(2)),
    );
    assert_eq!(app.mobile.detail, None, "dead detail pops");
    tap(&mut app, MTarget::SnackUndo);
    assert!(app.desk.get(2).is_some());
    tap(&mut app, MTarget::Row(Item::Win(1)));
    tap(&mut app, MTarget::Back);
    assert_eq!(app.mobile.detail, None);
    tap(&mut app, MTarget::Tab(Mode::Tile));
    assert_eq!(app.mode, Mode::Tile);
}

#[test]
fn fab_lifts_above_snackbar_and_tiny_sizes_render() {
    let mut app = phone(43, 21);
    let before = app.hits.rect_of(&m(MTarget::Fab)).unwrap();
    tap(&mut app, MTarget::Fab);
    let after = app.hits.rect_of(&m(MTarget::Fab)).unwrap();
    assert_eq!(after.y + 2, before.y, "lifted by the 2-row snackbar");
    for (w, h) in [(24, 6), (30, 8), (43, 21), (64, 40)] {
        app.mobile.sheet = None;
        draw(&mut app, w, h);
        app.open_sheet("x".into(), vec![]);
        draw(&mut app, w, h);
    }
}

#[test]
fn keyboard_paths() {
    let mut app = phone(43, 21);
    let k = |app: &mut App, code| app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    k(&mut app, KeyCode::Down);
    k(&mut app, KeyCode::Left);
    assert_eq!(app.mobile.reveal.unwrap().item, Item::Pane(2));
    k(&mut app, KeyCode::Esc);
    assert_eq!(app.mobile.reveal.unwrap().target, 0);
    k(&mut app, KeyCode::Char('m'));
    assert!(app.mobile.sheet.is_some());
    k(&mut app, KeyCode::Enter);
    assert_eq!(app.mobile.detail, Some(Item::Pane(2)));
}

/// Every mobile tap target is finger-sized: at least 2 rows by 5 columns.
fn assert_touch_sized(app: &App, what: &str) {
    for (r, t) in app.hits.entries() {
        if let Target::Mobile(_) = t {
            assert!(r.height >= 2 && r.width >= 5, "{what}: {t:?} is {r:?}");
        }
    }
}

#[test]
fn every_mobile_target_is_at_least_two_rows() {
    for h in [39, 21] {
        let mut app = phone(43, h);
        assert_touch_sized(&app, "list");
        let first = app.items()[0];
        tap(&mut app, MTarget::RowMore(first));
        settle(&mut app);
        assert_touch_sized(&app, "revealed");
        tap(&mut app, MTarget::Overflow);
        assert_touch_sized(&app, "sheet");
        tap(&mut app, MTarget::Sheet(SheetHit::Grabber));
        assert_touch_sized(&app, "sheet expanded");
        tap(&mut app, MTarget::Sheet(SheetHit::Cancel));
        key(&mut app, KeyCode::Char('x'));
        assert!(app.mobile.snack.is_some());
        assert_touch_sized(&app, "snackbar");
        let first = app.items()[0];
        tap(&mut app, MTarget::Row(first));
        assert_touch_sized(&app, "detail");
    }
}

// ----------------------------------------------------------------- gallery

use crate::gallery::{GTarget, MENU_PAGE, MODAL_PAGE, Prefs, TOOLTIP_PAGE};
use crate::sidebar::{MIN_MAIN, RAIL_WIDTH};
use crate::tooltip;

fn gallery(w: u16, h: u16) -> App {
    gallery_with(Theme::dark(), w, h)
}

fn gallery_with(theme: Theme, w: u16, h: u16) -> App {
    let mut app = App::new(Mode::Gallery, theme);
    draw(&mut app, w, h);
    app
}

fn gt(target: GTarget) -> Target {
    Target::Gallery(target)
}

fn rect(app: &App, target: &Target) -> Rect {
    app.hits
        .rect_of(target)
        .unwrap_or_else(|| panic!("{target:?} not in hit map"))
}

fn divider(app: &App) -> Rect {
    app.hits
        .entries()
        .iter()
        .find_map(|(r, t)| matches!(t, Target::Gallery(GTarget::Divider(_))).then_some(*r))
        .expect("divider in hit map")
}

fn divider_target(app: &App) -> Target {
    app.hits
        .entries()
        .iter()
        .find_map(|(_, t)| matches!(t, Target::Gallery(GTarget::Divider(_))).then(|| t.clone()))
        .expect("divider in hit map")
}

fn style_at(term: &Terminal<TestBackend>, r: Rect) -> ratatui::style::Style {
    term.backend().buffer()[(r.x, r.y)].style()
}

fn row_text(term: &Terminal<TestBackend>, r: Rect) -> String {
    // Skip the continuation cell each wide glyph occupies.
    let buf = term.backend().buffer();
    let (mut row, mut x) = (String::new(), r.x);
    while x < r.right() {
        let sym = buf[(x, r.y)].symbol();
        row.push_str(sym);
        x += unicode_width::UnicodeWidthStr::width(sym).max(1) as u16;
    }
    row
}

fn ctrl(app: &mut App, c: char) {
    app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    let (w, h) = app.size;
    draw(app, w, h);
}

#[test]
fn collapsed_sidebar_is_the_rail_and_rail_rows_navigate() {
    // Below 65 columns the lab switches to the mobile view, so the automatic rail at 30
    // columns is checked on the layout (sidebar::tests); here the rail comes from ctrl-b.
    let mut app = gallery(80, 12);
    ctrl(&mut app, 'b');
    let page0 = rect(&app, &gt(GTarget::Page(0)));
    assert_eq!(page0.width, RAIL_WIDTH);
    assert!(
        app.hits
            .entries()
            .iter()
            .all(|(_, t)| !matches!(t, Target::Gallery(GTarget::Divider(_))))
    );
    let at = center(&app, &gt(GTarget::Page(4)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.active, 4, "rail rows carry the row targets");
    let open = center(&app, &gt(GTarget::Rail));
    mouse(&mut app, LEFT, open);
    assert_eq!(divider(&app).x, crate::sidebar::DEFAULT_WIDTH);
}

#[test]
fn sidebar_divider_drag_stops_at_min_main_and_esc_restores() {
    let mut app = gallery(80, 24);
    let start = center(&app, &divider_target(&app));
    mouse(&mut app, LEFT, start);
    mouse(&mut app, DRAG, (79, 5));
    assert_eq!(divider(&app).x, 80 - 1 - MIN_MAIN);
    mouse(&mut app, DRAG, (30, 5));
    assert_eq!(divider(&app).x, 30, "live while dragging, off the divider");
    key(&mut app, KeyCode::Esc);
    assert_eq!(divider(&app).x, crate::sidebar::DEFAULT_WIDTH);
    let start = center(&app, &divider_target(&app));
    mouse(&mut app, LEFT, start);
    mouse(&mut app, DRAG, (40, 5));
    mouse(&mut app, UP, (40, 5));
    assert!(app.gallery.drag.is_none());
    assert_eq!(app.gallery.sidebar.width, 40);
}

#[test]
fn cursor_active_and_hover_rows_are_distinct_with_and_without_color() {
    for theme in [Theme::dark(), Theme::mono()] {
        let mut app = gallery_with(theme, 80, 24);
        key(&mut app, KeyCode::Down); // cursor on 1, active stays 0
        let hover = center(&app, &gt(GTarget::Page(2)));
        mouse(&mut app, MouseEventKind::Moved, hover);
        let term = draw(&mut app, 80, 24);
        let s = |i| style_at(&term, rect(&app, &gt(GTarget::Page(i))));
        let (active, cursor, hovered, plain) = (s(0), s(1), s(2), s(3));
        let all = [active, cursor, hovered, plain];
        for i in 0..all.len() {
            for j in i + 1..all.len() {
                assert_ne!(
                    all[i], all[j],
                    "no_color={} rows {i} and {j}",
                    app.theme.no_color
                );
            }
        }
    }
}

#[test]
fn esc_returns_the_cursor_to_the_active_row() {
    let mut app = gallery(80, 24);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.gallery.active, 1);
    assert!(!app.gallery.navigating, "enter focuses the main area");
    key(&mut app, KeyCode::Tab);
    key(&mut app, KeyCode::End);
    assert_eq!(app.gallery.cursor, crate::gallery::PAGES.len() - 1);
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.gallery.cursor, 1);
    assert_eq!(app.gallery.active, 1);
}

#[test]
fn width_split_collapsed_and_tree_survive_a_restart() {
    let mut app = gallery(80, 24);
    let start = center(&app, &divider_target(&app));
    mouse(&mut app, LEFT, start);
    mouse(&mut app, DRAG, (33, 5));
    mouse(&mut app, UP, (33, 5));
    let split = app
        .hits
        .entries()
        .iter()
        .find_map(|(r, t)| {
            matches!(t, Target::Gallery(GTarget::SectionDivider(_))).then(|| (*r, t.clone()))
        })
        .unwrap();
    mouse(&mut app, LEFT, (split.0.x + 2, split.0.y));
    mouse(&mut app, DRAG, (split.0.x + 2, 15));
    mouse(&mut app, UP, (split.0.x + 2, 15));
    let at = center(&app, &gt(GTarget::TreeToggle("src".into())));
    mouse(&mut app, LEFT, at);
    ctrl(&mut app, 'b');
    let text = app.gallery.prefs().to_text();
    assert!(text.contains("tree_collapsed=src\n"), "{text}");

    let mut restarted = App::new(Mode::Gallery, Theme::dark());
    restarted.gallery.apply(&Prefs::parse(&text));
    assert_eq!(restarted.gallery.prefs(), app.gallery.prefs());
    assert!(restarted.gallery.sidebar.collapsed);
    ctrl(&mut restarted, 'b');
    draw(&mut restarted, 80, 24);
    assert_eq!(divider(&restarted).x, 33);
    assert_eq!(rect(&restarted, &split.1).y, 15);
    assert_eq!(Prefs::parse("width=x\nsplit=nope\njunk"), Prefs::parse(""));
}

#[test]
fn six_rows_tall_renders_only_the_first_section() {
    for h in [7, 6, 0, 1] {
        let app = gallery(80, h);
        assert!(
            app.hits.rect_of(&gt(GTarget::Section(1))).is_none(),
            "h={h}"
        );
    }
    let app = gallery(80, 7); // 6 work rows + bar
    assert!(app.hits.rect_of(&gt(GTarget::Section(0))).is_some());
}

#[test]
fn tree_glyph_toggles_and_label_only_focuses() {
    let mut app = gallery(80, 30);
    let label = rect(&app, &gt(GTarget::TreeRow("docs".into())));
    mouse(&mut app, LEFT, (label.x + 6, label.y));
    assert_eq!(app.gallery.tree.focused.as_deref(), Some("docs"));
    assert!(
        app.gallery.tree.collapsed.is_empty(),
        "label click only focuses"
    );
    let at = center(&app, &gt(GTarget::TreeToggle("docs".into())));
    mouse(&mut app, LEFT, at);
    assert!(app.gallery.tree.collapsed.contains("docs"));
    assert!(
        app.hits
            .rect_of(&gt(GTarget::TreeRow("docs/README.md".into())))
            .is_none()
    );
    let at = center(&app, &gt(GTarget::TreeToggle("docs".into())));
    mouse(&mut app, LEFT, at);
    assert!(app.gallery.tree.collapsed.is_empty(), "round trip");
    assert!(
        app.hits
            .rect_of(&gt(GTarget::TreeRow("docs/README.md".into())))
            .is_some()
    );
}

#[test]
fn mouse_collapse_keeps_the_focused_child_visible_and_rolls_up_status() {
    let mut app = gallery(80, 30);
    let child = center(&app, &gt(GTarget::TreeRow("src/widgets/dialog.rs".into())));
    mouse(&mut app, LEFT, child);
    let at = center(&app, &gt(GTarget::TreeToggle("src".into())));
    mouse(&mut app, LEFT, at);
    assert!(
        app.hits
            .rect_of(&gt(GTarget::TreeRow("src/widgets/dialog.rs".into())))
            .is_some()
    );
    assert!(
        app.hits
            .rect_of(&gt(GTarget::TreeRow("src/main.rs".into())))
            .is_none()
    );
    let term = draw(&mut app, 80, 30);
    let src = rect(&app, &gt(GTarget::TreeRow("src".into())));
    assert!(
        row_text(&term, src).contains('✗'),
        "collapsed parent shows its error child"
    );
}

#[test]
fn tree_keyboard_left_focuses_parent_then_collapses() {
    let mut app = gallery(80, 30);
    let child = center(&app, &gt(GTarget::TreeRow("src/app.rs".into())));
    mouse(&mut app, LEFT, child);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.gallery.tree.focused.as_deref(), Some("src"));
    key(&mut app, KeyCode::Left);
    assert!(app.gallery.tree.collapsed.contains("src"));
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Right);
    assert_eq!(app.gallery.tree.focused.as_deref(), Some("src/main.rs"));
}

fn on_page(page: usize) -> App {
    let mut app = gallery(80, 24);
    let at = center(&app, &gt(GTarget::Page(page)));
    mouse(&mut app, LEFT, at);
    app
}

#[test]
fn dropdown_on_the_last_row_opens_above_and_second_click_closes() {
    let mut app = on_page(MENU_PAGE);
    let trigger = rect(&app, &gt(GTarget::Dropdown));
    assert!(trigger.y >= 21, "the trigger sits near the bottom");
    let at = center(&app, &gt(GTarget::Dropdown));
    mouse(&mut app, LEFT, at);
    let body = rect(&app, &Target::Menu(MenuHit::Body));
    assert!(
        body.bottom() <= trigger.y,
        "opens above: {body:?} vs {trigger:?}"
    );
    mouse(&mut app, LEFT, at);
    assert!(app.overlay.is_none(), "second click on the trigger closes");
    assert_eq!(app.gallery.choice, None);
}

#[test]
fn dropdown_row_two_activates_and_disabled_row_is_muted() {
    let mut app = on_page(MENU_PAGE);
    key(&mut app, KeyCode::Char('o'));
    key(&mut app, KeyCode::Up);
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("menu open")
    };
    assert_eq!(
        menu.highlighted, 3,
        "up from the first wraps to the last enabled"
    );
    let term = draw(&mut app, 80, 24);
    let disabled = rect(&app, &Target::Menu(MenuHit::Row(4)));
    assert_eq!(
        style_at(
            &term,
            Rect {
                x: disabled.x + 1,
                ..disabled
            }
        )
        .fg,
        Some(app.theme.muted)
    );
    let at = center(&app, &Target::Menu(MenuHit::Row(4)));
    mouse(&mut app, LEFT, at);
    assert!(app.overlay.is_some(), "a disabled row does nothing");
    let at = center(&app, &Target::Menu(MenuHit::Row(2)));
    mouse(&mut app, LEFT, at);
    assert!(app.overlay.is_none());
    assert_eq!(app.gallery.choice, Some(2));
}

#[test]
fn dropdown_cjk_label_is_whole_and_the_border_intact() {
    let mut app = on_page(MENU_PAGE);
    key(&mut app, KeyCode::Char('o'));
    let term = draw(&mut app, 80, 24);
    let body = rect(&app, &Target::Menu(MenuHit::Body));
    let row = rect(&app, &Target::Menu(MenuHit::Row(3)));
    assert!(row_text(&term, row).contains("ＸＬ 特大"));
    let buf = term.backend().buffer();
    for y in body.top() + 1..body.bottom() - 1 {
        assert_eq!(buf[(body.x, y)].symbol(), "│");
        assert_eq!(buf[(body.right() - 1, y)].symbol(), "│");
    }
}

#[test]
fn info_dialog_scrolls_with_the_action_row_fixed_and_outside_click_closes() {
    let mut app = on_page(MODAL_PAGE);
    let at = center(&app, &gt(GTarget::OpenInfo));
    mouse(&mut app, LEFT, at);
    assert!(matches!(app.overlay, Some(Overlay::Info { scroll: 0 })));
    let close = rect(&app, &Target::Button(DialogButton::Cancel));
    let body = rect(&app, &Target::DialogBody);
    let first_line = Rect::new(body.x + 2, body.y + 1, body.width - 4, 1);
    let term = draw(&mut app, 80, 24);
    assert!(row_text(&term, first_line).trim_start().starts_with("1."));
    key(&mut app, KeyCode::PageDown);
    key(&mut app, KeyCode::Down);
    let term = draw(&mut app, 80, 24);
    assert!(row_text(&term, first_line).trim_start().starts_with("12."));
    key(&mut app, KeyCode::PageUp);
    key(&mut app, KeyCode::End);
    assert_eq!(
        rect(&app, &Target::Button(DialogButton::Cancel)),
        close,
        "action row stays"
    );
    key(&mut app, KeyCode::Char('x'));
    assert!(app.overlay.is_some(), "keys stay in the dialog");
    mouse(&mut app, LEFT, (body.x + 3, body.y + 2));
    assert!(app.overlay.is_some(), "click inside does nothing");
    mouse(&mut app, LEFT, (0, 0));
    assert!(
        app.overlay.is_none(),
        "click outside an info dialog closes it"
    );
    key(&mut app, KeyCode::Char('i'));
    let at = center(&app, &Target::Button(DialogButton::Cancel));
    mouse(&mut app, LEFT, at);
    assert!(app.overlay.is_none(), "close button");
}

#[test]
fn reload_in_another_order_keeps_collapsed_groups_and_focus() {
    let mut app = gallery(80, 30);
    let at = center(&app, &gt(GTarget::TreeToggle("docs".into())));
    mouse(&mut app, LEFT, at);
    let row = center(&app, &gt(GTarget::TreeRow("src/app.rs".into())));
    mouse(&mut app, LEFT, row);
    key(&mut app, KeyCode::Esc);
    key(&mut app, KeyCode::Char('r'));
    assert_eq!(app.gallery.roots[0].id, "Cargo.toml", "reordered");
    assert!(app.gallery.tree.collapsed.contains("docs"));
    assert!(
        app.hits
            .rect_of(&gt(GTarget::TreeRow("docs/README.md".into())))
            .is_none()
    );
    assert_eq!(app.gallery.tree.focused.as_deref(), Some("src/app.rs"));
}

// --------------------------------------------- acceptance items without a test before T1

#[test]
fn esc_cancels_a_dialog_from_every_button_focus() {
    let mut app = app();
    for tabs in 0..2 {
        key(&mut app, KeyCode::Char('x'));
        for _ in 0..tabs {
            key(&mut app, KeyCode::Tab);
        }
        key(&mut app, KeyCode::Esc);
        assert!(app.overlay.is_none(), "confirm, {tabs} tab(s)");
        assert_eq!(app.root.leaves().len(), 3, "esc never confirms");
        key(&mut app, KeyCode::Char('L'));
        for _ in 0..tabs {
            key(&mut app, KeyCode::Tab);
        }
        key(&mut app, KeyCode::Esc);
        assert!(app.overlay.is_none(), "layout, {tabs} tab(s)");
        assert_eq!(app.root.leaves(), vec![1, 2, 3]);
    }
}

#[test]
fn click_outside_a_confirm_does_nothing() {
    let mut app = app();
    key(&mut app, KeyCode::Char('x'));
    mouse(&mut app, LEFT, (0, 0));
    assert!(matches!(app.overlay, Some(Overlay::ConfirmClose { .. })));
    assert_eq!(app.root.leaves().len(), 3);
}

#[test]
fn dialog_at_20x6_falls_back_and_esc_still_cancels() {
    let mut app = app();
    key(&mut app, KeyCode::Char('x'));
    for (w, h) in [(20, 6), (0, 0)] {
        let term = draw(&mut app, w, h);
        if w > 0 {
            let text: String = term
                .backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect();
            assert!(text.contains("too small"), "{text:?}");
        }
    }
    key(&mut app, KeyCode::Esc);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves().len(), 3);
}

#[test]
fn every_dialog_button_center_activates_it() {
    let mut app = app();
    key(&mut app, KeyCode::Char('x'));
    let cancel = center(&app, &Target::Button(DialogButton::Cancel));
    mouse(&mut app, LEFT, cancel);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves().len(), 3);
    key(&mut app, KeyCode::Char('L'));
    let cancel = center(&app, &Target::Button(DialogButton::Cancel));
    mouse(&mut app, LEFT, cancel);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves(), vec![1, 2, 3]);
    key(&mut app, KeyCode::Char('L'));
    key(&mut app, KeyCode::End);
    let apply = center(&app, &Target::Button(DialogButton::Primary));
    mouse(&mut app, LEFT, apply);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves().len(), 3, "three columns");
    assert!(app.status.contains("layout"));
}

#[test]
fn context_menu_keys_move_wrap_and_activate() {
    let mut app = app();
    key(&mut app, KeyCode::Char('m'));
    key(&mut app, KeyCode::Up);
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("menu open")
    };
    assert_eq!(menu.highlighted, 3, "up from the first wraps to the last");
    key(&mut app, KeyCode::Home);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Enter);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves().len(), 4, "split down");
}

#[test]
fn taskbar_button_menu_differs_from_title_and_desktop_menus() {
    let mut app = desk_app();
    let labels = |app: &App| -> Vec<String> {
        let Some(Overlay::Menu(menu)) = &app.overlay else {
            panic!("no menu")
        };
        menu.items.iter().map(|i| i.label.clone()).collect()
    };
    let f = frame_of(&app, 1);
    mouse(&mut app, RIGHT, (f.x + 3, f.y));
    let title = labels(&app);
    key(&mut app, KeyCode::Esc);
    mouse(&mut app, RIGHT, (78, 20));
    let desktop = labels(&app);
    key(&mut app, KeyCode::Esc);
    let task = center(&app, &Target::TaskButton(1));
    mouse(&mut app, RIGHT, task);
    let taskbar = labels(&app);
    assert!(taskbar.contains(&"Close window".to_string()), "{taskbar:?}");
    assert_ne!(taskbar, title);
    assert_ne!(taskbar, desktop);
    assert_ne!(title, desktop);
}

fn sheet_items(n: usize) -> Vec<crate::mobile::SheetItem> {
    (0..n)
        .map(|i| crate::mobile::SheetItem {
            label: format!("item {i}"),
            action: crate::mobile::MAction::New,
        })
        .collect()
}

#[test]
fn expanded_sheet_keeps_a_scrim_row_and_wheel_scrolls_inside() {
    let mut app = phone(43, 21);
    app.open_sheet("many".into(), sheet_items(20));
    draw(&mut app, 43, 21);
    tap(&mut app, MTarget::Sheet(SheetHit::Grabber));
    let body = app
        .hits
        .rect_of(&m(MTarget::Sheet(SheetHit::Body)))
        .unwrap();
    assert_eq!(body.bottom(), 21);
    assert_eq!(body.y, 1, "one scrim row stays visible when expanded");
    let cancel = app
        .hits
        .rect_of(&m(MTarget::Sheet(SheetHit::Cancel)))
        .unwrap();
    let at = center(&app, &m(MTarget::Sheet(SheetHit::Item(1))));
    for _ in 0..10 {
        mouse(&mut app, MouseEventKind::ScrollDown, at);
    }
    assert!(
        app.mobile.sheet.as_ref().unwrap().scroll >= 2,
        "the wheel scrolls the sheet"
    );
    assert!(
        app.hits
            .rect_of(&m(MTarget::Sheet(SheetHit::Item(0))))
            .is_none()
    );
    assert_eq!(
        app.hits.rect_of(&m(MTarget::Sheet(SheetHit::Cancel))),
        Some(cancel)
    );
    assert_eq!(app.mobile.scroll, 0, "the list behind did not scroll");
}

#[test]
fn scrim_tap_over_a_row_closes_without_reaching_it() {
    let mut app = phone(43, 21);
    let row = app.hits.rect_of(&m(MTarget::Row(Item::Pane(1)))).unwrap();
    tap(&mut app, MTarget::Overflow);
    let body = app
        .hits
        .rect_of(&m(MTarget::Sheet(SheetHit::Body)))
        .unwrap();
    assert!(row.y < body.y, "the row is under the scrim");
    mouse(&mut app, LEFT, (row.x + 2, row.y));
    mouse(&mut app, UP, (row.x + 2, row.y));
    assert!(app.mobile.sheet.is_none());
    assert!(app.mobile.detail.is_none(), "the row behind did not react");
}

#[test]
fn destructive_sheet_items_use_the_danger_style() {
    let mut app = phone(43, 21);
    app.open_sheet(
        "pane".into(),
        vec![
            crate::mobile::SheetItem {
                label: "split".into(),
                action: crate::mobile::MAction::New,
            },
            crate::mobile::SheetItem {
                label: "close".into(),
                action: crate::mobile::MAction::ClosePane(2),
            },
        ],
    );
    let term = draw(&mut app, 43, 21);
    let close = app
        .hits
        .rect_of(&m(MTarget::Sheet(SheetHit::Item(1))))
        .unwrap();
    let style = term.backend().buffer()[(close.x + 2, close.y)].style();
    assert_eq!(style.fg, Some(app.theme.danger));
}

#[test]
fn zero_item_sheet_still_has_grabber_title_and_cancel_at_24x6() {
    let mut app = phone(24, 6);
    app.open_sheet("empty".into(), vec![]);
    let term = draw(&mut app, 24, 6);
    for hit in [SheetHit::Grabber, SheetHit::Cancel] {
        assert!(
            app.hits.rect_of(&m(MTarget::Sheet(hit))).is_some(),
            "{hit:?}"
        );
    }
    let text: String = term
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(
        text.contains("empty") && text.contains("Cancel"),
        "{text:?}"
    );
}

#[test]
fn undo_restores_position_and_focus_exactly() {
    let mut app = phone(43, 21);
    let leaves = app.root.leaves();
    let root = app.root.clone();
    app.focus = 2;
    draw(&mut app, 43, 21);
    tap(&mut app, MTarget::RowMore(Item::Pane(2)));
    settle(&mut app);
    tap(
        &mut app,
        MTarget::RowAction(crate::mobile::MAction::ClosePane(2)),
    );
    assert_ne!(app.root.leaves(), leaves);
    tap(&mut app, MTarget::SnackUndo);
    assert_eq!(app.root, root, "same tree position");
    assert_eq!(app.focus, 2, "same focus");
}

#[test]
fn overscroll_shows_the_pull_indicator_before_refreshing() {
    let mut app = phone(43, 21);
    let at = center(&app, &m(MTarget::Row(Item::Pane(1))));
    mouse(&mut app, MouseEventKind::ScrollUp, at);
    assert_eq!(app.mobile.pull, 1);
    let term = draw(&mut app, 43, 21);
    let text: String = term
        .backend()
        .buffer()
        .content
        .iter()
        .map(|c| c.symbol())
        .collect();
    assert!(text.contains("pull to refresh"), "{text:?}");
}

#[test]
fn reveal_animates_open_within_four_ticks() {
    let mut app = phone(43, 21);
    tap(&mut app, MTarget::RowMore(Item::Pane(2)));
    let r = app.mobile.reveal.unwrap();
    assert!(r.target > 0 && r.shown < r.target, "starts animating");
    for _ in 0..4 {
        app.tick();
    }
    let r = app.mobile.reveal.unwrap();
    assert_eq!(r.shown, r.target, "open within 4 ticks");
}

#[test]
fn short_drag_settles_closed_without_opening_the_detail() {
    let mut app = phone(43, 21);
    let row = app.hits.rect_of(&m(MTarget::Row(Item::Pane(1)))).unwrap();
    let y = row.y;
    mouse(&mut app, LEFT, (30, y));
    mouse(&mut app, DRAG, (24, y));
    assert_eq!(app.mobile.reveal.unwrap().shown, 6);
    mouse(&mut app, UP, (24, y));
    assert_eq!(
        app.mobile.reveal.unwrap().target,
        0,
        "under half settles closed"
    );
    assert!(app.mobile.detail.is_none());
}

#[test]
fn first_tap_on_another_row_only_closes_the_strip() {
    let mut app = phone(43, 21);
    tap(&mut app, MTarget::RowMore(Item::Pane(2)));
    settle(&mut app);
    tap(&mut app, MTarget::Row(Item::Pane(1)));
    assert_eq!(app.mobile.reveal.unwrap().target, 0);
    assert!(app.mobile.detail.is_none(), "first tap only closes");
    settle(&mut app);
    tap(&mut app, MTarget::Row(Item::Pane(1)));
    assert_eq!(app.mobile.detail, Some(Item::Pane(1)));
}

#[test]
fn deleting_the_revealed_item_drops_the_reveal() {
    let mut app = phone(43, 21);
    tap(&mut app, MTarget::RowMore(Item::Pane(2)));
    settle(&mut app);
    tap(
        &mut app,
        MTarget::RowAction(crate::mobile::MAction::ClosePane(2)),
    );
    assert!(
        app.mobile
            .reveal
            .is_none_or(|r| r.item != Item::Pane(2) || r.target == 0)
    );
    let strip_cells = app
        .hits
        .entries()
        .iter()
        .filter(|(_, t)| matches!(t, Target::Mobile(MTarget::RowAction(_))))
        .count();
    assert_eq!(strip_cells, 0, "no strip on the next row");
}

#[test]
fn empty_sheet_keys_are_no_ops() {
    let mut app = phone(40, 20);
    app.open_sheet("empty".into(), vec![]);
    for code in [
        KeyCode::Char('j'),
        KeyCode::Char('k'),
        KeyCode::Down,
        KeyCode::Up,
        KeyCode::Enter,
    ] {
        key(&mut app, code);
        assert!(app.mobile.sheet.is_some(), "{code:?}");
    }
    key(&mut app, KeyCode::Esc);
    assert!(app.mobile.sheet.is_none());
}

// ------------------------------------------------------------------ key-hint bar

fn hint_target(code: KeyCode) -> Target {
    Target::Hint(KeyEvent::new(code, KeyModifiers::NONE))
}

fn bar_text(term: &Terminal<TestBackend>, app: &App) -> String {
    let (w, h) = app.size;
    row_text(term, Rect::new(0, h - 1, w, 1))
}

/// Display column where `needle` starts in `text`.
fn col_of(text: &str, needle: &str) -> u16 {
    let at = text
        .find(needle)
        .unwrap_or_else(|| panic!("{needle:?} in {text:?}"));
    unicode_width::UnicodeWidthStr::width(&text[..at]) as u16
}

#[test]
fn hints_follow_the_state_they_describe() {
    let mut app = app();
    let term = draw(&mut app, 120, 24);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("x close") && text.contains("q quit"),
        "{text}"
    );
    app.open_context(Target::Pane(app.focus), 2, 2);
    let term = draw(&mut app, 120, 24);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("esc close") && text.contains("↵ choose") && !text.contains("x close"),
        "{text}"
    );
}

#[test]
fn desk_window_keys_vanish_when_no_window_is_focused() {
    let mut app = desk_app();
    let term = draw(&mut app, 160, 24);
    assert!(bar_text(&term, &app).contains("x close"));
    app.desk.focus = None;
    let term = draw(&mut app, 160, 24);
    let text = bar_text(&term, &app);
    assert!(
        !text.contains("x close") && text.contains("n new"),
        "{text}"
    );
}

#[test]
fn a_narrow_bar_shows_only_whole_hints_and_keeps_quit() {
    for w in [65u16, 72, 80, 100, 140] {
        let mut app = app();
        let term = draw(&mut app, w, 24);
        let text = bar_text(&term, &app);
        assert!(text.contains("q quit"), "{w}: {text}");
        let bar = crate::hints::bar(&app);
        let mut shown = 0;
        for hint in &bar.hints {
            let Some(press) = hint.press else { continue };
            if let Some(r) = app.hits.rect_of(&Target::Hint(press)) {
                shown += 1;
                assert_eq!(row_text(&term, r), format!("{} {}", hint.key, hint.label));
                assert!(r.right() <= w);
            }
        }
        assert!(shown >= 1);
        // Nothing cut: the bar never ends in an ellipsis without a message.
        assert!(!text.trim_end().ends_with('…'), "{w}: {text}");
    }
}

#[test]
fn clicking_a_hint_sends_its_key_even_over_a_modal() {
    let mut app = app();
    draw(&mut app, 120, 24);
    let x = center(&app, &hint_target(KeyCode::Char('x')));
    mouse(&mut app, LEFT, x);
    assert!(matches!(app.overlay, Some(Overlay::ConfirmClose { .. })));
    let esc = center(&app, &hint_target(KeyCode::Esc));
    mouse(&mut app, LEFT, esc);
    assert!(app.overlay.is_none());
    assert_eq!(app.root.leaves().len(), 3);
}

#[test]
fn a_family_hint_is_not_clickable_and_a_ctrl_hint_sends_the_modifier() {
    let mut app = gallery(200, 24);
    let term = draw(&mut app, 200, 24);
    let text = bar_text(&term, &app);
    let x = col_of(&text, "↑↓ move") + 1;
    assert_eq!(app.hits.hit(x, 23), Some(Target::StatusBar));
    let rail = Target::Hint(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL));
    let at = center(&app, &rail);
    mouse(&mut app, LEFT, at);
    assert!(app.gallery.sidebar.collapsed);
}

#[test]
fn a_hovered_hint_gets_the_hover_style_and_keys_are_bold() {
    let mut app = app();
    draw(&mut app, 120, 24);
    let q = rect(&app, &hint_target(KeyCode::Char('q')));
    let term = draw(&mut app, 120, 24);
    let plain = style_at(&term, Rect::new(q.x + 2, q.y, 1, 1));
    assert!(
        style_at(&term, q)
            .add_modifier
            .contains(ratatui::style::Modifier::BOLD)
    );
    mouse(&mut app, MouseEventKind::Moved, (q.x + 2, q.y));
    let term = draw(&mut app, 120, 24);
    let hovered = style_at(&term, Rect::new(q.x + 2, q.y, 1, 1));
    assert_ne!(plain, hovered);
    assert!(
        hovered
            .add_modifier
            .contains(ratatui::style::Modifier::UNDERLINED)
    );
}

#[test]
fn a_result_message_lasts_until_the_next_key_and_never_pushes_out_quit() {
    let mut app = app();
    app.status = "a long result message that would fill the whole bar by itself".into();
    let term = draw(&mut app, 80, 24);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("a long result") && text.contains('…') && text.contains("q quit"),
        "{text}"
    );
    key(&mut app, KeyCode::Tab);
    let term = draw(&mut app, 80, 24);
    assert!(!bar_text(&term, &app).contains("a long result"));
}

#[test]
fn a_divider_drag_shows_its_state_and_the_esc_hint() {
    let mut app = app();
    let Some(Target::Divider(d)) = app
        .hits
        .hit(app.hits.rect_of(&Target::Pane(1)).unwrap().right(), 5)
    else {
        panic!("no divider")
    };
    mouse(&mut app, LEFT, (d.rect.x, 5));
    mouse(&mut app, DRAG, (40, 5));
    let term = draw(&mut app, 80, 24);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("resizing 5") && text.contains("esc restore"),
        "{text}"
    );
}

// ------------------------------------------------------------------------- toast

use crate::toast::{INFO_TICKS, Level};

fn toast_page() -> App {
    let mut app = gallery(100, 24);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::TOAST_PAGE)));
    mouse(&mut app, LEFT, at);
    app
}

fn toast_rects(app: &App) -> Vec<(u64, Rect)> {
    app.hits
        .entries()
        .iter()
        .filter_map(|(r, t)| match t {
            Target::Toast(id) => Some((*id, *r)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_toast_shows_in_the_bottom_right_corner_above_the_status_bar() {
    let mut app = toast_page();
    let at = center(&app, &gt(GTarget::Toast(Level::Error)));
    mouse(&mut app, LEFT, at);
    let term = draw(&mut app, 100, 24);
    let rects = toast_rects(&app);
    assert_eq!(rects.len(), 1);
    let r = rects[0].1;
    assert_eq!(r.bottom(), 23, "just above the status bar row");
    assert_eq!(r.right(), 100 - crate::toast::MARGIN);
    let first = row_text(&term, Rect::new(r.x + 1, r.y + 1, r.width - 2, 1));
    assert!(first.contains("✗ build failed"), "{first:?}");
}

#[test]
fn a_toast_never_takes_focus_and_esc_leaves_it() {
    let mut app = toast_page();
    key(&mut app, KeyCode::Char('w'));
    assert_eq!(app.toasts.items.len(), 1);
    assert!(!app.gallery.navigating);
    key(&mut app, KeyCode::Tab);
    assert!(app.gallery.navigating, "keys still reach the page");
    key(&mut app, KeyCode::Esc);
    assert_eq!(app.toasts.items.len(), 1, "esc is not for toasts");
}

#[test]
fn info_expires_by_ticks_and_an_error_stays_until_clicked() {
    let mut app = toast_page();
    key(&mut app, KeyCode::Char('i'));
    key(&mut app, KeyCode::Char('e'));
    assert!(app.wants_tick());
    for _ in 0..INFO_TICKS {
        app.tick();
    }
    draw(&mut app, 100, 24);
    assert_eq!(app.toasts.items.len(), 1);
    assert_eq!(app.toasts.items[0].level, Level::Error);
    assert!(!app.wants_tick(), "a sticky toast needs no ticks");
    let (_, r) = toast_rects(&app)[0];
    mouse(&mut app, LEFT, (r.x + 2, r.y + 1));
    assert!(app.toasts.items.is_empty());
    assert!(toast_rects(&app).is_empty());
}

#[test]
fn pointing_at_a_toast_pauses_its_countdown() {
    let mut app = toast_page();
    key(&mut app, KeyCode::Char('i'));
    let (_, r) = toast_rects(&app)[0];
    mouse(&mut app, MouseEventKind::Moved, (r.x + 2, r.y + 1));
    for _ in 0..INFO_TICKS * 2 {
        app.tick();
    }
    assert_eq!(app.toasts.items.len(), 1);
    mouse(&mut app, MouseEventKind::Moved, (1, 1));
    for _ in 0..INFO_TICKS {
        app.tick();
    }
    assert!(app.toasts.items.is_empty());
}

#[test]
fn an_overlay_covers_a_toast_and_owns_the_mouse() {
    let mut app = toast_page();
    key(&mut app, KeyCode::Char('e'));
    let (_, r) = toast_rects(&app)[0];
    // A context menu opened over the toast is drawn and hit on top of it.
    app.open_context(Target::StatusBar, r.x + 1, r.y);
    draw(&mut app, 100, 24);
    let menu = app
        .hits
        .entries()
        .iter()
        .find_map(|(m, t)| matches!(t, Target::Menu(_)).then_some(*m))
        .unwrap();
    let overlap = (menu.x.max(r.x) + 1, menu.y.max(r.y) + 1);
    assert!(matches!(
        app.hits.hit(overlap.0, overlap.1),
        Some(Target::Menu(_))
    ));
    // A click on the uncovered part of the toast goes to the menu (which closes), not the toast.
    let free = (r.right() - 2, r.bottom() - 1);
    assert_eq!(
        app.hits.hit(free.0, free.1),
        Some(Target::Toast(app.toasts.items[0].id))
    );
    mouse(&mut app, LEFT, free);
    assert!(app.overlay.is_none());
    assert_eq!(app.toasts.items.len(), 1);
}

#[test]
fn levels_read_without_color_and_wide_text_stays_whole() {
    let mut app = gallery_with(Theme::mono(), 100, 24);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::TOAST_PAGE)));
    mouse(&mut app, LEFT, at);
    for c in ['i', 'w', 'e'] {
        key(&mut app, KeyCode::Char(c));
    }
    let term = draw(&mut app, 100, 24);
    let mut firsts = vec![];
    for (_, r) in toast_rects(&app) {
        firsts.push(row_text(&term, Rect::new(r.x + 2, r.y + 1, r.width - 4, 1)));
    }
    let glyphs: Vec<String> = firsts.iter().map(|l| l.chars().take(2).collect()).collect();
    assert_eq!(glyphs, vec!["✗ ", "! ", "i "], "newest first: {firsts:?}");
    let (_, r) = toast_rects(&app)[0];
    let both = row_text(&term, Rect::new(r.x + 2, r.y + 1, r.width - 4, 1))
        + &row_text(&term, Rect::new(r.x + 2, r.y + 2, r.width - 4, 1));
    assert!(both.replace(' ', "").contains("ＷＩＤＥ"), "{both:?}");
}

#[test]
fn the_mobile_view_draws_no_toast_and_keeps_it_queued() {
    let mut app = toast_page();
    key(&mut app, KeyCode::Char('i'));
    draw(&mut app, 43, 20);
    assert!(toast_rects(&app).is_empty());
    for _ in 0..INFO_TICKS * 2 {
        app.tick();
    }
    assert_eq!(app.toasts.items.len(), 1, "no countdown while unseen");
    draw(&mut app, 100, 24);
    assert_eq!(toast_rects(&app).len(), 1);
}

#[test]
fn toasts_fit_small_desktop_screens() {
    for (w, h) in [(65u16, 6u16), (65, 8), (80, 7), (200, 50)] {
        let mut app = toast_page();
        for c in ['i', 'w', 'e', 'e'] {
            key(&mut app, KeyCode::Char(c));
        }
        draw(&mut app, w, h);
        for (_, r) in toast_rects(&app) {
            assert!(r.right() <= w && r.bottom() < h, "{w}x{h}: {r:?}");
        }
    }
}

// ------------------------------------------------------------- progress / spinner

use crate::progress::{FRAMES, JobState, PREPARE_TICKS, TOTAL};

fn progress_page() -> App {
    let mut app = gallery(100, 40);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::PROGRESS_PAGE)));
    mouse(&mut app, LEFT, at);
    app
}

/// The page's job rows: (state line, gauge line), read from the frame.
fn job_rows(app: &mut App) -> (String, String) {
    let (w, h) = app.size;
    let term = draw(app, w, h);
    let toggle = rect(app, &gt(GTarget::JobToggle));
    let width = w - toggle.x - 1;
    let state = row_text(&term, Rect::new(toggle.x, toggle.y - 2, width, 1));
    let gauge = row_text(&term, Rect::new(toggle.x, toggle.y - 1, width, 1));
    (state, gauge)
}

fn ticks(app: &mut App, n: u32) {
    for _ in 0..n {
        app.tick();
    }
}

#[test]
fn an_unknown_size_shows_a_spinner_and_no_bar() {
    let mut app = progress_page();
    let at = center(&app, &gt(GTarget::JobToggle));
    mouse(&mut app, LEFT, at);
    ticks(&mut app, 3);
    let (state, gauge) = job_rows(&mut app);
    assert!(
        state.starts_with(FRAMES[3]) && state.contains("preparing"),
        "{state:?}"
    );
    assert!(!gauge.contains('█') && !gauge.contains('%'), "{gauge:?}");
}

#[test]
fn a_known_size_shows_a_gauge_with_its_percentage() {
    let mut app = progress_page();
    key(&mut app, KeyCode::Enter);
    ticks(&mut app, PREPARE_TICKS + TOTAL / 2);
    let (state, gauge) = job_rows(&mut app);
    assert!(
        state.contains("copying") && state.contains("20/40"),
        "{state:?}"
    );
    assert!(gauge.contains("50%"), "{gauge:?}");
    let filled = gauge.chars().filter(|c| *c == '█').count();
    let width = gauge.chars().count();
    assert!(
        filled.abs_diff(width / 2) <= 3,
        "{filled} of {width}: {gauge:?}"
    );
}

#[test]
fn the_spinner_moves_one_frame_per_tick_and_stops_when_paused() {
    let mut app = progress_page();
    key(&mut app, KeyCode::Enter);
    let mut seen = vec![];
    for _ in 0..3 {
        seen.push(job_rows(&mut app).0.chars().next().unwrap());
        app.tick();
    }
    assert_eq!(
        seen.iter().collect::<std::collections::HashSet<_>>().len(),
        3
    );
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.gallery.job.state, JobState::Paused);
    assert!(!app.wants_tick(), "a paused job needs no ticks");
    let before = job_rows(&mut app).0;
    ticks(&mut app, 5);
    assert_eq!(job_rows(&mut app).0, before);
    assert!(before.contains("paused"));
}

#[test]
fn cancel_is_valid_only_while_the_job_runs_or_is_paused() {
    let mut app = progress_page();
    let x_hint = hint_target(KeyCode::Char('x'));
    assert!(app.hits.rect_of(&gt(GTarget::JobCancel)).is_none());
    draw(&mut app, 140, 40);
    assert!(app.hits.rect_of(&x_hint).is_none());
    key(&mut app, KeyCode::Enter);
    draw(&mut app, 140, 40);
    assert!(app.hits.rect_of(&x_hint).is_some());
    let at = center(&app, &gt(GTarget::JobCancel));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.job.state, JobState::Cancelled);
    assert!(app.hits.rect_of(&gt(GTarget::JobCancel)).is_none());
    assert!(!app.wants_tick());
}

#[test]
fn finishing_raises_one_toast_and_start_runs_again_from_zero() {
    let mut app = progress_page();
    key(&mut app, KeyCode::Enter);
    // Leave the page: the job keeps running.
    let at = center(&app, &gt(GTarget::Page(0)));
    mouse(&mut app, LEFT, at);
    ticks(&mut app, PREPARE_TICKS + TOTAL + 10);
    assert_eq!(app.gallery.job.state, JobState::Done);
    let finished: Vec<_> = app
        .toasts
        .items
        .iter()
        .filter(|t| t.text.starts_with("copy finished"))
        .collect();
    assert_eq!(finished.len(), 1);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::PROGRESS_PAGE)));
    mouse(&mut app, LEFT, at);
    let (state, gauge) = job_rows(&mut app);
    assert!(
        state.starts_with('✓') && gauge.contains("100%"),
        "{state:?} {gauge:?}"
    );
    key(&mut app, KeyCode::Enter);
    assert_eq!(app.gallery.job.ticks, 0);
    assert_eq!(app.gallery.job.state, JobState::Running);
}

#[test]
fn the_progress_page_survives_tiny_screens() {
    for (w, h) in [(65u16, 6u16), (65, 9), (66, 24), (24, 6), (0, 0)] {
        let mut app = progress_page();
        key(&mut app, KeyCode::Enter);
        ticks(&mut app, PREPARE_TICKS + 5);
        draw(&mut app, w, h);
    }
}

#[test]
fn a_full_taskbar_never_pushes_out_quit() {
    let mut app = desk_app();
    for _ in 0..6 {
        key(&mut app, KeyCode::Char('n'));
    }
    for w in [65u16, 70, 80] {
        let term = draw(&mut app, w, 24);
        let text = bar_text(&term, &app);
        assert!(text.trim_end().ends_with("q quit"), "{w}: {text}");
    }
}

#[test]
fn the_gallery_bar_has_no_taskbar() {
    let mut app = gallery(80, 40);
    draw(&mut app, 80, 40);
    assert!(
        app.hits.rect_of(&Target::TaskButton(1)).is_none(),
        "gallery is not desk mode"
    );
    let term = draw(&mut app, 80, 40);
    let text = bar_text(&term, &app);
    assert!(!text.contains('▪') && !text.contains('▫'), "{text}");
}

#[test]
fn ctrl_x_dismisses_the_newest_toast_and_its_hint_shows_only_with_a_toast() {
    let mut app = toast_page();
    let dismiss = Target::Hint(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
    draw(&mut app, 160, 24);
    assert!(app.hits.rect_of(&dismiss).is_none());
    key(&mut app, KeyCode::Char('e'));
    key(&mut app, KeyCode::Char('w'));
    draw(&mut app, 160, 24);
    assert!(app.hits.rect_of(&dismiss).is_some());
    ctrl(&mut app, 'x');
    assert_eq!(app.toasts.items.len(), 1);
    assert_eq!(app.toasts.items[0].level, Level::Error);
    ctrl(&mut app, 'x');
    assert!(app.toasts.items.is_empty());
    // With no toast, ctrl-x is still not the tile `x` (close pane).
    let mut tile = self::app();
    ctrl(&mut tile, 'x');
    assert!(tile.overlay.is_none());
    assert_eq!(tile.root.leaves().len(), 3);
}

// ------------------------------------------------------------------- tabs

fn tabs_page(w: u16) -> App {
    let mut app = gallery(w, 40);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::TABS_PAGE)));
    mouse(&mut app, LEFT, at);
    app
}

fn tab_row(app: &mut App) -> String {
    let (w, h) = app.size;
    let bar = rect(app, &gt(GTarget::TabBar));
    let term = draw(app, w, h);
    row_text(&term, bar)
}

#[test]
fn tabs_fit_without_markers_when_there_is_room() {
    let mut app = tabs_page(120);
    for i in 0..crate::tabs::TITLES.len() {
        assert!(app.hits.rect_of(&gt(GTarget::Tab(i))).is_some(), "tab {i}");
    }
    assert!(app.hits.rect_of(&gt(GTarget::TabMore(false))).is_none());
    assert!(app.hits.rect_of(&gt(GTarget::TabMore(true))).is_none());
    let row = tab_row(&mut app);
    assert!(
        row.contains(" 設定 settings ") && row.contains(" ＷＩＤＥ 寬字 "),
        "{row}"
    );
    // Wide titles: each tab's rect is exactly its display width.
    assert_eq!(rect(&app, &gt(GTarget::Tab(1))).width, 15);
}

#[test]
fn overflowing_tabs_scroll_and_keep_the_active_tab_in_view() {
    let mut app = tabs_page(80);
    assert!(
        app.hits.rect_of(&gt(GTarget::TabMore(false))).is_none(),
        "nothing to the left"
    );
    assert!(app.hits.rect_of(&gt(GTarget::TabMore(true))).is_some());
    let last = crate::tabs::TITLES.len() - 1;
    for _ in 0..last {
        key(&mut app, KeyCode::Right);
        let i = app.gallery.tabs.active;
        let r = rect(&app, &gt(GTarget::Tab(i)));
        assert_eq!(
            r.width,
            crate::geom::text_width(&crate::tabs::label(crate::tabs::TITLES[i])),
            "tab {i} whole"
        );
    }
    assert!(app.hits.rect_of(&gt(GTarget::TabMore(false))).is_some());
    assert!(
        app.hits.rect_of(&gt(GTarget::TabMore(true))).is_none(),
        "nothing to the right"
    );
    // Moving back inside the view does not scroll (sticky).
    let first = app.gallery.tabs.first;
    key(&mut app, KeyCode::Left);
    assert_eq!(app.gallery.tabs.first, first);
    for _ in 0..last {
        key(&mut app, KeyCode::Left);
    }
    assert_eq!(app.gallery.tabs.first, 0);
    assert!(app.hits.rect_of(&gt(GTarget::Tab(0))).is_some());
}

#[test]
fn tab_keys_clamp_jump_and_alias() {
    let mut app = tabs_page(120);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.gallery.tabs.active, 0, "clamped at the first tab");
    key(&mut app, KeyCode::Char(']'));
    assert_eq!(app.gallery.tabs.active, 1);
    key(&mut app, KeyCode::Char('['));
    assert_eq!(app.gallery.tabs.active, 0);
    key(&mut app, KeyCode::Char('7'));
    assert_eq!(app.gallery.tabs.active, 6);
    key(&mut app, KeyCode::Right);
    assert_eq!(app.gallery.tabs.active, 6, "clamped at the last tab");
    key(&mut app, KeyCode::Char('9'));
    assert_eq!(app.gallery.tabs.active, 6, "no tab 9");
    key(&mut app, KeyCode::Char('3'));
    assert_eq!(app.gallery.tabs.active, 2);
}

#[test]
fn clicking_a_tab_or_a_marker_switches() {
    let mut app = tabs_page(80);
    let at = center(&app, &gt(GTarget::Tab(2)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.tabs.active, 2);
    let at = center(&app, &gt(GTarget::TabMore(true)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.tabs.active, 3, "› = next tab, same as →");
    while app.hits.rect_of(&gt(GTarget::TabMore(false))).is_none() {
        key(&mut app, KeyCode::Right);
    }
    let before = app.gallery.tabs.active;
    let at = center(&app, &gt(GTarget::TabMore(false)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.tabs.active, before - 1, "‹ = previous tab");
}

#[test]
fn tab_pane_follows_the_active_tab_and_resize_keeps_it_in_view() {
    let mut app = tabs_page(120);
    key(&mut app, KeyCode::Char('6'));
    let term = draw(&mut app, 120, 40);
    let bar = rect(&app, &gt(GTarget::TabBar));
    let pane = row_text(&term, Rect::new(bar.x, bar.y + 2, bar.width, 1));
    assert!(pane.contains("pane 6/7: ＷＩＤＥ 寬字"), "{pane}");
    // Narrower: the stored first tab is stale, the frame still shows the active one.
    draw(&mut app, 70, 40);
    assert!(app.hits.rect_of(&gt(GTarget::Tab(5))).is_some());
    assert!(app.hits.rect_of(&gt(GTarget::TabMore(false))).is_some());
}

#[test]
fn active_tab_is_the_cursor_only_while_the_page_has_focus() {
    let mut app = tabs_page(120);
    let term = draw(&mut app, 120, 40);
    let r = rect(&app, &gt(GTarget::Tab(0)));
    assert_eq!(style_at(&term, r).bg, app.theme.focus().bg);
    key(&mut app, KeyCode::Tab);
    let term = draw(&mut app, 120, 40);
    assert_eq!(
        style_at(&term, r).bg,
        app.theme.selection().bg,
        "sidebar has the cursor"
    );
    assert_eq!(app.gallery.tabs.active, 0);
}

#[test]
fn tab_hints_show_only_valid_directions_and_press_their_key() {
    let mut app = tabs_page(120);
    let term = draw(&mut app, 120, 40);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("→ next tab") && !text.contains("← prev tab"),
        "{text}"
    );
    let at = center(&app, &hint_target(KeyCode::Right));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.tabs.active, 1);
    key(&mut app, KeyCode::Char('7'));
    let term = draw(&mut app, 120, 40);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("← prev tab") && !text.contains("→ next tab"),
        "{text}"
    );
}

#[test]
fn tab_keys_belong_to_the_tabs_page_only() {
    let mut app = progress_page();
    key(&mut app, KeyCode::Right);
    key(&mut app, KeyCode::Char('3'));
    assert_eq!(app.gallery.tabs, crate::tabs::TabsState::default());
}

// ------------------------------------------------------- checkbox / radio / toggle

use crate::choice::{Row as CRow, Tri};

fn choice_page(w: u16) -> App {
    let mut app = gallery(w, 40);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::CHOICE_PAGE)));
    mouse(&mut app, LEFT, at);
    app
}

fn choice_row(app: &mut App, i: usize) -> String {
    let (w, h) = app.size;
    let r = rect(app, &gt(GTarget::ChoiceRow(i)));
    let term = draw(app, w, h);
    row_text(&term, r)
}

fn row_index(row: CRow) -> usize {
    crate::choice::ROWS.iter().position(|r| *r == row).unwrap()
}

#[test]
fn space_and_enter_cycle_every_control() {
    let mut app = choice_page(100);
    key(&mut app, KeyCode::Down); // wrap lines, on
    key(&mut app, KeyCode::Char(' '));
    assert!(!app.gallery.choices.items[0]);
    key(&mut app, KeyCode::Enter);
    assert!(app.gallery.choices.items[0], "Enter = Space");
    while app.gallery.choices.row() != CRow::Theme {
        key(&mut app, KeyCode::Down);
    }
    for want in [1, 2, 0] {
        key(&mut app, KeyCode::Char(' '));
        assert_eq!(app.gallery.choices.theme, want, "radio cycles and wraps");
    }
    key(&mut app, KeyCode::Down);
    assert!(app.gallery.choices.sync);
    key(&mut app, KeyCode::Char(' '));
    assert!(!app.gallery.choices.sync);
    assert!(choice_row(&mut app, row_index(CRow::Sync)).contains("[off] sync"));
}

#[test]
fn all_checkbox_is_tri_state() {
    let mut app = choice_page(100);
    assert_eq!(app.gallery.choices.all(), Tri::Mixed);
    assert!(choice_row(&mut app, 0).contains("[-] all options"));
    key(&mut app, KeyCode::Char(' '));
    assert_eq!(app.gallery.choices.items, [true; 3], "[-] -> all checked");
    key(&mut app, KeyCode::Char(' '));
    assert_eq!(app.gallery.choices.items, [false; 3], "[x] -> all cleared");
    assert!(choice_row(&mut app, 0).contains("[ ] all options"));
    let at = center(&app, &gt(GTarget::ChoiceRow(row_index(CRow::Item(1)))));
    mouse(&mut app, LEFT, at);
    assert_eq!(
        app.gallery.choices.all(),
        Tri::Mixed,
        "a child moves the parent"
    );
    assert!(choice_row(&mut app, row_index(CRow::Item(1))).contains("[x] show hidden 隱藏檔"));
}

#[test]
fn disabled_row_is_muted_skipped_and_not_clickable() {
    let mut app = choice_page(100);
    for _ in 0..10 {
        key(&mut app, KeyCode::Down);
    }
    assert_eq!(
        app.gallery.choices.row(),
        CRow::Sync,
        "cursor stops before the disabled row"
    );
    let i = row_index(CRow::Telemetry);
    assert!(app.hits.rect_of(&gt(GTarget::ChoiceRow(i))).is_none());
    for _ in 0..10 {
        key(&mut app, KeyCode::Up);
    }
    assert_eq!(app.gallery.choices.cursor, 0, "clamped at the top");
}

#[test]
fn radio_row_picks_with_arrows_and_clicks() {
    let mut app = choice_page(100);
    key(&mut app, KeyCode::Right);
    assert_eq!(
        app.gallery.choices.theme, 0,
        "← → only act on the radio row"
    );
    let at = center(&app, &gt(GTarget::ChoiceOption(2)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.choices.theme, 2);
    assert_eq!(
        app.gallery.choices.row(),
        CRow::Theme,
        "click moves the cursor there"
    );
    key(&mut app, KeyCode::Right);
    assert_eq!(app.gallery.choices.theme, 2, "clamped");
    key(&mut app, KeyCode::Left);
    key(&mut app, KeyCode::Left);
    key(&mut app, KeyCode::Left);
    assert_eq!(app.gallery.choices.theme, 0);
    let row = choice_row(&mut app, row_index(CRow::Theme));
    assert!(
        row.contains("theme  (•) dark  ( ) light  ( ) auto"),
        "{row}"
    );
}

#[test]
fn choice_cursor_shows_only_while_the_page_has_focus() {
    let mut app = choice_page(100);
    let term = draw(&mut app, 100, 40);
    let r = rect(&app, &gt(GTarget::ChoiceRow(0)));
    assert_eq!(style_at(&term, r).bg, app.theme.focus().bg);
    key(&mut app, KeyCode::Tab);
    let term = draw(&mut app, 100, 40);
    assert_ne!(style_at(&term, r).bg, app.theme.focus().bg);
    key(&mut app, KeyCode::Char(' '));
    assert_eq!(
        app.gallery.choices.all(),
        Tri::Mixed,
        "space belongs to the sidebar now"
    );
}

#[test]
fn choice_hints_name_what_space_does() {
    let mut app = choice_page(80);
    let term = draw(&mut app, 80, 40);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("space toggle") && !text.contains("←→ pick"),
        "{text}"
    );
    let at = center(&app, &hint_target(KeyCode::Char(' ')));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.choices.items, [true; 3], "hint press = Space");
    let at = center(&app, &gt(GTarget::ChoiceOption(1)));
    mouse(&mut app, LEFT, at);
    let term = draw(&mut app, 80, 40);
    let text = bar_text(&term, &app);
    assert!(
        text.contains("space next") && text.contains("←→ pick"),
        "{text}"
    );
}

#[test]
fn narrow_radio_row_clips_options_without_overlap() {
    let mut app = choice_page(80);
    app.gallery.sidebar.width = 45;
    draw(&mut app, 80, 40);
    let row = rect(&app, &gt(GTarget::ChoiceRow(row_index(CRow::Theme))));
    for k in 0..crate::choice::THEMES.len() {
        if let Some(r) = app.hits.rect_of(&gt(GTarget::ChoiceOption(k))) {
            assert!(r.right() <= row.right(), "option {k} inside the row");
        }
    }
    assert!(app.hits.rect_of(&gt(GTarget::ChoiceOption(0))).is_some());
    assert!(
        app.hits.rect_of(&gt(GTarget::ChoiceOption(2))).is_none(),
        "the last option does not fit"
    );
    let text = choice_row(&mut app, row_index(CRow::Theme));
    assert!(text.trim_end().ends_with('…'), "{text}");
}

// ------------------------------------------------------------------ breadcrumb

const DEEP: &str = "src/widgets/表單 forms/日期選擇器 date_picker.rs";

fn crumb_page(w: u16, focused: &str) -> App {
    let mut app = gallery(w, 40);
    let at = center(&app, &gt(GTarget::Page(crate::gallery::CRUMB_PAGE)));
    mouse(&mut app, LEFT, at);
    app.gallery.tree.focused = Some(focused.into());
    draw(&mut app, w, 40);
    app
}

fn crumb_row(app: &mut App) -> String {
    let (w, h) = app.size;
    let r = rect(app, &gt(GTarget::CrumbBar));
    let term = draw(app, w, h);
    row_text(&term, r).trim_end().to_string()
}

#[test]
fn breadcrumb_layout_folds_the_middle_then_cuts_the_current() {
    use crate::breadcrumb::{Seg, layout};
    let labels = ["src", "widgets", "表單 forms", "日期選擇器 date_picker.rs"];
    let full = layout(&labels, 60);
    assert_eq!(full.len(), 4);
    assert_eq!(
        full[3],
        (Seg::Crumb(3), 29, 25),
        "wide glyphs count two columns"
    );
    let folded = layout(&labels, 50);
    assert_eq!(folded[1].0, Seg::More(vec![1]));
    assert_eq!(folded.last().unwrap().0, Seg::Crumb(3));
    let tight = layout(&labels, 30);
    assert_eq!(tight[0].0, Seg::More(vec![0, 1, 2]), "{tight:?}");
    assert_eq!(tight[1], (Seg::Crumb(3), 4, 25));
    let cut = layout(&labels, 12);
    assert_eq!(cut[1], (Seg::Crumb(3), 4, 8), "current node cut to fit");
    assert_eq!(layout(&["src"], 2), vec![(Seg::Crumb(0), 0, 2)]);
}

#[test]
fn breadcrumb_shows_the_tree_focus_with_links_to_ancestors() {
    let mut app = crumb_page(100, DEEP);
    assert_eq!(
        crumb_row(&mut app),
        "src › widgets › 表單 forms › 日期選擇器 date_picker.rs"
    );
    for d in 0..3 {
        assert!(
            app.hits.rect_of(&gt(GTarget::Crumb(d))).is_some(),
            "link {d}"
        );
    }
    assert!(
        app.hits.rect_of(&gt(GTarget::Crumb(3))).is_none(),
        "current is not a link"
    );
    let at = center(&app, &gt(GTarget::TreeRow("docs/README.md".into())));
    mouse(&mut app, LEFT, at);
    assert_eq!(crumb_row(&mut app), "docs › README.md", "follows the tree");
}

#[test]
fn clicking_a_segment_focuses_that_ancestor() {
    let mut app = crumb_page(100, DEEP);
    let at = center(&app, &gt(GTarget::Crumb(1)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.tree.focused.as_deref(), Some("src/widgets"));
    assert!(
        app.hits
            .rect_of(&gt(GTarget::TreeRow("src/widgets".into())))
            .is_some()
    );
    assert_eq!(crumb_row(&mut app), "src › widgets");
}

#[test]
fn backspace_goes_up_and_stops_at_a_root() {
    let mut app = crumb_page(160, DEEP);
    let term = draw(&mut app, 160, 40);
    assert!(bar_text(&term, &app).contains("⌫ up"));
    for want in ["src/widgets/表單 forms", "src/widgets", "src", "src"] {
        key(&mut app, KeyCode::Backspace);
        assert_eq!(app.gallery.tree.focused.as_deref(), Some(want));
    }
    let term = draw(&mut app, 160, 40);
    assert!(
        !bar_text(&term, &app).contains("⌫ up"),
        "nothing above a root"
    );
}

#[test]
fn folded_middle_opens_a_menu_of_hidden_segments() {
    let mut app = crumb_page(80, DEEP);
    assert_eq!(
        crumb_row(&mut app),
        "src › … › 表單 forms › 日期選擇器 date_picker.rs"
    );
    let at = center(&app, &gt(GTarget::CrumbMore));
    mouse(&mut app, LEFT, at);
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("menu open");
    };
    let names: Vec<&str> = menu.items.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(names, ["widgets"]);
    mouse(&mut app, LEFT, at);
    assert!(app.overlay.is_none(), "second click on … closes");
    mouse(&mut app, LEFT, at);
    key(&mut app, KeyCode::Enter);
    assert!(app.overlay.is_none());
    assert_eq!(app.gallery.tree.focused.as_deref(), Some("src/widgets"));
}

#[test]
fn very_narrow_breadcrumb_keeps_the_current_node() {
    let mut app = crumb_page(80, DEEP);
    app.gallery.sidebar.width = 45;
    draw(&mut app, 80, 40);
    let row = crumb_row(&mut app);
    assert!(row.starts_with("… › 日期選擇器"), "{row}");
    assert!(app.hits.rect_of(&gt(GTarget::Crumb(0))).is_none());
    let at = center(&app, &gt(GTarget::CrumbMore));
    mouse(&mut app, LEFT, at);
    let Some(Overlay::Menu(menu)) = &app.overlay else {
        panic!("menu open");
    };
    assert_eq!(menu.items.len(), 3, "every ancestor is in the menu");
}

// ------------------------------------------------------------------ tooltip

fn tooltip_page(w: u16, h: u16) -> App {
    let mut app = gallery(w, h);
    let at = center(&app, &gt(GTarget::Page(TOOLTIP_PAGE)));
    mouse(&mut app, LEFT, at);
    app
}

/// The screen the popup is clamped into: the frame minus the one-row bar (`ui.rs`).
fn work_area(app: &App) -> Rect {
    let (w, h) = app.size;
    Rect::new(0, 0, w, h - 1)
}

#[test]
fn hovering_a_row_shows_its_tip_only_after_the_dwell() {
    let mut app = tooltip_page(100, 40);
    let row = rect(&app, &gt(GTarget::TipRow(0)));
    let popup = tooltip::place(row, "Write changes to disk", work_area(&app)).unwrap();
    mouse(&mut app, MouseEventKind::Moved, (row.x + 2, row.y));
    assert_eq!(app.hover_ticks, 0);
    for _ in 0..tooltip::DWELL_TICKS - 1 {
        app.tick();
    }
    let (w, h) = app.size;
    let term = draw(&mut app, w, h);
    assert!(
        !row_text(&term, popup).contains("Write changes"),
        "not dwelled yet"
    );
    app.tick();
    let term = draw(&mut app, w, h);
    assert_eq!(app.hover_ticks, tooltip::DWELL_TICKS);
    assert!(row_text(&term, popup).contains("Write changes to disk"));
}

#[test]
fn the_popup_does_not_block_a_click_on_what_it_covers() {
    let mut app = tooltip_page(100, 40);
    let row0 = rect(&app, &gt(GTarget::TipRow(0)));
    mouse(&mut app, MouseEventKind::Moved, (row0.x + 2, row0.y));
    ticks(&mut app, tooltip::DWELL_TICKS.into());
    let popup = tooltip::place(row0, "Write changes to disk", work_area(&app)).unwrap();
    let (w, h) = app.size;
    draw(&mut app, w, h);
    // The popup sits over row 1, but it is not in the hit map: a click there still reaches
    // row 1, not a tooltip target.
    assert_eq!(
        app.hits.hit(popup.x, popup.y),
        Some(Target::Gallery(GTarget::TipRow(1)))
    );
    mouse(&mut app, LEFT, (popup.x, popup.y));
    assert_eq!(app.gallery.tip_cursor, 1);
}

#[test]
fn moving_off_a_key_a_click_or_a_resize_hides_the_popup_and_dwelling_again_rearms_it() {
    let mut app = tooltip_page(100, 40);
    let row = rect(&app, &gt(GTarget::TipRow(0)));
    let arm = |app: &mut App| {
        mouse(app, MouseEventKind::Moved, (row.x + 2, row.y));
        ticks(app, tooltip::DWELL_TICKS.into());
    };

    arm(&mut app);
    assert_eq!(app.hover_ticks, tooltip::DWELL_TICKS);
    mouse(&mut app, MouseEventKind::Moved, (0, 0));
    assert_eq!(app.hover_ticks, 0, "move off");

    arm(&mut app);
    key(&mut app, KeyCode::Char('z'));
    assert_eq!(app.hover_ticks, 0, "any key");

    arm(&mut app);
    mouse(&mut app, LEFT, (row.x + 2, row.y));
    assert_eq!(app.hover_ticks, 0, "a click");

    arm(&mut app);
    app.on_resize();
    assert_eq!(app.hover_ticks, 0, "a resize");

    arm(&mut app);
    assert_eq!(
        app.hover_ticks,
        tooltip::DWELL_TICKS,
        "dwelling again rearms it"
    );
}

#[test]
fn the_focused_row_shows_its_tip_in_the_status_line_not_a_popup() {
    let mut app = tooltip_page(90, 40);
    let term = draw(&mut app, 90, 40);
    assert!(bar_text(&term, &app).contains("Save: Write changes to disk"));
    key(&mut app, KeyCode::Down);
    let term = draw(&mut app, 90, 40);
    assert!(bar_text(&term, &app).contains("Export: Export as JSON, CSV, or Markdown"));
    // Leaving the page (navigating the sidebar) drops the status tip.
    key(&mut app, KeyCode::Tab);
    let term = draw(&mut app, 90, 40);
    assert!(!bar_text(&term, &app).contains("Export:"));
}

#[test]
fn a_row_too_long_for_its_width_is_truncated_but_its_tip_is_the_full_text() {
    let full = "design doc: the sections every spec follows, in order";
    let mut app = tooltip_page(80, 40);
    let row = rect(&app, &gt(GTarget::TipRow(2)));
    assert!(
        row.width < crate::geom::text_width(full),
        "narrow enough to truncate"
    );
    let term = draw(&mut app, 80, 40);
    let text = row_text(&term, row);
    assert!(text.ends_with('…'), "{text:?}");
    for _ in 0..2 {
        key(&mut app, KeyCode::Down);
    }
    let term = draw(&mut app, 155, 40);
    assert!(bar_text(&term, &app).contains(full));
    let popup = tooltip::place(row, full, Rect::new(0, 0, 80, 39)).unwrap();
    mouse(&mut app, MouseEventKind::Moved, (row.x + 2, row.y));
    ticks(&mut app, tooltip::DWELL_TICKS.into());
    let term = draw(&mut app, 80, 40);
    assert!(row_text(&term, popup).contains(full));
}

// --------------------------------------------------------------------- table

use crate::gallery::TABLE_PAGE;

fn table_page(w: u16, h: u16) -> App {
    let mut app = gallery(w, h);
    for _ in 0..TABLE_PAGE {
        key(&mut app, KeyCode::Down);
    }
    key(&mut app, KeyCode::Enter);
    app
}

#[test]
fn cursor_moves_with_arrows_pgup_pgdn_home_end_clamped() {
    let mut app = table_page(100, 40);
    let last = crate::table::ROWS.len() - 1;
    key(&mut app, KeyCode::Up);
    assert_eq!(app.gallery.table.cursor, 0, "clamped at the top");
    for _ in 0..last + 2 {
        key(&mut app, KeyCode::Down);
    }
    assert_eq!(app.gallery.table.cursor, last, "clamped at the bottom");
    key(&mut app, KeyCode::PageUp);
    assert_eq!(app.gallery.table.cursor, 0);
    key(&mut app, KeyCode::End);
    assert_eq!(app.gallery.table.cursor, last);
    key(&mut app, KeyCode::Home);
    assert_eq!(app.gallery.table.cursor, 0);
    key(&mut app, KeyCode::PageDown);
    assert_eq!(
        app.gallery.table.cursor, last,
        "a short table pages to the end in one press"
    );
}

#[test]
fn clicking_a_row_moves_the_cursor_there() {
    let mut app = table_page(100, 40);
    let at = center(&app, &gt(GTarget::TableRow(2)));
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.table.cursor, 2);
}

#[test]
fn the_cursor_is_sticky_when_the_view_is_shorter_than_every_row() {
    // height 16: the body shows 5 of 6 rows (row 5 is out of view until the cursor reaches it).
    let mut app = table_page(100, 16);
    assert!(app.hits.rect_of(&gt(GTarget::TableRow(5))).is_none());
    let last = crate::table::ROWS.len() - 1;
    for _ in 0..last {
        key(&mut app, KeyCode::Down);
    }
    assert_eq!(app.gallery.table.cursor, last);
    assert!(
        app.hits.rect_of(&gt(GTarget::TableRow(last))).is_some(),
        "the cursor's row scrolled into view"
    );
    assert!(app.hits.rect_of(&gt(GTarget::TableRow(0))).is_none());
}

#[test]
fn a_header_click_sorts_ascending_then_a_second_click_reverses_and_resets_the_cursor() {
    let mut app = table_page(100, 40);
    key(&mut app, KeyCode::Down);
    key(&mut app, KeyCode::Down);
    assert_eq!(app.gallery.table.cursor, 2);
    let at = center(&app, &gt(GTarget::TableHeader(1))); // Owner
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.table.sort_col, 1);
    assert_eq!(app.gallery.table.dir, crate::table::Dir::Asc);
    assert_eq!(app.gallery.table.cursor, 0, "sorting resets the cursor");
    let ascending: Vec<&str> = app
        .gallery
        .table
        .order
        .iter()
        .map(|&i| crate::table::ROWS[i][1])
        .collect();
    let mut sorted = ascending.clone();
    sorted.sort_unstable();
    assert_eq!(ascending, sorted);
    mouse(&mut app, LEFT, at);
    assert_eq!(app.gallery.table.dir, crate::table::Dir::Desc);
    let descending: Vec<&str> = app
        .gallery
        .table
        .order
        .iter()
        .map(|&i| crate::table::ROWS[i][1])
        .collect();
    sorted.reverse();
    assert_eq!(descending, sorted);
}

#[test]
fn s_cycles_columns_ascending_and_shift_s_reverses() {
    let mut app = table_page(100, 40);
    key(&mut app, KeyCode::Char('s'));
    assert_eq!(app.gallery.table.sort_col, 1);
    assert_eq!(app.gallery.table.dir, crate::table::Dir::Asc);
    key(&mut app, KeyCode::Char('S'));
    assert_eq!(app.gallery.table.dir, crate::table::Dir::Desc);
}

#[test]
fn a_cell_too_narrow_for_its_text_is_cut_with_an_ellipsis() {
    assert!(
        crate::geom::text_width(crate::table::ROWS[2][0]) > 22,
        "the demo name is longer than the fixed Name column width"
    );
    let mut app = table_page(100, 40);
    let term = draw(&mut app, 100, 40);
    let row2 = rect(&app, &gt(GTarget::TableRow(2)));
    let text = row_text(&term, row2);
    assert!(text.contains('…'), "{text:?}");
}

#[test]
fn too_narrow_for_every_column_drops_low_priority_ones_but_never_the_first() {
    let app = table_page(100, 40);
    for col in 0..4 {
        assert!(
            app.hits.rect_of(&gt(GTarget::TableHeader(col))).is_some(),
            "column {col} fits at 100 cols"
        );
    }
    // A wide sidebar (same trick as the breadcrumb tests) narrows just the page.
    let mut app = table_page(100, 40);
    app.gallery.sidebar.width = 45;
    draw(&mut app, 80, 40);
    assert!(
        app.hits.rect_of(&gt(GTarget::TableHeader(0))).is_some(),
        "the first column is never dropped"
    );
    assert!(app.hits.rect_of(&gt(GTarget::TableHeader(1))).is_some());
    assert!(app.hits.rect_of(&gt(GTarget::TableHeader(2))).is_none());
    assert!(app.hits.rect_of(&gt(GTarget::TableHeader(3))).is_none());
}

// ------------------------------------------------------------------ palette

use crate::app::Overlay as Ovl;

fn palette_state(app: &App) -> &crate::palette::PaletteState {
    match &app.overlay {
        Some(Ovl::Palette(state)) => state,
        other => panic!("palette not open: {other:?}"),
    }
}

#[test]
fn ctrl_p_opens_a_registry_scoped_to_the_mode_not_on_mobile() {
    let mut app = app();
    ctrl(&mut app, 'p');
    palette_state(&app);
    let entries = app.palette_entries();
    let labels: Vec<&str> = entries.iter().map(|e| e.label.as_str()).collect();
    assert!(labels.contains(&"Tiling workspace"));
    assert!(labels.contains(&"Desktop"));
    assert!(labels.contains(&"Gallery"));
    assert!(labels.contains(&"Layout…"), "tile mode has Layout…");
    assert!(
        !labels.contains(&"New window"),
        "desk-only entries stay out of tile mode"
    );
    assert!(labels.contains(&"Quit"));
    let tiling = entries
        .iter()
        .find(|e| e.label == "Tiling workspace")
        .unwrap();
    assert!(!tiling.enabled, "already in tile mode");

    let mut desk = App::new(Mode::Desk, Theme::dark());
    draw(&mut desk, 80, 24);
    ctrl(&mut desk, 'p');
    let desk_entries = desk.palette_entries();
    let desk_labels: Vec<&str> = desk_entries.iter().map(|e| e.label.as_str()).collect();
    assert!(desk_labels.contains(&"New window"));
    assert!(desk_labels.contains(&"Tile windows"));
    assert!(desk_labels.contains(&"Cascade windows"));
    assert_eq!(desk_labels.last(), Some(&"Quit"), "Quit stays last");

    let mut phone = phone(43, 21);
    ctrl(&mut phone, 'p');
    assert!(phone.overlay.is_none(), "no palette on mobile");
}

#[test]
fn typing_filters_by_fuzzy_subsequence_and_highlights_matches() {
    let mut app = app();
    ctrl(&mut app, 'p');
    for c in "qt".chars() {
        key(&mut app, KeyCode::Char(c));
    }
    let entries = app.palette_entries();
    let matches = crate::palette::filter(&entries, &palette_state(&app).query);
    assert_eq!(matches.len(), 1, "only Quit matches q…t");
    assert_eq!(entries[matches[0].0].label, "Quit");
    assert_eq!(matches[0].1, vec![0, 3], "q and t positions in \"Quit\"");
}

#[test]
fn arrows_skip_disabled_entries_and_enter_runs_and_closes() {
    let mut app = app();
    ctrl(&mut app, 'p');
    // "Tiling workspace" (index 0, disabled in tile mode) must be skipped going down from it.
    assert_eq!(palette_state(&app).highlighted, 0);
    let before = app.mode;
    key(&mut app, KeyCode::Down);
    let entries = app.palette_entries();
    let matches = crate::palette::filter(&entries, "");
    let hl = palette_state(&app).highlighted;
    assert!(
        entries[matches[hl].0].enabled,
        "never lands on a disabled row"
    );
    assert_ne!(entries[matches[hl].0].label, "Tiling workspace");
    assert_eq!(app.mode, before, "still just navigating, nothing ran yet");
    key(&mut app, KeyCode::Enter);
    assert!(app.overlay.is_none(), "closed after running");
    assert_ne!(app.mode, before, "the highlighted mode switch ran");
}

#[test]
fn esc_clears_the_query_first_then_closes_on_the_next_press() {
    let mut app = app();
    ctrl(&mut app, 'p');
    key(&mut app, KeyCode::Char('x'));
    assert_eq!(palette_state(&app).query, "x");
    key(&mut app, KeyCode::Esc);
    assert_eq!(palette_state(&app).query, "", "first esc clears the query");
    key(&mut app, KeyCode::Esc);
    assert!(app.overlay.is_none(), "second esc closes");
}

#[test]
fn clicking_a_row_runs_it() {
    let mut app = app();
    ctrl(&mut app, 'p');
    let entries = app.palette_entries();
    let matches = crate::palette::filter(&entries, "");
    let desktop_row = matches
        .iter()
        .position(|&(idx, _)| entries[idx].label == "Desktop")
        .unwrap();
    let at = center(
        &app,
        &Target::Palette(crate::palette::PaletteHit::Row(desktop_row)),
    );
    mouse(&mut app, LEFT, at);
    assert!(app.overlay.is_none(), "closed after the click ran it");
    assert_eq!(app.mode, Mode::Desk);
}

#[test]
fn clicking_outside_the_palette_closes_it_without_acting() {
    let mut app = app();
    let before = app.mode;
    ctrl(&mut app, 'p');
    mouse(&mut app, LEFT, (0, 0));
    assert!(app.overlay.is_none(), "click outside closes");
    assert_eq!(app.mode, before, "but nothing ran");
}
