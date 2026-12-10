# wens-tui-lab

A ratatui 0.30 demo with **no real functionality**. It exists to exercise the
[`tui-components`](https://github.com/superyngo/wensdev/tree/main/skills/tui-components) skill: every
pattern built here is written back into that skill as a spec.

```sh
cargo run            # tiling workspace (default)
cargo run -- desk    # desktop with floating windows
cargo run -- gallery # one page per tui-components spec, in a sidebar + toggle tree
cargo run -- mobile  # phone view, forced (it also turns on by itself at ≤ 64 columns)
```

## Modes

| Mode | What it shows |
|---|---|
| `tile` (F1) | A split-tree workspace. You can drag the dividers, pick a preset layout from the Layout dialog (`L`), split a pane (`\|` / `-`) and close a pane (`x`, asks for confirmation) |
| `desk` (F2) | Overlapping windows: click raises, drag the title bar to move, drag an edge or corner to resize. Edges snap to a hidden 12×6 grid that shows only while dragging. Drag to the left or right edge to snap to that half, or to the top edge to maximize. Esc cancels a drag. Title-bar buttons `_ □ ×` and a taskbar. Keys: arrows move and Shift+arrows resize, one grid cell per press. `n` new, `t` tile, `c` cascade, `+`/`-` maximize/minimize |
| `gallery` (F4) | One page per Specified component of the skill: its spec, where the lab implements it, how to try it. The left sidebar (`sidebar-nav.md`) has two sections, the page list and a toggle tree (`toggle-tree.md`); drag its edge or the line between the sections, `ctrl-b` collapses it to a rail, Tab moves between the sections and the page. The menu-dropdown page has a dropdown trigger on its last row (it opens upward); the modal-dialog page opens a scrolling info dialog (`i`). The toast page raises info / warning / error toasts (`i` `w` `e`) in the bottom-right corner: info and warning expire, an error stays until clicked or `ctrl-x` (dismisses the newest), pointing at one pauses it. The progress / spinner page runs a demo job (`↵` start / pause / resume, `x` cancel): a spinner while its size is unknown, then a gauge; it keeps running off the page and raises a toast when done. The tabs page has seven tabs (`←` `→` or `[` `]`, `1`–`7`, or a click); when they overflow the row scrolls between `‹` `›` markers and the active tab stays in view. The checkbox / radio / toggle page is a small form: `↑` `↓` move, Space or `↵` changes the row, `←` `→` pick a radio option; an "all" checkbox shows `[-]` when only some children are checked, and a disabled row is skipped. The breadcrumb page shows the path of the tree's focused node: click a segment or press `⌫` to go up; when the row is too narrow the middle folds into `…`, which opens a menu of the folded segments. The tooltip page's rows show a popup under them after a ~500 ms hover (never in the hit map, so it never blocks a click), or their tip in the status line once they have keyboard focus; a too-narrow row cuts to `…` but its tip is always the full text. The table page is a 6-row demo table (`↑↓` `PgUp`/`PgDn` `Home`/`End` or a click moves the cursor, sticky when the view scrolls); a header click or `s`/`S` sorts by that column (ascending, then descending) and resets to the top; a cell too long for its column cuts to `…`; too narrow for every column drops the lowest-priority ones first, never the first. The command palette page (`p` or the button) opens the same `ctrl-p` overlay from anywhere: typing fuzzy-filters the mode's actions, `↑↓` move (skipping disabled rows), `↵` or a click runs the highlighted one, Esc clears the query first and closes on the next press. `r` reloads the tree in another order and re-reads the sidebar prefs from text (the lab writes no file) |
| mobile (≤ 64 cols, F3, or `mobile`) | The phone-terminal shell over the same panes and windows. App bar with ` ‹ ` back and ` ⋮ ` overflow, a bottom tab bar (Panes / Windows) and 2-row list rows. Every tap target is at least 2 rows × 5 columns (finger-sized). Tap ` ⋯ ` (or `←`) to reveal row actions; on a desktop mouse you can also drag a row left. Actions open in a bottom sheet (tap the grabber to expand). Tap the FAB `+` to add. Closing acts at once and shows a snackbar with UNDO. Swiping up at the top of the list refreshes. Built for Termux: every action is a tap target, and a swipe is treated as wheel events |

Right-click opens a context menu for whatever is under the pointer: a pane, a divider, a window, the
desktop, a taskbar button or the status bar. `m` opens the
same menu for the focused pane from the keyboard. `NO_COLOR=1` switches to the monochrome theme.

The right part of the status bar is a key-hint bar (`key-hint-bar.md`): it lists only the keys that
work right now (open a menu and it changes), drops whole hints, lowest priority first, when the bar is
narrow, and a click on a hint sends its key. A result message ("closed editor #1") sits on its left
until the next key or click. `ctrl-p` opens a command palette (`command-palette.md`) over tile, desk
or gallery: fuzzy-filter every action valid in the current mode and run it with `↵` or a click.

## Layout

A cargo workspace: the binary is the root package; `crates/wens-tui-kit` (unpublished,
`publish = false`) holds the shared pieces, and the lab's `hitmap`, `geom` and `theme` modules
re-export it.

| Module | Role (skill contract) |
|---|---|
| `hitmap` | Frame hit map (C2), in `wens-tui-kit` |
| `geom` | Clamp, centered rect, display-width truncation (C6, C7), in `wens-tui-kit` |
| `theme` | Role palette + `NO_COLOR` (C8), in `wens-tui-kit` |
| `menu`, `dialog` | `menu-dropdown.md`, `modal-dialog.md` |
| `tile` | Split tree + divider geometry (`split-panes.md`) |
| `desk`, `desk_input` | Window z-order, move/resize/snap geometry, drag sessions (`floating-windows.md`) |
| `mobile` | Mobile shell, bottom sheet, swipe actions, touch input (`mobile-shell.md`, `bottom-sheet.md`, `swipe-actions.md`, C12) |
| `sidebar` | Sidebar layout, rail, section split (`sidebar-nav.md`) |
| `tree` | Flatten model, rollup, keyboard moves (`toggle-tree.md`) |
| `hints` | Key-hint bar: hints from state, priority layout (`key-hint-bar.md`) |
| `toast` | Toast queue, expiry, corner stack layout, wrap (`toast.md`) |
| `progress` | Demo job state, spinner frames, gauge label rule (`progress-spinner.md`) |
| `tabs` | Tab row layout: overflow markers, sticky first tab (`tabs.md`) |
| `choice` | Checkbox / tri-state / radio / switch values and cursor (`choice-controls.md`) |
| `breadcrumb` | Path of a tree node, middle-fold layout (`breadcrumb.md`) |
| `tooltip` | Hover dwell, popup placement, status-line tip (`tooltip.md`) |
| `table` | Column layout, priority drop, sort order (`table.md`) |
| `palette` | Fuzzy filter, query editing, action registry (`command-palette.md`) |
| `gallery` | Gallery pages, sidebar + tree input and render, prefs text, dropdown trigger, info dialog |
| `app` | State + input; drag sessions (C11) |
| `ui` | Pure render returning the hit map |

## Tests

`cargo test --workspace` covers geometry and whole-frame input (plain `cargo test` skips the kit's
own tests). The frame tests render with `TestBackend` and
click at the centers of rects taken from the hit map. To exercise the real binary in a pty,
`scripts/pty_drive.py` sends keys and SGR mouse sequences and prints the screen as
the `pyte` terminal emulator sees it. Run it with `uv run --with pyte python3 scripts/pty_drive.py scripts/pty/s1.json`
(`s1`–`s3` tile, `s4` desk, `s5` mobile at 43×39 then 43×21, `s6` gallery, `s7` key hints, toasts and the progress job at 120×40). Steps: `key`, `mouse`, `tap` (press +
release, like Termux), `wheel` (a burst, like a Termux swipe), `resize` (like the soft keyboard
opening), `shot`. Known emulator limitation: if a wide glyph is partly overwritten, pyte leaves
orphaned continuation cells, which the dump shows as `?`. Real terminals clear both halves, and the
`TestBackend` buffer is clean.

## Skill reference

This repo is the worked example for the [`tui-components`](https://github.com/superyngo/wensdev/tree/main/skills/tui-components)
skill ([SKILL.md](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/SKILL.md)). The specs each mode exercises:

| Mode | Specs |
|---|---|
| tile | [split-panes](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/split-panes.md), [menu-dropdown](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/menu-dropdown.md), [modal-dialog](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/modal-dialog.md) |
| desk | [floating-windows](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/floating-windows.md), [menu-dropdown](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/menu-dropdown.md) |
| mobile | [mobile-shell](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/mobile-shell.md), [bottom-sheet](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/bottom-sheet.md), [swipe-actions](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/swipe-actions.md) |
| gallery | [sidebar-nav](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/sidebar-nav.md), [toggle-tree](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/toggle-tree.md), [menu-dropdown](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/menu-dropdown.md) (dropdown), [modal-dialog](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/modal-dialog.md) (info dialog), [toast](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/toast.md), [progress-spinner](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/progress-spinner.md), [tabs](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/tabs.md), [choice-controls](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/choice-controls.md), [breadcrumb](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/breadcrumb.md), [tooltip](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/tooltip.md), [table](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/table.md) |
| tile, desk, gallery | [key-hint-bar](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/key-hint-bar.md) (status bar), [command-palette](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/components/command-palette.md) (`ctrl-p`) |

All modes follow [contracts.md](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/contracts.md): frame hit map, overlay stack, CJK width,
drag sessions (C11), and touch input (C12).
