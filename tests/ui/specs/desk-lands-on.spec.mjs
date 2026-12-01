// Which branch a Desk's finished work goes on (#1190, lands.js ldfOnto): on Settings → When it's done, first: main,
// or Another branch with a box for its name, saved with the rest of the screen. An item landed there says
// "Committed on <branch>" on its header's quiet line (desk/c.js deskLandsTag).
import { test, expect, openDesk } from "./cue.mjs";

const openDone = (page) => page.evaluate(() => landsChange(deskSelection(), "done"));

test("When it's done asks which branch finished work goes on: main, or another branch you name", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openDone(page);
  const dlg = page.locator(".ld-dialog"), row = dlg.locator('[data-ld-key="onto"]');
  await expect(row.locator(".ld-label")).toHaveText("Which branch does finished work go on?");
  await expect(dlg.locator(".ld-q .ld-label").first()).toHaveText("Which branch does finished work go on?");
  await expect(row.locator("[data-ld-onto-pick]")).toHaveText(["main", "Another branch"]);
  await expect(row.locator('[data-ld-onto-pick="main"]')).toHaveAttribute("aria-checked", "true");
  await expect(row.locator(".ld-hint")).toHaveCount(0);
  await expect(row.locator("[data-ld-onto]")).toHaveCount(0);
  await expect(dlg.locator("[title]")).toHaveCount(0);
  // Another branch: a box for its name, ready to type in; Save comes on once there's one.
  await row.locator('[data-ld-onto-pick="other"]').click();
  const box = row.locator("[data-ld-onto]");
  await expect(box).toBeFocused();
  await expect(row.locator(".ld-hint")).toContainText("Main isn't touched");
  // The questions under it name the branch as it's typed: nothing runs after it and nothing goes to GitHub there.
  const after = dlg.locator('[data-ld-key="after"]'), push = dlg.locator('[data-ld-key="push"]');
  await expect(after.locator(".ld-label")).toHaveText("Once it's on main?");
  await box.pressSequentially("next");
  await expect(box).toHaveValue("next");
  await expect(box).toBeFocused();
  await expect(after.locator(".ld-label")).toHaveText("Once it's on next?");
  await expect(after.locator(".ld-hint").first()).toHaveText("An item is done once it's on next.");
  await expect(after.locator("button[disabled]")).toHaveText(["Deploy it only on main", "Run my steps only on main"]);
  await expect(after.locator('[data-ld-pick="nothing"]')).toHaveAttribute("aria-checked", "true");
  await expect(push.locator("button[disabled]")).toHaveText(["Right away only from main", "Ask me only from main"]);
  await expect(push.locator('[data-ld-pick="never"]')).toHaveAttribute("aria-checked", "true");
  await expect(dlg.locator(".ld-foot-t")).toHaveText("Unsaved changes");
  await dlg.locator('[data-ld="save"]').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands.onto).toBe("next");
  await expect(dlg).toHaveCount(0);
  // Opened again it shows the branch; main puts it back.
  await openDone(page);
  await expect(row.locator('[data-ld-onto-pick="other"]')).toHaveAttribute("aria-checked", "true");
  await expect(row.locator("[data-ld-onto]")).toHaveValue("next");
  await row.locator('[data-ld-onto-pick="main"]').click();
  await expect(row.locator("[data-ld-onto]")).toHaveCount(0);
  await dlg.locator('[data-ld="save"]').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands.onto).toBe("");
});

test("a branch name git won't take is refused when saved, and the screen stays", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await openDone(page);
  const dlg = page.locator(".ld-dialog"), row = dlg.locator('[data-ld-key="onto"]');
  await row.locator('[data-ld-onto-pick="other"]').click();
  await row.locator("[data-ld-onto]").fill("bad name");
  await dlg.locator('[data-ld="save"]').click();
  await expect(page.locator(".toast")).toContainText("\"bad name\" isn't a name git takes for a branch");
  await expect(dlg).toHaveCount(1);
});

test("an item landed on the Desk's branch says where it was committed; one at work says nothing of it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await page.evaluate(() => deskOf(deskSelection()).items.find((i) => i.state === "working")?.id);
  await page.evaluate((id) => deskShow({ kind: "item", id }), id);
  const head = page.locator('.dkh:not([data-desk-head="desk"])').first();
  await expect(head).toBeVisible();
  await expect(head.locator(".dk-lands")).toHaveCount(0);
  await cue.change((st, id) => { Object.assign(st.desk.projects.flatMap((d) => d.items).find((i) => i.id === id), { state: "to_check", committed_on: "next" }); }, id);
  await expect(head.locator(".dk-lands")).toHaveText("Committed on next");
});
