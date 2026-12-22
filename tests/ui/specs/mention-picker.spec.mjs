// "@" and "#" in every chat's box (#1870, chat/mention.js): "@" lists the Desk's sessions, "#" its items by number and
// title, only at the start of a word; it narrows as you type, ↑ / ↓ and Enter or Tab put the pick in (nothing is sent),
// and Esc, a space or Backspace past the "@" or "#" close it with the text as typed. Enter sends when nothing is listed.
// SHOT_DIR=<folder> saves a picture of each list.
import { test, expect, openDesk } from "./cue.mjs";

const leadBox = (page) => page.locator(".dk-right .foot:not(.held) .composer textarea");
const menu = (page) => page.locator(".dk-right .at-menu");
const rows = (page) => menu(page).locator(".cmd-row");
/** The box with the list over it (the list sits above the box, outside its own frame). */
const shot = async (page, name) => {
  if (!process.env.SHOT_DIR) return;
  const f = await page.locator(".dk-right .foot:not(.held) .field").boundingBox(), m = await menu(page).boundingBox();
  const y = Math.min(f.y, m.y) - 8;
  await page.screenshot({ path: `${process.env.SHOT_DIR}/${name}.png`, clip: { x: f.x - 8, y, width: f.width + 16, height: f.y + f.height + 8 - y } });
};

test.beforeEach(async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await leadBox(page).click();
});

test("# lists the Desk's items, open ones first, newest first; a title word narrows it; Enter puts the number in", async ({ page, cue }) => {
  const box = leadBox(page);
  await box.pressSequentially("see #");
  await expect(rows(page).locator("b")).toHaveText(["#d6", "#d5", "#d4", "#d3", "#d2", "#d1", "#d9", "#d8", "#d7"]);
  await expect(rows(page).first().locator("span")).toHaveText("Tidy the Settings copy");
  await expect(rows(page).first().locator("i")).toHaveText("task");
  await expect(rows(page).nth(6).locator("i")).toHaveText("done");
  await expect(rows(page).first()).toHaveClass(/\bon\b/);
  await expect(rows(page).first(), "no hover text").not.toHaveAttribute("title", /.*/);
  await shot(page, "hash-list");
  await box.pressSequentially("hos");
  await expect(rows(page).locator("b"), "a word of the title").toHaveText(["#d5", "#d9"]);
  await box.press("ArrowDown");
  await expect(rows(page).nth(1)).toHaveClass(/\bon\b/);
  await box.press("Enter");
  await expect(box).toHaveValue("see #d9 ");
  await expect(menu(page)).toHaveCount(0);
  expect(await cue.calls("desk_send"), "picking sends nothing").toHaveLength(0);
  // With nothing listed, Enter sends as usual.
  await box.pressSequentially("please");
  await box.press("Enter");
  await cue.called("desk_send", { project: "cue" });
});

test("@ lists the lead's crew, then the Desk's other sessions, never the one you write to; Tab picks", async ({ page }) => {
  const box = leadBox(page);
  await box.pressSequentially("ask @");
  await expect(rows(page).locator("b")).toHaveText(["@search-centre", "@focus-fix", "@host-lead"]);
  await expect(rows(page).last().locator("i")).toHaveText("session");
  await shot(page, "at-list");
  await box.pressSequentially("ho");
  await expect(rows(page).locator("b")).toHaveText(["@host-lead"]);
  await box.press("Tab");
  await expect(box).toHaveValue("ask @host-lead ");
  await expect(box).toBeFocused();
});

test("a session's own box lists the same: its Desk's lead for @, the items for #", async ({ page }) => {
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const box = leadBox(page);
  await box.click();
  await box.pressSequentially("@");
  await expect(rows(page).locator("b")).toHaveText(["@web-lead"]);
  await expect(rows(page).first().locator("i")).toHaveText("lead");
  await box.press("Enter");
  await box.pressSequentially("#tid");
  await expect(rows(page).locator("b")).toHaveText(["#d6"]);
  await box.press("Enter");
  await expect(box).toHaveValue("@web-lead #d6 ");
});

test("only at a word's start: never in an email or a word", async ({ page }) => {
  const box = leadBox(page);
  await box.pressSequentially("mail me@ho and C#d");
  await expect(menu(page)).toHaveCount(0);
});

test("Esc, a space and Backspace past the mark close it, the text left as typed", async ({ page }) => {
  const box = leadBox(page);
  await box.pressSequentially("#d");
  await expect(menu(page)).toBeVisible();
  await box.press("Escape");
  await expect(menu(page)).toHaveCount(0);
  await expect(box).toHaveValue("#d");
  await expect(box).toBeFocused();
  await box.pressSequentially(" ");
  await expect(menu(page)).toHaveCount(0);
  await expect(box).toHaveValue("#d ");
  await box.pressSequentially("@h");
  await expect(menu(page)).toBeVisible();
  await box.press("Backspace");
  await expect(menu(page)).toBeVisible();
  await box.press("Backspace");
  await expect(menu(page)).toHaveCount(0);
  await expect(box).toHaveValue("#d ");
});
