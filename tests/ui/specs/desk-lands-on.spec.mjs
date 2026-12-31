// Which branch a Desk's finished work goes on (#1190, lands.js ldfOnto): on Settings → How does it land? (#1354): main,
// or Another branch with a box for its name, saved as you leave the box or press Enter. An item landed there says
// "Committed on <branch>" in How it lands at the top of its Activity (desk/c.js deskLandsTag, #1788).
import { test, expect, openDesk } from "./cue.mjs";

const openLand = (page) => page.evaluate(() => landsChange(deskSelection(), "land"));
const ontoOf = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args.lands.onto;

test("How does it land? asks which branch finished work goes on: main, or another branch you name", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openLand(page);
  const dlg = page.locator(".ld-dialog"), row = dlg.locator('[data-ld-key="onto"]');
  await expect(dlg.locator('[data-ld-q="land"]')).toHaveClass(/\bon\b/);
  await expect(dlg.locator('[data-ld-pane="land"] [data-ld-key="onto"]')).toHaveCount(1);
  await expect(row.locator(".ld-label")).toHaveText("Which branch does finished work go on?");
  await expect(row.locator("[data-ld-onto-pick]")).toHaveText(["main", "Another branch"]);
  await expect(row.locator('[data-ld-onto-pick="main"]')).toHaveAttribute("aria-checked", "true");
  await expect(row.locator(".ld-hint")).toHaveCount(0);
  await expect(row.locator("[data-ld-onto]")).toHaveCount(0);
  await expect(dlg.locator("[title]")).toHaveCount(0);
  // Another branch: a box for its name, ready to type in; nothing is saved till there's one.
  await row.locator('[data-ld-onto-pick="other"]').click();
  const box = row.locator("[data-ld-onto]");
  await expect(box).toBeFocused();
  await expect(row.locator(".ld-hint")).toContainText("Main isn't touched");
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  await box.pressSequentially("next");
  await expect(box).toHaveValue("next");
  await expect(box).toBeFocused();
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  // Enter saves it, with Undo; the sheet stays.
  await box.press("Enter");
  await expect.poll(() => ontoOf(cue)).toBe("next");
  await expect(dlg.locator(".ld-undo-t")).toHaveText("Saved: On next");
  await expect(dlg.locator('.ld-undo [data-ld="undo"]')).toBeVisible();
  // Opened again it shows the branch.
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await openLand(page);
  await expect(row.locator('[data-ld-onto-pick="other"]')).toHaveAttribute("aria-checked", "true");
  await expect(row.locator("[data-ld-onto]")).toHaveValue("next");
  // What happens after? names the branch: nothing runs after it there; GitHub sends that branch as set (#1457), only
  // Once my steps pass is for main.
  await dlg.locator('[data-ld-q="after"]').click();
  const after = dlg.locator('[data-ld-key="after"]'), push = dlg.locator('[data-ld-key="push"]');
  await expect(after.locator(".ld-label")).toHaveText("Once it's on next?");
  await expect(after.locator(".ld-hint").first()).toHaveText("An item is done once it's on next.");
  await expect(after.locator("button[disabled]")).toHaveText(["Deploy it only on main", "Run my steps only on main"]);
  await expect(after.locator('[data-ld-pick="nothing"]')).toHaveAttribute("aria-checked", "true");
  await expect(push.locator("button[disabled]")).toHaveText(["Once my steps pass only on main"]);
  await expect(push.locator('[data-ld-pick="ask"]')).toHaveAttribute("aria-checked", "true");
  // Main puts it back. GitHub was Ask me on next too, so nothing goes further than before: saved at once.
  await dlg.locator('[data-ld-q="land"]').click();
  await row.locator('[data-ld-onto-pick="main"]').click();
  await expect(row.locator("[data-ld-onto]")).toHaveCount(0);
  await expect.poll(() => ontoOf(cue)).toBe("");
  await expect(dlg.locator(".ld-qa-yes")).toHaveCount(0);
});

test("a branch name git won't take is refused when saved, and the screen stays", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openLand(page);
  const dlg = page.locator(".ld-dialog"), row = dlg.locator('[data-ld-key="onto"]');
  await row.locator('[data-ld-onto-pick="other"]').click();
  await row.locator("[data-ld-onto]").fill("bad name");
  await row.locator("[data-ld-onto]").press("Enter");
  await expect(page.locator(".toast")).toContainText("\"bad name\" isn't a name git takes for a branch");
  await expect(dlg).toHaveCount(1);
  await expect(dlg.locator(".ld-undo")).toHaveCount(0);
});

test("an item landed on the Desk's branch says where it was committed; one at work says nothing of it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await page.evaluate(() => deskOf(deskSelection()).items.find((i) => i.state === "working")?.id);
  await page.evaluate((id) => deskShow({ kind: "item", id }), id);
  const head = page.locator('.dkh:not([data-desk-head="desk"])').first();
  await expect(head).toBeVisible();
  // At the top of its Activity, in How it lands (#1788), not on its header's quiet line.
  await page.locator(".dk-right .dkn-stab", { hasText: "Activity" }).click();
  const act = page.locator(".dk-right .dkn-sact");
  await expect(act.locator(".dk-lands")).toHaveCount(0);
  await cue.change((st, id) => { Object.assign(st.desk.projects.flatMap((d) => d.items).find((i) => i.id === id), { state: "to_check", committed_on: "next" }); }, id);
  await expect(act.locator(".dkn-iblands .dk-lands")).toHaveText("Committed on next");
  await expect(head.locator(".dk-lands")).toHaveCount(0);
});
