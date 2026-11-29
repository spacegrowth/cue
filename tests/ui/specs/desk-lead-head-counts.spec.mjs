// #1030, the Desk lead's header: "The Desk lead · N items · M working" sits at the right end of the quiet line under
// its name, as the Board's folder sits under its buttons; the line's start keeps chatMetaLine's model, context and cache
// (#1007). On a narrow window the line still cuts from the right: the counts give way first, the model stays.
import { test, expect, openDesk } from "./cue.mjs";

test("the Desk lead's role and counts sit at the quiet line's right, model and context at its left", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const now = await page.evaluate(() => Date.now());
  const meta = { model: "claude-opus-5-5", context: 390000, window: 1000000, cost: 4.2, last_call_ms: now - 5 * 60000, cache_ttl_s: 3600 };
  await cue.override("session_steps", (_a, m) => ({ version: 1, meta: m, turns: [] }), meta);

  const line = page.locator('.dk-right [data-desk-page="dispatcher"] .dkh-m');
  const left = line.locator(".dkh-ml"), side = line.locator(".dkh-side");
  await expect(left.locator(".ap-meta")).toContainText("Opus 5.5");
  await expect(side).toContainText(/^The Desk lead · \d+ items?/);
  // The left part is only the model, context and cache: no role or counts in it.
  expect((await left.innerText()).startsWith("Opus 5.5")).toBe(true);
  await expect(left).toContainText("context");
  await expect(left).not.toContainText("Desk lead");
  await expect(left).not.toContainText("items");

  // Positions: the model at the line's left edge, the counts against its right edge.
  const at = async () => line.evaluate((el) => {
    const r = el.getBoundingClientRect(), l = el.querySelector(".dkh-ml").getBoundingClientRect(), s = el.querySelector(".dkh-side").getBoundingClientRect();
    const cs = getComputedStyle(el.querySelector(".dkh-side"));
    return { lineL: r.left, lineR: r.right, lineW: r.width, lL: l.left, lR: l.right, sL: s.left, sR: s.right, sW: s.width, wrap: cs.whiteSpace, over: cs.overflow, cut: cs.textOverflow };
  });
  const wide = await at();
  expect(Math.abs(wide.lL - wide.lineL)).toBeLessThan(2);
  expect(Math.abs(wide.sR - wide.lineR)).toBeLessThan(2);
  expect(wide.sL).toBeGreaterThan(wide.lR);

  // A narrow window: still one line, the counts cut at their right end and never more than half of it, the model first.
  await page.setViewportSize({ width: 760, height: 800 });
  const narrow = await at();
  expect({ wrap: narrow.wrap, over: narrow.over, cut: narrow.cut }).toEqual({ wrap: "nowrap", over: "hidden", cut: "ellipsis" });
  expect(narrow.sW).toBeLessThanOrEqual(narrow.lineW / 2 + 1);
  expect(Math.abs(narrow.sR - narrow.lineR)).toBeLessThan(2);
  expect(narrow.sL).toBeGreaterThanOrEqual(narrow.lR);
  expect((await left.innerText()).startsWith("Opus 5.5")).toBe(true);
});
