// The add-on's place in the top bar and its full-window views (core/addon.js addOn.markAfterHtml, a view's `full`): a
// button right after Cue's mark, and a view drawn without the top bar (the strip that drags the window stays), which
// Back and Forward step through as any other. Without an add-on, the window has neither.
import { test, expect } from "./cue.mjs";

/** An add-on with a button after the mark that opens its full-window view, and an ordinary view beside it. */
async function withAddOn(page) {
  await page.evaluate(() => {
    addOn.markAfterHtml =() => `<button class="top-btn" data-view="whole">Whole</button>`;
    addOn.views.push({ id: "whole", full: true, label: () => "Whole", html: () => `<div class="board whole-page">whole page</div>` });
    addOn.views.push({ id: "part", label: () => "Part", html: () => `<div class="board">part page</div>` });
    renderMain();
  });
}

const switchViews = (page) => page.locator(".switch-view button").evaluateAll((els) => els.map((e) => e.dataset.view));

test("without an add-on: nothing after the mark, the switch as before, the top bar on every view", async ({ cue, page }) => {
  await cue.open("many-sessions");
  expect(await page.locator(".top .wordmark").evaluate((el) => el.nextElementSibling.className)).toBe("hchips");
  expect(await switchViews(page)).toEqual(["inbox", "board", "desk", "loops", "read"]);
  await expect(page.locator(".dragbar")).toHaveCount(1);
  for (const v of ["inbox", "desk", "loops", "read", "board"]) {
    await page.locator(`.switch-view [data-view="${v}"]`).click();
    await expect(page.locator(".top")).toHaveCount(1);
  }
});

test("the add-on's button sits right after Cue's mark", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await withAddOn(page);
  const next = page.locator(".top .wordmark + button");
  await expect(next).toHaveText("Whole");
  await expect(next).toHaveAttribute("data-view", "whole");
});

test("a full-window view: no switch button, no top bar, the drag strip stays", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await withAddOn(page);
  // Only the ordinary view gets a button in the switch.
  expect(await switchViews(page)).toEqual(["inbox", "board", "desk", "loops", "part", "read"]);
  await page.locator(".top .wordmark + button").click();
  await expect(page.locator(".whole-page")).toBeVisible();
  await expect(page.locator(".top")).toHaveCount(0);
  await expect(page.locator(".dragbar[data-tauri-drag-region]")).toHaveCount(1);
  // The ordinary view keeps the top bar.
  await page.evaluate(() => { view = "part"; renderMain(); });
  await expect(page.locator(".top")).toHaveCount(1);
});

test("Back and Forward step through a full-window view", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await withAddOn(page);
  await page.locator(".top .wordmark + button").click();
  await expect(page.locator(".whole-page")).toBeVisible();
  await page.keyboard.press("Meta+BracketLeft");
  await expect.poll(() => page.evaluate(() => view)).toBe("board");
  await expect(page.locator(".top")).toHaveCount(1);
  await page.keyboard.press("Meta+BracketRight");
  await expect.poll(() => page.evaluate(() => view)).toBe("whole");
  await expect(page.locator(".whole-page")).toBeVisible();
  await expect(page.locator(".top")).toHaveCount(0);
});
