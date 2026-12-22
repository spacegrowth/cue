// "Checking with <session>…" under the Desk lead's reply (#1874): it settles once that session has acted on the
// lead's NOTE, by any of: its message back, its answer or turn's end after the note went in, or its item moving on
// to Ready to check, Done or Dropped. It never stays on for good. Item d5 is host-lead's, at work, in the desk scenario.
import { test, expect, openDesk } from "./cue.mjs";

const REPLY = "I'll ask host-lead.";
const NOTE = "Note from the Desk lead on Desk item #d5 (Host page): check the footer too";

/** The lead's reply to your question, with its NOTE to d5's holder, 8 minutes ago. */
async function asked(cue, page) {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, reply) => {
    const now = Date.now(), q = now - 9 * 60000;
    st.sessions.find((x) => x.session_id === "lead").thread.push(
      { role: "you", text: "Did #d5 change the footer?", at_ms: q, images: [] },
      { role: "agent", text: `${reply}\nNOTE: #d5 | check the footer too`, answers: "you", took: [q], reqs: [q], at_ms: now - 8 * 60000, images: [] });
  }, REPLY);
  await openDesk(page);
  const line = page.locator(".dk-chat .cv-agent", { hasText: REPLY }).locator(".dk-checking");
  await expect(line).toHaveText("Checking with host-lead…");
  return line;
}
/** host-lead's own chat gets the note 7 minutes ago, then `after`, and its `state`. */
const holderGets = (cue, after, state) => cue.change((st, [note, after, state]) => {
  const s = st.sessions.find((x) => x.session_id === "host"), now = Date.now();
  s.thread.push({ role: "you", text: note, cue: true, kind: "desk", at_ms: now - 7 * 60000, images: [] },
    ...after.map((x) => ({ images: [], ...x, at_ms: now - 6 * 60000 })));
  if (state) s.state = state;
}, [NOTE, after, state]);

test("the session just does the work the note asked and ends its turn: Asked it (the reported case)", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await asked(cue, page);
  await holderGets(cue, [{ role: "agent", text: "Ran the footer check; it passes." }], "idle");
  await expect(line).toHaveText("Asked host-lead");
});

test("the note went in and the session is still at it: still Checking; once its turn ends: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await asked(cue, page);
  await holderGets(cue, [], "working");
  await expect(line).toHaveText("Checking with host-lead…");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").state = "idle"; });
  await expect(line).toHaveText("Asked host-lead");
});

test("the session answers in its own chat while still at work: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await asked(cue, page);
  await holderGets(cue, [{ role: "agent", text: "On it: the footer too." }], "working");
  await expect(line).toHaveText("Asked host-lead");
});

test("a note older than the reply in the session's chat doesn't count", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await asked(cue, page);
  await cue.change((st, note) => {
    const s = st.sessions.find((x) => x.session_id === "host"), now = Date.now();
    s.thread.push({ role: "you", text: note, cue: true, kind: "desk", at_ms: now - 30 * 60000, images: [] },
      { role: "agent", text: "Done earlier.", at_ms: now - 29 * 60000, images: [] });
  }, NOTE);
  await expect(line).toHaveText("Checking with host-lead…");
});

test("the session writes back to the lead: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await asked(cue, page);
  await cue.change((st) => {
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "you", text: "From host-lead on #d5 (Host page):\nthe footer is fine\nAnswer it with NOTE: #d5 | <your words>.", cue: true, kind: "question", at_ms: Date.now() - 60000, images: [] });
  });
  await expect(line).toHaveText("Asked host-lead");
});

test("its item moves on to Ready to check or Done: finished it; Dropped: Asked", async ({ page, cue }) => {
  await cue.open("desk");
  const line = await asked(cue, page);
  const to = (s) => cue.change((st, s) => { st.desk.projects[0].items.find((i) => i.id === "d5").state = s; }, s);
  await to("to_check");
  await expect(line).toHaveText("host-lead finished it");
  await to("done");
  await expect(line).toHaveText("host-lead finished it");
  await to("dropped");
  await expect(line).toHaveText("Asked host-lead");
});
