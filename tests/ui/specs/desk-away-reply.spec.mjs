// While Away is on, the lead's reply to a message you just wrote shows in full, its question with it, and one line
// under it says how many other questions still wait (#1401, desk/away.js deskAwayReplyRows). Not under a reply to Cue.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

/** Away on for the cue Desk since `since`, and the lead's thread ending with `last` (to it) then its reply. Runs in the
 *  page (cue.change), so it takes everything as one argument. */
const awayWith = (st, { since, last }) => {
  const d = st.desk.projects.find((x) => x.project === "cue");
  d.away = { on: true, active: true, ended: "", since, budget: null, spent: 0, rules: {} };
  const lead = st.sessions.find((x) => x.session_id === d.lead.sid);
  const at = since + 60000;
  lead.thread.push({ role: "you", text: last, at_ms: at }, { role: "agent", text: "The font is left. Serif or sans for the footer?", at_ms: at + 5000 });
};

test("while away, the lead's reply to your message shows with one line saying how many questions still wait (#1401)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change(awayWith, { since: NOW - 600000, last: "What's left on the footer?" });
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Serif or sans for the footer?");
  await expect(chat.locator(".dk-aw-reply")).toHaveCount(1);
  await expect(chat.locator(".dk-aw-reply")).toHaveText(/^Away is on · (\d+ questions? waiting|no other questions waiting)$/);
  // Away off: the line goes.
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").away.on = false; });
  await expect(chat.locator(".dk-aw-reply")).toHaveCount(0);
});

test("while away, a reply to Cue's own message gets no such line (#1401)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change(awayWith, { since: NOW - 600000, last: "Away mode:\nRobin is away until 18:00, with no budget set.\n" });
  await expect(page.locator(".dk-chat")).toContainText("Serif or sans for the footer?");
  await expect(page.locator(".dk-chat .dk-aw-reply")).toHaveCount(0);
});
