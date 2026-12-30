# Changelog

## [Unreleased]

### 2026-12-30

- docs: update to repo-guides 5.13.0 (instructions v10: the pins name the pace the owner may set, `conduct.pace`; no new MUST; new SHOULD `docs.working-preferences`, `conduct.pace`)

### 2026-12-29

- docs: update to repo-guides 5.11.0 (version stamps only; no new MUST, no template hunk applies; new SHOULD `conduct.route-work`)

### 2026-12-26

- docs: update to repo-guides 5.7.1 (version stamps only; `docs.rewrite-compare` and `docs.adapted-source` apply to later changes)
- docs: update to repo-guides 5.6.1 (instructions v9): facts about the host or another repo are found through the host index; `CONTEXT.md` lists the skills the design follows

### 2026-12-25

- docs: re-pin to repo-guides 5.4.0 (instructions v8): the `conduct.approve-change` pin exempts the in-repo records `conduct.record-now` requires; no new MUST, no hunk skipped

### 2026-12-17

- docs: re-pin to repo-guides 5.2.0 (5.1.2 nest-only, 5.1.3 work-only, 5.2.0 new SHOULDs conduct.sync-on-touch/conduct.backup-ledger — none apply here, no new MUST, no template change)

### 2026-12-16

- docs: re-pin to repo-guides 5.1.1 (5.1.0 new SHOULDs docs.backlog-archive/docs.changelog-window/docs.summary-line; 5.1.1 procedure wording fix): no new MUST, instructions stays v7; thresholds: no BACKLOG, changelog within 90 days

### 2026-12-11

- docs: re-pin to repo-guides 5.0.0 (instructions v7; 5.0.0 changes only the work profile): CONTEXT gains `VCS: git`. Skipped instructions v7 hunks: H1 (work MUST rules in the precedence line), H2/H3 (`VCS: none` readings)

### 2026-12-10

- docs!: re-pin to repo-guides 4.0.0 (instructions v6): `conduct.align-done` replaces `conduct.align-first` (alignment states what done looks like and how it is checked); the `conduct.approve-change` pin names the optional authorization list; the user-level precedence line from 3.2.0 added
- refactor: the lab is a cargo workspace; the unpublished `crates/wens-tui-kit` (`publish = false`, ratatui + unicode-width only) holds `theme` (roles), `hitmap` (frame hit map) and `geom` (popup geometry, display width), moved unchanged except that `HitMap::entries` is no longer test-only; the lab's `src/theme.rs`, `src/geom.rs`, `src/hitmap.rs` are one-line re-exports, so no other import changed; run checks with `--workspace` (wensdev BACKLOG T2; the overlay stack is deferred until overlays really nest)
- fix: the status bar's taskbar (one button per desk window) no longer shows in gallery mode; it belongs to desk mode only; `the_gallery_bar_has_no_taskbar` and the two tests it used to widen around now run at a normal width (BACKLOG L2)
- feat: command palette (`src/palette.rs`) and a gallery page (`ctrl-p` anywhere in tile, desk or gallery, or `p` / its button on the page): fuzzy-filters the status-bar menu's registry (mode switches, `Layout…` in tile, `New window`/`Tile windows`/`Cascade windows` in desk, `Quit`) by a case-insensitive subsequence match, matched letters highlighted, contiguous/earlier matches first; `↑↓` move the highlighted row, skipping disabled ones; `↵` or a click runs it and closes; the query is edited with `←→` Home/End `ctrl-a/e` Backspace/Delete `ctrl-u` `ctrl-w` (no selection, clipboard or undo, a deliberate gap against `ui.text-editing`); Esc clears a non-empty query first, closes on the next press; a click outside closes without running anything; not available on mobile. `scripts/pty/s11.json`
- feat: table (`src/table.rs`) and a gallery table page: a header + 6 CJK-aware rows drawn with the built-in `Table`; the row cursor moves with `↑↓` `PgUp`/`PgDn` `Home`/`End` or a click, sticky in a scrolling view; a header click or `s`/`S` sorts by that column (ascending, then a second click/`S` reverses) and resets the cursor to the top; a cell too narrow for its text cuts to `…`; too narrow for every column hides the lowest-priority ones first, the first column never dropped. `scripts/pty/s10.json`
- feat: tooltip (`src/tooltip.rs`) and a gallery tooltip page: hovering a row for ~500 ms shows a one-line popup directly under it (flipped above when there is no room, clamped into the screen); it never takes focus and is never in the hit map, so it never blocks a click. Moving off, any key, a click, or a resize hides it; dwelling again re-arms it. With the keyboard, the row with the page's own cursor shows its tip in the status line instead of a popup. A row whose own text is too long for its width cuts to `…`; its tip (popup or status line) is always the full text. `scripts/pty/s9.json`
- feat: breadcrumb (`src/breadcrumb.rs`) and a gallery breadcrumb page: the path of the sidebar tree's focused node (a deeper CJK-named node added to the demo tree); every ancestor is a link that focuses it in the tree, the current node is bold and not a link; `⌫` goes up one level (hint shown only below a root); too narrow, the first and last segments stay and the middle folds into `…`, narrower still only `… › current` (cut to fit); `…` opens a dropdown of the folded segments, a second click closes it; lab BACKLOG L1 "Closed by" now names `948a0c8`; `scripts/pty/s8.json` drives the three new pages in a real pty
- feat: checkbox / radio / toggle (`src/choice.rs`) and a gallery form page: `[x]` checkboxes under a tri-state `[-]` "all" parent (`[ ]`/`[-]` → all checked, `[x]` → all cleared), a one-row radio group (Space cycles, `←` `→` pick, click an option), an `[on ]`/`[off]` switch, a disabled row that is muted, skipped by the cursor and not clickable; Space and `↵` advance any row (`ui.space-cycles`), a click focuses and advances; radio options that do not fit whole are replaced by `…`; the hint names what Space does
- feat: tabs (`src/tabs.rs`) and a gallery tabs page: seven tabs with CJK titles, `←` `→` (aliases `[` `]`) clamped at the ends, `1`–`7` jump, click a tab; when the titles overflow, the row scrolls between clickable `‹` `›` markers (= previous / next tab), the active tab is always whole and in view, and the first shown tab only moves when the active one would leave the view; the active tab is the page cursor only while the page has focus; hints show only the valid direction
- feat: `ctrl-x` dismisses the newest toast — the keyboard path contracts C5 requires, since toasts never take focus; its hint shows only while a toast is up; ctrl-x never reaches tile's `x` (close pane)
- feat: the status bar's mode tabs and taskbar stop short of the priority-0 hints, so `q quit` / `esc` stay visible with a full taskbar; zero-width bar buttons no longer advance the cursor; `scripts/pty/s7.json` (gallery at 120×40: hint click, toast stack and expiry, job spinner → gauge → pause → cancel → done, 70 columns); BACKLOG L2 (gallery shows the desk taskbar)
- feat: progress / spinner (`src/progress.rs`) and a gallery page with a demo job (`↵` start / pause / resume, `x` cancel, or its buttons): braille spinner while the size is unknown (no fake bar), then a built-in `Gauge` with a percentage label that drops below 10 columns; frames come from the tick count; paused and cancelled jobs stop ticking and keep a muted bar; cancel is muted and unclickable when not valid; the job runs off-page and raises one toast when done
- feat: toast (`src/toast.rs`) and a gallery toast page (`i` / `w` / `e` or its buttons): bottom-right stack above the status bar, newest in the corner, at most 3 (an error outlives older notices), info 3 s / warning 5 s / error until clicked, pointing pauses the countdown, level glyph readable without color, wrap to 2 lines with `…`; drawn above content and below overlays, never focused; not drawn and not counting down in the mobile view
- feat: key-hint bar (`src/hints.rs`): the status bar's hints are derived from state (mode, overlay, drag, focused window, gallery page) instead of fixed strings; a narrow bar drops whole hints by priority (`q quit` / `esc` last); clicking a hint sends its key, ctrl included, even over a modal; a result message shows on the left until the next key or click; README skill-reference table fixed (stray blank line split it)
- fix: keys on a zero-item bottom sheet no longer panic; Up/Down/j/k and Enter do nothing there (L1)

### 2026-12-09

- test: every Acceptance item of the seven earlier tui-components specs now has a test (bottom sheet scrim/scroll/danger/empty, taskbar menu, exact undo, pull indicator, dialog Esc/outside/20×6/button centers, context-menu keys, every preset at several sizes, reveal ticks, short drag, strip-closing tap, delete drops the reveal); 82 tests
- feat: `gallery` mode (F4, `cargo run -- gallery`): one page per Specified `tui-components` spec in a sidebar (`src/sidebar.rs`, sidebar-nav: rail, divider and section drag, ctrl-b) whose second section is a toggle tree (`src/tree.rs`, toggle-tree: flatten model, rollup, glyph vs label clicks, reload by id); the menu-dropdown page adds a `MenuAnchor::Below` dropdown that flips above its trigger and closes on a second click; the modal-dialog page adds a scrolling info dialog (`Overlay::Info`); sidebar prefs round-trip as text (no file). Mobile view treats gallery mode like tile. Tests for every sidebar-nav and toggle-tree Acceptance item and the new menu/dialog items; `scripts/pty/s6.json`
- docs: code comments cite `wens-dev-principles` 2.0.0 IDs (`ui.focus-visible`, `ui.sticky-cursor`, `ui.overflow-scrolls`, `ui.toggle-close`, `ui.pure-render`) instead of the retired `ui <n>` numbers
- docs!: adopt repo-guides 3.1.0, profile `dev` (from the frozen repo-docs): `CONTEXT.md` gains the `Guide:` line; new `AGENTS.md` from the instructions v4 template pins every MUST conduct rule of core and `dev` plus two repo rules (fix the skill when the lab disagrees; Termux check for mobile changes); `CLAUDE.md` is `@AGENTS.md`

### 2026-11-21

- docs: lay down the repo-docs skeleton (`docs/reference/glossary.md` linking the `tui-components`
  skill's vocabulary, `adr/`, `spec/`, `plan/`, `debug/`, `audit/`, `memo/` index stubs, empty
  `docs/plan/BACKLOG.md`); `CONTEXT.md` rewritten as the folder-table index with a `Profile: dev`
  line and repointed to the plan/findings now frozen in `wensdev`; `.gitignore` narrowed to
  `docs/tmp/*-scratch/`; README Modes table's broken `mobile` row fixed.

### 2026-10-14

- docs: publish to GitHub (superyngo/wens-tui-lab); README links each mode to its tui-components skill specs.
- feat(mobile): finger-sized tap targets, at least 2 rows × 5 columns everywhere. The app bar
  (title + rule), tab bar (icon over label) and snackbar are 2 rows tall; `‹` `⋮` `⋯` are 5 columns
  wide; bottom sheet grabber, items and Cancel are 2 rows, and the half detent is 2/3 of the
  height. A new test walks the hit map at 43×39 and 43×21.
- feat: mobile view for phone terminals (Termux first). It turns on at ≤ 64 columns, or with
  `mobile` / F3. App bar with back and overflow, bottom tab bar, 2-row list rows with a ` ⋯ ` button
  that reveals swipe actions (a real drag also works with a desktop mouse), bottom sheet with scrim
  and a grabber detent, FAB, snackbar with undo instead of a confirm dialog, damped wheel scrolling,
  and pull-to-refresh on overscroll. The pty driver gains `tap`, `wheel` and `resize` steps; `s5`
  runs at 43×39 then 43×21.

### 2026-10-13

- feat: desktop mode. Overlapping windows in z-order (click raises), title-bar move and edge or corner
  resize as drag sessions snapping to a hidden 12×6 grid that shows while dragging, edge snap to
  left/right half or maximize with a preview, minimize/maximize/close buttons, a taskbar, keyboard
  move/resize, and right-click menus for window/desktop/taskbar targets.
- feat: tiling workspace mode. Adds a split tree with draggable dividers (Esc cancels a drag), a Layout dialog with
  six presets and a live preview, split/close-pane actions, a destructive close confirm, and right-click
  context menus per target (pane, divider, status bar). Shared modules: hit map, geometry, theme
  roles, menu, dialog frame.
