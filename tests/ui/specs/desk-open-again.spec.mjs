import { test, expect, openDesk } from "./cue.mjs";

// #1218: a closed Desk opens again from where you'd look for it: Open Desk again on its page, in the Desks menu in Close
// Desk's place, and its line in the Board's Desks drawer. Each brings its lead back and keeps its items.

/** Desk "cue" closed through Close Desk in the Desks menu, then the menu shut. */
async function closeCue(page, cue) {
  await page.locator('.top [data-hv-menu="desks"]').click();
  await page.locator('.top .hv-menu [data-hv-desk-close="cue"]').click();
  await page.locator('[data-act="desk-close-yes"]').click();
  await cue.called("desk_close", { id: "cue" });
}

test("Open Desk again on a closed Desk's page brings its lead and items back", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  const items = await page.evaluate(() => deskOf("cue").items.length);
  await closeCue(page, cue);
  const again = page.locator('.dk-closedline [data-desk-open-again="cue"]');
  await expect(again).toHaveText("Open Desk again");
  await again.click();
  await cue.called("desk_reopen", { id: "cue" });
  await expect(page.locator(".dk-closedline")).toHaveCount(0);
  await expect(page.locator(".dk-items .dk-closed-tag")).toHaveCount(0);
  expect(await page.evaluate(() => ({ closed: !!deskOf("cue").closed, lead: deskOf("cue").lead?.state, n: deskOf("cue").items.length }))).toEqual({ closed: false, lead: "live", n: items });
  // Back on the top bar's Desks menu, with Close Desk again.
  await page.locator('.top [data-hv-menu="desks"]').click();
  await expect(page.locator('.top .hv-menu [data-hv-desk="cue"]')).toHaveCount(1);
  await expect(page.locator('.top .hv-menu [data-hv-desk-close="cue"]')).toHaveCount(1);
});

test("the Desks menu on a closed Desk has Open Desk again in Close Desk's place", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await closeCue(page, cue);
  await page.locator('.top [data-hv-menu="desks"]').click();
  await expect(page.locator(".top .hv-menu [data-hv-desk-close]")).toHaveCount(0);
  await page.locator('.top .hv-menu [data-hv-desk-reopen="cue"]').click();
  await cue.called("desk_reopen", { id: "cue" });
  await expect(page.locator(".top .hv-menu")).toHaveCount(0);
  await expect(page.locator(".dk-closedline")).toHaveCount(0);
  await expect(page.locator('.top .hv-chip[data-hv-desk="cue"], .top .hv-open')).not.toHaveCount(0);
  expect(await page.evaluate(() => deskOf("cue").closed)).toBe(false);
});

test("a closed Desk's line on the Board opens it again; an open Desk's line only opens it", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await closeCue(page, cue);
  await page.locator('.switch-view [data-view="board"]').click();
  const fold = page.locator('[data-fold="desks"]');
  if ((await fold.getAttribute("aria-expanded")) !== "true") await fold.click();
  await page.locator('.dkw-line[data-desk-hand="cue"]').click();
  await cue.called("desk_reopen", { id: "cue" });
  await expect(page.locator(".dk-closedline")).toHaveCount(0);
  expect(await page.evaluate(() => ({ view, closed: deskOf("cue").closed, lead: deskOf("cue").lead?.state }))).toEqual({ view: "desk", closed: false, lead: "live" });

  await page.locator('.switch-view [data-view="board"]').click();
  if ((await fold.getAttribute("aria-expanded")) !== "true") await fold.click();
  await page.locator('.dkw-line[data-desk-hand="cue"]').click();
  expect(await cue.calls("desk_reopen")).toHaveLength(1);
});
