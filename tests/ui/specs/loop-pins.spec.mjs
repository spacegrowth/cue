// Loops pinned (#1516), as Desks are: the top bar's Loops ▾ menu (each loop with a pin) and the pinned loops as chips
// after it, and a Pinned group above the rest of the Loops list. Pins are Cue's (loop_pin), so they come back after a
// restart (?pins=, as loops_list reads them then). Screenshots of both, beside the Desk's own Desks ▾ menu.
import { test, expect, deskPick } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

const WIDE = { width: 1600, height: 920 };
const loops = (page) => page.locator('[data-view="loops"]').click();
/** A screenshot compared with its baseline, nothing under the pointer, fonts in, two frames drawn. */
async function shot(page, name) {
  await page.mouse.move(0, 0);
  await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
  const r = compareShot(name, await page.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
  expect(r.differ, `${name}: pixels that differ from baseline/${name}.png (see shots/${name}.diff.png)`).toBe(0);
}

test("a loop pinned from the Loops menu is a chip in the top bar and the first in the list's Pinned group", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await cue.open("board-waiting", { flags: "runs=t", frozen: true });
  await loops(page);
  // Nothing pinned yet: the menu chip reads Loops, no Pinned group.
  await expect(page.locator('.top [data-hv-menu="loops"]')).toHaveText("Loops");
  await expect(page.locator(".lpv-left .lpv-pins")).toHaveCount(0);
  await page.locator('.top [data-hv-menu="loops"]').click();
  const row = page.locator('.top .hv-menu .hv-row[data-lp-head="lpr"]');
  await expect(row.locator(".hv-rn")).toHaveText("Review each PR");
  await expect(row.locator(".hv-rs")).toHaveText("scheduled");
  await row.locator("[data-lp-pin]").click();
  await cue.called("loop_pin", { id: "lpr", pinned: true });
  // The menu stays open, its pin lit; the chip is in the top bar, the loop on top of the list and only there.
  await expect(row.locator('[data-lp-pin][aria-pressed="true"]')).toHaveCount(1);
  await expect(page.locator('.top .hv-chip[data-lp-head="lpr"]')).toHaveText("Review each PR");
  await expect(page.locator('.lpv-left .lpv-pins [data-lp-sel="lpr"]')).toHaveCount(1);
  await expect(page.locator('.lpv-left .dkn-list [data-lp-sel="lpr"]')).toHaveCount(0);
  // Esc closes the menu; the chip opens its loop.
  await page.keyboard.press("Escape");
  await expect(page.locator(".top .hv-menu")).toHaveCount(0);
  await page.locator('.top .hv-chip[data-lp-head="lpr"]').click();
  await page.locator('.lpv-mid[data-loop-page="lpr"]').waitFor();
  await expect(page.locator('.top .hv-chip[data-lp-head="lpr"]')).toHaveClass(/hot/);
});

test("a row's pin pins and unpins it; a fourth pin says to unpin one first", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await cue.open("board-waiting", { flags: "runs=t&pins=lmain,lpr", frozen: true });
  await loops(page);
  // Pinned before the restart: back in the order pinned, in the list and the top bar.
  await expect(page.locator(".lpv-left .lpv-pins [data-lp-sel]")).toHaveCount(2);
  expect(await page.locator(".lpv-left .lpv-pins [data-lp-sel]").evaluateAll((rs) => rs.map((r) => r.dataset.lpSel))).toEqual(["lmain", "lpr"]);
  expect(await page.locator(".top .hv-chip[data-lp-head]").evaluateAll((cs) => cs.map((c) => c.dataset.lpHead))).toEqual(["lmain", "lpr"]);
  // A row's pin: pinned at the end, the row not opened.
  const deps = page.locator('.lpv-left [data-lp-sel="ldeps"]');
  await deps.hover();
  await deps.locator("[data-lp-pin]").click();
  await cue.called("loop_pin", { id: "ldeps", pinned: true });
  await expect(page.locator(".lpv-mid[data-loop-page]")).toHaveCount(0);
  expect(await page.locator(".top .hv-chip[data-lp-head]").evaluateAll((cs) => cs.map((c) => c.dataset.lpHead))).toEqual(["lmain", "lpr", "ldeps"]);
  // A fourth: refused, said so.
  const bundle = page.locator('.lpv-left [data-lp-sel="lbundle"]');
  await bundle.hover();
  await bundle.locator("[data-lp-pin]").click();
  await expect(page.locator(".toast", { hasText: "3 pinned at most: unpin one first" })).toBeVisible();
  await expect(page.locator(".lpv-left .lpv-pins [data-lp-sel]")).toHaveCount(3);
  // Unpinned from its row in Pinned: back in its group.
  await page.locator('.lpv-left .lpv-pins [data-lp-sel="lmain"] [data-lp-pin]').click();
  await cue.called("loop_pin", { id: "lmain", pinned: false });
  await expect(page.locator('.lpv-left .lpv-pins [data-lp-sel="lmain"]')).toHaveCount(0);
  await expect(page.locator('.lpv-left .dkn-list [data-lp-sel="lmain"]')).toHaveCount(1);
});

test("a pinned loop that's closed goes under Closed, and is back in Pinned once opened again", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await cue.open("board-waiting", { flags: "runs=t&pins=lmain,ldeps", frozen: true });
  await loops(page);
  await page.evaluate(() => invoke("loop_close", { id: "ldeps" }).then(loopsRead));
  await expect(page.locator('.lpv-left .lpv-pins [data-lp-sel="ldeps"]')).toHaveCount(0);
  await expect(page.locator('.lpv-left .dkn-list [data-lp-sel="ldeps"]')).toContainText("closed");
  await expect(page.locator('.lpv-left .dkn-list [data-lp-sel="ldeps"] [data-lp-pin]')).toHaveCount(0);
  await expect(page.locator('.top .hv-chip[data-lp-head="ldeps"]')).toHaveCount(0);
  await page.evaluate(() => invoke("loop_close", { id: "ldeps", open: true }).then(loopsRead));
  await expect(page.locator('.lpv-left .lpv-pins [data-lp-sel="ldeps"]')).toHaveCount(1);
});

test("screen: loops-pinned and loops-pins-menu, beside desk-pins-menu", async ({ cue, page }) => {
  await page.setViewportSize(WIDE);
  await page.addInitScript(() => document.addEventListener("DOMContentLoaded", () => {
    const s = document.createElement("style");
    s.textContent = "*, *::before, *::after { caret-color: transparent !important; }";
    document.head.appendChild(s);
  }));
  // The Desk's Desks ▾ menu open, its pins and chips: what Loops copies.
  await cue.open("desk", { frozen: true });
  await deskPick(page, "cue");
  await page.locator('.top [data-hv-menu="desks"]').click();
  await page.locator(".top .hv-menu .hv-row[data-hv-desk]").first().waitFor();
  await shot(page, "desk-pins-menu");
  // Loops with two pinned, one of them open; then its Loops ▾ menu open.
  await cue.open("board-waiting", { flags: "runs=t&pins=lmain,lpr", frozen: true });
  await loops(page);
  await page.locator('.lpv-left .lpv-pins [data-lp-sel="lpr"]').click();
  await page.locator('.lpv-mid[data-loop-page="lpr"]').waitFor();
  await shot(page, "loops-pinned");
  await page.locator('.top [data-hv-menu="loops"]').click();
  await page.locator('.top .hv-menu .hv-row[data-lp-head="lpr"]').waitFor();
  await shot(page, "loops-pins-menu");
});
