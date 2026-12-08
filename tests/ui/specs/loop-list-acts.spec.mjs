// Every loop in the Loops list with its own Close (Open again once closed) and Delete… on its row (#1526), as the Desks
// list has Delete… on each Desk: Close asks first in Close's dialog and moves the loop under Closed, still listed; Open
// again brings it back; Delete… asks under the row (Cancel or Delete loop) before the loop goes. No hover text.
import { test, expect } from "./cue.mjs";

const WIDE = { width: 1600, height: 920 };
const rowOf = (page, key) => page.locator(`.lpv-left .lpv-row[data-lp-sel="${key}"]`);
const groups = (page) => page.locator(".lpv-left .dk-gh");
const toLoops = (page) => page.locator('[data-view="loops"]').click();

test("a row's Close asks first, moves the loop under Closed, and Open again on that row brings it back", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  // Shown on the row under the pointer, hidden on the others; no hover text anywhere in the list.
  await rowOf(page, "l1").hover();
  await expect(rowOf(page, "l1").locator(".lpv-ract")).toHaveText(["Close", "Delete…"]);
  await expect(rowOf(page, "l2").locator(".lpv-racts")).toBeHidden();
  await expect(page.locator(".lpv-left [title]")).toHaveCount(0);

  await rowOf(page, "l1").locator("[data-lp-row-close]").click();
  // The row's button doesn't open the loop; Close's dialog asks, Cancel leaves it be.
  await expect(page.locator(".lpv-mid[data-loop-page]")).toHaveCount(0);
  const dialog = page.locator('[role=alertdialog][aria-labelledby="lpc-title"]');
  await expect(dialog).toBeVisible();
  await dialog.locator("[data-lp-close-no]").click();
  expect(await cue.calls("loop_close")).toEqual([]);

  await rowOf(page, "l1").hover();
  await rowOf(page, "l1").locator("[data-lp-row-close]").click();
  await page.keyboard.press("Enter");
  await cue.called("loop_close", { id: "l1", open: false });
  // Still listed, under Closed at the bottom, with Open again in Close's place.
  await expect(groups(page).last()).toHaveText("Closed 1");
  await expect(page.locator(".lpv-left .lpv-row").last()).toHaveAttribute("data-lp-sel", "l1");
  await rowOf(page, "l1").hover();
  await expect(rowOf(page, "l1").locator(".lpv-ract")).toHaveText(["Open again", "Delete…"]);
  await rowOf(page, "l1").locator("[data-lp-reopen]").click();
  await cue.called("loop_close", { id: "l1", open: true });
  await expect(groups(page).filter({ hasText: "Closed" })).toHaveCount(0);
  await expect(page.locator(".lpv-mid[data-loop-page]")).toHaveCount(0);
});

test("a row's Delete… asks under the row first: Cancel keeps it, Delete loop removes it", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l2").hover();
  await rowOf(page, "l2").locator("[data-lp-row-del]").click();
  const ask = page.locator(".lpv-left .lpv-rconfirm");
  await expect(ask).toContainText("for good?");
  await expect(ask).toContainText("Its past runs stay in the list.");
  // Its buttons stay shown while it asks, the pointer elsewhere.
  await page.mouse.move(0, 0);
  await expect(rowOf(page, "l2").locator(".lpv-racts")).toBeVisible();
  await ask.locator("[data-lp-row-del-no]").click();
  await expect(ask).toHaveCount(0);
  expect(await cue.calls("loop_delete")).toEqual([]);

  // Esc is Cancel too.
  await rowOf(page, "l2").hover();
  await rowOf(page, "l2").locator("[data-lp-row-del]").click();
  await page.keyboard.press("Escape");
  await expect(ask).toHaveCount(0);

  await rowOf(page, "l2").hover();
  await rowOf(page, "l2").locator("[data-lp-row-del]").click();
  await ask.locator("[data-lp-row-del-yes]").click();
  await cue.called("loop_delete", { id: "l2" });
  await expect(rowOf(page, "l2")).toHaveCount(0);
  await expect(rowOf(page, "l1")).toHaveCount(1);
});

test("the open loop's row shows its Close and Delete… without the pointer; deleting it empties the middle", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l1").click();
  await page.mouse.move(0, 0);
  await expect(rowOf(page, "l1").locator(".lpv-racts")).toBeVisible();
  await rowOf(page, "l1").locator("[data-lp-row-del]").click();
  await page.locator(".lpv-left [data-lp-row-del-yes]").click();
  await cue.called("loop_delete", { id: "l1" });
  await expect(page.locator(".lpv-mid[data-loop-page]")).toHaveCount(0);
});
