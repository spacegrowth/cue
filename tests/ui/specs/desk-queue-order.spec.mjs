// The Queued list in your order (#387): drag a queued item up or down and it takes its place (desk_item_act
// "reorder"); one can't go above the item it waits on: it snaps back and says why; a running item doesn't move.
import { test, expect, openDesk } from "./cue.mjs";

/** The Desk open, then its list settled. Up next shows every queued item (no Show all), open. */
const openSettled = async (page) => {
  await openDesk(page);
  await expect(page.locator('.dk-items [data-desk-c-fold="next"]')).toHaveAttribute("aria-expanded", "true");
  // The list is drawn again just after the Desk opens: wait for it to settle, so a row looked up isn't swapped mid-drag.
  await page.evaluate(() => new Promise((ok) => {
    let t = setTimeout(done, 200);
    const mo = new MutationObserver(() => { clearTimeout(t); t = setTimeout(done, 200); });
    function done() { mo.disconnect(); ok(); }
    mo.observe(document.querySelector(".dk-items"), { childList: true, subtree: true });
  }));
};
// Where rows are, looked up again if the list was drawn anew meanwhile (it may be, now and then).
const boxes = async (page, from, other) => {
  let r;
  await expect(async () => {
    await page.locator(from).scrollIntoViewIfNeeded({ timeout: 1000 });
    const a = await page.locator(from).boundingBox(), b = await page.locator(other).boundingBox();
    expect(a && b).toBeTruthy();
    r = { a, b };
  }).toPass({ timeout: 5000 });
  return r;
};
const drag = async (page, from, to) => {
  const { a, b } = await boxes(page, `.dk-items [data-desk-item="${from}"]`, `.dk-items [data-desk-item="${to}"]`);
  await page.mouse.move(a.x + 60, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(a.x + 60, a.y + a.height / 2 + 8, { steps: 2 });
  await page.mouse.move(a.x + 60, b.y + (b.y < a.y ? 2 : b.height - 2), { steps: 6 });
  await page.mouse.up();
};
const order = (page) => page.locator(".dk-items .dk-it[data-desk-qg]").evaluateAll((rows) => rows.map((r) => r.dataset.deskItem));

test("Queued items drag into your order; one can't go above the item it waits on", async ({ page, cue }) => {
  await cue.open("desk");
  // d4 waits on d3 (at work); d6 is new; d10 waits on d4.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), d4 = d.items.find((i) => i.id === "d4");
    d.items.push({ ...d4, id: "d10", title: "Footer links", after: "d4", after_why: "same file", created: Math.max(...d.items.map((i) => i.created)) + 1 });
  });
  await openSettled(page);
  // They're UP NEXT (C, #748), each with its grip.
  const next = page.locator('.dk-items [data-desk-c-fold="next"]');
  await expect(next).toContainText("UP NEXT");
  await expect(next.locator(".dkn-dn")).toHaveText("3");
  expect(await order(page)).toEqual(["d4", "d6", "d10"]);
  // Footer links above Rail dot, which it waits on: back in its place, and why.
  await drag(page, "d10", "d4");
  await expect(page.locator(".toast").filter({ hasText: "#d10 waits on #d4" })).toBeVisible();
  expect(await order(page)).toEqual(["d4", "d6", "d10"]);
  expect(await cue.calls("desk_item_act")).toEqual([]);
  // Tidy the Settings copy to the top: it takes its place, and stays there.
  await drag(page, "d6", "d4");
  await cue.called("desk_item_act", { id: "d6", act: "reorder", text: "d6 d4 d10" });
  await expect.poll(() => order(page)).toEqual(["d6", "d4", "d10"]);
  // A drag isn't a click: nothing opened.
  await expect(page.locator(".dk-it.on")).toHaveCount(0);
  // A running item isn't in Queued: nothing to drag.
  await expect(page.locator('[data-desk-item="d3"][data-desk-qg]')).toHaveCount(0);
});

test("a dropped item stays where you let it go, selects no text, and the list scrolls when you hold it at an edge", async ({ page, cue }) => {
  await cue.open("desk");
  // Twelve queued, more than the list shows at once.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), d6 = d.items.find((i) => i.id === "d6"), t = Math.max(...d.items.map((i) => i.created));
    for (let k = 1; k <= 10; k++) d.items.push({ ...d6, id: `q${k}`, title: `Queued thing ${k}`, created: t + k });
  });
  await openSettled(page);
  // Cue is slow to save it: a change that comes in meanwhile still shows your order.
  await cue.override("desk_item_act", () => new Promise(() => {}));
  await drag(page, "d6", "d4");
  await cue.change(() => {});
  await expect.poll(() => order(page)).toEqual(["d6", "d4", ...Array.from({ length: 10 }, (_, k) => `q${k + 1}`)]);
  expect(await page.evaluate(() => getSelection().toString())).toBe("");
  // A short window, so the list scrolls.
  await page.setViewportSize({ width: 1280, height: 560 });
  // The last one, held at the list's top edge: the list scrolls up and it goes to the top.
  // Up next's own list on the green (desk/c.js deskCDrawer).
  const list = '.dk-items [data-dkn-list="next"]';
  await expect.poll(() => page.locator(list).evaluate((el) => el.scrollHeight - el.clientHeight)).toBeGreaterThan(40);
  const { a, b: box } = await boxes(page, '.dk-items [data-desk-item="q10"]', list);
  await page.mouse.move(a.x + 60, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(a.x + 60, a.y + a.height / 2 - 10, { steps: 2 });
  await page.mouse.move(a.x + 60, box.y + 4, { steps: 8 });
  await expect.poll(() => page.locator(list).evaluate((el) => el.scrollTop), { timeout: 5000 }).toBe(0);
  await page.waitForTimeout(300);
  await page.mouse.up();
  await expect.poll(async () => (await order(page))[0]).toBe("q10");
});

test("each queued item shows a grip with a grab hand, only on queued rows, and dragging by it works (#424)", async ({ page, cue }) => {
  await cue.open("desk");
  await openSettled(page);
  // A grip on each queued row, none on any other.
  const queued = await order(page);
  expect(queued.length).toBeGreaterThan(1);
  for (const id of queued) await expect(page.locator(`.dk-items [data-desk-item="${id}"] > .dk-grip`)).toBeVisible();
  await expect(page.locator(".dk-items .dk-it:not([data-desk-qg]) .dk-grip")).toHaveCount(0);
  // A ridged bar of three short lines at the row's right end, in its padding, level with its title (C's rows are two
  // lines: title, then number and words); the pointer a grab hand over it. (Read in one go: the list may be drawn
  // again between two looks.)
  const id = queued[1];
  const look = await page.evaluate((id) => {
    const r = document.querySelector(`.dk-items [data-desk-item="${id}"]`), g = r.querySelector(":scope > .dk-grip"), t = r.querySelector(".dkn-a1");
    const rb = r.getBoundingClientRect(), gb = g.getBoundingClientRect(), tb = t.getBoundingClientRect();
    return { d: g.querySelector("path").getAttribute("d"), dx: rb.right - gb.right, dy: Math.abs((tb.top + tb.bottom) / 2 - (gb.top + gb.bottom) / 2), cursor: getComputedStyle(g).cursor };
  }, id);
  expect(look).toEqual({ d: "M1 1h10M1 5h10M1 9h10", dx: expect.any(Number), dy: expect.any(Number), cursor: "grab" });
  expect(look.dx).toBeLessThan(14);
  expect(look.dy).toBeLessThan(2);
  // Dragged by the grip, it takes its place.
  await expect(async () => {
    if ((await order(page))[0] === id) return;
    const grip = page.locator(`.dk-items [data-desk-item="${id}"] > .dk-grip`);
    await grip.scrollIntoViewIfNeeded();
    const g = await grip.boundingBox(), top = await page.locator(`.dk-items [data-desk-item="${queued[0]}"]`).boundingBox();
    await page.mouse.move(g.x + g.width / 2, g.y + g.height / 2);
    await page.mouse.down();
    await page.mouse.move(g.x + g.width / 2, g.y + 10, { steps: 2 });
    await page.mouse.move(g.x + g.width / 2, top.y + 2, { steps: 6 });
    await page.mouse.up();
    await expect.poll(async () => (await order(page))[0], { timeout: 2000 }).toBe(id);
  }).toPass({ timeout: 15000 });
});

// #1276: rows sat on top of each other while dragging, and a big empty gap was left after a drop. At every stage of a
// drag (picked up, moved past rows, the list refreshed mid-drag, dropped, saved, called off with Esc) the rows tile:
// nothing overlaps, and the only gap bigger than the list's spacing is the one slot the dragged row will drop into.
/** Up next's rows as they're seen now (offsets taken in): { id, top, bottom, drag } top to bottom, the dragged row's
 *  background, and the list's spacing between two rows at rest. */
const seen = (page) => page.evaluate(() => {
  const list = document.querySelector('.dk-items [data-dkn-list="next"]');
  const rows = [...list.querySelectorAll(":scope > .dk-it[data-desk-qg]")].map((r) => {
    const b = r.getBoundingClientRect();
    return { id: r.dataset.deskItem, top: b.top, bottom: b.bottom, drag: r.classList.contains("dk-drag") };
  });
  const d = list.querySelector(".dk-drag");
  // The spacing at rest: from where the first two rows are laid out, offsets not counted.
  const [a, b] = list.querySelectorAll(":scope > .dk-it[data-desk-qg]");
  return { rows, bg: d ? getComputedStyle(d).backgroundColor : null, gap: b.offsetTop - a.offsetTop - a.offsetHeight };
});
/** The rows other than the dragged one tile with the list's spacing: no overlap, and at most `holes` gaps (the slot
 *  being made) as big as the dragged row. Returns the order they're seen in. */
const tiles = (s, holes) => {
  const still = s.rows.filter((r) => !r.drag).sort((a, b) => a.top - b.top);
  const drag = s.rows.find((r) => r.drag), h = drag ? drag.bottom - drag.top : 0;
  let big = 0;
  for (let k = 1; k < still.length; k++) {
    const space = still[k].top - still[k - 1].bottom;
    expect(space, `${still[k - 1].id} → ${still[k].id}`).toBeGreaterThan(s.gap - 1);
    if (space > s.gap + 1) { big++; expect(Math.abs(space - (h + 2 * s.gap)), `slot ${still[k - 1].id} → ${still[k].id}`).toBeLessThan(1.5); }
  }
  expect(big).toBeLessThanOrEqual(holes);
  return still.map((r) => r.id);
};
/** Up next at rest after a drop or a call-off: no row held, none offset, nothing in the list still gliding or sliding. */
const settled = (page) => expect.poll(() => page.evaluate(() => {
  const list = document.querySelector('.dk-items [data-dkn-list="next"]');
  const rows = [...list.querySelectorAll(":scope > .dk-it[data-desk-qg]")];
  return !list.querySelector(".dk-drag") && !document.body.classList.contains("dk-dragging") && rows.every((r) => !r.style.transform && !r.style.transition) && list.getAnimations({ subtree: true }).every((a) => a.effect?.getTiming().iterations === Infinity);
})).toBe(true);
/** A background nothing shows through: rgb(…), color(srgb …) with no alpha, or an alpha of 1. */
const solid = (bg) => {
  const slash = bg.match(/\/\s*([\d.]+)\s*\)$/), rgba = bg.match(/^rgba\([^,]+,[^,]+,[^,]+,\s*([\d.]+)\)$/);
  return Number((slash || rgba)?.[1] ?? 1) === 1 && bg !== "transparent";
};

for (const scheme of ["light", "dark"]) {
  test(`dragging Up next: rows never overlap or leave a gap, at every stage (#1276, ${scheme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    // Tall enough that every row of Up next is in view in its list.
    await page.setViewportSize({ width: 1280, height: 1100 });
    await cue.open("desk");
    await cue.change((st) => {
      const d = st.desk.projects.find((x) => x.project === "cue"), d6 = d.items.find((i) => i.id === "d6"), t = Math.max(...d.items.map((i) => i.created));
      for (let k = 1; k <= 1; k++) d.items.push({ ...d6, id: `q${k}`, title: `Queued thing ${k}`, created: t + k });
    });
    await openSettled(page);
    expect(await order(page)).toEqual(["d4", "d6", "q1"]);
    const list = await page.locator('.dk-items [data-dkn-list="next"]').boundingBox();
    const at = await seen(page);
    expect(at.rows.at(-1).bottom).toBeLessThanOrEqual(list.y + list.height + 1);
    tiles(at, 0);
    const box = (id) => at.rows.find((r) => r.id === id), mid = (r) => (r.top + r.bottom) / 2;
    const x = (await page.locator('.dk-items [data-desk-item="q1"]').boundingBox()).x + 60;
    // Picked up: q1 lifted and solid, the others where they were, its slot open where it was.
    const y0 = mid(box("q1"));
    await page.mouse.move(x, y0);
    await page.mouse.down();
    await page.mouse.move(x, y0 - 8, { steps: 2 });
    let s = await seen(page);
    expect(s.rows.find((r) => r.drag)?.id).toBe("q1");
    expect(solid(s.bg), s.bg).toBe(true);
    expect(tiles(s, 1)).toEqual(["d4", "d6"]);
    // Moved up past d6: they slide down for it, the slot above d6; the row follows the pointer.
    const y1 = mid(box("d6")) - 4;
    await page.mouse.move(x, y1, { steps: 6 });
    s = await seen(page);
    tiles(s, 1);
    const q1 = s.rows.find((r) => r.drag), d4 = s.rows.find((r) => r.id === "d4"), d6 = s.rows.find((r) => r.id === "d6");
    expect(Math.abs(mid(q1) - (y0 + (y1 - y0)))).toBeLessThan(2);
    expect(Math.abs(d6.top - d4.bottom - (q1.bottom - q1.top + 2 * s.gap))).toBeLessThan(1.5);
    // The list refreshes mid-drag (a row's words change, a new item comes): the drag carries on untouched.
    await cue.change((st) => {
      const d = st.desk.projects.find((x) => x.project === "cue"), d6 = d.items.find((i) => i.id === "d6");
      d6.title = "Tidy the Settings copy, renamed";
      d.items.push({ ...d6, id: "q3", title: "Queued thing 3", created: Math.max(...d.items.map((i) => i.created)) + 1 });
    });
    // It has reached the window (whose draws wait while a row is held down, the list's too): the rows haven't moved.
    await expect.poll(() => page.evaluate(() => state.desk.projects.find((x) => x.project === "cue").items.some((i) => i.id === "q3"))).toBe(true);
    expect((await seen(page)).rows).toEqual(s.rows);
    await page.mouse.move(x, y1 - 1, { steps: 1 });
    tiles(await seen(page), 1);
    // Dropped: it's in the slot, nothing overlapping, no gap; the refresh shows now; the order is saved.
    await page.mouse.up();
    await cue.called("desk_item_act", { id: "q1", act: "reorder", text: "d4 q1 d6" });
    await expect.poll(() => order(page)).toEqual(["d4", "q1", "d6", "q3"]);
    await settled(page);
    s = await seen(page);
    expect(s.rows.some((r) => r.drag)).toBe(false);
    expect(tiles(s, 0)).toEqual(["d4", "q1", "d6", "q3"]);
    await expect(page.locator('.dk-items [data-desk-item="d6"]')).toContainText("renamed");
    // Another refresh after the save (a row's words change again) keeps it so, still tiled.
    await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d4").title += " again"; });
    await expect(page.locator('.dk-items [data-desk-item="d4"]')).toContainText("again");
    await settled(page);
    expect(tiles(await seen(page), 0)).toEqual(["d4", "q1", "d6", "q3"]);
    // Called off with Esc: back where it was, nothing saved, nothing opened.
    const before = (await cue.calls("desk_item_act")).length;
    const a = (await seen(page)).rows.find((r) => r.id === "d6");
    await page.mouse.move(x, mid(a));
    await page.mouse.down();
    await page.mouse.move(x, a.top - 40, { steps: 5 });
    s = await seen(page);
    expect(s.rows.find((r) => r.drag)?.id).toBe("d6");
    tiles(s, 1);
    await page.keyboard.press("Escape");
    await page.mouse.up();
    await settled(page);
    s = await seen(page);
    expect(s.rows.some((r) => r.drag)).toBe(false);
    expect(tiles(s, 0)).toEqual(["d4", "q1", "d6", "q3"]);
    expect((await cue.calls("desk_item_act")).length).toBe(before);
    await expect(page.locator(".dk-it.on")).toHaveCount(0);
  });
}

// #1760 (option C): Up next is grouped by what each item waits for; a drag moves a row among its own group's rows, and
// what's saved is the whole queue with the other groups' rows where they were.
test("Up next grouped by what it waits for: a drag stays inside its group and keeps the others' places", async ({ page, cue }) => {
  await cue.open("desk");
  // In queue order: d4 after d3, q1 any free session, q2 after d3, q3 any free session (d6, routing failed, in none).
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), d4 = d.items.find((i) => i.id === "d4"), t = Math.max(...d.items.map((i) => i.created));
    delete d4.holder;
    const add = (id, k, f) => d.items.push({ ...d4, id, title: `Queued thing ${id}`, created: t + k, ...f });
    add("q1", 1, { after: null });
    add("q2", 2, { after: "d3" });
    add("q3", 3, { after: null });
  });
  await openSettled(page);
  const heads = () => page.locator('.dk-items [data-dkn-list="next"] .dkn-qgh').allTextContents();
  await expect.poll(heads).toEqual(["After #d3 lands", "Waits for a free session"]);
  expect(await order(page)).toEqual(["d6", "d4", "q2", "q1", "q3"]);
  // Dragged onto a row of another group: it stays in its own, nothing saved.
  await drag(page, "q2", "q3");
  await page.waitForTimeout(300);
  expect(await order(page)).toEqual(["d6", "d4", "q2", "q1", "q3"]);
  expect(await cue.calls("desk_item_act")).toEqual([]);
  // Inside its group: q3 over q1; the queue saved whole, q3 and q1 swapping places and the rest where they were.
  await drag(page, "q3", "q1");
  await cue.called("desk_item_act", { id: "q3", act: "reorder", text: "d4 d6 q3 q2 q1" });
  await expect.poll(() => order(page)).toEqual(["d6", "d4", "q2", "q3", "q1"]);
});
