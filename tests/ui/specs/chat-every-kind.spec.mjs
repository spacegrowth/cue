// Every kind of Cue's message on every chat screen (#1439, docs/reviews/notice-flow-review.md section 5): one message
// of each kind the hub has (read from sessions/cue_said.rs, so a new kind is in here without anyone adding it) and one
// made-up kind, each with a word of its own, on the lead's chat, a Desk session's, an item's page and the Board's. None
// of those words may show in a chat; each must be in that chat's Activity. Then the lead's replies, as the hub stamps
// them (`answers`, `took`): a reply to a turn only Cue started is Activity's, under the message it answers, and only the
// line it addresses to you (TO YOU) shows in the chat; a reply that answers you is the chat's, never Activity's.
import { readFileSync } from "node:fs";
import { test, expect, openDesk } from "./cue.mjs";

/** The hub's kinds of Cue's messages (cue_said.rs Kind::as_str), and one no screen has heard of. */
const KINDS = (() => {
  const rs = readFileSync(new URL("../../../src-tauri/src/sessions/cue_said.rs", import.meta.url), "utf8");
  const body = rs.slice(rs.indexOf("pub fn as_str(self)"), rs.indexOf("}", rs.indexOf("pub fn as_str(self)") + 400));
  return [...body.matchAll(/Kind::\w+ => "([a-z]+)"/g)].map((m) => m[1]);
})();
const ALL = [...KINDS, "zzmadeup"];
/** The word only kind `k`'s message has. */
const mark = (k) => `marker${k}word`;
/** Another Desk's message keeps its band in a session's and the Board's chat (docs/chat-rule.md): only the lead's chat
 *  moves it out. */
const BAND_KINDS = new Set(["peer"]);

/** Session `sid`'s thread: one message of Cue's of each kind, a minute apart, then a reply; no earlier pages. */
async function everyKind(cue, sid) {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, [sid, ALL]) => {
    const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 3600000;
    s.thread = [...ALL.map((k, n) => ({ role: "you", text: `Cue says ${`marker${k}word`} about #d2.`, cue: true, kind: k, at_ms: t0 + n * 60000, images: [] })),
      { role: "agent", text: "Working on it.", at_ms: t0 + ALL.length * 60000, images: [] }];
  }, [sid, ALL]);
}

/** Session `sid`'s Activity rows' words, as the Desk files them. */
const activityWords = (page, sid) => page.evaluate((sid) => dkActivityOf(sid).map((r) => r.e.text).join("\n"), sid);

test("the hub's kinds are read: more than a handful, the notice among them", async () => {
  expect(KINDS.length).toBeGreaterThan(10);
  expect(KINDS).toContain("notice");
});

for (const [screen, sid, open, inChat] of [
  ["the lead's chat", "lead", async (page) => openDesk(page), (page) => page.locator(".dk-chat")],
  ["a Desk session's chat", "site", async (page) => { await openDesk(page); await page.evaluate(() => deskShow({ kind: "chat", sid: "site" })); }, (page) => page.locator('.dk-right [data-desk-chat="site"]')],
  ["an item's page", "host", async (page) => { await openDesk(page); await page.locator('.dkn-items [data-desk-item="d5"]').first().click(); }, (page) => page.locator('.dk-right [data-desk-chat="host"]')],
]) {
  test(`${screen}: no kind of Cue's message shows in the chat, each is in Activity`, async ({ page, cue }) => {
    await cue.open("desk");
    await everyKind(cue, sid);
    await open(page);
    const chat = inChat(page);
    await expect(chat.locator(".cv-agent", { hasText: "Working on it." })).toHaveCount(1);
    const lead = sid === "lead";
    for (const k of ALL) if (lead || !BAND_KINDS.has(k)) await expect(chat, `kind ${k}`).not.toContainText(mark(k));
    const act = await activityWords(page, sid);
    for (const k of ALL) if (lead || !BAND_KINDS.has(k)) expect(act, `kind ${k} in Activity`).toContain(mark(k));
  });
}

test("the Board's chat: no kind of Cue's message shows in the chat, each is in its Activity tab", async ({ page, cue }) => {
  await cue.open("desk");
  await everyKind(cue, "site");
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const pane = page.locator(".active-pane");
  await expect(pane.locator(".cv-agent", { hasText: "Working on it." })).toHaveCount(1);
  for (const k of ALL) if (!BAND_KINDS.has(k)) await expect(pane.locator("[data-chat]"), `kind ${k}`).not.toContainText(mark(k));
  await pane.locator('[data-bg-tab="activity"]').click();
  const act = pane.locator(".bg-acts");
  for (const k of ALL) if (!BAND_KINDS.has(k)) await expect(act, `kind ${k} in Activity`).toContainText(mark(k));
});

/** The lead's thread gets `msgs` (each { role, text, … }; `at` minutes before now). */
const leadThread = async (cue, msgs) => {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, msgs) => {
    const now = Date.now();
    st.sessions.find((x) => x.session_id === "lead").thread.push(...msgs.map(({ at, took, ...m }) => ({ images: [], ...m, at_ms: now - at * 60000, ...(took ? { took: took.map((t) => now - t * 60000) } : {}) })));
  }, msgs);
};
const leadActivity = (page) => page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });

test("the lead's reply to a turn only Cue started: Activity's under the notice; only its TO YOU line is in the chat", async ({ page, cue }) => {
  await cue.open("desk");
  const notice = "Landing stopped for #d2: its branch doesn't build on main. Send it back or wait.";
  await leadThread(cue, [
    { role: "you", text: notice, cue: true, kind: "desk", at: 6 },
    { role: "agent", text: "Sent #d2 back to its holder to fix the build.\n\nTO YOU: #d2 needs the build fixed before it can land; nothing for you yet.\n\nNOTE: #d2 | Fix the build on main.", answers: "cue", took: [6], at: 5 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-agent", { hasText: "needs the build fixed" })).toHaveCount(1);
  await expect(chat).not.toContainText("TO YOU:");
  await expect(chat).not.toContainText("Sent #d2 back to its holder");
  await expect(chat).not.toContainText("Landing stopped");
  await leadActivity(page);
  const row = page.locator(".dk-moves .dk-mv", { hasText: "Landing stopped for #d2" });
  await expect(row).toHaveCount(1);
  await expect(row.locator(".dk-ans")).toContainText("Sent #d2 back to its holder");
});

test("the lead's reply in words to a turn only Cue started, with nothing for you: none of it in the chat", async ({ page, cue }) => {
  await cue.open("desk");
  const notice = "#d2 (Quick phrases at the right of Send) finished: it's ready for the owner's check.";
  await leadThread(cue, [
    { role: "you", text: notice, cue: true, kind: "desk", at: 6 },
    { role: "agent", text: "Good, #d2 is ready for your check; I'll look at what's next.", answers: "cue", took: [6], at: 5 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat).not.toContainText("I'll look at what's next");
  await leadActivity(page);
  await expect(page.locator(".dk-moves .dk-mv", { hasText: "ready for the owner's check" }).locator(".dk-ans")).toContainText("I'll look at what's next");
});

// The thread's order isn't the lead's: your message waited behind a notice the lead was answering. By order alone the
// reply after the notice looks like the answer to you; the stamp says which is which.
test("a reply the hub stamped as answering you is the chat's, never Activity's, wherever it sits", async ({ page, cue }) => {
  await cue.open("desk");
  const notice = "#d3 (Header) stopped: its session ended its turn with no DONE.";
  const asked = "What's left before the push?";
  await leadThread(cue, [
    { role: "you", text: notice, cue: true, kind: "desk", at: 8 },
    { role: "you", text: asked, at: 7 },
    { role: "agent", text: "ROUTE: #d3 -> cue-789 | why: carry on", answers: "cue", took: [8], at: 6 },
    { role: "you", text: "Desk changes: #d4 added.", cue: true, kind: "desk", at: 5 },
    { role: "agent", text: "Two items before the push: #d2 lands once it builds, then #d3.", answers: "you", took: [7, 5], at: 4 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-you-text", { hasText: asked })).toHaveCount(1);
  await expect(chat.locator(".cv-agent", { hasText: "Two items before the push" })).toHaveCount(1);
  await expect(chat).not.toContainText("carry on");
  await leadActivity(page);
  await expect(page.locator(".dk-moves .dk-ans", { hasText: "Two items before the push" })).toHaveCount(0);
});
