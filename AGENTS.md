<!-- repo-guides template instructions v4 @3.1.0 -->
# AGENTS — wens-tui-lab

Start at [CONTEXT.md](CONTEXT.md). Guide: repo-guides 3.1.0, Profile: dev.
Follow the conduct of that profile (`repo-guides` skill, references/profiles/dev.md).

## Pinned MUST rules

- `conduct.record-now` — write findings, decisions, follow-ups to their file in the same turn.
- `conduct.align-first` — state facts and unknowns; confirm understanding before execution (pure questions exempt).
- `conduct.approve-change` — every change waits for explicit approval; an approved plan covers only its listed steps.
- `conduct.scratch-not-evidence` — committed docs never cite gitignored scratch.
- `conduct.no-destroy` — no permanent deletion unless the owner names it; trash or archive.
- `conduct.verify-real` — claim done only after checking the real result, not an exit code.
- `conduct.no-secrets` — no secret written or printed; never guess one; ask the owner.
- `conduct.backup-outside-git` — back up anything git does not track before changing it.
- `conduct.task-commit` — each task ends with its changelog entry, docs, and one commit before the next.
- `conduct.service-inbox` — if the repo has or reads a service inbox, triage it at session start, before other work.
- `dev.plan-before-code` — before writing code, present the plan (files, approach, checks) and wait for approval.
- `dev.bugfix-report` — a bug fix starts with a diagnosis report that ends the turn and waits for approval; no fix is exempt.

## This repo

- The lab proves the `tui-components` skill on real code: when a pattern here and the skill disagree, fix the skill (wensdev `skills/tui-components`) in the same piece of work.
- Mobile-view changes are verified on a Termux device by the owner; until then they wait in [BACKLOG](docs/plan/BACKLOG.md) §Pending verification.
