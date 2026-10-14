# Changelog

## [Unreleased]

### 2026-10-14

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
