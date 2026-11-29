// #985, a loop's chat and its Now tab: the message that started the loop shows once (Cue sends its goal twice: asking
// for a check before round 1, then round 1 once you chose one, which reads as "Round 1 started"); its Money counts
// what the turn under way has used so far; the line under the chat says what a command does, not its shell text.
import { test, expect } from "./cue.mjs";

const GOAL = "Build the team view";

async function openLoop(page) {
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
}

test("the loop's start message shows once; round 1 after the check question is a quiet line", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const t0 = await page.evaluate(() => Date.now() - 20 * 60000);
  const msgs = [
    { role: "you", text: `${GOAL}\n\nThis is a loop Cue runs. Before any work, Cue needs a shell command it can run in /work/cue that tells when this is done (exit 0: done). Done when: the view shows the crew\n\nCHECK: the command` },
    { role: "agent", text: "CHECK: cargo test" },
    { role: "you", text: `${GOAL}\n\nThis is a loop Cue runs, up to 3 rounds. Done when \`cargo test\` passes.` },
    { role: "agent", text: "Round 1 is under way." },
  ].map((m, k) => ({ images: [], ...m, at_ms: t0 + k * 60000 }));
  await cue.change((st, msgs) => { Object.assign(st.sessions.find((x) => x.session_id === "lead"), { thread: msgs, state: "waiting" }); }, msgs);
  await openLoop(page);
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat.locator(".lpv-you", { hasText: "started the loop" })).toHaveCount(1);
  await expect(chat.locator(".lpv-brief")).toHaveCount(1);
  await expect(chat.locator(".lpv-div", { hasText: "Round 1 started" })).toHaveCount(1);
  // The brief is the first one: above the lead's CHECK line, the round-1 line under it.
  const order = await chat.evaluate((el) => [...el.querySelectorAll(".lpv-brief, .lpv-div, .cv-agent")].map((x) => (x.classList.contains("lpv-brief") ? "brief" : x.classList.contains("lpv-div") ? "round" : "reply")));
  expect(order.slice(0, 3)).toEqual(["brief", "reply", "round"]);
});

test("Money on the Now tab counts the turn under way; the working line says what its command does", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const now = await page.evaluate(() => Date.now());
  await cue.change((st, now) => { Object.assign(st.sessions.find((x) => x.session_id === "lead"), { state: "working", since_ms: now - 60000, doing: "Running: cd /work/cue && npm test -- --grep dates", doing_ms: now - 5000 }); }, now);
  const run = { t: "step", id: "s1", kind: "run", verb: "Running", subject: "npm test -- --grep dates", mono: true, result: "", bad: false, done: false, at_ms: now - 5000, desc: "run the date tests" };
  await cue.override("session_steps", ({ sessionId }, t) => (sessionId === "lead" ? t : { version: 1, turns: [] }), { version: 2, turns: [{ at_ms: now - 30000, prompt: "", more: 0, items: [run] }] });
  await openLoop(page);
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat.locator(".cv-status .cv-what")).toHaveText("Run the date tests");
  await expect(chat.locator(".cv-status")).not.toContainText("npm test");
  // $1.20 counted from round 1, $2.50 of the turn under way (the tick's live_usd).
  await page.evaluate(() => { loopRuns.find((x) => x.id === "r1").live_usd = 2.5; renderMain(); });
  await page.locator('.lpv-right [data-lpv-tab="now"]').click();
  await expect(page.locator(".lpv-right .lpv-lim", { hasText: "Money" })).toContainText("$3.70");
});
