// #1060, what you tell a running loop's lead from its chat in Loops: Send under the box sends it (the Desk's own
// clicks take only the Desk's), it shows in the chat at once as yours, and the lead's reply shows under it. Its empty
// box says when the lead reads it: now when it's idle; at work, Cue keeps it and it goes at the next round. A loop over
// (or paused): its session is a chat like any other, answering now; closed, Resume & send brings it back.
import { test, expect } from "./cue.mjs";

/** The loop "Team view" picked in Loops, its lead (`lead`) in state `st` with nothing asked, its chat on screen. */
async function openLoopChat(cue, page, st) {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((state, st) => {
    state.items = state.items.filter((i) => i.session_id !== "lead");
    const s = state.sessions.find((x) => x.session_id === "lead");
    s.state = st;
    delete s.held;
    delete s.queued;
  }, st);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  await expect(page.locator(".lpv-mid .lpv-foot textarea")).toBeVisible();
}

test("idle lead: Send shows your message at once, it goes now, and the lead's reply shows under it", async ({ cue, page }) => {
  await openLoopChat(cue, page, "waiting");
  const box = page.locator(".lpv-mid .lpv-foot textarea");
  await expect(box).toHaveAttribute("placeholder", "Tell its lead… it reads this now");
  await box.fill("Why is the second test still red?");
  await page.locator(".lpv-mid .lpv-foot [data-desk-send]").click();
  await cue.called("send_to_session", { sessionId: "lead", text: "Why is the second test still red?" });
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat.locator(".cv-you").filter({ hasText: "Why is the second test still red?" })).toHaveCount(1);
  await expect(box).toHaveValue("");
  // Its answer comes in: under your message.
  await cue.change((state) => {
    const s = state.sessions.find((x) => x.session_id === "lead");
    s.state = "waiting";
    s.thread.push({ role: "agent", text: "It waits on the fixture the first one writes.", at_ms: state.now_ms || Date.now(), images: [] });
  });
  const reply = chat.getByText("It waits on the fixture the first one writes.");
  await expect(reply).toBeVisible();
  const order = await chat.evaluate((el) => { const t = el.innerText; return [t.indexOf("Why is the second test still red?"), t.indexOf("It waits on the fixture")]; });
  expect(order[0]).toBeGreaterThanOrEqual(0);
  expect(order[1]).toBeGreaterThan(order[0]);
});

test("lead at work: the box says it reads it at the next round, and Send shows it kept till then", async ({ cue, page }) => {
  await openLoopChat(cue, page, "working");
  const box = page.locator(".lpv-mid .lpv-foot textarea");
  await expect(box).toHaveAttribute("placeholder", "Tell its lead… it's at work: it reads this at the next round");
  await box.fill("Skip the flaky one for now");
  await page.locator(".lpv-mid .lpv-foot [data-desk-send]").click();
  await cue.called("send_to_session", { sessionId: "lead", text: "Skip the flaky one for now" });
  const kept = page.locator(".lpv-mid .lpv-chat").locator(".cv-you, .mg-you").filter({ hasText: "Skip the flaky one for now" });
  await expect(kept).toHaveCount(1);
  await expect(page.locator(".lpv-mid .lpv-chat")).toContainText("Not sent yet");
});

/** Its run (r1) ended: stopped, its round over. */
const loopOver = (cue, page) => page.evaluate(() => loopRuns.map((r) => (r.id === "r1" ? { ...r, status: "stopped", step: "" } : r))).then((runs) => cue.emit("loop-runs", runs));

test("a loop that's over: its box talks to its session as any chat, which answers under your message", async ({ cue, page }) => {
  await openLoopChat(cue, page, "waiting");
  await loopOver(cue, page);
  const box = page.locator(".lpv-mid .lpv-foot textarea");
  await expect(box).toHaveAttribute("placeholder", "Message its session… the loop is over, so it answers now, as any chat");
  await box.fill("What did you leave unfinished?");
  await page.locator(".lpv-mid .lpv-foot [data-desk-send]").click();
  await cue.called("send_to_session", { sessionId: "lead", text: "What did you leave unfinished?" });
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat.locator(".cv-you").filter({ hasText: "What did you leave unfinished?" })).toHaveCount(1);
  // Sent, not kept for a round: no Not sent yet.
  await expect(chat).not.toContainText("Not sent yet");
  await cue.change((state) => {
    const s = state.sessions.find((x) => x.session_id === "lead");
    s.state = "waiting";
    s.thread.push({ role: "agent", text: "Only the narrow-window layout.", at_ms: state.now_ms || Date.now(), images: [] });
  });
  await expect(chat.getByText("Only the narrow-window layout.")).toBeVisible();
  const order = await chat.evaluate((el) => { const t = el.innerText; return [t.indexOf("What did you leave unfinished?"), t.indexOf("Only the narrow-window layout.")]; });
  expect(order[1]).toBeGreaterThan(order[0]);
});

test("a loop that's over, its session closed: Resume & send brings it back with your message, still in Loops", async ({ cue, page }) => {
  await openLoopChat(cue, page, "waiting");
  await cue.change((state) => {
    const i = state.sessions.findIndex((x) => x.session_id === "lead");
    const [s] = state.sessions.splice(i, 1);
    (state.ended ||= []).unshift({ ...s, ended_ms: state.now_ms || Date.now() });
  });
  await loopOver(cue, page);
  const box = page.locator(".lpv-mid .lpv-foot textarea");
  await expect(box).toHaveAttribute("placeholder", "Message its session… it was closed, so sending resumes it first");
  await box.fill("Pick up the narrow layout");
  await page.locator(".lpv-mid .lpv-foot [data-lpv-wake]").click();
  await cue.called("resume_closed", { sessionId: "lead", message: "Pick up the narrow layout" });
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat.locator(".cv-you").filter({ hasText: "Pick up the narrow layout" })).toHaveCount(1);
  // Back: its live chat, your message in it, the page still Loops.
  await expect(page.locator(".lpv-mid .lpv-foot [data-desk-send]")).toBeVisible();
  await expect(chat.locator(".cv-you").filter({ hasText: "Pick up the narrow layout" })).toHaveCount(1);
  await expect(page.locator(".lpv")).toBeVisible();
});
