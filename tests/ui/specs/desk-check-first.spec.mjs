// Check before it lands (#1483, docs/reviews/own-flows-check-before-land-preview.md case 1): each way to land asks
// When do you check?, Once it's finished or Before it lands, saved as every change on Settings is. An item finished on
// a way that checks first waits on its own copy (finish step "try"): in Waiting on you under a label of its own, saying
// it's ready to try and not on main yet, with Looks right and Send back as an item to check has; the Desk counts them.
import { test, expect, openDesk } from "./cue.mjs";

/** The Desk's own way and a Try first way beside it, as the hub's view gives them. */
const withWays = (cue) => cue.change((st) => {
  const d = st.desk.projects.find((x) => x.project === "cue");
  d.lands.ways = [{ name: "Standard", when: "", check_steps: [], after_steps: [], base: true, check_first: false },
    { name: "Try first", when: "Changes to try on a copy first.", check_steps: [], after_steps: ["[Deploy] ./deploy.sh"], base: false, check_first: true }];
  d.lands.way_default = "";
});
const openWays = (page) => page.evaluate(() => landsChange(deskSelection(), "land"));
const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args.lands;

test("Each way asks When do you check?, the Desk's own too; a change is saved in the ways with Undo", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  await openWays(page);
  const dlg = page.locator(".ld-dialog"), ways = dlg.locator(".ld-way");
  await expect(ways).toHaveCount(2);
  const q = (n) => ways.nth(n).locator('[data-ld-key="check_first"]');
  await expect(q(0).locator(".ld-label")).toHaveText("When do you check?");
  await expect(q(0).locator("button")).toHaveText(["Once it's finished", "Before it lands"]);
  await expect(q(0).locator('button[aria-checked="true"]')).toHaveText("Once it's finished");
  await expect(q(0).locator(".ld-hint")).toHaveText("It lands and its steps after run; then it's with you to check.");
  await expect(q(1).locator('button[aria-checked="true"]')).toHaveText("Before it lands");
  await expect(q(1).locator(".ld-hint")).toHaveText("It waits on its own copy for your Looks right; then it lands and its steps after run.");
  // Only Try first checks first: How does it land?'s answer names it.
  await expect(dlg.locator('.ld-side-q[data-ld-q="land"] .ld-side-a')).toContainText("Try first: you check before it lands");
  // The Desk's own way to Before it lands: saved at once, in the same list, its own way first.
  await q(0).getByRole("radio", { name: "Before it lands" }).click();
  await expect.poll(async () => (await lastSet(cue))?.ways).toMatchObject([{ name: "Standard", base: true, check_first: true }, { name: "Try first", check_first: true }]);
  await expect(dlg.locator(".ld-undo")).toContainText("Ways to land");
  await expect(q(0).locator('button[aria-checked="true"]')).toHaveText("Before it lands");
  await expect(dlg.locator('.ld-side-q[data-ld-q="land"] .ld-side-a')).toContainText("you check before it lands");
  await expect(dlg.locator('.ld-side-q[data-ld-q="land"] .ld-side-a')).not.toContainText("Try first:");
  // Undo puts it back.
  await dlg.locator('[data-ld="undo"]').click();
  await expect.poll(async () => (await lastSet(cue))?.ways?.[0]).toMatchObject({ base: true, check_first: false });
  await expect(q(0).locator('button[aria-checked="true"]')).toHaveText("Once it's finished");
});

test("In the shared folder Before it lands can't be picked and says why; picking it turns that off (#2109)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  await page.evaluate(() => landsChange(deskSelection(), "run"));
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-part="where"][data-ld-pick="shared"]').click();
  await expect.poll(async () => (await lastSet(cue))?.where).toBe("shared");
  expect((await lastSet(cue)).ways).toMatchObject([{ base: true, check_first: false }, { name: "Try first", check_first: false }]);
  await openWays(page);
  const q = (n) => dlg.locator(".ld-way").nth(n).locator('[data-ld-key="check_first"]');
  for (const n of [0, 1]) {
    await expect(q(n).locator('button[aria-checked="true"]')).toHaveText("Once it's finished");
    await expect(q(n).locator("button[disabled]")).toHaveText("Before it lands needs each item in its own copy");
    await expect(q(n).locator(".ld-hint")).toHaveText("Before it lands needs each item in its own copy: in the shared folder its changes would wait among everyone else's.");
  }
});

test("An item to try before it lands is in Ready to check with a not on main yet tag, counted, with Looks right and Send back", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  const id = await page.evaluate(() => deskOf(deskSelection()).items.find((i) => i.holder && ["working", "queued"].includes(i.state))?.id);
  expect(id).toBeTruthy();
  await cue.change((st, id) => {
    const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === id);
    Object.assign(it, { state: "finishing", way: "Try first", finish: { step: "try", way: "Try first", at: Math.floor(Date.now() / 1000) } });
  }, id);
  const you = page.locator('[data-dkn-band="you"]');
  const row = you.locator(`.dk-it[data-desk-item="${id}"]`);
  await expect(row).toHaveCount(1);
  // Its way shows as the row's tag (#1482), so its line doesn't name it again.
  await expect(row.locator(".dkn-way")).toHaveText("Try first");
  // A "not on main yet" tag on its row (#1586), in place of a label of its own inside Ready to check, so its line
  // says only that it's ready to try; not in Landing, not at work.
  await expect(row.locator(".dkn-full")).toHaveText("Ready to try");
  await expect(row.locator(".dkn-sub .dkn-nomain")).toHaveText("not on main yet");
  await expect(you.locator(".dkn-sub-h, [data-dkn-sub]")).toHaveCount(0);
  await expect(page.locator(`[data-dkn-band="landing"] [data-desk-item="${id}"], [data-dkn-band="working"] [data-desk-item="${id}"]`)).toHaveCount(0);
  await expect(row.locator(".dkn-full")).not.toHaveClass(/turning/);
  // The Desk's head counts it.
  await expect(page.locator(".dkn-side .dkn-head")).toContainText("1 waiting to land");
  // Its row has Looks right; its page Looks right and Send back as an item to check has.
  await expect(row.locator('[data-desk-act="looks_right"]')).toHaveCount(1);
  // Where no tag sits beside it (the line of what to check, as its page and the mini window say it), it names its way.
  expect(await page.evaluate((id) => deskWhereLine(deskOf(deskSelection()).items.find((i) => i.id === id)).text, id)).toMatch(/^Try first · ready to try · not on main yet · /);
  await row.click();
  await expect(page.locator(`[data-desk-act="looks_right"][data-id="${id}"]`).filter({ hasText: "Looks right" }).first()).toBeVisible();
  await expect(page.locator(`[data-desk-act="send_back"][data-id="${id}"]`).first()).toBeVisible();
  // Looks right lets it go in: the same act as an item to check.
  await page.locator(`[data-desk-act="looks_right"][data-id="${id}"]`).filter({ hasText: "Looks right" }).first().click();
  await expect.poll(async () => (await cue.calls("desk_looks_right")).length).toBeGreaterThan(0);
  // It isn't done yet: it's landing.
  await expect(page.locator(".toast.show")).toHaveText("Landing it");
});

/** The ids of the first `n` items on the cue Desk that someone has at work, to turn into items to try. */
const workIds = (page, n) => page.evaluate((n) => deskOf(deskSelection()).items.filter((i) => i.holder && ["working", "queued"].includes(i.state)).slice(0, n).map((i) => i.id), n);
/** Item `id` finished and waiting to try, its finish `finish` as the hub gives it; `way` the one picked for it. */
const toTry = (cue, id, finish, way = "") => cue.change((st, [id, finish, way]) => {
  const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === id);
  Object.assign(it, { state: "finishing", way, finish });
}, [id, finish, way]);
const tryRow = (page, id) => page.locator(`[data-dkn-band="you"] .dk-it[data-desk-item="${id}"]`);

test("An item to try with no way of its own names none, not the Desk's default way", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  const [id] = await workIds(page, 1);
  await toTry(cue, id, { step: "try", way: "", at: Math.floor(Date.now() / 1000) });
  await expect(tryRow(page, id).locator(".dkn-full")).toHaveText("Ready to try");
  // Untagged too (its page's line): no name, though the Desk's default way is Standard.
  expect(await page.evaluate((id) => deskTryLine(deskOf(deskSelection()).items.find((i) => i.id === id)), id)).toBe("Ready to try · not on main yet");
  expect(await page.evaluate((id) => deskWhereLine(deskOf(deskSelection()).items.find((i) => i.id === id)).text, id)).toMatch(/^Ready to try · not on main yet · /);
});

test("An item to try whose row tag names another way keeps its own way's name in its line", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  const [id] = await workIds(page, 1);
  // Picked on Standard, finished by Try first: the tag says Standard, so the line must still say Try first.
  await toTry(cue, id, { step: "try", way: "Try first", at: Math.floor(Date.now() / 1000) }, "Standard");
  await expect(tryRow(page, id).locator(".dkn-way")).toHaveText("Standard");
  await expect(tryRow(page, id).locator(".dkn-full")).toHaveText("Try first · ready to try");
});

test("An item to try that main moved under says it changed since you looked", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  const [id] = await workIds(page, 1);
  await toTry(cue, id, { step: "try", way: "Try first", wait: "changed since you looked", at: Math.floor(Date.now() / 1000) }, "Try first");
  await expect(tryRow(page, id).locator(".dkn-full")).toHaveText(/(^Ready|^Try first · ready) to try · changed since you looked$/);
});

test("Two items to try: the Desk says 2 waiting to land", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await withWays(cue);
  const ids = await workIds(page, 2);
  expect(ids).toHaveLength(2);
  for (const id of ids) await toTry(cue, id, { step: "try", way: "Try first", at: Math.floor(Date.now() / 1000) }, "Try first");
  for (const id of ids) await expect(tryRow(page, id)).toHaveCount(1);
  await expect(page.locator(".dkn-side .dkn-head")).toContainText("2 waiting to land");
});

test("An item to try whose finish says only its step shows as one, its row and its page", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const [id] = await workIds(page, 1);
  await toTry(cue, id, { step: "try" });
  await expect(tryRow(page, id).locator(".dkn-full")).toHaveText("Ready to try");
  await expect(page.locator(".dkn-side .dkn-head")).toContainText("1 waiting to land");
  expect(await page.evaluate((id) => deskWhereLine(deskOf(deskSelection()).items.find((i) => i.id === id)).text, id)).toMatch(/^Ready to try · not on main yet · /);
  // Its page opens as any item's does (the fixture fails on any page error).
  await tryRow(page, id).click();
  await expect.poll(() => page.evaluate(() => deskOpen?.kind)).toBe("item");
  await expect(page.locator(`[data-desk-act="send_back"][data-id="${id}"]`).first()).toBeVisible();
});

test("An item to try's own page says Ready to try · not on main yet, as its row does, never Ready to check (#1506)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const [id] = await workIds(page, 1);
  await toTry(cue, id, { step: "try", at: Math.floor(Date.now() / 1000) });
  await cue.change((st, id) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === id), { check: { kind: "nothing", text: "tests show it" } }); }, id);
  await tryRow(page, id).click();
  const bar = page.locator(".dk-right .dkn-hc");
  await expect(bar.locator(".dkn-hcw b")).toHaveText("Ready to try · not on main yet · Nothing to try");
  await expect(bar).not.toContainText("Ready to check");
  // With steps to follow: folded it says How to try, opened its heading says Ready to try too.
  await cue.change((st, id) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === id), { check: { kind: "try", text: "open it", where: "Desk", do: "open it", expect: "it opens" } }); }, id);
  await expect(bar.locator(".dkn-hcc")).toHaveText("Ready to try · not on main yet · How to try");
  await expect(bar).not.toContainText("check");
});

test("A lone item to try isn't at work: the header's Desks menu doesn't say 1 working", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const it = d.items.find((i) => i.holder && ["working", "queued"].includes(i.state));
    Object.assign(it, { state: "finishing", way: "", finish: { step: "try", at: Math.floor(Date.now() / 1000) } });
    d.items = [it];
  });
  await page.locator('.top [data-hv-menu="desks"]').click();
  const going = page.locator('.top .hv-menu [data-hv-desk="cue"] .hv-rs');
  await expect(going).toHaveCount(1);
  await expect(going).not.toHaveText("1 working");
  expect(await page.evaluate(() => hvDeskGoing(deskOf("cue")).working)).toBe(0);
});
