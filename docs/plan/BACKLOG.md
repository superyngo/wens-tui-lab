# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| L2 | 2026-12-10 | 2026-12-10 | P3 | Gallery mode's status bar shows the desk taskbar (one button per desk window), crowding the key hints; it belongs to desk mode only | `src/ui.rs` `render_bar`: the `else` branch of `if app.mode == Mode::Tile` also runs for `Mode::Gallery`; `scripts/pty/s7.json` shots | S | Bug protocol: report, approval before the fix; then gallery's bar has no taskbar and a test says so |

## Pending verification

Landed, but the check needs a platform or pipeline not available locally.

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|
| Mobile view in gallery mode: F4 then a narrow screen shows the Panes tab active and the pane list (gallery is treated like tile; tile and desk paths unchanged) | `dd4f2a3` (`src/mobile.rs` `items`, tab bar style) | The owner checks on Termux | Revert the `Mode::Gallery` arms in `src/mobile.rs` to leave mobile untouched and hide gallery below 65 columns |

## Awaiting external

Blocked on a person or third party. **Not counted as open** — no amount of local work closes it.

| Item | Blocked on | Ready when |
|---|---|---|

None.

## Watching

Known, deliberately not scheduled — each with the reason it is not a defect *yet*, the **trigger**
that would promote it to Open, and the date it was last re-read.

| Item | Why not now | Trigger | Re-read |
|---|---|---|---|
| pyte shows orphan `?` continuation cells after a wide-glyph title or row is partly overwritten | Confirmed emulator artifact (real terminals and `TestBackend` are clean); recorded in skill contracts C10 | A real-terminal pty harness becomes available | 2026-11-21 |

## Done

| ID | Finding | Closed by |
|---|---|---|
| L1 | Zero-item bottom sheet panicked on Up/Down/j/k (`% 0`, usize underflow) and Enter (`items[0]`); reproduced by a test (panic at `src/mobile.rs:683`), not reachable from the app's own sheets | fix commit of 2026-12-10: guards in `mobile_key` sheet branch; test `empty_sheet_keys_are_no_ops` |
