// A loop's chat in Loops follows its lead's steps live (#984), as the Board's and the Desk's chats do: while the
// loop works, what it writes mid-turn and the steps it takes show in the chat as they come, not a blank chat until the
// round ends. It used to show nothing: the steps were only fetched for the Board's open chat and the Desk's.
import { test, expect } from "./cue.mjs";

test("a working loop's chat shows its lead's steps and what it writes as it goes", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const now = await page.evaluate(() => Date.now());
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "lead"), { state: "working", since_ms: Date.now() - 60000 }); });
  const step = (id, verb, subject, at, done = true) => ({ t: "step", id, kind: "run", verb, subject, mono: true, result: done ? "done" : "", bad: false, done, at_ms: at });
  const turn = (items) => ({ version: 2, turns: [{ at_ms: now - 30000, prompt: "", more: 0, items }] });
  const first = [step("s1", "Ran", "npm test", now - 20000), { t: "say", text: "Only one node test fails now; fixing the date check.", at_ms: now - 15000 }];
  await cue.override("session_steps", ({ sessionId }, t) => (sessionId === "lead" ? t : { version: 1, turns: [] }), turn(first));

  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat).toContainText("Only one node test fails now");
  await expect(chat.locator(".stx-line", { hasText: "npm test" })).toHaveCount(1);

  // A step taken while you watch comes into the chat by itself.
  await cue.override("session_steps", ({ sessionId }, t) => (sessionId === "lead" ? { ...t, version: 3 } : { version: 1, turns: [] }), turn([...first, step("s2", "Edited", "src/dates.js", now - 5000)]));
  await page.clock.runFor(2500);
  await expect(chat.locator(".stx-line", { hasText: "src/dates.js" })).toHaveCount(1);
  // The loop's own parts stay: its header and its tabs over the chat.
  await expect(page.locator(".lpv-mid .lpv-dkh")).toBeVisible();
  await expect(page.locator('.lpv-mid [data-lpv-stab="chat"]')).toHaveAttribute("aria-selected", "true");
});
