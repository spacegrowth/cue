# Rows drawn over each other in Done today (#1505, #1499 finding L2)

**Cause.** When the Desk redraws, rows that moved glide from where they were (`ui/board_motion.js` `flipPlay`). With
Cue's window hidden, the page's clock stands still, so a glide begun then stays on its first frame: the row that made
room is drawn back in its old place, over the row that just came in. The e2e run's window is hidden the whole time,
so every move it photographed looked like this (Done today, and "Not on main yet" over the first row in Items).
Measured in the real app: both rows at the same top, the lower one holding a paused `translate(0, -59px)` glide.

**Fix.** No glide while the window is hidden; rows go straight to their places. In sight they glide as before.

**Pictures.**
- `before-real-app.png`: the e2e journey (`tests/e2e/journeys/desk-try-preview.test.js`, path f) before the fix.
- `before-spec.png`, `after-spec.png`: `tests/ui/specs/desk-done-today-rows.spec.mjs`, hidden window, before and after.
