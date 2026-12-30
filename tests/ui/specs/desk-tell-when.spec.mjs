// Tell me when these are done, from the Items list (#2089, option D of #2085; desk/tell_when.js). A row at work has
// its ⋯ only as you point at it or reach it with the keys, and nothing moves; its menu reads Open, Tell me when it's
// done ⌘D, Open its chat, Park. The second and third say they join the others; a watched row reads Stop telling me
// about this one and carries a tiny tada after its number. ⌘D on the row does the same; ⌘D in a chat still tells you
// of its turn. One sign by the Items header counts finished of all, with a dot while one needs you; it lists them
// with Stop telling me. A set made by words to the lead, and the whole Desk, show the same. No hover text.
import { test, expect, openDesk } from "./cue.mjs";

const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`);
const dots = (page, id) => row(page, id).locator(":scope > .dkn-rwrap > .dkn-rmore");
const menu = (page) => page.locator(".dkn-items .dkn-rwrap .dk-moremenu");
const shown = (loc) => loc.evaluate((e) => getComputedStyle(e.closest(".dkn-rwrap")).opacity);
const sign = (page) => page.locator(".dkn-items .dkn-ih .dkn-tsign");
const tada = (page, id) => row(page, id).locator(".dkn-id .dkn-tada");

/** The Desk, with a third item at work (d10) beside d3 and d5. */
async function open(page, cue, dark = false) {
  if (dark) await page.emulateMedia({ colorScheme: "dark" });
  await page.setViewportSize({ width: 1440, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const t = Date.now() / 1000;
    d.items.push({ id: "d10", project: "cue", kind: "bug", title: "Keep a draft when a chat reloads", state: "working", created: t, updated: t, holder: { kind: "crew", sid: "id-search", name: "drafts", lead_sid: "lead" }, from: "you" });
  });
  await expect(row(page, "d10")).toHaveCount(1);
}

/** Item `id` picked from its row's ⋯. */
async function pick(page, cue, id) {
  await row(page, id).hover();
  await dots(page, id).click();
  await menu(page).locator(".dk-mi-tell").click();
  await cue.called("desk_item_act", { id, act: "tell_done_on" });
  await expect(tada(page, id)).toHaveCount(1);
}

test("a row at work: its ⋯ shows only as you point at it or reach it with the keys, nothing moves, and its menu is Open, Tell me, Open its chat, Park", async ({ page, cue }) => {
  await open(page, cue);
  await page.mouse.move(2, 2);
  const title = row(page, "d5").locator(".dkn-tt"), before = await title.boundingBox();
  await expect.poll(() => shown(dots(page, "d5"))).toBe("0");
  await row(page, "d5").hover();
  await expect.poll(() => shown(dots(page, "d5"))).toBe("1");
  expect(await title.boundingBox()).toEqual(before);
  await page.mouse.move(2, 2);
  await row(page, "d5").focus();
  await expect.poll(() => shown(dots(page, "d5"))).toBe("1");
  await dots(page, "d5").click();
  await expect(menu(page).locator('[role^="menuitem"]')).toHaveText(["Open", "Tell me when it's done⌘D", "Open its chat", "Pause", "Park", "Drop this item"]);
  await expect(menu(page).locator(".dk-mi-note")).toHaveCount(0);
  // Open opens the item and shuts the menu; Park parks it, as on its page.
  await menu(page).locator('[data-desk-tell-go="item"]').click();
  await expect(menu(page)).toHaveCount(0);
  await expect(row(page, "d5")).toHaveClass(/\bon\b/);
  await dots(page, "d5").click();
  await menu(page).locator('[data-desk-act="park"]').click();
  await cue.called("desk_item_act", { id: "d5", act: "park" });
  // A row not at work keeps its own menu.
  await row(page, "d6").hover();
  await dots(page, "d6").click();
  await expect(menu(page).locator('[role^="menuitem"]')).toHaveText(["Start now", "Tell me when it lands", "Pause", "Park", "Drop this item"]);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});

test("the second and third join the first: a tada after each number, one sign counting finished of all, and a watched row reads Stop telling me", async ({ page, cue }) => {
  await open(page, cue);
  await expect(sign(page)).toHaveCount(0);
  await pick(page, cue, "d3");
  await expect(sign(page)).toHaveText("0 of 1");
  await row(page, "d5").hover();
  await dots(page, "d5").click();
  await expect(menu(page).locator(".dk-mi-note")).toHaveText("Joins the other 1");
  await menu(page).locator(".dk-mi-tell").click();
  await row(page, "d10").hover();
  await dots(page, "d10").click();
  await expect(menu(page).locator(".dk-mi-note")).toHaveText("Joins the other 2");
  await menu(page).locator(".dk-mi-tell").click();
  await expect(sign(page)).toHaveText("0 of 3");
  for (const id of ["d3", "d5", "d10"]) await expect(tada(page, id)).toHaveCount(1);
  await expect(tada(page, "d6")).toHaveCount(0);
  // One finished: the sign counts it.
  await cue.change((st) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.items.find((i) => i.id === "d3").state = "to_check"; d.tell_done[0].done = 1; });
  await expect(sign(page)).toHaveText("1 of 3");
  // Off one at a time from its row.
  await row(page, "d5").hover();
  await dots(page, "d5").click();
  await expect(menu(page).locator(".dk-mi-tell")).toHaveText("Stop telling me about this one⌘D");
  await expect(menu(page).locator(".dk-mi-note")).toHaveCount(0);
  await menu(page).locator(".dk-mi-tell").click();
  await cue.called("desk_item_act", { id: "d5", act: "tell_done_off" });
  await expect(tada(page, "d5")).toHaveCount(0);
});

test("⌘D on a row puts it in or takes it out without the menu; ⌘D in a chat still tells you of its turn", async ({ page, cue }) => {
  await open(page, cue);
  await row(page, "d5").focus();
  await page.keyboard.press("Meta+d");
  await cue.called("desk_item_act", { id: "d5", act: "tell_done_on" });
  await expect(tada(page, "d5")).toHaveCount(1);
  await expect(menu(page)).toHaveCount(0);
  await page.keyboard.press("Meta+d");
  await cue.called("desk_item_act", { id: "d5", act: "tell_done_off" });
  await expect(tada(page, "d5")).toHaveCount(0);
  // Typing in the lead's chat: ⌘D is the chat's, as before.
  const n = (await cue.calls("desk_item_act")).length;
  await page.locator(".dk-right textarea, .dk-lead textarea").first().focus();
  await page.keyboard.press("Meta+d");
  await expect(page.locator(".toast")).toBeVisible();
  expect((await cue.calls("desk_item_act")).length).toBe(n);
});

test("the sign lists them and Stop telling me turns them all off; one that needs you puts a dot on it", async ({ page, cue }) => {
  await open(page, cue);
  await pick(page, cue, "d3");
  await pick(page, cue, "d10");
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").tell_done[0].asks = true; });
  await expect(sign(page).locator(".dkn-tdot")).toHaveCount(1);
  await expect(sign(page)).toHaveAttribute("aria-label", "Telling you when these are done: 0 of 2, one needs you. Show them");
  await sign(page).click();
  const list = page.locator(".dkn-tlist");
  await expect(list.locator(".dkn-trow .dkn-id")).toHaveText(["#d3", "#d10"]);
  await list.locator(".dkn-tstop").click();
  await cue.called("desk_item_act", { id: "d3", act: "tell_done_stop" });
  await expect(sign(page)).toHaveCount(0);
  await expect(page.locator(".dkn-items .dkn-tada")).toHaveCount(0);
});

test("a set made by words to the lead, and the whole Desk, show the same marks and sign", async ({ page, cue }) => {
  await open(page, cue);
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").tell_done = [{ id: "set:1", whole: false, items: ["d3", "d5"], at: 1, done: 0, of: 2, asks: false }]; });
  await expect(sign(page)).toHaveText("0 of 2");
  await expect(tada(page, "d5")).toHaveCount(1);
  await row(page, "d10").hover();
  await dots(page, "d10").click();
  await expect(menu(page).locator(".dk-mi-note")).toHaveText("Joins the other 2");
  await page.keyboard.press("Escape");
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").tell_done = [{ id: "whole:1", whole: true, items: ["d3", "d5", "d10"], at: 1, done: 1, of: 3, asks: false }]; });
  await expect(sign(page)).toHaveText("1 of 3");
  await expect(sign(page)).toHaveAttribute("aria-label", /when the Desk is done/);
  await row(page, "d10").hover();
  await dots(page, "d10").click();
  await expect(menu(page).locator(".dk-mi-tell")).toHaveText("Stop telling me when the Desk is done⌘D");
});

for (const dark of [false, true]) {
  test(`picked, ${dark ? "dark" : "light"}: a screenshot of the list with its sign and a row's menu`, async ({ page, cue }) => {
    await open(page, cue, dark);
    await pick(page, cue, "d3");
    await row(page, "d5").hover();
    await dots(page, "d5").click();
    await expect(menu(page).locator(".dk-mi-note")).toHaveText("Joins the other 1");
    if (process.env.OUT) await page.locator(".dkn-items").screenshot({ path: `${process.env.OUT}/tell-when-${dark ? "dark" : "light"}.png` });
    // The menu inside the window.
    const m = await menu(page).boundingBox(), vp = page.viewportSize();
    expect(m.x + m.width).toBeLessThanOrEqual(vp.width);
    expect(m.y + m.height).toBeLessThanOrEqual(vp.height);
  });
}
