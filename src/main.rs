mod app;
mod desk;
mod desk_input;
mod dialog;
mod geom;
mod hitmap;
mod menu;
mod theme;
mod tile;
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
    let mode = match std::env::args().nth(1).as_deref() {
        None | Some("tile") => Mode::Tile,
        Some("desk") => Mode::Desk,
        Some(other) => {
            eprintln!("usage: wens-tui-lab [tile|desk]  (got `{other}`)");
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
    let result = run(&mut terminal, App::new(mode, theme::Theme::from_env()));
    execute!(stdout(), DisableMouseCapture)?;
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, mut app: App) -> std::io::Result<()> {
    while !app.quit {
        let mut hits = Default::default();
        terminal.draw(|frame| hits = ui::render(frame, &app))?;
        app.hits = hits;
        match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => app.on_key(key),
            Event::Mouse(mouse) => app.on_mouse(mouse),
            Event::Resize(..) => app.on_resize(),
            _ => {}
        }
    }
    Ok(())
}
