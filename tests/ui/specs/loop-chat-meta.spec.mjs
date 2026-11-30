// #1011, a loop's chat header: its session's model, context and cache start the quiet line under the loop's name, as
// on the Desk chats (#1007, chatMetaLine), without the cost; then its project and when it runs. The line cuts from the
// right, so on a narrow window the model stays and the rest gives way. No Open its session button over it: it is the
// session's chat already (a Desk session's chat has none either: desk-layout.spec).
import { test, expect } from "./cue.mjs";

test("a loop's header starts with model · context · cache, no cost, and cuts from the right", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  // The cache countdown is a nudge, off until you turn nudges on (a8aaf12d8e); this scenario has them off.
  await cue.change((s) => { s.settings.insights = { ...s.settings.insights, on: true, cache: true }; });
  const now = await page.evaluate(() => Date.now());
  const meta = { model: "claude-opus-5-5", context: 620000, window: 1000000, cost: 4.2, last_call_ms: now - 56 * 60000, cache_ttl_s: 3600 };
  await cue.override("session_steps", ({ sessionId }, m) => (sessionId === "lead" ? { version: 1, meta: m, turns: [] } : { version: 1, turns: [] }), meta);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const line = page.locator(".lpv-mid .lpv-dkh .dkh-m");
  await expect(line.locator(".ap-meta")).toContainText("Opus 5.5");
  const text = await line.innerText();
  expect(text.startsWith("Opus 5.5")).toBe(true);
  expect(text).toContain("62% context");
  expect(text).toContain("cache");
  expect(text).not.toContain("$");
  expect(text).toContain("loop");
  // No Open its session over it: this is already its chat (#1011).
  await expect(page.locator(".lpv-mid .lpv-dkh")).not.toContainText("Open its session");
  await expect(page.locator(".lpv-mid [data-lp-chat]")).toHaveCount(0);
  // A narrow window: still one line, cut at its right end, the model still first.
  await page.setViewportSize({ width: 760, height: 800 });
  const box = await line.evaluate((el) => ({ wrap: getComputedStyle(el).whiteSpace, over: getComputedStyle(el).overflow, cut: getComputedStyle(el).textOverflow }));
  expect(box).toEqual({ wrap: "nowrap", over: "hidden", cut: "ellipsis" });
  expect((await line.innerText()).startsWith("Opus 5.5")).toBe(true);
});
