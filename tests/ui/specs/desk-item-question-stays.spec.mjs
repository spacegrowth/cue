// Your question on an item waiting for your check stays in its chat (#1738): shown at once as you send it, then as
// its holder got it (Cue's words around it left out, the item's head over it), its answer under it, and still there
// once the holder is back at its prompt. Its holder isn't closed while the item waits for your check (hub/idle_cap.rs),
// so its chat stays on the item's page.
import { test, expect, openDesk } from "./cue.mjs";

const Q = "Why is there a microphone icon?";

test("your question on an item to check stays in its chat, its answer under it, after its turn ends", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d2"]').click();
  const box = page.locator(".dk-right .dkn-spm textarea");
  await box.fill(Q);
  await box.press("Enter");
  // A question, not a Send back: its holder answers it and the item stays to check.
  await cue.called("desk_item_act", { id: "d2", act: "note", text: Q });
  const chat = page.locator('.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="lead"]');
  await expect(chat.locator(".cv-you", { hasText: Q })).toHaveCount(1);
  // Delivered as the hub sends it (the fake bridge puts it in its thread: yours, not Cue's, as desk_send_out marks
  // it), then answered, and the holder idle again.
  await expect.poll(() => page.evaluate(() => sessionOf("lead").thread.some((e) => /^A question about Desk item #d2 /.test(e.text || "")))).toBe(true);
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: "The microphone marks your own voice message.", at_ms: Date.now() + 4000 });
    s.state = "waiting";
  });
  const yours = chat.locator(".cv-you.mg-you", { hasText: Q });
  await expect(yours).toHaveCount(1);
  await expect(yours.locator(".dk-about")).toContainText("#d2");
  await expect(yours).not.toContainText("Answer it.");
  await expect(chat).toContainText("The microphone marks your own voice message.");
  // A later redraw (another session's change) leaves both where they are.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").state = "waiting"; });
  await expect(yours).toHaveCount(1);
  await expect(chat).toContainText("The microphone marks your own voice message.");
});

// Its holder closed (Close, three idle days, or after Looks right): the item's page draws its chat from Cue's log. One
// woken by your question, answering, then closed again shows that question and its answer too (#1738: the log the
// page read at the first close was kept, and they were gone from it).
test("an item's closed holder's chat on its page has your question and its answer after it closes again", async ({ page, cue }) => {
  await cue.open("desk");
  const t0 = Date.now() - 10 * 60000;
  const before = [{ role: "you", text: "About #d5 (x): go on", at_ms: t0 }, { role: "agent", text: "I added the new page.", at_ms: t0 + 5000 }];
  const asked = [{ role: "you", text: `A question about Desk item #d5 (x), which is with the user to check: ${Q}\nAnswer it. If you change code for it, say DONE: #d5 once that's done; if you don't, the item stays as it was.`, at_ms: t0 + 60000 },
    { role: "agent", text: "The microphone marks your own voice message.", at_ms: t0 + 65000 }];
  // Cue's log of it, as the hub keeps it: what it had said by now.
  await cue.override("session_log", ({ sessionId }, log) => (sessionId === "host" ? log : []), before);
  const close = (thread) => cue.change((st, thread) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "to_check", now_on: false });
    const s = st.sessions.find((x) => x.session_id === "host");
    if (s) s.thread = thread;
    st.sessions = st.sessions.filter((x) => x.session_id !== "host");
  }, thread);
  await close(before);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator('.dk-right [data-desk-chat="item:d5"]');
  await expect(chat).toContainText("I added the new page.");
  await expect(chat).toContainText("no session on it now");
  // Woken by your question: its session is back, says more, and closes again. Cue's log has all of it now.
  await cue.change((st, thread) => {
    const host = structuredClone(st.sessions.find((x) => x.session_id === "lead"));
    Object.assign(host, { session_id: "host", name: "host-lead", state: "waiting", thread });
    st.sessions.push(host);
  }, [...before, ...asked]);
  await cue.override("session_log", ({ sessionId }, log) => (sessionId === "host" ? log : []), [...before, ...asked]);
  await close([...before, ...asked]);
  const yours = chat.locator(".cv-you", { hasText: Q });
  await expect(yours).toHaveCount(1);
  await expect(yours.locator(".dk-about")).toContainText("#d5");
  await expect(chat).toContainText("The microphone marks your own voice message.");
  await expect(chat).toContainText("I added the new page.");
});
