# CONTEXT

`wens-tui-lab` is a demo with no real functionality. Its job is to prove the `tui-components` skill
(`~/repos/wensdev/skills/tui-components`) on real code. When a pattern here and the skill disagree,
fix the skill.

Guide: repo-guides 5.11.0
Profile: dev
VCS: git

- Terms follow the skill: State / Geometry / Render / Input, frame hit map, overlay, drag session
  — see [`docs/reference/glossary.md`](docs/reference/glossary.md).
- Plan and findings: `wensdev`
  [docs/plan/2026-10-13-tui-demo.md](https://github.com/superyngo/wensdev/blob/main/docs/plan/2026-10-13-tui-demo.md)
  (Shipped 2026-10-14) and
  [docs/audit/2026-10-13-tui-demo-mobile-view-evaluation.md](https://github.com/superyngo/wensdev/blob/main/docs/audit/2026-10-13-tui-demo-mobile-view-evaluation.md)
  (Resolved 2026-10-14).
- Status: stage a+b (skeleton, tiling), stage c (desktop windows), stage d (mobile view) and
  stage e (2-row touch targets) done; gallery mode (sidebar-nav, toggle-tree) added 2026-12-09;
  key-hint bar, toast, progress/spinner, tabs, choice controls, breadcrumb, tooltip, table, command palette 2026-12-10.
- Cargo workspace (2026-12-10, wensdev BACKLOG T2): the binary is the root package;
  `crates/wens-tui-kit` (`publish = false`) holds theme roles, frame hit map and popup geometry.
  Overlays stay one `Option<Overlay>` slot in `src/app.rs` until nesting is real. Checks run with `--workspace`.
- Mobile view targets Termux: tap = press+release, swipe = wheel burst, no drag/right-click/long-press
  (skill contracts C12). Tap targets are at least 2 rows × 5 cols. Verified on a Termux device by the user (2026-10-14).
- Remote: github.com/superyngo/wens-tui-lab (public, no CI/release workflow).

| Folder | Holds | Canonical? | Lifecycle |
|---|---|---|---|
| [`docs/reference/`](docs/reference/README.md) | Current behavior: glossary | Yes — the only source of truth | Kept in sync with the code |
| [`docs/adr/`](docs/adr/README.md) | Decisions that were expensive to reach and would be expensive to reverse | No — historical | Never edited; superseded by a new ADR |
| [`docs/spec/`](docs/spec/README.md) | Design records written before implementation | No — historical | Frozen once approved; only `Status:` changes |
| [`docs/plan/`](docs/plan/README.md) | Task-by-task implementation plans derived from a spec | No — historical | Frozen once shipped; only `Status:` changes |
| [`docs/plan/BACKLOG.md`](docs/plan/BACKLOG.md) | The one living tracker of open work | No — live state | Never frozen while anything is open |
| [`docs/debug/`](docs/debug/README.md) | Handoff notes from investigations, with repro scripts | No — historical | Frozen once resolved; only `Status:` changes |
| [`docs/audit/`](docs/audit/README.md) | Point-in-time sweeps for bugs, dead code, inconsistency, plus assessment / verification runs | No — historical | Frozen once findings are addressed; only `Status:` changes |
| [`docs/memo/`](docs/memo/README.md) | The human's notes: ideas still forming, loose thinking, background | No — not evidence of behavior | Free-form; edited by people, by agents only on request |
| `docs/tmp/` | Scratch; `<agent>-scratch/` is gitignored | No | Swept at each release: promoted, archived to `tmp/archive/YYYY-MM.tar.gz`, or trashed |

## Skills

### Development skills

| Skill | Checked against | Date | Covers here |
|---|---|---|---|
| `tui-components` | unknown | — | Every pattern the lab shows |

## Reading order

1. [`docs/reference/glossary.md`](docs/reference/glossary.md) — the vocabulary every other file uses.
2. [`docs/reference/README.md`](docs/reference/README.md) — the subsystem map.
3. [`docs/adr/README.md`](docs/adr/README.md) — why the shape is what it is.
4. `CHANGELOG.md` — what changed recently.
5. [`docs/plan/BACKLOG.md`](docs/plan/BACKLOG.md) — what is still open.
