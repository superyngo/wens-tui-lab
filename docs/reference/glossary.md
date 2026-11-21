# Glossary

Shared vocabulary (State / Geometry / Render / Input, frame hit map, overlay stack, drag
session, touch input) follows the `tui-components` skill — see
[SKILL.md §The doctrine](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/SKILL.md)
and [references/contracts.md](https://github.com/superyngo/wensdev/blob/main/skills/tui-components/references/contracts.md).
When a term here and the skill disagree, fix the skill, not this file.

Demo-specific terms only:

**Tile mode**:
The default `Mode` (`cargo run`, F1, or no CLI argument): a split-tree workspace with draggable
dividers and a Layout-dialog preset picker.
_Avoid_: Tiling mode, workspace mode.

**Desk mode**:
The `Mode` selected with `cargo run -- desk` or F2: free-floating, z-ordered windows with
title-bar drag, edge/corner resize, snap grid, and a taskbar.
_Avoid_: Desktop mode, window mode.

**Mobile mode**:
The phone-terminal shell, forced with `cargo run -- mobile` or F3, auto-enabled at <= 64 columns.
Wraps the same tile/desk panes in an app bar, bottom tab bar, bottom sheet, and FAB; every tap
target is at least 2 rows x 5 columns. See `src/mobile.rs` and the skill's
`mobile-shell.md`/`bottom-sheet.md`/`swipe-actions.md` specs.
_Avoid_: Phone mode, portrait mode.
