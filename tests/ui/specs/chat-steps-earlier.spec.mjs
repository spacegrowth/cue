// A chat's replies from before a restart keep their steps (#1269). A session's step feed holds only its last turns,
// read from the end of its log; a Desk lead takes a turn every few seconds, so after a restart the steps under its
// earlier replies were gone. The chat now asks for the turns older than the feed's (session_steps_before, read from
// the whole log) when it shows replies that far back: in the lead's chat and in a session's alike.
import { test, expect, openDesk } from "./cue.mjs";

const step = (id, subject, at) => ({ t: "step", id, kind: "run", verb: "Ran", subject, mono: true, result: "done", bad: false, done: true, at_ms: at });
const turn = (at, items) => ({ at_ms: at, prompt: "", more: 0, items });
// The lead's chat (desk.json): your message at …3080000, its reply at …3140000, a Desk block at …3980000, its reply at
// …4040000. Its feed has only the turn after the Desk block; the one before is in its log.
const LEAD_PAST = 1793983085000, LEAD_LIVE = 1793983985000;
// host's chat: your message at …4040000, its reply at …4220000; it's at work on a newer turn.
const HOST_PAST = 1793984045000, HOST_LIVE = 1793984300000;
const FEEDS = {
  lead: { live: [turn(LEAD_LIVE, [step("l1", "git log", LEAD_LIVE + 5000)])], past: [turn(LEAD_PAST, [step("p1", "git status", LEAD_PAST + 10000), step("p2", "npm test", LEAD_PAST + 20000)])] },
  host: { live: [turn(HOST_LIVE, [step("h3", "cargo build", HOST_LIVE + 5000)])], past: [turn(HOST_PAST, [step("h1", "grep canvas", HOST_PAST + 10000), step("h2", "cargo test", HOST_PAST + 20000)])] },
};
const feeds = (cue, on = true) => cue.override("session_steps", ({ sessionId }, [f, on]) => (on && f[sessionId] ? { version: 2, partial: true, turns: f[sessionId].live } : { version: 0, turns: [] }), [FEEDS, on]);

test("the lead's and a session's earlier replies keep their steps, before and after a restart", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "waiting"; });
  await feeds(cue);
  await cue.override("session_steps_before", ({ sessionId }, f) => f[sessionId]?.past || [], FEEDS);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  // The earlier reply's turn, from the whole log, asked from the chat's first message up to the feed's first turn.
  await expect(chat.locator(".stx").filter({ hasText: "2 steps" })).toHaveCount(1);
  await expect(chat.locator(".stx").filter({ hasText: "git log" })).toHaveCount(1);
  // From the first message the chat shows (Earlier messages may have put older ones above the thread's).
  const asked = await cue.called("session_steps_before", { sessionId: "lead", beforeMs: LEAD_LIVE });
  expect(asked.args.fromMs).toBeLessThanOrEqual(1793983080000);

  // Restarted: while it's down its feed has nothing; once back, the earlier steps are there again.
  await feeds(cue, false);
  await page.clock.runFor(2500);
  await feeds(cue);
  await page.clock.runFor(2500);
  await expect(chat.locator(".stx").filter({ hasText: "2 steps" })).toHaveCount(1);
  // Opened, the older turn shows its steps.
  await chat.locator(".stx").filter({ hasText: "2 steps" }).locator(".stx-fold").click();
  await expect(chat.locator(".stx-line", { hasText: "npm test" })).toHaveCount(1);

  // A session's chat on the Desk: the same.
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const host = page.locator(".dk-right");
  await expect(host.locator(".stx").filter({ hasText: "2 steps" })).toHaveCount(1);
  expect((await cue.called("session_steps_before", { sessionId: "host", beforeMs: HOST_LIVE })).args.fromMs).toBeLessThanOrEqual(1793984040000);
});

test("a feed that has every turn asks for nothing older", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.override("session_steps", ({ sessionId }, f) => (f[sessionId] ? { version: 2, partial: false, turns: f[sessionId].live } : { version: 0, turns: [] }), FEEDS);
  await openDesk(page);
  await expect(page.locator(".dk-chat .stx").filter({ hasText: "git log" })).toHaveCount(1);
  await page.clock.runFor(2500);
  expect(await cue.calls("session_steps_before")).toEqual([]);
});
