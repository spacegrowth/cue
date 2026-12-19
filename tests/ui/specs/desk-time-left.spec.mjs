// The Desk's time left (#1748, option A of #1744; #1756): at the top right of each item's row in Items and of the
// Items card, on one line, always how much longer: a range within its usual time, "~N min left" once past it (Cue
// works it out again from the step it's on, desk/hub/core/time_left.rs), "~N min to installed" after its DONE.
// Never on the session rows, never "running long". The time and the strip are one row: the strip, then the time
// right after it, at the row's far right.
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

/** The cue Desk changed by `fn(desk)`. */
const patchDesk = (cue, fn) => cue.change((st, src) => { (0, eval)(`(${src})`)(st.desk.projects.find((x) => x.project === "cue")); }, fn.toString());

test("time left is one line at the top right, always how much longer: a range, a re-estimate past its usual time, to installed; the Items card too, the session rows not (#1756)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  // As Cue sends them: d5 a bug within its usual time (a range); d3 a feature two hours in, past its usual time, worked
  // out again from its step (about 15 minutes); d4 said DONE and is on main, waiting to install.
  await patchDesk(cue, (d) => {
    const at = Date.UTC(2026, 10, 6, 17, 0, 0), m = 60_000;
    d.left = { d5: { look: "range", lo_at: at + 6.4 * m, hi_at: at + 43 * m }, d3: { look: "about", at: at + 15 * m }, d4: { look: "after", at: at + 25 * m } };
    Object.assign(d.items.find((i) => i.id === "d4"), { state: "finishing", after: null, finish: { step: "queued", commit: "abc9999", at: at - 5 * m } });
  });
  const corner = (id) => page.locator(`.dkn-items [data-desk-item="${id}"] .dkn-tl`);
  await expect(corner("d5")).toHaveText("6–45 min left");
  await expect(corner("d3")).toHaveText("~15 min left");
  await expect(corner("d4")).toHaveText("~25 min to installed");
  await expect(page.locator(".dkn-items .dkn-tl-all")).toHaveText("All in by ~5:43pm");
  await expect(page.locator(".dkn-items")).not.toContainText("Running long");
  // Items only: the session rows keep their full width for their names.
  await expect(page.locator(".dkn-side .dkn-tl")).toHaveCount(0);
  // Each is one line: as tall as one line of its text, at its row's top right.
  for (const el of [corner("d5"), corner("d3"), corner("d4"), page.locator(".dkn-items .dkn-tl-all")]) {
    const { h, lh } = await el.evaluate((e) => ({ h: e.getBoundingClientRect().height, lh: parseFloat(getComputedStyle(e).lineHeight) }));
    expect(h).toBeLessThan(lh * 1.5);
  }
  // One row at the row's top right: the strip, then the time right after it at the far right (no line of its own, no
  // gap between them), level with the title.
  for (const id of ["d5", "d3", "d4"]) {
    const box = (sel) => page.locator(`.dkn-items [data-desk-item="${id}"] ${sel}`).boundingBox();
    const [tl, ks, pl, tt] = await Promise.all([corner(id).boundingBox(), box(".dkn-ks"), box(".dkn-pl"), box(".dkn-tt")]);
    expect(Math.abs(tl.x + tl.width - (pl.x + pl.width)), "the time ends at the far right").toBeLessThanOrEqual(1);
    expect(tl.x - (ks.x + ks.width), "the time sits right after the strip").toBeGreaterThanOrEqual(8);
    expect(tl.x - (ks.x + ks.width)).toBeLessThanOrEqual(12);
    expect(ks.y, "the strip's bar is on the time's line").toBeGreaterThan(tl.y);
    expect(ks.y).toBeLessThan(tl.y + tl.height);
    expect(Math.abs(tl.y - tt.y), "level with the title").toBeLessThanOrEqual(3);
    expect(pl.height, "nothing under it but the strip's own times").toBeLessThanOrEqual(tl.height + 12);
  }
  const r = compareShot("desk-time-left", await page.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline).not.toBe("missing");
  expect(r.differ, "desk-time-left: pixels that differ from baseline/desk-time-left.png").toBe(0);
});
