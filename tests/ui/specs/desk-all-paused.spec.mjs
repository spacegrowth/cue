// "All N in progress →" under Working counts only what's at work or landing, never a paused item (#1775), and All
// items keeps paused (and stopped, waiting for a resume) items under a Paused state of their own.
import { test, expect, openDesk } from "./cue.mjs";

const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`);
const band = (page, k) => page.locator(`.dkn-items .dkn-b-${k}`);
const facet = (page, v) => page.locator(`.ai-rail [data-ai-f="state"][data-v="${v}"]`);

test("a paused item isn't counted in progress: Working's line matches its rows, and All items shows it under Paused", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // #d3 and #d5 at work; pause #d5 from its row's ⋯.
  await row(page, "d5").locator(":scope > .dkn-rwrap > .dkn-rmore").click();
  await page.locator('.dkn-items .dk-moremenu [data-desk-act="pause"]').click();
  await expect(band(page, "paused").locator('[data-desk-item="d5"]')).toHaveCount(1);
  await expect(band(page, "working").locator('[data-desk-item="d5"]')).toHaveCount(0);
  // All items, every state shown: one in progress (#d3), #d5 under Paused.
  await page.evaluate(() => allItemsOpen("cue"));
  await expect(facet(page, "work").locator(".ai-fm")).toHaveText("1");
  await expect(facet(page, "paused").locator(".ai-fl")).toHaveText("Paused");
  await expect(facet(page, "paused").locator(".ai-fm")).toHaveText("1");
  await facet(page, "paused").click();
  await expect(page.locator(".ai-list [data-ai-row]")).toHaveCount(1);
  await expect(page.locator('.ai-list [data-ai-row="d5"]')).toHaveCount(1);
  await page.locator("[data-ai-close]").click();
  // Working's line into All items: with nothing hidden, the count is its own rows', so no "All 2 in progress".
  const shown = await band(page, "working").locator(".dkn-row[data-desk-item]").count();
  await expect(band(page, "working").locator(".dkn-allln")).toHaveCount(0);
  expect(shown).toBe(1);
});
