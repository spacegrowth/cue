// The Desk's time left (#1748, option A of #1744; #1756): at the top right of each item's row in Items and of the
// Items card, on one line, always how much longer: a range within its usual time, "~N min left" once past it (Cue
// works it out again from the step it's on, desk/hub/core/time_left.rs), "~N min to installed" after its DONE.
// Never on the session rows, never "running long". The time and the strip are one row: the strip in the column
// every row's strip has, then the time at the row's far right.
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

/** The cue Desk changed by `fn(desk)`. */
const patchDesk = (cue, fn) => cue.change((st, src) => { (0, eval)(`(${src})`)(st.desk.projects.find((x) => x.project === "cue")); }, fn.toString());
/** No caret from the start, as screens.spec.mjs: the lead's box focused just before the shot can keep the caret it
 *  painted, even under the screenshot's own caret: "hide" (#1792: a 1px line at its start in some runs). */
const noCaret = (page) => page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });

test("time left is one line at the top right, always how much longer: a range, a re-estimate past its usual time, to installed; the Items card too, the session rows not (#1756)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  await cue.open("desk", { frozen: true });
  await noCaret(page);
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
    const { h, lh } = await el.evaluate((e) => { const cs = getComputedStyle(e); return { h: e.getBoundingClientRect().height - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom), lh: parseFloat(cs.lineHeight) }; });
    expect(h).toBeLessThan(lh * 1.5);
  }
  // One row at the row's top right: the strip in its column, then the time at the far right (no line of its own),
  // level with the title.
  for (const id of ["d5", "d3", "d4"]) {
    const box = (sel) => page.locator(`.dkn-items [data-desk-item="${id}"] ${sel}`).boundingBox();
    const [tl, ks, pl, tt] = await Promise.all([corner(id).boundingBox(), box(".dkn-ks"), box(".dkn-pl"), box(".dkn-tt")]);
    const edge = await page.locator(`.dkn-items [data-desk-item="${id}"]`).evaluate((e) => e.getBoundingClientRect().right - parseFloat(getComputedStyle(e).paddingRight));
    expect(Math.abs(tl.x + tl.width - edge), "the time ends at the row's right edge, whatever the strip's length").toBeLessThanOrEqual(1);
    const more = await box(".dkn-rwrap");
    if (more) {
      expect(Math.abs(more.x + more.width - edge), "the ⋯ is in the same column, ending at the same edge").toBeLessThanOrEqual(1);
      expect(more.y, "the ⋯ is under the time").toBeGreaterThanOrEqual(tl.y + tl.height);
    }
    expect(tl.x - (ks.x + ks.width), "the time is after the strip, which keeps its own column, and never runs into it").toBeGreaterThanOrEqual(8);
    expect(ks.y, "the strip's bar is on the time's line").toBeGreaterThan(tl.y);
    expect(ks.y).toBeLessThan(tl.y + tl.height);
    expect(Math.abs(tl.y - tt.y), "level with the title").toBeLessThanOrEqual(3);
    expect(pl.height, "nothing under it but the strip's own times").toBeLessThanOrEqual(tl.height + 12);
  }
  // The Desk's line is at the card's bottom right, on the "↓ N more" line, not in the header.
  await expect(page.locator(".dkn-ih .dkn-tl-all")).toHaveCount(0);
  const foot = await page.evaluate(() => {
    const card = document.querySelector(".dkn-items .dkn-card").getBoundingClientRect(), all = document.querySelector(".dkn-items .dkn-tl-all"), more = all.previousElementSibling;
    const range = document.createRange(); range.selectNodeContents(all);
    const [a, m, w] = [all, more, range].map((x) => x.getBoundingClientRect());
    return { moreShows: !more.hidden && more.matches(".dkn-more"), sameLine: Math.abs(a.bottom - m.bottom), toRight: card.right - w.right, toBottom: card.bottom - a.bottom };
  });
  expect(foot.moreShows, "the list has more rows than fit here").toBe(true);
  expect(foot.sameLine).toBeLessThanOrEqual(1);
  expect(foot.toRight).toBeGreaterThanOrEqual(8);
  expect(foot.toRight).toBeLessThanOrEqual(20);
  expect(foot.toBottom).toBeLessThanOrEqual(2);
  // The picture has a row's ⋯ in view: it shows at the row under the pointer.
  await expect(page.locator('.dkn-items [data-desk-item="d3"] .dkn-rwrap')).toHaveCount(1);
  await page.locator('.dkn-items [data-desk-item="d3"] .dkn-sub').hover();
  await expect(page.locator('.dkn-items [data-desk-item="d3"] .dkn-rwrap')).toHaveCSS("opacity", "1");
  // Up next's "All 2 in the queue →" comes once Cue's full list has loaded (desk/all.js allItemsFetch): the picture is
  // taken after it, or it has the line one run and not the next.
  await expect(page.locator('[data-desk-all-open="next"]')).toHaveText("All 2 in the queue →");
  const r = compareShot("desk-time-left", await page.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline).not.toBe("missing");
  expect(r.differ, "desk-time-left: pixels that differ from baseline/desk-time-left.png").toBe(0);
});

test("the strip sits in the same place on every row: Asking you, Working, Landing, Paused, Ready to check (#1756)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 1500 });
  await cue.open("desk", { frozen: true });
  await noCaret(page);
  await openDesk(page);
  // One item in each band: d1 asks, d3 works (with a time left), d4 said DONE and lands, a copy of d5 is paused, d2 is
  // ready to check.
  await patchDesk(cue, (d) => {
    const at = Date.UTC(2026, 10, 6, 17, 0, 0), m = 60_000;
    d.left = { d3: { look: "about", at: at + 15 * m }, d4: { look: "after", at: at + 25 * m } };
    Object.assign(d.items.find((i) => i.id === "d4"), { state: "finishing", after: null, finish: { step: "queued", commit: "abc9999", at: at - 5 * m } });
    Object.assign(d.items.find((i) => i.id === "d5"), { state: "paused", paused: [Math.floor(at / 1000), "You paused it"] });
    d.awake = "#d4 lands";
  });
  // The header is Items, the Add an item box, Away and Pause: no "Mac kept awake", no "All in by". With every row in
  // view there's no "↓ N more", and the Desk's line sits at the card's bottom right on its own.
  await expect(page.locator(".dkn-ih")).not.toContainText("Mac kept awake");
  await expect(page.locator(".dkn-ih")).not.toContainText("All in by");
  const all = page.locator(".dkn-items .dkn-card > .dkn-tl-all");
  await expect(all).toHaveText(/^All in by ~/);
  const foot = await all.evaluate((el) => {
    const card = el.closest(".dkn-card").getBoundingClientRect(), a = el.getBoundingClientRect(), list = el.parentElement.querySelector(".dkn-body").getBoundingClientRect();
    const range = document.createRange(); range.selectNodeContents(el);
    return { moreHidden: el.previousElementSibling.hidden, toRight: card.right - range.getBoundingClientRect().right, toBottom: card.bottom - a.bottom, underList: a.top - list.bottom };
  });
  expect(foot.moreHidden).toBe(true);
  expect(foot.toRight).toBeGreaterThanOrEqual(8);
  expect(foot.toRight).toBeLessThanOrEqual(20);
  expect(foot.toBottom).toBeLessThanOrEqual(2);
  expect(foot.underList, "under the list, never over a row").toBeGreaterThanOrEqual(-1);
  const items = page.locator(".dkn-items");
  for (const b of ["ASKING YOU", "WORKING", "LANDING", "PAUSED", "READY TO CHECK"]) await expect(items.locator(".dkn-gh", { hasText: b })).toBeVisible();
  const rows = await items.locator(".dkn-row[data-desk-item]").evaluateAll((els) => els.map((r) => {
    const box = (sel) => r.querySelector(sel)?.getBoundingClientRect();
    const [ks, tt, ok, more, tl] = [".dkn-ks", ".dkn-tt", ":scope > .dkn-okc", ":scope > .dkn-rwrap", ".dkn-tl"].map(box);
    return { id: r.dataset.deskItem, x: Math.round(ks.x), w: Math.round(ks.width), top: Math.round(ks.y - tt.y), edge: r.getBoundingClientRect().right - parseFloat(getComputedStyle(r).paddingRight),
      okX: ok && Math.round(ok.x), moreX: more && Math.round(more.x), tlRight: tl && tl.right, ksRight: ks.right, tlLeft: tl && tl.left };
  }));
  expect(rows.length).toBeGreaterThanOrEqual(5);
  const first = rows[0];
  for (const r of rows) {
    expect([r.id, r.x, r.w], "the same left edge and width").toEqual([r.id, first.x, 180]);
    expect([r.id, r.top], "starts on the title's line").toEqual([r.id, first.top]);
    expect(r.top).toBeGreaterThan(0);
    expect(r.top).toBeLessThan(18);
    expect([r.id, r.okX], "the ✓ column in one place").toEqual([r.id, first.okX]);
    if (r.moreX != null) expect(Math.abs(r.moreX + 24 - r.edge), "the ⋯ column ends at the row's edge").toBeLessThanOrEqual(1);
    if (r.tlRight != null) {
      expect(Math.abs(r.tlRight - r.edge), "the time left ends at the row's right edge").toBeLessThanOrEqual(1);
      expect(r.tlLeft, "and never runs into the strip").toBeGreaterThan(r.ksRight + 4);
    }
  }
  expect(rows.filter((r) => r.tlRight != null).length).toBeGreaterThanOrEqual(2);
  // The heading's Progress starts where the strips do.
  const th = await items.locator(".dkn-th > span").nth(1).boundingBox();
  expect(Math.round(th.x)).toBe(first.x);
  const r = compareShot("desk-strip-column", await page.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline).not.toBe("missing");
  expect(r.differ, "desk-strip-column: pixels that differ from baseline/desk-strip-column.png").toBe(0);
});
