// Up next, Parked and a paused Desk's lists on the green show every row whole (#1772): a row's title and its #number
// line, never cut mid-row, and "↓ N more" only when rows are really below the edge, under them, never over one. #1760's
// group headings ("After #d3 lands") are no place to end a list, and a list that fits once its "↓ N more" line is gone
// isn't cut. The cut is measured by layout: a row sliding down under a new heading as the list redraws is measured where
// it's going, not where it's drawn (the cut fell mid-row there, the case in the screenshot: one item, a short window).
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

/** The cue Desk's Up next set to `n` items (each `fields(k)` on top of a queued item), and one parked item with `park`. */
const upNext = (cue, n, fields, park = 0) => cue.change((st, [n, rows, park]) => {
  const d = st.desk.projects.find((x) => x.project === "cue"), at = Date.now() / 1000;
  d.items = d.items.filter((i) => !["queued", "new", "held"].includes(i.state));
  const base = (id, title) => ({ id, project: "cue", kind: "task", title, holder: null, after: null, created: at, updated: at, from: "you" });
  for (let k = 0; k < n; k++) d.items.push({ ...base(`q${k + 1}`, k ? `Queued item number ${k + 1}` : "Release v0.9 to the update feed and tag it"), state: "queued", queued_at: Date.now() + k, ...rows[k] });
  for (let k = 0; k < park; k++) d.items.push({ ...base(`p${k + 1}`, `Parked item number ${k + 1}`), state: "held", held: [Math.floor(at), "You", ""] });
}, [n, Array.from({ length: n }, (_, k) => fields(k)), park]);

/** Grouped by what they wait for (#1760): the first two after #d3, the rest for any free session. */
const GROUPED = (k) => (k < 2 ? { after: "d3" } : {});
/** In no group: an older queued item with a holder reads as before, with no heading over it. */
const LOOSE = () => ({ holder: { kind: "lead", sid: "lead", name: "web-lead" } });

/** What list `key` ("next", "parked") shows: each row whole or wholly below its edge, the rows below it, and its
 *  "↓ N more" line (its words, shown or not, and whether it starts under the list's edge). */
const fitOf = (page, key) => page.locator(`.dkn-items [data-dkn-list="${key}"]`).evaluate((el) => {
  const box = el.getBoundingClientRect(), more = el.nextElementSibling, mb = more.getBoundingClientRect();
  const rows = [...el.querySelectorAll(":scope > .dk-it")].map((r) => { const b = r.getBoundingClientRect(); return { top: b.top - box.top, bottom: b.bottom - box.top }; });
  return {
    cutMidRow: rows.some((r) => r.top < box.height - 1 && r.bottom > box.height + 1),
    below: rows.filter((r) => r.top >= box.height - 1).length,
    more: more.hidden || getComputedStyle(more).visibility === "hidden" ? "" : more.textContent,
    moreUnder: more.hidden || mb.top >= box.bottom - 1,
    numbers: [...el.querySelectorAll(":scope > .dk-it .dkn-a2 .dkn-id")].filter((n) => n.getBoundingClientRect().bottom <= box.bottom + 1).length,
  };
});
/** Every row whole; "↓ N more" says the rows below, and only when there are. */
async function expectWhole(page, key) {
  await expect.poll(async () => { const f = await fitOf(page, key); return !f.cutMidRow && f.more === (f.below ? `↓ ${f.below} more` : "") && f.moreUnder; }).toBe(true);
  const f = await fitOf(page, key);
  expect(f.numbers, "a #number line for every row in sight").toBeGreaterThan(0);
  return f;
}
/** The green under Items, as a picture against its baseline. */
async function shot(page, name) {
  await page.mouse.move(0, 0);
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const r = compareShot(name, await page.locator(".dkn-low").screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline).not.toBe("missing");
  expect(r.differ, `pixels that differ from tests/ui/baseline/${name}.png`).toBe(0);
}
const SHORT = { width: 1280, height: 640 };

for (const [n, grouped] of [[1, true], [1, false], [2, true], [2, false], [6, true], [6, false]]) {
  test(`Up next with ${n} item${n > 1 ? "s" : ""}, ${grouped ? "under what they wait for" : "in no group"}: every row whole (#1772)`, async ({ page, cue }) => {
    await page.setViewportSize(SHORT);
    await cue.open("desk", { frozen: true });
    await openDesk(page);
    // Changed with the Desk open, so the rows slide to their places as the lists are cut (the screenshot's case).
    await upNext(cue, n, grouped ? GROUPED : LOOSE, 1);
    await expect(page.locator('.dkn-items [data-dkn-list="next"] .dk-it')).toHaveCount(n);
    const f = await expectWhole(page, "next");
    // One fits whole, under its heading; six don't, and say how many are below (two, in this short window, show one).
    if (n === 1) expect(f.below).toBe(0);
    if (n === 6) expect(f.below).toBeGreaterThan(0);
    await expect(page.locator('.dkn-items [data-dkn-list="next"] .dkn-qgh')).toHaveCount(!grouped ? 0 : n === 6 ? 2 : 1);
    await shot(page, `desk-upnext-${n}-${grouped ? "grouped" : "loose"}`);
  });
}

test("Parked, opened, shows every row whole, one or many (#1772)", async ({ page, cue }) => {
  await page.setViewportSize(SHORT);
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await upNext(cue, 1, GROUPED, 1);
  await page.locator('[data-dkn-drawer="parked"] [data-desk-c-fold]').click();
  await expect(page.locator('.dkn-items [data-dkn-list="parked"] .dk-it')).toHaveCount(1);
  expect((await expectWhole(page, "parked")).below).toBe(0);
  await shot(page, "desk-parked-1");
  await upNext(cue, 1, GROUPED, 5);
  await expect(page.locator('.dkn-items [data-dkn-list="parked"] .dk-it')).toHaveCount(5);
  expect((await expectWhole(page, "parked")).below).toBeGreaterThan(0);
  await shot(page, "desk-parked-many");
});

test("a paused Desk's Up next shows its row whole too (#1772)", async ({ page, cue }) => {
  await page.setViewportSize(SHORT);
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").paused = { on: true, since: Date.now(), by: "You", held: 0 }; });
  await upNext(cue, 1, GROUPED, 1);
  await expect(page.locator(".dk-pz-tag")).toHaveText("Paused");
  expect((await expectWhole(page, "next")).below).toBe(0);
  await shot(page, "desk-upnext-paused");
});
