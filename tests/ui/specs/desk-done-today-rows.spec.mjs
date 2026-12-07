// Done today's rows each on a line of their own (#1505, #1499 finding L2): a row that moves to make room glides there
// (board_motion.js flipPlay), but not while Cue's window is hidden. There the page's clock stands still, so a glide
// begun then stayed on its first frame: the row drawn back where it was, over the row that had just come in (seen in
// the e2e run, whose window is hidden all along).
import { test, expect, openDesk } from "./cue.mjs";

/** The window hidden, as Cue's is when it's put away (and the e2e run's always is): the page says so, and its clock
 *  stands still, so an animation begun now stays on its first frame. */
const hideWindow = (page) => page.evaluate(() => {
  for (const [k, v] of [["visibilityState", "hidden"], ["hidden", true]]) Object.defineProperty(document, k, { configurable: true, get: () => v });
  const animate = Element.prototype.animate;
  Element.prototype.animate = function (...a) { const x = animate.apply(this, a); x.pause(); return x; };
});
/** Only d7 done today, then d8 done as well: the newest first, so d7 moves down a row to make room. */
const oneDone = (cue) => cue.change((st) => {
  for (const i of st.desk.projects.flatMap((d) => d.items)) if (i.state === "done") i.done_at = i.updated = "2020-01-01T00:00:00Z";
  const now = Math.floor(Date.now() / 1000);
  Object.assign(st.desk.projects.flatMap((d) => d.items).find((i) => i.id === "d7"), { done_at: now, updated: now, title: "Header jumps" });
});
const secondDone = (cue) => cue.change((st) => {
  const now = Math.floor(Date.now() / 1000) + 5;
  Object.assign(st.desk.projects.flatMap((d) => d.items).find((i) => i.id === "d8"), { done_at: now, updated: now, title: "Footer gap" });
});
/** Done today's rows where they're drawn: [id, top, bottom], and the ids of any drawn over another. */
const doneRows = (page) => page.locator('[data-dkn-list="done"] .dkn-nx').evaluateAll((els) => {
  const rows = els.map((e) => { const b = e.getBoundingClientRect(); return [e.dataset.deskItem, b.top, b.bottom]; });
  return { ids: rows.map((r) => r[0]), over: rows.filter((r, k) => rows.some((o, j) => j !== k && r[1] < o[2] - 1 && o[1] < r[2] - 1)).map((r) => r[0]) };
});

test("Done today: a row that comes in while the window is hidden takes its own line, the one under it already in place", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1100, height: 702 });
  await cue.open("desk");
  await openDesk(page);
  await oneDone(cue);
  await expect(page.locator('[data-dkn-list="done"] .dkn-nx')).toHaveCount(1);
  await hideWindow(page);
  await secondDone(cue);
  await expect(page.locator('[data-dkn-list="done"] .dkn-nx')).toHaveCount(2);
  await page.locator(".dkn-low").screenshot({ path: test.info().outputPath("done-today-hidden.png") });
  expect(await doneRows(page)).toEqual({ ids: ["d8", "d7"], over: [] });
  // Nothing left gliding to finish when the window shows again.
  expect(await page.locator('[data-dkn-list="done"] .dkn-nx').evaluateAll((els) => els.flatMap((e) => e.getAnimations()).length)).toBe(0);
});

test("Done today: with the window in sight, the row under a new one still glides down to make room", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1100, height: 702 });
  await cue.open("desk");
  await openDesk(page);
  await oneDone(cue);
  await expect(page.locator('[data-dkn-list="done"] .dkn-nx')).toHaveCount(1);
  // Which Done today rows were set gliding.
  await page.evaluate(() => {
    const animate = Element.prototype.animate;
    window.glided = [];
    Element.prototype.animate = function (...a) { if (this.closest?.('[data-dkn-list="done"]')) glided.push(this.dataset.deskItem); return animate.apply(this, a); };
  });
  await secondDone(cue);
  await expect(page.locator('[data-dkn-list="done"] .dkn-nx')).toHaveCount(2);
  // d7 glides down from where it was; once there, each row on its own line.
  expect(await page.evaluate(() => glided)).toEqual(["d7"]);
  await expect.poll(async () => (await doneRows(page)).over).toEqual([]);
  expect((await doneRows(page)).ids).toEqual(["d8", "d7"]);
});
