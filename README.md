# wens-tui-lab

A ratatui 0.30 demo with **no real functionality**. It exists to exercise the
[`tui-components`](https://github.com/superyngo/wensdev/tree/main/skills/tui-components) skill: every
pattern built here is written back into that skill as a spec.

```sh
cargo run            # tiling workspace (default)
cargo run -- desk    # desktop with floating windows
```

## Modes

| Mode | What it shows |
|---|---|
| `tile` (F1) | A split-tree workspace. You can drag the dividers, pick a preset layout from the Layout dialog (`L`), split a pane (`\|` / `-`) and close a pane (`x`, asks for confirmation) |
| `desk` (F2) | Overlapping windows: click raises, drag the title bar to move, drag an edge or corner to resize. Edges snap to a hidden 12×6 grid that shows only while dragging. Drag to the left or right edge to snap to that half, or to the top edge to maximize. Esc cancels a drag. Title-bar buttons `_ □ ×` and a taskbar. Keys: arrows move and Shift+arrows resize, one grid cell per press. `n` new, `t` tile, `c` cascade, `+`/`-` maximize/minimize |

Right-click opens a context menu for whatever is under the pointer: a pane, a divider, a window, the
desktop, a taskbar button or the status bar. `m` opens the
same menu for the focused pane from the keyboard. `NO_COLOR=1` switches to the monochrome theme.

## Layout

| Module | Role (skill contract) |
|---|---|
| `hitmap` | Frame hit map (C2) |
| `geom` | Clamp, centered rect, display-width truncation (C6, C7) |
| `theme` | Role palette + `NO_COLOR` (C8) |
| `menu`, `dialog` | `menu-dropdown.md`, `modal-dialog.md` |
| `tile` | Split tree + divider geometry (`split-panes.md`) |
| `desk`, `desk_input` | Window z-order, move/resize/snap geometry, drag sessions (`floating-windows.md`) |
| `app` | State + input; drag sessions (C11) |
| `ui` | Pure render returning the hit map |

## Tests

`cargo test` covers geometry and whole-frame input. The frame tests render with `TestBackend` and
click at the centers of rects taken from the hit map. To exercise the real binary in a pty,
`scripts/pty_drive.py` sends keys and SGR mouse sequences and prints the screen as
the `pyte` terminal emulator sees it. Run it with `uv run --with pyte python3 scripts/pty_drive.py scripts/pty/s1.json`
(`s1`–`s3` tile, `s4` desk). Known emulator limitation: if a wide glyph is partly overwritten, pyte
can leave orphaned continuation cells, which the dump shows as `?`. The `TestBackend` buffer is clean, so
confirm those cells in a real terminal.
