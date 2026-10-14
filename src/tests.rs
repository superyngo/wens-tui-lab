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
