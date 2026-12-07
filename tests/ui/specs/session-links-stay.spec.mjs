// #1470: a session's name linked in a chat opens that session in the area showing, not always on the Board. In the
// Desk lead's chat it opens in the Desk's middle (‹ back to the lead); in a loop's chat it opens in Loops' middle (‹ back
// to the loop). Only on the Board does it open on the Board.
import { test, expect, openDesk } from "./cue.mjs";

/** A session other than `not` whose name has a dash in it (so a reply's words link it): its id and name. */
const otherSession = (page, not) => page.evaluate((n) => {
  const s = state.sessions.find((x) => x.session_id !== n && /-/.test(nameOf(x.session_id, x.project)));
  return s && { sid: s.session_id, name: nameOf(s.session_id, s.project) };
}, not);
const say = (page, sid, text) => page.evaluate(([s, t]) => { sessionOf(s).thread.push({ at_ms: Date.now(), role: "agent", text: t }); renderMain(); }, [sid, text]);

test("a session named in the Desk lead's chat opens in the Desk, and you stay in the Desk", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const other = await otherSession(page, "lead");
  expect(other).toBeTruthy();
  await say(page, "lead", `It's with ${other.name} now.`);
  await page.locator(`.dk-chat .cv-agent a[data-desk-session="${other.sid}"]`).last().click();
  await expect.poll(() => page.evaluate(() => view)).toBe("desk");
  await expect.poll(() => page.evaluate(() => deskOpen && { kind: deskOpen.kind, sid: deskOpen.sid })).toEqual({ kind: "chat", sid: other.sid });
  await expect(page.locator(".dk-board")).toHaveCount(1);
});

test("a session named in a loop's chat opens in Loops, and you stay in Loops", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const lead = await page.evaluate(() => lpvChatSid);
  expect(lead).toBeTruthy();
  // A second session, named as a Desk names its sessions (this world has only the loop's lead).
  await cue.change((s, l) => { s.sessions.push({ ...JSON.parse(JSON.stringify(s.sessions.find((x) => x.session_id === l))), session_id: "s1470", name: "cue-1470", state: "idle", thread: [] }); }, lead);
  const other = await otherSession(page, lead);
  expect(other).toBeTruthy();
  await say(page, lead, `Asked ${other.name} to look.`);
  await page.locator(`.lpv-chat .cv-agent a[data-desk-session="${other.sid}"]`).last().click();
  await expect.poll(() => page.evaluate(() => view)).toBe("loops");
  await expect(page.locator(`.lpv-mid[data-loop-sess="${other.sid}"]`)).toHaveCount(1);
  await expect(page.locator(".lpv-mid .lpv-dkh .dkh-n")).toHaveText(other.name);
  // ‹ goes back to the loop's own chat.
  await page.locator("[data-lpv-sess-back]").click();
  await expect(page.locator(".lpv-mid[data-loop-sess]")).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => lpvChatSid)).toBe(lead);
});
