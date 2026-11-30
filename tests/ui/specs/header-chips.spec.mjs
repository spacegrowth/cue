// The header's chips (ui/board_motion.js headerChips): no "N live" chip and no "N waiting" count (#950); ← → still step
// through what waits on you.
import { test, expect } from "./cue.mjs";

test("no live chip and no waiting count; ← → still step through what waits on you, newest first", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await expect(page.locator(".top .lv-chip")).toHaveCount(0);
  await expect(page.locator(".top .hchips")).not.toContainText(" live");
  await expect(page.locator(".top .hchips")).not.toContainText("waiting");
  await expect(page.locator(".top .hchips")).not.toContainText("all clear");
  const want = await page.evaluate(() => state.items.filter((i) => i.kind === "waiting").sort((a, b) => b.created_ms - a.created_ms).map((i) => i.id));
  expect(want.length).toBe(6);
  await page.locator(".col.main").click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => page.evaluate((w) => w.indexOf(active?.id), want)).toBeGreaterThanOrEqual(0);
  const at = await page.evaluate((w) => w.indexOf(active?.id), want);
  // Opening a session puts the cursor in its box, ready to type (setActive → focusComposer), where ← → move the
  // cursor; step on from the board, as before the first →.
  await page.locator(".col.main").click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => page.evaluate(() => active?.id)).toBe(want[(at + 1) % want.length]);
});

test("⌘L still opens every live session, now in the middle of the window", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.keyboard.press("Meta+l");
  await expect(page.locator(".spot-scrim .lv-pop")).toBeVisible();
  await page.keyboard.press("Meta+l");
  await expect(page.locator(".lv-pop")).toHaveCount(0);
});
