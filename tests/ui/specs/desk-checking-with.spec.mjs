// The quiet line under the Desk lead's reply for each session its NOTE lines told (#1874). A NOTE that only tells shows
// "Sent to <name>", gone once that session's turn takes it up (a reply of only Desk lines keeps it). A NOTE that asks
// has "Checking with <name>…" as the live line at the chat's foot (#2064, desk-lead-wait.spec.mjs), never under the
// reply, only till it's answered, the session's turn ends after it, or its item moves on to Ready to check, Done or
// Dropped; then the reply says how it went. Never an in-progress line for good. Item d5 is host-lead's, at work, in the desk scenario.
import { test, expect, openDesk } from "./cue.mjs";

const REPLY = "I'll tell host-lead.";
const NOTE = "Note from the Desk lead on Desk item #d5 (Host page): ";
const TELL = "check the footer too";
const ASK = "did you change the footer too?";

/** The lead's reply to your question 8 minutes ago, with its NOTE `words` to d5's holder (`bare`: only the NOTE). */
async function noted(cue, page, words, bare = false) {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, [reply, words, bare]) => {
    const now = Date.now(), q = now - 9 * 60000;
    st.sessions.find((x) => x.session_id === "lead").thread.push(
      { role: "you", text: "Did #d5 change the footer?", at_ms: q, images: [] },
      { role: "agent", text: `${bare ? "" : `${reply}\n`}NOTE: #d5 | ${words}`, answers: "you", took: [q], reqs: [q], at_ms: now - 8 * 60000, images: [] });
  }, [REPLY, words, bare]);
  await openDesk(page);
  return bare ? page.locator(".dk-chat .dk-checking") : page.locator(".dk-chat .cv-agent", { hasText: REPLY }).locator(".dk-checking");
}
/** host-lead's own chat gets the note `words` 7 minutes ago (`pending`: still waiting to go in), then `after`, and its `state`. */
const holderGets = (cue, words, after, state, pending = false) => cue.change((st, [note, after, state, pending]) => {
  const s = st.sessions.find((x) => x.session_id === "host"), now = Date.now();
  s.thread.push({ role: "you", text: note, cue: true, kind: "desk", at_ms: now - 7 * 60000, images: [], ...(pending ? { pending: true } : {}) },
    ...after.map((x) => ({ images: [], ...x, at_ms: now - 6 * 60000 })));
  if (state) s.state = state;
}, [NOTE + words, after, state, pending]);
/** While it waits: the live line at the foot says so, nothing under the reply (`line`). */
async function checking(page, line) {
  await expect(page.locator(".dk-chat .dk-wait .cv-what")).toHaveText("Checking with host-lead…");
  await expect(line).toHaveCount(0);
}
/** Settled: the reply says `words`, the live line is gone. */
async function settled(page, line, words) {
  await expect(line).toHaveText(words);
  await expect(page.locator(".dk-chat .dk-wait")).toHaveCount(0);
}
const hostState = (cue, state) => cue.change((st, state) => { st.sessions.find((x) => x.session_id === "host").state = state; }, state);
const writesBack = (cue) => cue.change((st) => {
  st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "you", text: "From host-lead on #d5 (Host page):\nthe footer is fine\nAnswer it with NOTE: #d5 | <your words>.", cue: true, kind: "question", at_ms: Date.now() - 60000, images: [] });
});

test("a NOTE to a working session: Sent to it while it waits to go in, gone once its turn takes it up (the reported case)", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, TELL);
  await expect(line).toHaveText("Sent to host-lead");
  await holderGets(cue, TELL, [], "working", true);
  await expect(line).toHaveText("Sent to host-lead");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").thread.at(-1).pending = false; });
  await expect(line).toHaveCount(0);
  await expect(page.locator(".dk-chat")).not.toContainText("Checking with");
});

test("a NOTE to an idle session: gone once it goes in and its turn takes it up", async ({ page, cue }) => {
  await cue.open("desk");
  await hostState(cue, "idle");
  const line = await noted(cue, page, TELL);
  await expect(line).toHaveText("Sent to host-lead");
  await holderGets(cue, TELL, [], "working");
  await expect(line).toHaveCount(0);
});

test("a reply that is only the NOTE keeps Sent to it once taken up, never a bare Checking", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, TELL, true);
  await holderGets(cue, TELL, [{ role: "agent", text: "Footer checked." }], "idle");
  await expect(line).toHaveText("Sent to host-lead");
  await expect(page.locator(".dk-chat")).not.toContainText("Checking");
});

test("a NOTE the session writes back about: it answered", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, TELL);
  await writesBack(cue);
  await settled(page, line, "host-lead answered");
});

test("a NOTE that asks: Checking with it; it just does the work and ends its turn: Asked it", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, ASK);
  await checking(page, line);
  await holderGets(cue, ASK, [{ role: "agent", text: "Ran the footer check; it passes." }], "idle");
  await settled(page, line, "Asked host-lead");
});

test("a NOTE that asks, taken up and still at it: Checking; once its turn ends: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, ASK);
  await holderGets(cue, ASK, [], "working");
  await checking(page, line);
  await hostState(cue, "idle");
  await settled(page, line, "Asked host-lead");
});

test("a NOTE that asks, answered in the session's own chat while at work: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, ASK);
  await holderGets(cue, ASK, [{ role: "agent", text: "On it: the footer too." }], "working");
  await settled(page, line, "Asked host-lead");
});

test("a note older than the reply in the session's chat doesn't count", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, ASK);
  await cue.change((st, note) => {
    const s = st.sessions.find((x) => x.session_id === "host"), now = Date.now();
    s.thread.push({ role: "you", text: note, cue: true, kind: "desk", at_ms: now - 30 * 60000, images: [] },
      { role: "agent", text: "Done earlier.", at_ms: now - 29 * 60000, images: [] });
  }, NOTE + ASK);
  await checking(page, line);
});

test("a NOTE that asks, and the session writes back: it answered", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, ASK);
  await writesBack(cue);
  await settled(page, line, "host-lead answered");
});

test("a NOTE that asks, its item moves on to Ready to check or Done: finished it; Dropped: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await noted(cue, page, ASK);
  const to = (s) => cue.change((st, s) => { st.desk.projects[0].items.find((i) => i.id === "d5").state = s; }, s);
  await to("to_check");
  await settled(page, line, "host-lead finished it");
  await to("done");
  await settled(page, line, "host-lead finished it");
  await to("dropped");
  await settled(page, line, "Asked host-lead");
});
