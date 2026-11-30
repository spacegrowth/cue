// The Desk's Items list stays still while things update in the background (#996): live progress lines, timers and
// items' notes redraw the window several times a second, and no row leaves the page or changes place, even without
// moveBefore (WebKit, the app's engine). A row that really changes group is the same element in its new group, and
// glides there.
import { test, expect, openDesk } from "./cue.mjs";

const ROW = ".dk-items .dk-it[data-desk-item]";
// The list is drawn again as the Desk's finished items come in: wait till it has been still for a moment.
const settle = (page) => page.evaluate(() => new Promise((res) => {
  let t;
  const done = () => { mo.disconnect(); res(); };
  const mo = new MutationObserver(() => { clearTimeout(t); t = setTimeout(done, 300); });
  mo.observe(document.querySelector(".dk-items"), { childList: true, subtree: true, attributes: true, characterData: true });
  t = setTimeout(done, 300);
}));
/** The rows in the order they're drawn, and a watch from now on for any row taken out of the page (or put in). */
const watch = (page) => page.evaluate((ROW) => {
  window.__rows = new Map([...document.querySelectorAll(ROW)].map((r) => [r.dataset.deskItem, r]));
  window.__out = new Set();
  // A marked row moved, or anything holding one (the whole list lifted out and put back).
  const note = (n) => { if (n.nodeType !== 1) return; for (const [id, r] of window.__rows) if (n === r || n.contains(r)) window.__out.add(id); };
  window.__mo?.disconnect();
  window.__mo = new MutationObserver((ms) => { for (const m of ms) { m.removedNodes.forEach(note); m.addedNodes.forEach(note); } });
  window.__mo.observe(document.body, { childList: true, subtree: true });
  return [...window.__rows.keys()];
}, ROW);
const order = (page) => page.evaluate((ROW) => [...document.querySelectorAll(ROW)].map((r) => r.dataset.deskItem), ROW);
const report = (page) => page.evaluate((ROW) => ({
  out: [...window.__out],
  same: [...window.__rows].filter(([id, r]) => r.isConnected && [...document.querySelectorAll(ROW)].includes(r)).map(([id]) => id),
}), ROW);
// The Desk's one list is the card's bands (desk/c.js deskCBand, since 688d38d0ad / #896 the only look): a row's group is
// its band's key, "working", "you" (Waiting on you, where an item to check sits), "install"…
const groupOf = (page, id) => page.locator(`${ROW}[data-desk-item="${id}"]`).evaluate((r) => r.closest("[data-dkn-band]")?.dataset.dknBand);

/** One background update: the Desk's state changed by `fn` and sent, as the hub does. */
const feed = (cue, fn) => cue.change(fn);
const UPDATES = [
  // d3's holder starts a step: its live line shows.
  (st) => { const i = st.desk.projects[0].items.find((x) => x.id === "d3"); i.act = { now: "Editing desk.rs", was: "", at_ms: Date.now(), stalls_at: 0 }; i.updated += 5; },
  // d5's holder is at it too; d2 gets a note (its `updated` moves).
  (st) => { const its = st.desk.projects[0].items; its.find((x) => x.id === "d5").act = { now: "Running tests", was: "", at_ms: Date.now(), stalls_at: 0 }; its.find((x) => x.id === "d2").updated += 30; },
  // Nothing changed: a timer's redraw.
  () => {},
  // d3's next step, and its latest line.
  (st) => { const i = st.desk.projects[0].items.find((x) => x.id === "d3"); i.act = { ...i.act, now: "Reading list.js", at_ms: Date.now() }; i.latest = "step 3 of 3"; i.updated += 5; },
  // Every item noted on at once.
  (st) => { for (const i of st.desk.projects[0].items) i.updated += 1; },
];

test("background updates leave every Items row where it is, the same element (#996, without moveBefore)", async ({ page, cue }) => {
  await page.addInitScript(() => { delete Element.prototype.moveBefore; });
  await cue.open("desk");
  await openDesk(page);
  await settle(page);
  const before = await watch(page);
  expect(before).toEqual(expect.arrayContaining(["d1", "d2", "d3", "d5"]));
  for (const fn of UPDATES) {
    await feed(cue, fn);
    await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  }
  // Its row's one sentence (688d38d0ad, #896): its latest step, how long it's been at work, and what's next.
  await expect(page.locator(`${ROW}[data-desk-item="d3"] .dkn-full`)).toHaveText("Reading list.js · 1h. Next: tests");
  await settle(page);
  // No row was taken out of the page or put back, each is the very element it was, in the same order.
  const r = await report(page);
  expect(r.out, "rows taken out and put back").toEqual([]);
  expect(r.same.sort()).toEqual([...before].sort());
  expect(await order(page)).toEqual(before);
});

test("a row that changes group is the same element there and glides; the others stay put (#996)", async ({ page, cue }) => {
  await page.addInitScript(() => { delete Element.prototype.moveBefore; });
  await cue.open("desk");
  await openDesk(page);
  await settle(page);
  expect(await groupOf(page, "d3")).toBe("working");
  await watch(page);
  // d3 finishes and waits for your check: Working → Waiting on you.
  await feed(cue, (st) => { const i = st.desk.projects[0].items.find((x) => x.id === "d3"); i.state = "to_check"; i.act = null; i.updated += 10; });
  await expect.poll(() => groupOf(page, "d3")).toBe("you");
  const glides = await page.locator(`${ROW}[data-desk-item="d3"]`).evaluate((el) => el.getAnimations().length);
  expect(glides, "d3 glides into its new place").toBeGreaterThan(0);
  await settle(page);
  const r = await report(page);
  // Only d3 moved; it is the same row, and every other row was never taken out.
  expect(r.out).toEqual(["d3"]);
  expect(r.same).toContain("d3");
});
