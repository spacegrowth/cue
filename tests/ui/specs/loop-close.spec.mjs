// A loop's ⋯ menu in its chat header (#1508), as a session chat's header has one: what fits where the loop stands, each
// doing what the same button on its page does. Running: Pause, Stop. Once it has run: Set aside, Discard (a second press
// says what it undoes). A scheduled one: Pause schedule. A draft: Not now, Delete…. Then Close (as a Desk is closed: its
// run stops first, nothing is deleted, it sits under Closed at the bottom of the list, still opens) or Open again, and
// Delete (a second press).
import { test, expect } from "./cue.mjs";

const rowOf = (page, key) => page.locator(`.lpv-row[data-lp-sel="${key}"]`);
const pageOf = (page) => page.locator(".lpv-mid[data-loop-page]");
const moreOf = (page) => page.locator(".lpv-mid .dkh-acts [data-lp-more]");
const itemsOf = (page) => page.locator(".lpv-moremenu [role=menuitem]");
const itemOf = (page, label) => itemsOf(page).filter({ hasText: new RegExp(`^${label}`) });
/** The menu's choices by their words (each one's quiet line left out). */
const labels = (page) => itemsOf(page).evaluateAll((els) => els.map((b) => b.firstChild.textContent));
const groups = (page) => page.locator(".lpv-left .dk-gh");
const toLoops = (page) => page.locator('[data-view="loops"]').click();

test("a running loop's ⋯: Pause, Stop, Close, Delete, in the session chat header's menu; Stop ends the run", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l2").click();
  await page.locator(".lpv-right .lpv-rcb [data-lp-start]").click();
  await cue.called("loop_start");
  await moreOf(page).click();
  // The session chat header's ⋯ look: the same button and menu.
  await expect(page.locator(".lpv-mid .dkh-acts .more-wrap > .btn.more-btn")).toHaveText("⋯");
  await expect(page.locator(".lpv-mid .dkh-acts .more-menu")).toBeVisible();
  await expect(page.locator(".lpv-mid .dkh-acts [title]")).toHaveCount(0);
  expect(await labels(page)).toEqual(["Pause", "Stop", "Close", "Delete"]);
  const run = await page.evaluate(() => loopRuns[0].id);
  await itemOf(page, "Stop").click();
  await cue.called("loop_act", { id: run, act: "stop" });
  await expect(page.locator(".lpv-moremenu")).toHaveCount(0);
  await moreOf(page).click();
  expect(await labels(page)).not.toContain("Pause");
  await page.keyboard.press("Escape");
  await expect(page.locator(".lpv-moremenu")).toHaveCount(0);
});

test("a finished run's ⋯: Set aside and Discard, Discard taking a second press that says what it undoes", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  await toLoops(page);
  const run = await page.evaluate(() => loopRuns.find((r) => r.loop_id === "l-export").id);
  await rowOf(page, run).click();
  await moreOf(page).click();
  expect(await labels(page)).toEqual(["Set aside", "Discard"]);
  await itemOf(page, "Discard").click();
  await expect(page.locator(".lpv-moremenu")).toBeVisible();
  expect(await cue.calls("loop_act")).toEqual([]);
  await expect(itemsOf(page).last()).toHaveText(/^Discard: undo|^Nothing to undo/);
  await itemsOf(page).last().click();
  await cue.called("loop_act", { id: run, act: "discard" });
  await expect(page.locator(".lpv-moremenu")).toHaveCount(0);
});

test("a draft's ⋯: Not now takes it off the list; Delete… asks about its chat", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  const sid = await page.evaluate(() => state.sessions[0].session_id);
  await cue.override("new_session", (_args, sid) => ({ session_id: sid, detail: "Started Claude Code, runs in Cue" }), sid);
  await toLoops(page);
  const box = page.locator('.lpv-ask textarea[data-text="lp-ask"]');
  await box.fill("Keep the docs links working");
  await box.press("Enter");
  await expect(page.locator(`.lpv-mid[data-loop-ask="${sid}"]`)).toBeVisible();
  await moreOf(page).click();
  expect(await labels(page)).toEqual(["Not now", "Delete…"]);
  await itemOf(page, "Delete…").click();
  await expect(page.locator(".lpv-moremenu")).toHaveCount(0);
  await expect(page.locator('[role=alertdialog], .end-dialog').first()).toBeVisible();
  await page.keyboard.press("Escape");
  await moreOf(page).click();
  await itemOf(page, "Not now").click();
  await expect(rowOf(page, `ask:${sid}`)).toHaveCount(0);
  await expect(page.locator(".lpv-mid .lpv-ask")).toBeVisible();
});

test("Close on a running loop's ⋯ stops it, asks first, and moves it under Closed at the bottom; Open again brings it back", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l2").click();
  await page.locator(".lpv-right .lpv-rcb [data-lp-start]").click();
  await cue.called("loop_start");
  await expect(groups(page)).toHaveText(["Running 1", "Not run 1"]);

  await moreOf(page).click();
  await itemOf(page, "Close").click();
  await expect(page.locator(".lpv-moremenu")).toHaveCount(0);

  // Asked first, as Close Desk is: Cancel leaves it as it was.
  const dialog = page.locator('[role=alertdialog][aria-labelledby="lpc-title"]');
  await expect(dialog).toContainText("Its run stops first.");
  await dialog.locator("[data-lp-close-no]").click();
  await expect(dialog).toHaveCount(0);
  expect(await cue.calls("loop_close")).toEqual([]);

  await moreOf(page).click();
  await itemOf(page, "Close").click();
  await page.keyboard.press("Enter");
  expect((await cue.called("loop_close")).args).toMatchObject({ id: "l2", open: false });

  // Under Closed, last; it says closed; nothing deleted; it still opens, with Open again in place of Start.
  await expect(groups(page)).toHaveText(["Not run 1", "Closed 1"]);
  await expect(page.locator(".lpv-row").last()).toHaveAttribute("data-lp-sel", "l2");
  await expect(rowOf(page, "l2").locator(".dk-w")).toContainText("closed");
  expect(await cue.calls("loop_delete")).toEqual([]);
  await rowOf(page, "l1").click();
  await rowOf(page, "l2").click();
  await expect(pageOf(page)).toHaveAttribute("data-loop-page", "l2");
  await expect(pageOf(page).locator(".dkh-m")).toContainText("closed");
  await expect(page.locator(".lpv-right .lpv-rcb [data-lp-start]")).toHaveCount(0);

  await moreOf(page).click();
  expect(await labels(page)).toContain("Open again");
  expect(await labels(page)).not.toContain("Close");
  await itemOf(page, "Open again").click();
  await cue.called("loop_close", { id: "l2", open: true });
  await expect(groups(page).filter({ hasText: "Closed" })).toHaveCount(0);
  await expect(rowOf(page, "l2").locator(".dk-w")).not.toContainText("closed");
});

test("Open again on This loop's right opens a closed loop too", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l1").click();
  await moreOf(page).click();
  await itemOf(page, "Close").click();
  await page.keyboard.press("Enter");
  await cue.called("loop_close", { id: "l1", open: false });
  await page.locator(".lpv-right .lpv-rcb [data-lp-reopen]").click();
  await cue.called("loop_close", { id: "l1", open: true });
  await expect(page.locator(".lpv-right .lpv-rcb [data-lp-start]")).toBeVisible();
});

test("Delete in a loop's ⋯ takes a second press", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l1").click();
  await moreOf(page).click();
  expect(await labels(page)).toEqual(["Close", "Delete"]);
  await itemOf(page, "Delete").click();
  await expect(itemsOf(page).last()).toHaveText(/^Delete it/);
  expect(await cue.calls("loop_delete")).toEqual([]);
  await itemsOf(page).last().click();
  await cue.called("loop_delete", { id: "l1" });
  await expect(rowOf(page, "l1")).toHaveCount(0);
});
