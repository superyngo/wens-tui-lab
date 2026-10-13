//! Whole-frame tests: render with TestBackend, then click centers of hit-map rects (C10).

use ratatui::{
    Terminal,
    backend::TestBackend,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    layout::Rect,
};

use crate::{
    app::{App, Mode, Overlay, Target},
    dialog::DialogButton,
    menu::MenuHit,
    theme::Theme,
    tile::{Axis, Node},
    ui,
};

fn draw(app: &mut App, w: u16, h: u16) -> Terminal<TestBackend> {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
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
    draw(app, 80, 24);
}

fn key(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    draw(app, 80, 24);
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
