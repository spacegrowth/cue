// What you asked the Desk lead comes back to your chat whoever it checked with (#2027): the lead's answer to its crew
// member's report, to another Desk's lead, or to a session's word that it stopped, carries your question (the hub's
// `reqs`), so it's the chat's with one small line saying which question it's for; Cue's message that brought it stays
// Activity's. A report the lead's own crew made, with no question of yours, stays Activity's whole.
import { test, expect, openDesk } from "./cue.mjs";

/** The lead's thread gets `msgs` (each { role, text, … }; `at`, `took`, `reqs` in minutes before now). */
const leadThread = async (cue, msgs) => {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, msgs) => {
    const now = Date.now(), ago = (t) => now - t * 60000;
    st.sessions.find((x) => x.session_id === "lead").thread.push(...msgs.map(({ at, took, reqs, ...m }) => ({ images: [], ...m, at_ms: ago(at), ...(took ? { took: took.map(ago) } : {}), ...(reqs ? { reqs: reqs.map(ago) } : {}) })));
  }, msgs);
};

const asked = "Which file holds the footer?";

/** You asked, the lead said it's checking, Cue's message of kind `kind` (`said`) came back with your question, and the
 *  lead answered `answer`. */
const checkedWith = (cue, kind, said, answer) => leadThread(cue, [
  { role: "you", text: asked, at: 9 },
  { role: "agent", text: "Let me check.\nCREW: look | find the footer's file", answers: "you", took: [9], reqs: [9], at: 8 },
  { role: "you", text: said, cue: true, kind, reqs: [9], at: 4 },
  { role: "agent", text: answer, answers: "you", took: [4], reqs: [9], at: 3 },
]);

/** The lead's answer `answer` is the chat's, once, marked with your question; Cue's message `said` isn't in the chat. */
async function markedInChat(page, said, answer) {
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const reply = chat.locator(".cv-agent", { hasText: answer });
  await expect(reply).toHaveCount(1);
  await expect(reply.locator(".dk-about")).toContainText("About your question");
  await expect(reply.locator(".dk-about")).toContainText(asked);
  await expect(chat).not.toContainText(said.split("\n")[0]);
}

test("the lead's answer to its crew member's report on your question is the chat's, marked with your question", async ({ page, cue }) => {
  await cue.open("desk");
  const said = "(Cue) Your crew member look finished. Its reply:\n\nfooter.rs\n\n(Tell it more with CREW TO: look | <message>; stop it with CREW STOP: look.)";
  await checkedWith(cue, "crew", said, "The footer is in footer.rs.");
  await markedInChat(page, said, "The footer is in footer.rs.");
});

for (const [kind, said, answer] of [
  ["crew", "(Cue) Your crew member look ran past its 10 minutes, so Cue stopped it. File an item if the job needs longer.", "My check ran too long; I'll file an item for it."],
  ["peer", "[From another Desk: Feature B · lead web-b]\nfooter.rs, in our copy\n\n(To answer: TELL DESK: Feature B | <your words>.)", "Feature B says footer.rs."],
  ["question", "(Cue) cue-1604's session on #d2 stopped before it answered what you asked it for the user.", "Its session stopped before it answered."],
]) {
  test(`the lead's answer after a ${kind} message carrying your question is the chat's, marked with your question: ${answer}`, async ({ page, cue }) => {
    await cue.open("desk");
    await checkedWith(cue, kind, said, answer);
    await markedInChat(page, said, answer);
  });
}

test("the lead's answer to its own crew's report, with no question of yours, stays in Activity", async ({ page, cue }) => {
  await cue.open("desk");
  await leadThread(cue, [
    { role: "you", text: "(Cue) Your crew member tidy finished. Its reply:\n\nNone.", cue: true, kind: "crew", at: 4 },
    { role: "agent", text: "No stale branches left.", answers: "cue", took: [4], at: 3 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-you-text").first()).toBeVisible();
  await expect(chat).not.toContainText("No stale branches left.");
  await expect(chat).not.toContainText("Your crew member tidy");
});
