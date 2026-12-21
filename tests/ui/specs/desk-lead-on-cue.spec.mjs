// The lead's line while it works (#1848): "Thinking" only on a turn that answers your words; on one a session or Cue
// started, a quiet line saying what it's handling (which item, from whom), and that turn's words never drawn in the
// chat as they come. Whose the turn is comes from the hub (sessions/answers.rs live: `turn_answers`, `turn_took`).
import { test, expect, openDesk } from "./cue.mjs";

const SUMMARY = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>\n\n';
const RELAY = "From cue-1847 on #d5 (Header):\nIs the header meant to stay put on the narrow layout?\nAnswer it with NOTE: #d5 | <your words>.";

/** The lead at work on `msg` (the newest message of its thread), its turn as the hub says it (`answers`), the words
 *  it has written so far in its step feed (`said`). */
async function leadAtWork(cue, msg, answers, said) {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const t0 = await cue.page.evaluate(() => Date.now() - 10 * 60000);
  const thread = [
    { role: "you", text: `${SUMMARY}How is the header going?`, at_ms: t0 },
    { role: "agent", text: "The header is centred now.", answers: "you", took: [t0], at_ms: t0 + 60000 },
    { ...msg, at_ms: t0 + 120000 },
  ].map((m) => ({ images: [], ...m }));
  await cue.change((st, a) => {
    Object.assign(st.sessions.find((x) => x.session_id === "lead"), { thread: a.thread, state: "working", since_ms: a.at, doing: "", spinner: "", turn_answers: a.answers, turn_took: [a.at] });
  }, { thread, answers, at: t0 + 120000 });
  const turn = { at_ms: t0 + 120000, prompt: "", more: 0, items: [
    { t: "step", id: "s1", kind: "run", verb: "Ran", subject: "git log --oneline -3", mono: true, result: "done", bad: false, done: true, at_ms: t0 + 125000 },
    { t: "say", text: said, at_ms: t0 + 130000 },
  ] };
  await cue.override("session_steps", ({ sessionId }, turn) => (sessionId !== "lead" ? { version: 1, turns: [] } : { version: 1, turns: [turn] }), turn);
}

test("at work on a session's message: a quiet line names the item and the session, never Thinking, and its words stay out", async ({ page, cue }) => {
  await cue.open("desk");
  await leadAtWork(cue, { role: "you", text: RELAY, cue: true, kind: "question" }, "cue", "It stays put; I'll tell cue-1847 so.");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const line = chat.locator(".dk-lead-on");
  await expect(line).toContainText("Answering #d5's session, cue-1847");
  await expect(line.locator(".dk-pk-a")).toHaveText("#d5");
  await expect(chat.locator(".cv-think")).toHaveCount(0);
  // Its words as they come, and its steps, are Activity's from the first one: never drawn here, then moved.
  await expect(chat).not.toContainText("I'll tell cue-1847 so");
  await expect(chat.locator(".stx-line", { hasText: "git log --oneline -3" })).toHaveCount(0);
});

test("at work on Cue's notice: the quiet line says it's Cue's and which item", async ({ page, cue }) => {
  await cue.open("desk");
  await leadAtWork(cue, { role: "you", text: "#d5 (Header) finished: it's ready for your check.", cue: true, kind: "notice" }, "cue", "Looks fine to me.");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-lead-on")).toContainText("Handling Cue's message on #d5");
  await expect(chat.locator(".cv-think")).toHaveCount(0);
  await expect(chat).not.toContainText("Looks fine to me");
});

test("at work on your message: Thinking, with its words and steps in the chat as they come", async ({ page, cue }) => {
  await cue.open("desk");
  await leadAtWork(cue, { role: "you", text: `${SUMMARY}And the footer?` }, "you", "The footer is next; looking at it now.");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-lead-on")).toHaveCount(0);
  await expect(chat.locator(".cv-think")).toHaveText("Thinking");
  await expect(chat).toContainText("The footer is next");
  await expect(chat.locator(".stx-line", { hasText: "git log --oneline -3" })).toHaveCount(1);
});
