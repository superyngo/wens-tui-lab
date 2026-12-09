# Backlog
Status: In progress

The one living record of open work. Rows move to Done with the commit that closed them and are
never deleted. Evidence is file + symbol, never a line number. `Verified` is the date the row was
last checked against the tree — not when it was opened.

## Open

| ID | Opened | Verified | Pri | Finding | Evidence | Effort | Acceptance |
|---|---|---|---|---|---|---|---|
| L1 | 2026-12-09 | 2026-12-09 | P3 | Possible panic: with a zero-item bottom sheet open, Up/Down/j/k compute `% n` with n = 0 and Enter indexes `items[0]` (read, not yet reproduced) | `src/mobile.rs` `mobile_key` (sheet branch); reachable via `open_sheet(title, vec![])` | S | Bug protocol: reproduce, report, approval before the fix; then a test that drives keys on an empty sheet |

## Pending verification

Landed, but the check needs a platform or pipeline not available locally.

| Item | Closed by | Verifies when | Fallback |
|---|---|---|---|
| Mobile view in gallery mode: F4 then a narrow screen shows the Panes tab active and the pane list (gallery is treated like tile; tile and desk paths unchanged) | the gallery-mode commit of 2026-12-09 (`src/mobile.rs` `items`, tab bar style) | The owner checks on Termux | Revert the `Mode::Gallery` arms in `src/mobile.rs` to leave mobile untouched and hide gallery below 65 columns |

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
