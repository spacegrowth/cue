// The wait on your request (#1534, design 5): a lead reply to you that was only Desk lines (SHOW: #N) has one live
// line at the foot of its chat while it's looked up, "Checking #N…" (#2064), not nothing; and while the lead works the turn Cue's tagged answer started, your
// next message reads as waiting on it, not "busy with something else". An untagged Cue notice still reads as busy
// elsewhere.
import { test, expect, openDesk } from "./cue.mjs";

/** The lead's thread: your question, its reply of only `SHOW: #d2` (stamped for you), then Cue's message it took
 *  (`tagged`: Cue's SHOW answer carrying your request's tag; else an untagged notice), mid-turn on it, and your next
 *  message on its way. */
const lay = (page, tagged) => page.evaluate((tagged) => {
  const s = sessionOf("lead"), t = Date.now() - 300000;
  s.thread = [
    { at_ms: t, role: "you", text: "Is the retry item done?", reqs: [t] },
    { at_ms: t + 10000, role: "agent", text: "SHOW: #d2", answers: "you", reqs: [t], took: [t] },
    tagged
      ? { at_ms: t + 20000, role: "you", cue: true, kind: "answer", reqs: [t], text: "#d2 in full: Retry the upload. Ready to check." }
      : { at_ms: t + 20000, role: "you", cue: true, kind: "notice", text: "Cue: #d3 landed on main." },
    { at_ms: t + 30000, role: "you", text: "and the next one after that?", pending: true, step: "delivered" },
  ];
  Object.assign(s, { state: "working", since_ms: t + 20000, compacting_ms: 0 });
  renderMain();
}, tagged);

test("a reply of only SHOW to your request: Checking #N… at the foot of the chat, and the lead works on your request", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await lay(page, true);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-wait .cv-what")).toHaveText("Checking #d2…");
  await expect(chat.locator(".cv-rv")).toHaveCount(0);
  const row = chat.locator(".cv-you", { hasText: "and the next one after that?" });
  await expect(row).toContainText("goes in at its next step");
  await expect(row).not.toContainText("busy with something else");
});

test("an untagged Cue notice starting the turn still reads as busy elsewhere", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await lay(page, false);
  const row = page.locator(".dk-chat .cv-you", { hasText: "and the next one after that?" });
  await expect(row).toContainText("Delivered · Desk lead is busy with something else");
});
