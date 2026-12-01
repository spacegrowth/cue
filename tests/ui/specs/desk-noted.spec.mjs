// Cue's "Noted: …" answers to a lead's line (#1191; desk/hub/turn/route.rs route_under_way, desk/hub/landing/fit.rs):
// Cue's words to the lead, never a message in a chat. Marked Cue's answer, each is in no chat (the lead's, a session's
// on the Desk, an item's page, the Board's, a loop's) and is Cue's in Activity; unmarked (a thread read back before its marks), the
// lead's chat still takes it out by its words.
import { test, expect, openDesk } from "./cue.mjs";

const NOTED = [
  "Noted: #d5 is committed and waiting for the next install, so it stays as it is; your why went to host-lead as a note.",
  "Noted: #d5 won't start on build-box: it lacks the folder. It starts on this Mac, where this Desk's work lands, instead.",
];
const MINE = "How is the header going?";
const AI = "The header is centred now.";

/** Session `sid`'s thread: your words, its reply, then each Noted answer (marked Cue's unless `bare`) and a reply to it. */
const thread = (cue, sid, bare = false) => cue.change((st, [sid, NOTED, MINE, AI, bare]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 600000;
  const rows = [{ role: "you", text: MINE }, { role: "agent", text: AI }];
  for (const n of NOTED) rows.push({ role: "you", text: n, ...(bare ? {} : { cue: true, kind: "answer" }) }, { role: "agent", text: "Fine." });
  s.thread = rows.map((e, n) => ({ ...e, at_ms: t0 + n * 60000, images: [] }));
}, [sid, NOTED, MINE, AI, bare]);

const noNoted = async (chat) => {
  await expect(chat.locator(".cv-you-text", { hasText: MINE })).toHaveCount(1);
  await expect(chat).not.toContainText("Noted");
  await expect(chat).not.toContainText("stays as it is");
  await expect(chat).not.toContainText("won't start on");
};

/** The Desk, with no earlier messages in Cue's log, so each chat holds only `thread`'s. */
const openDeskBare = async (cue) => {
  await cue.open("desk");
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
};

test("the lead's chat: no Noted answer in it, marked or not; each is Cue's in Activity", async ({ page, cue }) => {
  await openDeskBare(cue);
  await thread(cue, "lead");
  await openDesk(page);
  await noNoted(page.locator(".dk-chat"));
  const rows = await page.evaluate(() => dkActivityOf("lead").map((r) => ({ cue: !!r.e.cue, text: r.e.text })));
  for (const text of NOTED) expect(rows.filter((r) => r.text === text)).toEqual([{ cue: true, text }]);
  await thread(cue, "lead", true);
  await noNoted(page.locator(".dk-chat"));
});

test("a session's chat on the Desk and an item's page: no Noted answer", async ({ page, cue }) => {
  await openDeskBare(cue);
  await openDesk(page);
  await thread(cue, "site");
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await noNoted(page.locator('.dk-right [data-desk-chat="site"]'));
  await thread(cue, "host");
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await noNoted(page.locator('.dk-right [data-desk-chat="host"]'));
});

test("the Board's chat: no Noted answer in the chat, each is Cue's in its Activity", async ({ page, cue }) => {
  await openDeskBare(cue);
  await thread(cue, "site");
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const pane = page.locator(".active-pane");
  await noNoted(pane.locator("[data-chat]"));
  await pane.locator('[data-bg-tab="activity"]').click();
  const acts = pane.locator(".bg-acts");
  await expect(acts).toContainText("Noted: #d5 is committed and waiting for the next install");
  await expect(acts).toContainText("Noted: #d5 won't start on build-box");
  await expect(pane.locator(".bg-acts .cv-you", { hasText: "Noted" })).toHaveCount(0);
});

test("a loop's chat: no Noted answer in it; its Activity has them", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await thread(cue, "lead");
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  await noNoted(page.locator(".lpv-mid .lpv-chat"));
  // Its Activity tab still has them.
  await page.locator('.lpv-mid [data-lpv-stab="activity"]').click();
  await expect(page.locator(".lpv-mid")).toContainText("Noted: #d5 is committed and waiting for the next install");
});
