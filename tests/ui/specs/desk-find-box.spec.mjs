// The box at the top of Items searches the Desk's lists as you type, and adds only when nothing matches (#1872,
// option A of #1871): by title, by the machine an item runs on, the "+ Add" row when none matches, ⌘Enter, Esc.
// SHOT_DIR=<folder> saves a picture of each step.
import { test, expect, openDesk } from "./cue.mjs";

const shot = async (page, name) => {
  if (process.env.SHOT_DIR) await page.locator(".dkn-items").first().screenshot({ path: `${process.env.SHOT_DIR}/find-box-${name}.png` });
};
const rows = (page) => page.locator(".dk-board .dkn-items [data-desk-item]");
const ids = async (page) => [...new Set(await rows(page).evaluateAll((els) => els.map((e) => e.dataset.deskItem)))].sort();

test("typing filters Items by title; Enter opens the first match; Esc clears and the whole list comes back", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const line = page.locator('.dk-qa [data-qa="line"]');
  await expect(line).toHaveAttribute("placeholder", "Search or add an item…");
  const all = await ids(page);
  expect(all.length).toBeGreaterThan(2);
  await shot(page, "1-rest");
  await line.pressSequentially("canvas");
  await expect.poll(() => ids(page)).toEqual(["d5"]);
  await expect(page.locator(".dk-find-hint")).toContainText("1 item matches");
  await expect(page.locator(".dk-find-add")).toHaveCount(0);
  // Search, Away and Pause stay on the one line.
  await expect(page.locator(".dkn-ih .dk-qa")).toHaveCount(1);
  await shot(page, "2-title");
  // Several words: each must be somewhere in the row; a number finds its item too.
  await line.fill("");
  await line.pressSequentially("#d3");
  await expect.poll(() => ids(page)).toEqual(["d3"]);
  // Esc: the box empties and every row is back.
  await line.press("Escape");
  await expect(line).toHaveValue("");
  await expect.poll(() => ids(page)).toEqual(all);
  await expect(page.locator(".dk-find-hint")).toHaveCount(0);
  await expect(line).toBeFocused();
  await shot(page, "4-esc");
  // Enter with a match opens it; nothing is added.
  await line.pressSequentially("canvas");
  await expect.poll(() => ids(page)).toEqual(["d5"]);
  await line.press("Enter");
  await expect.poll(() => page.evaluate(() => deskOpen && [deskOpen.kind, deskOpen.id])).toEqual(["item", "d5"]);
  expect((await cue.calls("desk_add")).length).toBe(0);
});

test("the machine an item runs on finds it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => {
    const it = state.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d3");
    it.machine = "ayla-mac";
    renderMain();
  });
  const line = page.locator('.dk-qa [data-qa="line"]');
  await line.pressSequentially("ayla");
  await expect.poll(() => ids(page)).toEqual(["d3"]);
  await expect(page.locator(".dk-find-hint")).toContainText("1 item matches");
  await shot(page, "2-machine");
  // Case doesn't matter, and the session holding it finds it too.
  await line.fill("");
  await line.pressSequentially("HOST-LEAD");
  await expect.poll(() => ids(page)).toContain("d5");
});

test("nothing matches: the top row adds what you typed (Enter); ⌘Enter adds even when something matches", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const line = page.locator('.dk-qa [data-qa="line"]');
  await line.pressSequentially("Read replies aloud on the Mac");
  await expect.poll(() => ids(page)).toEqual([]);
  const add = page.locator(".dk-find-add");
  await expect(add).toHaveText(/Add “Read replies aloud on the Mac” as an item/);
  await shot(page, "3-no-match");
  await line.press("Enter");
  await cue.called("desk_add", { project: "cue", kind: "", title: "Read replies aloud on the Mac" });
  await expect(line).toHaveValue("");
  await expect(add).toHaveCount(0);
  // A match, but ⌘Enter: it adds what you typed all the same.
  await line.pressSequentially("canvas");
  await expect.poll(() => ids(page)).toEqual(["d5"]);
  await line.press("Meta+Enter");
  await cue.called("desk_add", { project: "cue", kind: "", title: "canvas" });
  await expect(line).toHaveValue("");
});
