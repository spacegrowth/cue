// Where an item lands (#1190, desk/c.js deskLandsTag): on its header's quiet line, "Lands on main ▾"; its menu has
// main and A branch…, which opens a box to type the branch in (Enter or Save keeps it). Once landed on a branch the
// item says "Committed on <branch>".
import { test, expect, openDesk } from "./cue.mjs";

const openId = (page) => page.evaluate(() => deskOf(deskSelection()).items.find((i) => i.state === "working" && !i.remote && !i.tree?.in_place)?.id);
const showItem = (page, id) => page.evaluate((id) => deskShow({ kind: "item", id }), id);

test("an item's Lands on picks main or a typed branch, and says so", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await openId(page);
  await showItem(page, id);
  const head = page.locator('.dkh:not([data-desk-head="desk"])').first(), tag = head.locator(".dk-lands");
  await expect(tag).toHaveText("Lands on main ▾");
  expect(await tag.evaluate((el) => el.title)).toBe("");
  await tag.click();
  const menu = page.locator(".dk-landsmenu");
  await expect(menu.locator("button[role=menuitemradio] > span:first-child")).toHaveText(["main ✓", "A branch…"]);
  await menu.locator("button", { hasText: "A branch…" }).click();
  const box = menu.locator(".dk-lands-q");
  await expect(box).toBeFocused();
  await box.fill("my-work");
  await page.keyboard.press("Enter");
  await cue.called("desk_item_branch", { id, branch: "my-work" });
  await expect(menu).toHaveCount(0);
  await expect(tag).toHaveText("Lands on my-work ▾");
  // Opened again, the branch box starts with it; Save keeps a new one.
  await tag.click();
  await expect(menu.locator("button[role=menuitemradio] > span:first-child")).toHaveText(["main", "A branch… ✓"]);
  await menu.locator("button", { hasText: "A branch…" }).click();
  await expect(box).toHaveValue("my-work");
  await box.fill("bad name");
  await menu.getByRole("button", { name: "Save" }).click();
  await expect(page.locator(".toast")).toContainText("Couldn't change where it lands: \"bad name\" isn't a name git takes for a branch");
  await expect(tag).toHaveText("Lands on my-work ▾");
  // Back to main.
  await tag.click();
  await menu.locator("button", { hasText: "main" }).first().click();
  await cue.called("desk_item_branch", { id, branch: "" });
  await expect(tag).toHaveText("Lands on main ▾");
});

test("an item landed on a branch says where it was committed", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await openId(page);
  await cue.change((st, id) => { Object.assign(st.desk.projects.flatMap((d) => d.items).find((i) => i.id === id), { state: "to_check", committed_on: "my-work" }); }, id);
  await showItem(page, id);
  const head = page.locator('.dkh:not([data-desk-head="desk"])').first();
  await expect(head.locator(".dk-lands")).toHaveText("Committed on my-work");
  await expect(head.locator("button.dk-lands")).toHaveCount(0);
});
