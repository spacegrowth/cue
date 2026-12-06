// No "Show all" in any chat (#1467): every message shows whole, however long or old, and your latest is never hidden.
// It used to fold all but the 3 newest replies, counted over the whole log: the lead's answers to Cue's notices (which
// go to Activity, not the chat) counted too, so a few of those after your reply folded it under Show all.
import { test, expect, openDesk } from "./cue.mjs";

const SUMMARY = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>';
const long = (w, n = 14) => Array.from({ length: n }, (_, i) => `${w} paragraph ${i}, long enough that the chat used to fold it under Show all.`).join("\n\n");

test("a long lead chat: every reply whole, no Show all, the latest in view even after behind-the-scenes turns", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(([older, latest, summary]) => {
    const lead = sessionOf("lead");
    let at = Date.now() - 3_600_000;
    const push = (role, text) => lead.thread.push({ at_ms: (at += 30_000), role, text });
    // A long chat: six long exchanges…
    older.forEach((t, n) => { push("you", `Question ${n}?`); push("agent", t); });
    // …your latest question and its long answer…
    push("you", "Where are we?");
    push("agent", latest);
    // …then four turns of only Cue's notices, each answered with Desk lines alone: Activity's, not the chat's.
    for (let n = 0; n < 4; n++) {
      push("you", `${summary}\n\nQueued: #d3 is next for cue-789 (busy with #d2); it goes to a fresh session at 23:2${n} if cue-789 is still busy.`);
      push("agent", `NOTE: #d3 | You're next for cue-789 (${n}).`);
    }
    renderMain();
  }, [Array.from({ length: 6 }, (_, n) => long(`Older ${n}`)), long("Latest"), SUMMARY]);

  const chat = page.locator(".dk-chat");
  const latest = chat.locator(".cv-agent", { hasText: "Latest paragraph 0" });
  await expect(latest).toHaveCount(1);
  // Nothing folds, and there's no Show all anywhere in the chat.
  await expect(chat.locator(".cv-agent.folded")).toHaveCount(0);
  await expect(chat.getByRole("button", { name: /^Show all/ })).toHaveCount(0);
  // The latest reply whole, to its last paragraph, and in view at the chat's end.
  await expect(latest.locator(".cv-text")).toContainText("Latest paragraph 13");
  await latest.locator(".cv-text p").last().scrollIntoViewIfNeeded();
  await expect(latest.locator(".cv-text p").last()).toBeInViewport();
  // The oldest reply whole too.
  await expect(chat.locator(".cv-agent", { hasText: "Older 0 paragraph 0" }).locator(".cv-text")).toContainText("Older 0 paragraph 13");
  // The notice answers stayed out of the chat (Activity has them).
  await expect(chat).not.toContainText("You're next for cue-789");
});
