// Every kind of Cue's message on every chat screen (#1439, docs/reviews/notice-flow-review.md section 5): one message
// of each kind the hub has (read from sessions/cue_said.rs, so a new kind is in here without anyone adding it) and one
// made-up kind, each with a word of its own, on the lead's chat, a Desk session's, an item's page and the Board's. None
// of those words may show in a chat; each must be in that chat's Activity. Then the lead's replies, as the hub stamps
// them (`answers`, `took`): a reply to a turn only Cue started is Activity's whole, under the message it answers (#1624:
// no TO YOU line in the chat); a reply that answers you is the chat's, never Activity's.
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

/** Session `sid`'s Desk chat, opened by `open`, found by `inChat`: none of the kinds' words in it, each in its Activity.
 *  Each screen's test is written out by its title, so docs/rules/README.md can name it (tests/rules.test.js). */
async function noKindInDeskChat(page, cue, sid, open, inChat) {
  await cue.open("desk");
  await everyKind(cue, sid);
  await open(page);
  const chat = inChat(page);
  await expect(chat.locator(".cv-agent", { hasText: "Working on it." })).toHaveCount(1);
  const lead = sid === "lead";
  for (const k of ALL) if (lead || !BAND_KINDS.has(k)) await expect(chat, `kind ${k}`).not.toContainText(mark(k));
  const act = await activityWords(page, sid);
  for (const k of ALL) if (lead || !BAND_KINDS.has(k)) expect(act, `kind ${k} in Activity`).toContain(mark(k));
}

test("the lead's chat: no kind of Cue's message shows in the chat, each is in Activity", async ({ page, cue }) => {
  await noKindInDeskChat(page, cue, "lead", (page) => openDesk(page), (page) => page.locator(".dk-chat"));
});

test("a Desk session's chat: no kind of Cue's message shows in the chat, each is in Activity", async ({ page, cue }) => {
  await noKindInDeskChat(page, cue, "site", async (page) => { await openDesk(page); await page.evaluate(() => deskShow({ kind: "chat", sid: "site" })); }, (page) => page.locator('.dk-right [data-desk-chat="site"]'));
});

test("an item's page: no kind of Cue's message shows in the chat, each is in Activity", async ({ page, cue }) => {
  await noKindInDeskChat(page, cue, "host", async (page) => { await openDesk(page); await page.locator('.dkn-items [data-desk-item="d5"]').first().click(); }, (page) => page.locator('.dk-right [data-desk-chat="host"]'));
});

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

// #1440 (fix 6 of the review): the loop's chat, a crew member's chat and the one-line places come under the same rule.
test("a loop's chat: no kind of Cue's message shows in the chat, each is in its Activity tab; its round line stays", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await everyKind(cue, "lead");
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "you", text: "Round 2 of 5: `npm test` failed.", cue: true, kind: "nudge", at_ms: Date.now() - 60000, images: [] });
  });
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const chat = page.locator(".lpv-mid .lpv-chat");
  await expect(chat.locator(".cv-agent", { hasText: "Working on it." })).toHaveCount(1);
  await expect(chat).toContainText("Round 2 of 5");
  for (const k of ALL) if (!BAND_KINDS.has(k)) await expect(chat, `kind ${k}`).not.toContainText(mark(k));
  await page.locator('.lpv-mid [data-lpv-stab="activity"]').click();
  const act = page.locator(".lpv-mid .bg-acts");
  for (const k of ALL) if (!BAND_KINDS.has(k)) await expect(act, `kind ${k} in Activity`).toContainText(mark(k));
});

test("a crew member's chat: no kind of Cue's message shows in it; its words, yours and its answer do", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("session_steps", ({ sessionId }, [now, ALL]) => {
    if (sessionId !== "lead") return { version: 0, turns: [] };
    const say = (text, m, more = {}) => ({ t: "say", text, at_ms: now - m * 60000, ...more });
    const step = { t: "step", id: "s1", kind: "read", verb: "Read", subject: "ui/header.js", mono: true, result: "", bad: false, done: true, at_ms: now - 90 * 60000 };
    const cues = ALL.map((k, n) => say(`Cue says marker${k}word to it.`, 80 - n, { role: "you", cue: true, kind: k }));
    return { version: 7, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 99 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0,
      items: [say("Looking at the header.", 95), step, ...cues, say("How is it going?", 5, { role: "you" }), say("Centred the header.", 1)] }] };
  }, [Date.now(), ALL]);
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const chat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
  await expect(chat.locator(".bg-view-reply:not(.ag-ask) .msg")).toHaveText("Centred the header.");
  await expect(chat.locator(".cv-you-text")).toHaveText(["How is it going?"]);
  await expect(chat).toContainText("Looking at the header.");
  for (const k of ALL) await expect(chat, `kind ${k}`).not.toContainText(mark(k));
});

test("a session's card, its starred and later rows and the line under its chat never quote Cue's message as its prompt", async ({ page, cue }) => {
  await cue.open("desk");
  const drawn = (prompt, msg) => page.evaluate(([prompt, msg]) => {
    const s = { ...sessionOf("site"), session_id: "one-line", prompt, state: "working", doing: "", spinner: "", stuck_ms: 0, retry: null, compacting_ms: 0, queued: null, held: null,
      thread: [{ images: [], at_ms: Date.now() - 60000, ...msg }] };
    return [sessionCard(s, false), starEntry(s, false), laterRow({ sid: s.session_id, s, it: null }), whereNow(null, s)].join("\n");
  }, [prompt, msg]);
  for (const k of ALL) {
    const text = `Cue says ${mark(k)} about #d2.`;
    expect(await drawn(text, { role: "you", text, cue: true, kind: k }), `kind ${k}`).not.toContain(mark(k));
  }
  // Your own words are still its prompt there.
  const mine = "Centre the header on narrow windows.";
  expect(await drawn(mine, { role: "you", text: mine })).toContain(mine);
});

/** The lead's thread gets `msgs` (each { role, text, … }; `at` minutes before now). */
const leadThread = async (cue, msgs) => {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, msgs) => {
    const now = Date.now();
    st.sessions.find((x) => x.session_id === "lead").thread.push(...msgs.map(({ at, took, reqs, ...m }) => ({ images: [], ...m, at_ms: now - at * 60000, ...(took ? { took: took.map((t) => now - t * 60000) } : {}), ...(reqs ? { reqs: reqs.map((t) => now - t * 60000) } : {}) })));
  }, msgs);
};
const leadActivity = (page) => page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });

test("the lead's reply to a turn only Cue started: Activity's whole under the notice, its TO YOU line too", async ({ page, cue }) => {
  await cue.open("desk");
  const notice = "Landing stopped for #d2: its branch doesn't build on main. Send it back or wait.";
  await leadThread(cue, [
    { role: "you", text: notice, cue: true, kind: "desk", at: 6 },
    { role: "agent", text: "Sent #d2 back to its holder to fix the build.\n\nTO YOU: #d2 needs the build fixed before it can land; nothing for you yet.\n\nIF PICKED: #d2 | A | bug | Fix the build | you'll see: it lands | done when: it builds | by: me\n\nNOTE: #d2 | Fix the build on main.", answers: "cue", took: [6], at: 5 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-you-text").first()).toBeVisible();
  await expect(chat).not.toContainText("needs the build fixed");
  await expect(chat).not.toContainText("Sent #d2 back to its holder");
  await expect(chat).not.toContainText("Landing stopped");
  await expect(chat.locator('[data-dk="if-picked"]')).toHaveCount(0);
  await leadActivity(page);
  const row = page.locator(".dk-moves .dk-mv", { hasText: "Landing stopped for #d2" });
  await expect(row).toHaveCount(1);
  await expect(row.locator(".dk-ans")).toContainText("Sent #d2 back to its holder");
  await expect(row.locator(".dk-ans")).toContainText("needs the build fixed");
  await expect(row.locator(".dk-ans")).not.toContainText("TO YOU:");
});

test("the lead's answer to you never draws INBOX or TO YOU as text", async ({ page, cue }) => {
  await cue.open("desk");
  await leadThread(cue, [
    { role: "you", text: "Tell me when #d2 lands", at: 6 },
    { role: "agent", text: "Will do.\nINBOX: when #d2 lands | Footer is in | It landed.\nTO YOU: it's next in line.", answers: "you", took: [6], at: 5 },
  ]);
  await openDesk(page);
  const reply = page.locator(".dk-chat .cv-agent", { hasText: "Will do." });
  await expect(reply).toHaveCount(1);
  await expect(reply).toContainText("it's next in line.");
  await expect(reply).not.toContainText("INBOX");
  await expect(reply).not.toContainText("TO YOU");
  await expect(reply).not.toContainText("Footer is in");
});

test("the lead's words after a look-up read on as one answer, with no second head", async ({ page, cue }) => {
  await cue.open("desk");
  await leadThread(cue, [
    { role: "you", text: "Is #d2 done?", at: 6 },
    { role: "agent", text: "Let me look.\nSHOW: #d2", answers: "you", took: [6], reqs: [6], at: 5 },
    { role: "you", text: "#d2 in full, as you asked: Quick phrases", cue: true, kind: "answer", reqs: [6], at: 4 },
    { role: "agent", text: "Yes: #d2 waits for your check.", answers: "you", took: [4], reqs: [6], at: 3 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-agent.dk-goes-on", { hasText: "waits for your check" })).toHaveCount(1);
  await expect(chat.locator(".cv-agent.dk-goes-on .mg-h")).toBeHidden();
  await expect(chat.locator(".cv-agent:not(.dk-goes-on)", { hasText: "Let me look." })).toHaveCount(1);
});

test("a question the lead asks a session for you: Checking with it at the foot of the chat, its answer marked About your question", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.desk.projects[0].items.find((i) => i.id === "d2").state = "working"; });
  await leadThread(cue, [
    { role: "you", text: "Did #d2 change the footer too?", at: 9 },
    { role: "agent", text: "I'll ask its session.\nNOTE: #d2 | did you change the footer too?", answers: "you", took: [9], reqs: [9], at: 8 },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-wait .cv-what")).toHaveText("Checking with web-lead…");
  await expect(chat.locator(".cv-agent", { hasText: "I'll ask its session." }).locator(".dk-checking")).toHaveCount(0);
  // web-lead's answer comes back carrying your question (its tag: your message's moment).
  await cue.change((st) => {
    const t = st.sessions.find((x) => x.session_id === "lead").thread, q = t.find((e) => e.text === "Did #d2 change the footer too?").at_ms, now = Date.now();
    t.push({ role: "you", text: "From web-lead on #d2 (Quick phrases):\nyes, the footer too\nAnswer it with NOTE: #d2 | <your words>.", cue: true, kind: "question", reqs: [q], at_ms: now - 240000, images: [] },
      { role: "agent", text: "Yes: it changed the footer too.", answers: "you", took: [now - 240000], reqs: [q], at_ms: now - 180000, images: [] });
  });
  const answer = chat.locator(".cv-agent", { hasText: "it changed the footer too" });
  await expect(answer.locator(".dk-about")).toContainText("About your question");
  await expect(answer.locator(".dk-about")).toContainText("Did #d2 change the footer too?");
  await expect(chat.locator(".cv-agent", { hasText: "I'll ask its session." }).locator(".dk-checking")).toHaveText("web-lead answered");
  await expect(chat.locator(".dk-wait")).toHaveCount(0);
  await expect(chat).not.toContainText("From web-lead on #d2");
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
