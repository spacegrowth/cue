---
name: cue-ui-tests
description: How Cue's window is tested and looked at without the real app - Playwright specs on the fake bridge, scenarios, screenshots against baselines, and a throwaway spec to see a screen. Use before writing or running a UI spec, taking a screenshot of a Cue screen, or changing anything under ui/.
---

# Cue UI tests

The window (`ui/`) runs in headless Chromium on a fake bridge, served from the repo. No real Cue, no screen access.

## Run
- Everything: `tests/run.sh ui` (node tests, then every spec). Needs `npm ci` once.
- Some specs: `npx playwright test -c tests/ui/playwright.config.mjs <spec names…> -g "<test title>"` from the repo top.
- Only what your change touches: `tests/run.sh card --list` says which specs, `tests/run.sh card` runs them (map: `tests/card-tests.map`).
- The port is the checkout's own (hash of its path), so two copies can run at once. Set `CUE_UI_PORT=<n>` only if it clashes.
- Two browsers at a time (`CUE_UI_WORKERS`); don't raise it, many browsers next to a build stall the Mac.
- On a Desk whose Tests setting is None, Cue stops any test command: don't retry it, carry on.

## Pieces (read these, not the whole tree)
- `tests/ui/specs/cue.mjs`: the `cue` fixture. `cue.open("<scenario>", { frozen })`, `cue.calls(cmd)`, `cue.called(cmd, args)`,
  `cue.override(cmd, fn)`, `cue.emit(name, payload)`, `cue.change(fn)`; helpers `openDesk(page)`, `deskPick`, `deskShowPanel`,
  `deskShowStrip`, `onScreen`, `boxNow`. Every test fails on a page error, a console error or an unknown bridge command.
- `tests/ui/scenarios/<name>.json`: the whole window state, one snapshot. `README.md` there lists them; `desk.json` is the Desk.
- `tests/ui/fakes/*.js`: the fake bridge's answers per area (desk, chat, loops, settings…). A new command needs a fake here.
- `tests/ui/specs/shots.mjs` + `screens.spec.mjs`: screenshots compared with `tests/ui/baseline/<name>.png`; the shot lands in
  `tests/ui/shots/<name>.png`, a mismatch in `<name>.diff.png`. `CUE_UI_BASELINE=1` rewrites baselines: only after looking at each shot.
- Clock fixed (`specs/clock.mjs`), UTC, en-US, light, 1280x800 unless a test resizes.

## See a screen
Find the spec that already opens it (`grep -l "<selector or words>" tests/ui/specs/*.mjs`) and copy its opening lines into a
throwaway `tests/ui/specs/zz-<item>.spec.mjs`:

```js
import { test, openDesk } from "./cue.mjs";
test("zz look", async ({ cue, page }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await page.screenshot({ path: process.env.OUT + "/look.png" });
});
```
Run it with `OUT=<your scratchpad>` and open the PNG once. The name must start with `zz-`: git ignores
`tests/ui/specs/zz-*` and `tests/ui/scenarios/zz-*` (.gitignore), so a throwaway spec or scenario is never committed and
one left behind never holds your item from landing. Don't ask to delete it and don't wait on that: leave it, it's ignored.
Never `git add -f` a zz file, and never give a throwaway another name.

## Gotchas
- A spec reading an element right after a click can catch a redraw; use the fixture's `onScreen`/`boxNow`, not raw `evaluate`.
- `node --check ui/<file>.js` after editing a script. WebKit (the real window) silently skips a script whose top-level name
  another script already declares: give helpers unique names.
- The checkout may hold other sessions' half-done UI edits: a failing spec in a file you didn't touch may be theirs (`git diff <file>`).
- zsh: quote globs, `grep -rn x --include='*.js' ui`.
