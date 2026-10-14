# CONTEXT

`wens-tui-lab` is a demo with no real functionality. Its job is to prove the `tui-components` skill
(`~/repos/wensdev/skills/tui-components`) on real code. When a pattern here and the skill disagree,
fix the skill.

- Terms follow the skill: State / Geometry / Render / Input, frame hit map, overlay, drag session.
- Plan and findings: `~/repos/wensdev/docs/tmp/claude-scratch/tui-demo-plan.md` (scratch).
- Status: stage a+b (skeleton, tiling), stage c (desktop windows) and stage d (mobile view) done.
- Mobile view targets Termux: tap = press+release, swipe = wheel burst, no drag/right-click/long-press
  (skill contracts C12). Tap targets are at least 2 rows × 5 cols. Verified on a Termux device by the user (2026-10-14).
- Remote: github.com/superyngo/wens-tui-lab (public, no CI/release workflow).
