// Ways to land (#954, lands.js ldwPane, desk/c.js deskWayTag): a Desk can hold several named ways to land, each with
// its steps before an item goes in and after; one is the default and every item lands by one. Settings has them on
// How does it land? (#1354), each change saved at once; an item on a Desk with more than one says its way in How it lands
// at the top of its Activity (#1788), yours to change until it has gone in; a finished item says the way it went in by first.
import { test, expect, openDesk } from "./cue.mjs";

/** The Desk's own setting with its steps, and (with `more`) a Quick way beside it, as the hub's view gives them. */
const withWays = (cue, more = true) => cue.change((st, more) => {
  const d = st.desk.projects.find((x) => x.project === "cue");
  Object.assign(d.lands.set, { check: "command", check_steps: ["[Tests] npm test"], after: "command", after_steps: ["[Build] npm run build", "[Restart] ./restart.sh"] });
  d.lands.ways = [{ name: "Standard", when: "", check_steps: d.lands.set.check_steps, after_steps: d.lands.set.after_steps, base: true },
    ...(more ? [{ name: "Quick", when: "Notes and small text fixes.", check_steps: [], after_steps: [], base: false }] : [])];
  d.lands.way_default = "";
}, more);
const openWays = (page) => page.evaluate(() => landsChange(deskSelection(), "land"));
/** The last how-work-lands save's settings. */
const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args.lands;
/** An item of the Desk that hasn't gone in, and one that is done: their ids. */
const itemIds = (page) => page.evaluate(() => { const its = deskOf(deskSelection()).items; return { open: its.find((i) => !["done", "dropped", "to_check"].includes(i.state))?.id, done: its.find((i) => i.state === "done")?.id }; });
const showItem = (page, id) => page.evaluate((id) => deskShow({ kind: "item", id }), id);

test("How does it land? has Ways to land: the Desk's own way, Add a way starting as its copy, a default, each change saved at once", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue, false);
  await openWays(page);
  const dlg = page.locator(".ld-dialog"), ways = dlg.locator(".ld-way");
  await expect(dlg.locator(".ld-side-q.on")).toHaveAttribute("data-ld-q", "land");
  await expect(dlg.locator('[data-ld-pane="land"] .ld-sub')).toHaveText(["Ways to land", "What runs"]);
  // Calm with one way: its name, that it's the default, where its steps are; then Add a way and how to ask the lead.
  await expect(ways).toHaveCount(1);
  await expect(ways.first().locator('[data-ld-way-f="name"]')).toHaveValue("Standard");
  await expect(ways.first().locator(".ld-way-def")).toHaveText("Default");
  await expect(ways.first().locator(":scope > .ld-hint")).toHaveText("This Desk's own way. Its steps are the ones under How is it checked? and What happens after?");
  await expect(ways.first().locator("textarea")).toHaveCount(0);
  await expect(dlg.locator(".ld-way-foot .ld-hint")).toHaveText("Or tell this Desk's lead what a way should do in plain words: it works out the steps and asks you before saving.");
  await expect(dlg.locator('[data-ld="save"]')).toHaveCount(0);
  // A new way is named Quick and starts with the own way's steps; its name is ready to type over. Saved at once.
  await dlg.getByRole("button", { name: "Add a way" }).click();
  await expect(ways).toHaveCount(2);
  const quick = ways.nth(1);
  await expect(quick.locator('[data-ld-way-f="name"]')).toHaveValue("Quick");
  await expect(quick.locator('[data-ld-way-f="name"]')).toBeFocused();
  await expect(quick.locator(".ld-way-f .ld-label")).toHaveText(["When to use it", "Before it goes in", "After it's in"]);
  await expect.poll(async () => (await lastSet(cue))?.ways).toMatchObject([{ name: "Standard", base: true }, { name: "Quick" }]);
  // Its steps a short line each, as the Desk's own are (#1274).
  await expect(quick.locator('[data-ld-step="way:0:check"] .ld-step-t')).toHaveText(["Tests"]);
  await expect(quick.locator('[data-ld-step="way:0:after"] .ld-step-t')).toHaveText(["Build", "Restart"]);
  // Typing keeps the box and the caret, saved on leaving it; a step opened and removed runs no more, its editor named
  // after the way.
  await quick.locator('[data-ld-way-f="when"]').fill("Notes and small text fixes.");
  await quick.locator('[data-ld-way-f="when"]').press("Tab");
  const ed = page.locator(".ld-step-ed");
  await quick.locator('[data-ld-step="way:0:check"]').click();
  await expect(ed.locator(".move-title")).toHaveText("Quick: a step before it goes in");
  await ed.locator('[data-ld-step-act="remove"]').click();
  await expect(quick.locator('[data-ld-steps-list="way:0:check"] .ld-step-none')).toHaveText("No steps yet.");
  await quick.locator('[data-ld-step="way:0:after"][data-ld-i="1"]').click();
  await expect(ed.locator(".ld-step-of")).toHaveText("Step 2 of 2");
  await ed.locator('[data-ld-step-act="remove"]').click();
  await quick.getByRole("button", { name: "Make default" }).click();
  await expect(quick.locator(".ld-way-def")).toHaveText("Default");
  await expect(ways.first().getByRole("button", { name: "Make default" })).toBeVisible();
  await expect(quick.locator('[data-ld-way-f="when"]')).toHaveValue("Notes and small text fixes.");
  await expect.poll(async () => (await lastSet(cue))).toMatchObject({
    ways: [{ name: "Standard", base: true }, { name: "Quick", when: "Notes and small text fixes.", check_steps: [], after_steps: ["[Build] npm run build"] }], way_name: "Standard", way_default: "Quick",
    check: "command", check_steps: ["[Tests] npm test"],
  });
  // A second one is Way 2; Remove takes it away again.
  await dlg.getByRole("button", { name: "Add a way" }).click();
  await expect(ways.nth(2).locator('[data-ld-way-f="name"]')).toHaveValue("Way 2");
  await ways.nth(2).getByRole("button", { name: "Remove" }).click();
  await expect(ways).toHaveCount(2);
  await expect.poll(async () => (await lastSet(cue))?.ways?.length).toBe(2);
  await expect(dlg.locator("[title]")).toHaveCount(0);
  // Nothing left unsaved: Esc closes it.
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  // Opened again it shows what was saved.
  await openWays(page);
  await expect(ways).toHaveCount(2);
  await expect(ways.nth(1).locator(".ld-way-def")).toHaveText("Default");
});

test("five more ways is the most, and a change the Desk refuses says why and keeps the screen", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  await openWays(page);
  const dlg = page.locator(".ld-dialog"), ways = dlg.locator(".ld-way");
  await expect(ways).toHaveCount(2);
  for (let n = 0; n < 4; n++) {
    await dlg.getByRole("button", { name: "Add a way" }).click();
    await expect(ways).toHaveCount(3 + n);
  }
  await expect(ways).toHaveCount(6);
  await expect(dlg.getByRole("button", { name: "Add a way" })).toHaveCount(0);
  expect(await ways.locator('[data-ld-way-f="name"]').evaluateAll((els) => els.map((el) => el.value))).toEqual(["Standard", "Quick", "Way 2", "Way 3", "Way 4", "Way 5"]);
  // Two ways with one name: refused in a sentence, as the screen says any save that didn't go.
  await ways.nth(2).locator('[data-ld-way-f="name"]').fill("Quick");
  await ways.nth(2).locator('[data-ld-way-f="name"]').press("Enter");
  await expect(page.locator(".toast")).toContainText("Couldn't save how work lands: two ways to land are called Quick");
  await expect(dlg).toHaveCount(1);
  await expect(ways.nth(2).locator('[data-ld-way-f="name"]')).toHaveValue("Quick");
});

test("an item says its way to land only on a Desk with more than one; its tag opens the ways until it has gone in", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue, false);
  const ids = await itemIds(page);
  await showItem(page, ids.open);
  // In How it lands at the top of its Activity (#1788), not on its header.
  const head = page.locator('.dkh:not([data-desk-head="desk"])').first(), tag = page.locator(".dk-right .dkn-sact .dkn-iblands .dk-way");
  await expect(head).toBeVisible();
  await page.locator(".dk-right .dkn-stab", { hasText: "Activity" }).click();
  await expect(tag).toHaveCount(0);
  await withWays(cue);
  // The Desk's default until one is picked: outlined as the machine tags are, no fill, no hover words.
  await expect(tag).toHaveText("Standard ▾");
  await expect(head.locator(".dk-way")).toHaveCount(0);
  expect(await tag.evaluate((el) => { const s = getComputedStyle(el); return [el.localName, s.borderTopWidth, s.borderTopLeftRadius, s.backgroundColor, el.title]; })).toEqual(["button", "1px", "5px", "rgba(0, 0, 0, 0)", ""]);
  await tag.click();
  const menu = page.locator(".dk-waymenu");
  await expect(menu.locator("button > span:first-child")).toHaveText(["Standard ✓", "Quick"]);
  await expect(menu.locator(".dk-ls")).toHaveText(["Default", "Notes and small text fixes."]);
  // When to use it sits under the name.
  const [nb, wb] = await Promise.all([menu.locator("button").nth(1).locator("span").first().boundingBox(), menu.locator("button").nth(1).locator(".dk-ls").boundingBox()]);
  expect(wb.y).toBeGreaterThanOrEqual(nb.y + nb.height - 1);
  await menu.locator("button", { hasText: "Quick" }).click();
  await cue.called("desk_item_way", { id: ids.open, way: "Quick" });
  await expect(menu).toHaveCount(0);
  await expect(tag).toHaveText("Quick ▾");
  // Esc and a click outside shut the menu, as the item's other menus.
  await tag.click();
  await expect(menu).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  // A change the Desk refuses says why, and the tag keeps the way it had.
  await cue.override("desk_item_way", () => { throw "it is going in now"; });
  await tag.click();
  await menu.locator("button", { hasText: "Standard" }).click();
  await expect(page.locator(".toast")).toContainText("Couldn't change how it lands: it is going in now");
  await expect(tag).toHaveText("Quick ▾");
});

test("an item that has gone in says the way it used, as words: on its head and first on its lines", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  const ids = await itemIds(page);
  await cue.change((st, id) => { Object.assign(st.desk.projects.flatMap((d) => d.items).find((i) => i.id === id), { landed_way: "Quick", way: "" }); }, ids.done);
  await showItem(page, ids.done);
  // In How it lands at the top of its Activity (#1788), not on its header.
  await expect(page.locator('.dkh:not([data-desk-head="desk"])').first()).toBeVisible();
  await page.locator(".dk-right .dkn-stab", { hasText: "Activity" }).click();
  const tag = page.locator(".dk-right .dkn-sact .dkn-iblands .dk-way");
  await expect(tag).toHaveText("Quick");
  expect(await tag.evaluate((el) => el.localName)).toBe("span");
  await expect(page.locator(".dkn-ibsee .dk-cmt")).toHaveText(/^Quick · (Committed|Looked right|Commit )/);
  // Done today's row: the way, then how long it took and when it landed.
  expect(await page.evaluate((id) => deskCDoneLine(deskItem(deskSelection(), id)), ids.done)).toMatch(/^Quick( · took .*)?( · landed .*)?$/);
});

test("every item's row says the way it lands by, as plain words like its machine; a Desk with one way says none", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue, false);
  const rows = page.locator(".dkn-row[data-desk-item]");
  await expect(rows.first()).toBeVisible();
  await expect(page.locator(".dkn-way")).toHaveCount(0);
  // Two items on the list: one picked Quick, the other left to the Desk's default.
  const [a, b] = await rows.evaluateAll((els) => els.slice(0, 2).map((el) => el.dataset.deskItem));
  expect(b).toBeTruthy();
  await withWays(cue);
  await cue.change((st, a) => { st.desk.projects.flatMap((d) => d.items).find((i) => i.id === a).way = "Quick"; }, a);
  const wayOf = (id) => page.locator(`.dkn-row[data-desk-item="${id}"] .dkn-sub .dkn-way`);
  await expect(wayOf(a)).toHaveText("Quick");
  await expect(wayOf(b)).toHaveText("Standard");
  await expect(page.locator(`.dkn-row[data-desk-item="${b}"] .dkn-sub`)).toHaveText(/ · Standard$/);
  // Plain text like the machine: no border, no fill, no hover words.
  expect(await wayOf(a).evaluate((el) => { const s = getComputedStyle(el); return [el.localName, s.borderTopWidth, s.backgroundColor, el.title]; })).toEqual(["span", "0px", "rgba(0, 0, 0, 0)", ""]);
  // Back to one way: the rows say none again.
  await withWays(cue, false);
  await expect(page.locator(".dkn-way")).toHaveCount(0);
});
