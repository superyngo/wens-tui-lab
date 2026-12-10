mod app;
mod breadcrumb;
mod choice;
mod desk;
mod desk_input;
mod dialog;
mod gallery;
mod geom;
mod hints;
mod hitmap;
mod menu;
mod mobile;
mod palette;
mod progress;
mod sidebar;
mod table;
mod tabs;
mod theme;
mod tile;
mod toast;
mod tooltip;
mod tree;
mod ui;

#[cfg(test)]
mod tests;

use std::io::stdout;

use ratatui::crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
};

use app::{App, Mode};

fn main() -> std::io::Result<()> {
    let (mode, force_mobile) = match std::env::args().nth(1).as_deref() {
        None | Some("tile") => (Mode::Tile, false),
        Some("desk") => (Mode::Desk, false),
        Some("mobile") => (Mode::Tile, true),
        Some("gallery") => (Mode::Gallery, false),
        Some(other) => {
            eprintln!("usage: wens-tui-lab [tile|desk|gallery|mobile]  (got `{other}`)");
            std::process::exit(2);
        }
    };
    let mut terminal = ratatui::init();
    // ratatui::init's panic hook restores the screen; also release the mouse (contracts C5).
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(stdout(), DisableMouseCapture);
        hook(info);
    }));
    execute!(stdout(), EnableMouseCapture)?;
    let mut app = App::new(mode, theme::Theme::from_env());
    app.mobile.force = force_mobile;
    let result = run(&mut terminal, app);
    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, mut app: App) -> std::io::Result<()> {
    while !app.quit {
        let size = terminal.size()?;
        app.size = (size.width, size.height);
        let mut hits = Default::default();
        terminal.draw(|frame| hits = ui::render(frame, &app))?;
        app.hits = hits;
        // Animations and the snackbar timeout need ticks; otherwise block on input.
        if app.wants_tick() && !event::poll(std::time::Duration::from_millis(100))? {
            app.tick();
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => app.on_key(key),
            Event::Mouse(mouse) => app.on_mouse(mouse),
            Event::Resize(..) => app.on_resize(),
            _ => {}
        }
    }
    Ok(())
}
