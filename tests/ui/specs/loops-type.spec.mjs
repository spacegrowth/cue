// Loops text sizes (#1492): #767 removed --type-pill, and every rule in ui/styles/loops.css that still used it fell
// back to what it sat in: labels and hints came out as big as the field text, and a `font:` shorthand with it was
// dropped whole, so pills, output and keys lost the code font. Each now uses a current --type-* size.
import { test, expect } from "./cue.mjs";

/** Size and family of the first element matching `sel`, with the scale's own sizes to compare against. */
const fontOf = (page, sel) => page.evaluate((sel) => {
  const el = document.querySelector(sel);
  if (!el) return null;
  const cs = getComputedStyle(el), root = getComputedStyle(document.documentElement);
  return { size: parseFloat(cs.fontSize), family: cs.fontFamily, label: parseFloat(root.getPropertyValue("--type-label")), small: parseFloat(root.getPropertyValue("--type-small")) };
}, sel);
const mono = /mono|menlo/i;

test("New loop: NAME / RUNS labels and the hints are smaller than or equal to the field text, never bigger (#1492)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await page.locator('[data-view="loops"]').click();
  await page.evaluate(() => { lpOpen(); renderMain(); });
  await page.locator(".lp-form").waitFor();
  const field = await fontOf(page, ".lp-form .lp-f");
  const lab = await fontOf(page, ".lp-form .lp-lab");
  const hint = await fontOf(page, ".lp-form .lp-hint");
  expect(lab.size).toBe(lab.label);
  expect(hint.size).toBe(hint.small);
  expect(lab.size).toBeLessThanOrEqual(field.size);
  expect(hint.size).toBeLessThanOrEqual(field.size);
  expect(lab.family).not.toMatch(mono);
});

test("a loop's status pill and its test output are in the code font at the scale's sizes; the pill matches the Desk's (#1492)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all&chip=1" });
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-row[data-lp-sel="r1"]').click();
  await page.evaluate((sid) => { view = "board"; setActive(null, sid); renderMain(); }, "eng");
  const c = page.locator(".active-pane .lp-rec.lp-rec-top");
  await expect(c.locator(".lp-pill")).toHaveText("running");
  const pill = await fontOf(page, ".active-pane .lp-rec.lp-rec-top .lp-pill");
  expect(pill.family).toMatch(mono);
  expect(pill.size).toBe(pill.label);
  // The Desk's own pill (board.css .pill): same size and face.
  const desk = await page.evaluate(() => {
    const p = document.createElement("span"); p.className = "pill"; p.textContent = "running"; document.body.append(p);
    const cs = getComputedStyle(p), r = { size: parseFloat(cs.fontSize), family: cs.fontFamily, weight: cs.fontWeight }; p.remove(); return r;
  });
  expect(pill.size).toBe(desk.size);
  expect(pill.family).toBe(desk.family);

  // Test output: a <pre class="lp-out"> as a failing round shows it.
  const out = await page.evaluate(() => {
    const box = document.createElement("pre"); box.className = "lp-out"; box.textContent = "✗ parser::keeps_quotes";
    document.querySelector(".active-pane").append(box);
    const cs = getComputedStyle(box), root = getComputedStyle(document.documentElement);
    const r = { size: parseFloat(cs.fontSize), family: cs.fontFamily, small: parseFloat(root.getPropertyValue("--type-small")) }; box.remove(); return r;
  });
  expect(out.family).toMatch(mono);
  expect(out.size).toBe(out.small);
});

test("a run's Rounds: each round's label is in the code font at the label size (#1492)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-row[data-lp-sel="r1"]').click();
  await page.locator('.lpv-right[data-loop-side] [data-lpv-tab="rounds"]').click();
  await page.locator(".lpv-step > .lpv-k").first().waitFor();
  const k = await fontOf(page, ".lpv-step > .lpv-k");
  expect(k.family).toMatch(mono);
  expect(k.size).toBe(k.label);
});
