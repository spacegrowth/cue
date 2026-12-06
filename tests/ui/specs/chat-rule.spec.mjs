// One rule in every chat (#837, ui/chat/who.js): you see what you typed as your bubble and what the AI wrote as its
// reply; whatever Cue sent (marked `cue` by the hub, with its `kind`) is Cue's: a quiet line of Cue's, a card, or in
// Activity where a Desk chat moves Cue's rows. Never your bubble, whatever its words say. Checked in the five chats:
// the lead's, a session's on the Desk, an item's page, the Board's, a crew member's. Light and dark, laptop size and the
// smallest window.
import { test, expect, openDesk } from "./cue.mjs";

const ANSWER = "#852 in full, as you asked:\n- #852 bug: Your words show as Cue's | at work with cue-383 | you'll see: only your words in your bubble";
const NUDGE = "Your background agent “docs” has gone quiet. Ask it where it is and to carry on, with SendMessage (to: \"a1\").";
const NOTICE = "Main moved on while you worked: 3 new commits. Pull them in before you say DONE.";
const MINE = "How is the header going?";
const AI = "The header is centred now; I'm running its check.";
const SUMMARY = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>\n\n';
/** Cue's send-back of an item, in words that before the tags were read as yours (your Send back): marked Cue's, it's
 *  Cue's card, never your bubble. */
const BACK = "Desk item #d5 (Header) isn't done: the check failed on the narrow window.\nIts fixes stay in #d5; don't add new items for them.";
const CUE = [ANSWER, NUDGE, NOTICE, BACK];
/** Your words to the lead as its chat shows them: only yours, the Desk's block folded under them (#822). */
const LEAD_BUBBLE = MINE;
/** Words that only Cue's messages have: none of them may be in a bubble of yours. */
const CUE_WORDS = ["as you asked", "gone quiet", "Main moved on", "failed on the narrow window"];

/** Session `sid`'s thread: Cue's four (an answer, a nudge, one saved before kinds, a send-back), then yours, then the
 *  reply; no earlier messages in Cue's log, so the chat holds only these. */
const thread = async (cue, sid, mine = MINE) => {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await setThread(cue, sid, mine);
};
const setThread = (cue, sid, mine) => cue.change((st, [sid, ANSWER, NUDGE, NOTICE, BACK, mine, AI]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 600000;
  s.thread = [
    { role: "you", text: ANSWER, cue: true, kind: "answer" },
    { role: "you", text: NUDGE, cue: true, kind: "nudge" },
    { role: "you", text: NOTICE, cue: true },
    { role: "you", text: BACK, cue: true, kind: "note" },
    { role: "you", text: mine },
    { role: "agent", text: AI },
  ].map((e, n) => ({ ...e, at_ms: t0 + n * 60000, images: [] }));
}, [sid, ANSWER, NUDGE, NOTICE, BACK, mine, AI]);

/** In `chat`: your words are one bubble, the AI's words a reply, and none of Cue's words is in a bubble of yours. */
async function oneRule(chat, bubble = MINE) {
  await expect(chat.locator(".cv-you-text")).toHaveText([bubble]);
  await expect(chat.locator(".cv-agent", { hasText: AI })).toHaveCount(1);
  for (const w of CUE_WORDS) await expect(chat.locator(".cv-you", { hasText: w })).toHaveCount(0);
}

/** A Desk chat moves Cue's rows to Activity: none of Cue's words is in the chat at all. */
async function noneInChat(chat) {
  for (const w of CUE_WORDS) await expect(chat).not.toContainText(w);
}

/** Cue's rows in session `sid`'s Activity, as the Desk files them: each Cue's, never yours. */
const activityOf = (page, sid) => page.evaluate((sid) => dkActivityOf(sid).map((r) => ({ who: r.e.role === "you" && r.e.cue ? "Cue" : r.e.role, text: r.e.text })), sid);

/** The Board's chat's Activity tab, opened (#872): Cue's rows there, newest first, as on the Desk. */
async function boardActivity(chat) {
  await chat.locator('[data-bg-tab="activity"]').click();
  return chat.locator(".bg-acts");
}

async function cueInActivity(page, sid) {
  const rows = await activityOf(page, sid);
  for (const text of CUE) expect(rows.filter((r) => r.text === text)).toEqual([{ who: "Cue", text }]);
  expect(rows.some((r) => r.text === MINE)).toBe(false);
}

test("the lead's chat: your words a bubble alone, the lead's reply, Cue's answer, nudge and notice only in Activity under Cue", async ({ page, cue }) => {
  await cue.open("desk");
  await thread(cue, "lead", SUMMARY + MINE);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await oneRule(chat, LEAD_BUBBLE);
  await noneInChat(chat);
  // Your words alone: the Desk block Cue sent with them shows nowhere (#882).
  await expect(chat.locator(".cv-you-text", { hasText: MINE })).toHaveCount(1);
  await expect(chat.locator(".cv-you-text", { hasText: MINE }).locator(".cv-voice-note")).toHaveCount(0);
  await cueInActivity(page, "lead");
  // Activity, opened: Cue's answer is there, under Cue, not as you.
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  const moves = page.locator(".dk-moves");
  await expect(moves.locator(".dk-mv", { hasText: "#852" }).first()).toBeVisible();
  const metas = await page.evaluate(() => { const d = deskOf("cue"); return deskActivity(d).filter((r) => r.line?.e?.cue).map((r) => deskActMeta(r, d)); });
  expect(metas.length).toBeGreaterThanOrEqual(3);
  for (const m of metas) expect(m.who).toBe("Cue");
});

test("a session's chat on the Desk: your bubble, its reply; Cue's three are Activity's, never yours", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await thread(cue, "site");
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  const chat = page.locator('.dk-right [data-desk-chat="site"]');
  await oneRule(chat);
  await noneInChat(chat);
  await cueInActivity(page, "site");
});

test("an item's page: your bubble, its holder's reply; Cue's three are Activity's, never yours", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await thread(cue, "host");
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator('.dk-right [data-desk-chat="host"]');
  await oneRule(chat);
  await noneInChat(chat);
  await cueInActivity(page, "host");
});

test("the Board's chat: your bubble, its reply; in its Activity Cue's three a quiet line of Cue's and its send-back Cue's NOT DONE card", async ({ page, cue }) => {
  await cue.open("desk");
  await thread(cue, "site");
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const chat = page.locator(".active-pane");
  await oneRule(chat);
  await noneInChat(chat.locator("[data-chat]"));
  const act = await boardActivity(chat);
  const lines = act.locator(".cue-quiet");
  await expect(lines).toHaveCount(3);
  await expect(lines.locator(".dk-cue-t .mg-who")).toHaveText(["Cue", "Cue", "Cue"]);
  // Its words alone would read as your Send back; its mark says it's Cue's: Cue's card (#478's), from Cue.
  const back = act.locator(".cue-msg", { hasText: "#d5" });
  await expect(back).toHaveCount(1);
  await expect(back.locator(".mg-who").first()).toHaveText("Cue");
  // Newest first: Cue's answer (the oldest) is the last line.
  await lines.last().locator(".dk-cue-w").click();
  await expect(act.locator(".cue-quiet").last().locator(".mg-full")).toContainText("as you asked");
  for (const w of CUE_WORDS) await expect(act.locator(".cv-you", { hasText: w })).toHaveCount(0);
});

/** The lead's crew member "search-centre": its words, then yours, Cue's three, and its answer. */
const crew = (cue) => cue.override("session_steps", ({ sessionId }, [now, ANSWER, NUDGE, NOTICE, MINE, AI]) => {
  if (sessionId !== "lead") return { version: 0, turns: [] };
  const say = (text, m, more = {}) => ({ t: "say", text, at_ms: now - m * 60000, ...more });
  const step = { t: "step", id: "s1", kind: "read", verb: "Read", subject: "ui/header.js", mono: true, result: "", bad: false, done: true, at_ms: now - 7 * 60000 };
  return { version: 7, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0,
    items: [say("Looking at the header.", 8), step, say(ANSWER, 6, { role: "you", cue: true, kind: "answer" }), say(NUDGE, 5, { role: "you", cue: true, kind: "nudge" }),
      say(NOTICE, 4, { role: "you", cue: true }), say(MINE, 3, { role: "you" }), step, say(AI, 1)] }] };
}, [Date.now(), ANSWER, NUDGE, NOTICE, MINE, AI]);

test("a crew member's chat: your bubble, its words and answer, and each of Cue's a quiet line of Cue's", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await crew(cue);
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const chat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
  await expect(chat.locator(".cv-you-text")).toHaveText([MINE]);
  await expect(chat.locator(".cue-quiet")).toHaveCount(3);
  await expect(chat.locator(".cue-quiet .dk-cue-t .mg-who")).toHaveText(["Cue", "Cue", "Cue"]);
  // Its own words (with their Send to…), only them.
  await expect(chat.locator(".stx-say")).toHaveCount(1);
  await expect(chat.locator(".stx-say")).toContainText("Looking at the header.");
  await expect(chat.locator(".bg-view-reply:not(.ag-ask) .msg")).toHaveText(AI);
  for (const w of CUE_WORDS) {
    await expect(chat.locator(".cv-you", { hasText: w })).toHaveCount(0);
    await expect(chat.locator(".stx-say, .bg-view-reply", { hasText: w })).toHaveCount(0);
  }
});

test("a stuck background agent's Resume goes to its session as Cue's nudge: Cue's line in its chat, never yours", async ({ page, cue }) => {
  await cue.open("board-waiting", { frozen: true, flags: "many=1" });
  await page.evaluate(() => openSession("names"));
  await page.locator('[data-bg-tab="agents"]').first().click().catch(() => {});
  await page.locator('.ag-row[data-key="h:h4"] [data-ag-wake="resume"]').first().dispatchEvent("click");
  const sent = (await cue.called("send_to_session")).args;
  expect(sent).toMatchObject({ sessionId: "names", now: true, kind: "nudge" });
  expect(sent.cue).toBeUndefined();
  const copy = await page.evaluate(() => sessionOf("names").thread.at(-1));
  expect(copy).toMatchObject({ role: "you", cue: true, kind: "nudge" });
  const html = await page.evaluate(() => { const s = sessionOf("names"); return chatHtml(null, s, "claude"); });
  expect(html).toContain("cue-quiet");
  expect(html).not.toMatch(/cv-you-text[^>]*>[^<]*has gone quiet/);
});

for (const scheme of ["light", "dark"]) {
  for (const [size, viewport] of [["laptop", { width: 1440, height: 900 }], ["smallest", { width: 900, height: 600 }]]) {
    test(`the rule looks right: the Board's Cue lines, the lead's chat and its Activity (${scheme}, ${size})`, async ({ page, cue }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize(viewport);
      await cue.open("desk");
      await thread(cue, "site");
      await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
      const board = page.locator(".active-pane");
      await oneRule(board);
      await noneInChat(board.locator("[data-chat]"));
      if (process.env.SHOT_DIR) await board.screenshot({ path: `${process.env.SHOT_DIR}/chat-rule-board-${scheme}-${size}.png` });
      const act = await boardActivity(board);
      await expect(act.locator(".cue-quiet")).toHaveCount(3);
      // Cue's lines in its Activity: no left stripe, no hover text, inside the pane.
      const look = await page.evaluate(() => [...document.querySelectorAll(".active-pane .bg-acts .cue-quiet")].map((el) => ({
        border: getComputedStyle(el).borderLeftWidth, titled: !!el.querySelector("[title]") || el.hasAttribute("title"),
        fits: el.getBoundingClientRect().right <= el.closest(".active-pane").getBoundingClientRect().right + 0.5,
      })));
      for (const l of look) expect(l).toEqual({ border: "0px", titled: false, fits: true });
      if (process.env.SHOT_DIR) await board.screenshot({ path: `${process.env.SHOT_DIR}/chat-rule-board-activity-${scheme}-${size}.png` });
      await openDesk(page);
      await thread(cue, "lead", SUMMARY + MINE);
      const lead = page.locator(".dk-chat");
      await oneRule(lead, LEAD_BUBBLE);
      await noneInChat(lead);
      if (process.env.SHOT_DIR) await lead.screenshot({ path: `${process.env.SHOT_DIR}/chat-rule-lead-${scheme}-${size}.png` });
      await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
      await expect(page.locator(".dk-moves .dk-mv", { hasText: "#852" }).first()).toBeVisible();
      if (process.env.SHOT_DIR) await page.locator(".dk-moves").first().screenshot({ path: `${process.env.SHOT_DIR}/chat-rule-activity-${scheme}-${size}.png` });
    });

    test(`the rule looks right: a Desk session's chat, an item's page and a crew member's chat (${scheme}, ${size})`, async ({ page, cue }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize(viewport);
      await cue.open("desk");
      await thread(cue, "site");
      await thread(cue, "host");
      await crew(cue);
      await openDesk(page);
      const shot = (el, name) => (process.env.SHOT_DIR ? el.screenshot({ path: `${process.env.SHOT_DIR}/chat-rule-${name}-${scheme}-${size}.png` }) : null);
      // A Desk session's chat: your bubble, its reply; Cue's are Activity's.
      await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
      const sess = page.locator('.dk-right [data-desk-chat="site"]');
      await oneRule(sess);
      await noneInChat(sess);
      await shot(page.locator(".dk-right"), "session");
      // An item's page: the same.
      await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
      const item = page.locator('.dk-right [data-desk-chat="host"]');
      await oneRule(item);
      await noneInChat(item);
      await shot(page.locator(".dk-right"), "item");
      // A crew member's chat: your bubble, Cue's three its quiet lines (no stripe, no hover text, inside the chat).
      await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
      await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
      const crewChat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
      await expect(crewChat.locator(".cv-you-text")).toHaveText([MINE]);
      await expect(crewChat.locator(".cue-quiet")).toHaveCount(3);
      for (const w of CUE_WORDS) await expect(crewChat.locator(".cv-you", { hasText: w })).toHaveCount(0);
      const look = await page.evaluate(() => [...document.querySelectorAll(".dk-crewpg .cue-quiet")].map((el) => ({
        border: getComputedStyle(el).borderLeftWidth, titled: !!el.querySelector("[title]") || el.hasAttribute("title"),
        fits: el.getBoundingClientRect().right <= el.closest(".dk-crewpg").getBoundingClientRect().right + 0.5,
      })));
      for (const l of look) expect(l).toEqual({ border: "0px", titled: false, fits: true });
      await shot(page.locator(".dk-right"), "crew");
    });
  }
}

/** No earlier messages from Cue's log: a chat holds only what a test gives it. */
const noEarlier = async (cue) => {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
};

// Cue's kinds that keep a design of their own (#837): each is Cue's, by its kind, never your bubble.
const HAND = "Desk item #d5 (feature): Header stays put\nYou'll see: the header stays put as you scroll\nWhy you: you built the header";
const CREW = "Stop your teammate docs now (TaskStop, task id a1), and say so.";

test("a hand-off (brief) is its hand-off card and a crew message (crew) Cue's CREW card in the Board's Activity, never your bubble", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  await cue.change((st, [HAND, CREW, MINE]) => {
    const s = st.sessions.find((x) => x.session_id === "site"), t0 = Date.now() - 600000;
    s.thread = [{ role: "you", text: HAND, cue: true, kind: "brief", at_ms: t0 }, { role: "you", text: CREW, cue: true, kind: "crew", at_ms: t0 + 60000 },
      { role: "you", text: MINE, at_ms: t0 + 120000 }].map((e) => ({ ...e, images: [] }));
  }, [HAND, CREW, MINE]);
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const chat = page.locator(".active-pane");
  await expect(chat.locator(".cv-you-text")).toHaveText([MINE]);
  await expect(chat.locator("[data-chat]")).not.toContainText("Header stays put");
  await expect(chat.locator("[data-chat]")).not.toContainText("docs");
  const act = await boardActivity(chat);
  await expect(act.locator(".mg-hand")).toHaveCount(1);
  await expect(act.locator(".mg-hand")).toContainText("Header stays put");
  const crewCard = act.locator(".mg.cue-you", { hasText: "docs" });
  await expect(crewCard).toHaveCount(1);
  await expect(crewCard.locator(".mg-who").first()).toHaveText("Cue");
  await expect(crewCard.locator(".mg-tag")).toHaveText("Crew");
});

test("another Desk's message to the lead (peer) and the lead's answer to it are the chat's, its band there; neither is in Activity (#1143)", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const said = "Can #452 wait about 20 min for my scraper fix?", answer = "Yes: #452 waits for the scraper fix.";
  await cue.change((st, [said, answer]) => {
    const site = st.desk.projects.find((p) => p.project === "website"), at = Date.now() - 120000;
    site.name = "Docs site";
    site.items = [...(site.items || []), { id: "w118", project: "website", kind: "task", title: "Fix the scraper", state: "working", created: at, updated: at, holder: { kind: "session", sid: "site", name: "site-lead" }, from: "you" }];
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "peer", from: "site-lead", from_sid: "site", text: said, at_ms: at }, { role: "agent", text: answer, at_ms: at + 12000 });
  }, [said, answer]);
  await openDesk(page);
  // In the lead's chat (#1143, db28db4a4e; it was Activity's under #837): the band, the lead's answer under it.
  const chat = page.locator(".dk-chat");
  const band = chat.locator(".dk-band", { hasText: said });
  await expect(band).toHaveCount(1);
  await expect(band.locator(".dk-band-desk")).toHaveText("From Docs site Desk");
  await expect(chat).toContainText(answer);
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  const moves = page.locator(".dk-moves");
  await expect(moves).not.toContainText(said);
  await expect(moves).not.toContainText(answer);
});

// A lead turn Cue started (by the tags on the messages before the reply) is decided by what the reply says (#1370):
// words for you stay in the chat, Cue's message one quiet line over them; a reply of only Desk lines goes to Activity
// under Cue's message. Cue's message itself is Activity's either way; a turn you started stays.
test("a lead turn Cue started: a reply with words stays in the chat, one of only Desk lines goes to Activity; your turn stays", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const landing = "Landing stopped for #d2: its branch doesn't build on main (src/app.rs:12). Send it back or wait.";
  const acted = "Sending it back to its holder.\n\nNOTE: #d2 | Fix the build on main before it lands.";
  const stuck = "Landing stopped for #d3: it clashes with main in ui/app.js. Send it back or wait.";
  const lines = "NOTE: #d3 | Rebase on main and land again.";
  const asked = "What's left before the push?", told = "Two items: #d2 lands once it builds, then #d3.";
  await cue.change((st, [SUMMARY, landing, acted, stuck, lines, asked, told]) => {
    const t0 = Date.now() - 300000;
    st.sessions.find((x) => x.session_id === "lead").thread.push(
      { role: "you", text: landing, cue: true, kind: "desk", at_ms: t0 },
      { role: "agent", text: acted, at_ms: t0 + 12000 },
      { role: "you", text: stuck, cue: true, kind: "desk", at_ms: t0 + 30000 },
      { role: "agent", text: lines, at_ms: t0 + 42000 },
      { role: "you", text: SUMMARY + asked, at_ms: t0 + 60000 },
      { role: "agent", text: told, at_ms: t0 + 72000 });
  }, [SUMMARY, landing, acted, stuck, lines, asked, told]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const reply = chat.locator(".cv-agent", { hasText: "Sending it back to its holder." });
  await expect(reply).toHaveCount(1);
  await expect(chat.locator(".dk-quiet")).toHaveCount(0);
  for (const w of ["Fix the build", "Rebase on main", "clashes with main", "Landing stopped"]) await expect(chat).not.toContainText(w);
  await expect(chat.locator(".cv-you-text", { hasText: asked })).toHaveCount(1);
  await expect(chat.locator(".cv-agent", { hasText: told })).toHaveCount(1);
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  await expect(page.locator(".dk-moves .dk-mv", { hasText: "Landing stopped for #d2" })).toHaveCount(1);
  await expect(page.locator(".dk-moves .dk-mv", { hasText: "Landing stopped for #d3" })).toHaveCount(1);
  await expect(page.locator(".dk-moves")).toContainText("Rebase on main");
});

test("a lead reply with nothing left once its Desk lines are out never shows as an empty reply", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const asked = "Anything to route?";
  await cue.change((st, [SUMMARY, asked]) => {
    const t0 = Date.now() - 300000;
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "you", text: SUMMARY + asked, at_ms: t0 }, { role: "agent", text: "", at_ms: t0 + 12000 });
  }, [SUMMARY, asked]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-you-text", { hasText: asked })).toHaveCount(1);
  const empty = await chat.evaluate((el) => [...el.querySelectorAll(".cv-agent")].filter((a) => !a.querySelector(".cv-text")?.textContent.trim()).length);
  expect(empty).toBe(0);
});

// #1199, #1370: the session's question is Activity's, never your bubble; the lead's answer is decided by what it says,
// and words in it are for you to read.
test("a session's question for the lead (question) is Activity's, never your bubble; the lead's answer in words stays in the chat", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const words = "is stuck in a loop: Cue keeps sending it back. Please close it by hand.";
  const asked = `From cue-790 on #d2 (Away is just on or off):\n${words}\nAnswer it with NOTE: #d2 | <your words>.`;
  const answer = "I'll close #d2 by hand once its check is in.";
  await cue.change((st, [asked, answer]) => {
    const at = Date.now() - 120000;
    st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "you", text: asked, cue: true, kind: "question", at_ms: at }, { role: "agent", text: answer, at_ms: at + 12000 });
  }, [asked, answer]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-you", { hasText: "stuck in a loop" })).toHaveCount(0);
  await expect(chat.locator(".cv-agent", { hasText: answer })).toHaveCount(1);
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  await expect(page.locator(".dk-moves")).toContainText("stuck in a loop");
});

for (const where of ["the Board", "a Desk session's chat"]) {
  // #905: as Cue's sent messages (#872), its kept and queued ones aren't in a session's chat: Activity has them once sent.
  test(`Cue's kept and queued messages (a kind, no cue mark, as the hub sends them) are not in ${where}, never your bubble`, async ({ page, cue }) => {
    await cue.open("desk");
    await noEarlier(cue);
    await cue.change((st, [NOTICE, NUDGE, MINE]) => {
      const s = st.sessions.find((x) => x.session_id === "site"), now = Date.now();
      Object.assign(s, { state: "working", since_ms: now - 5000 });
      s.thread = [{ role: "you", text: MINE, at_ms: now - 60000, images: [] }];
      s.held = { role: "you", text: NOTICE, kind: "notice", at_ms: now - 30000, images: [] };
      s.queued = { role: "you", text: NUDGE, kind: "nudge", at_ms: now - 20000, images: [] };
    }, [NOTICE, NUDGE, MINE]);
    let chat;
    if (where === "the Board") {
      await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
      chat = page.locator(".active-pane");
    } else {
      await openDesk(page);
      await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
      chat = page.locator('.dk-right [data-desk-chat="site"]');
    }
    await expect(chat.locator(".cv-you-text")).toHaveText([MINE]);
    for (const w of ["Main moved on", "gone quiet"]) await expect(chat.locator(".cv-you", { hasText: w })).toHaveCount(0);
    await expect(chat.locator(".cue-quiet")).toHaveCount(0);
    for (const w of ["Main moved on", "gone quiet", "Not sent yet", "goes when its turn ends"]) await expect(chat).not.toContainText(w);
  });
}

test("a crew member's chat: Cue's line after its answer sits under the answer, one before it above, by their time", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("session_steps", ({ sessionId }, [now, NOTICE, NUDGE, AI]) => {
    if (sessionId !== "lead") return { version: 0, turns: [] };
    const say = (text, m, more = {}) => ({ t: "say", text, at_ms: now - m * 60000, ...more });
    const step = { t: "step", id: "s1", kind: "read", verb: "Read", subject: "ui/header.js", mono: true, result: "", bad: false, done: true, at_ms: now - 7 * 60000 };
    return { version: 7, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 30000, tokens: 0, running: false, more: 0,
      items: [say("Looking at the header.", 8), step, say(NUDGE, 3, { role: "you", kind: "nudge" }), say(AI, 2), say(NOTICE, 1, { role: "you", cue: true })] }] };
  }, [Date.now(), NOTICE, NUDGE, AI]);
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const chat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
  await expect(chat.locator(".bg-view-reply:not(.ag-ask) .msg")).toHaveText(AI);
  const order = await chat.evaluate((el) => [...el.children].map((c) => (c.classList.contains("cue-quiet") ? `cue:${c.querySelector(".dk-cue-w")?.textContent}` : c.classList.contains("bg-view-reply") && !c.classList.contains("ag-ask") ? "answer" : "")).filter(Boolean));
  expect(order).toEqual(["cue:Asked it to wake its background agent docs", "answer", "cue:Main moved on while you worked: 3 new commits."]);
});

/** The lead's thread gets `msgs` (each { role, text, cue?, kind? }), a minute apart, ending two minutes ago. */
const leadThread = (cue, msgs) => cue.change((st, msgs) => {
  const t0 = Date.now() - 120000 - msgs.length * 60000;
  st.sessions.find((x) => x.session_id === "lead").thread.push(...msgs.map((m, k) => ({ images: [], ...m, at_ms: t0 + k * 60000 })));
}, msgs);
const leadActivity = (page) => page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });

// #1338: the lead takes Cue's answer to its line as a turn of its own, so the reply after it answers Cue, not you; it's
// still the chat's when it says something (#1370), Cue's answer one quiet line over it. Cue's answer is Activity's.
test("Cue's reply to the lead's own line (answer) between two of the lead's replies: Activity's; both replies, in words, stay", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const refused = "Reply #869: note not sent: nobody holds it yet; route it first.";
  await leadThread(cue, [
    { role: "you", text: `${SUMMARY}What's next on the Desk?` },
    { role: "agent", text: "First, #869 needs a holder before anyone can hear about it." },
    { role: "you", text: refused, cue: true, kind: "answer" },
    { role: "agent", text: "Then #d3 goes once #d2 lands." },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-agent", { hasText: "#869 needs a holder" })).toHaveCount(1);
  const then = chat.locator(".cv-agent", { hasText: "#d3 goes once #d2 lands" });
  await expect(then).toHaveCount(1);
  await expect(chat.locator(".dk-quiet, .cue-quiet, .dk-cue")).toHaveCount(0);
  await expect(chat).not.toContainText("note not sent");
  await leadActivity(page);
  const row = page.locator(".dk-moves .dk-mv", { hasText: "#869" }).filter({ hasText: "Cue" });
  await expect(row.first()).toBeVisible();
  await expect(page.locator(".dk-moves .dk-ans", { hasText: "#d3 goes once" })).toHaveCount(0);
});

test("two lead replies to one Cue notice: the one in words stays in the chat, the one of only Desk lines is under it in Activity", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const notice = "#d2 (Quick phrases at the right of Send) finished: it's ready for the owner's check. Nothing to do unless it gets stuck.";
  await leadThread(cue, [
    { role: "you", text: notice, cue: true, kind: "desk" },
    { role: "agent", text: "Good, #d2 is ready; I'll look at what's next." },
    { role: "agent", text: "ROUTE: #d3 -> cue-789 | why: next in line" },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-agent", { hasText: "I'll look at what's next" })).toHaveCount(1);
  await expect(chat.locator(".cv-you", { hasText: "ready for the owner's check" })).toHaveCount(0);
  await expect(chat).not.toContainText("next in line");
  await leadActivity(page);
  const row = page.locator(".dk-moves .dk-mv", { hasText: "ready for the owner's check" });
  await expect(row).toHaveCount(1);
  await expect(page.locator(".dk-moves .dk-ans", { hasText: "I'll look at what's next" })).toHaveCount(0);
});

test("a lead reply to a Cue notice with a line for you stays in the chat, its line for you drawn, not raw", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  const notice = "#d2 (Quick phrases at the right of Send) finished: it's ready for the owner's check. Nothing to do unless it gets stuck.";
  await leadThread(cue, [
    { role: "you", text: notice, cue: true, kind: "desk" },
    { role: "agent", text: "It's ready for you.\n\nUSER VERIFY: open the header and look at the logo" },
  ]);
  await openDesk(page);
  const reply = page.locator(".dk-chat .cv-agent", { hasText: "It's ready for you." });
  await expect(reply).toHaveCount(1);
  await expect(reply.locator('[data-sg="user-verify"]')).toHaveCount(1);
  await expect(reply).not.toContainText("USER VERIFY:");
  await expect(page.locator(".dk-chat .cv-you", { hasText: "ready for the owner's check" })).toHaveCount(0);
});

test("a Desk session's chat: a reply to another session's message stays in its chat (only a lead's chat moves Cue's turns)", async ({ page, cue }) => {
  await cue.open("desk");
  await noEarlier(cue);
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "site"), t0 = Date.now() - 300000;
    s.thread = [
      { role: "peer", from: "host-lead", from_sid: "host", text: "Can you check the footer while you're there?", at_ms: t0, images: [] },
      { role: "agent", text: "Yes, I'll check the footer next.", at_ms: t0 + 60000, images: [] },
    ];
  });
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  const chat = page.locator('.dk-right [data-desk-chat="site"]');
  await expect(chat.locator(".cv-agent", { hasText: "I'll check the footer next" })).toHaveCount(1);
  // The same through the lead's way of drawing (its Desk lines): still in its chat.
  const html = await page.evaluate(() => chatHtml(null, sessionOf("site"), "claude", false, { lines: deskLineHtml, dkOut: true, you: deskCueNote }));
  expect(html).toContain("check the footer next");
  expect(html).not.toContain("data-dkr");
});

// Cue's answer to the lead's SHOW: desk (#909): the whole Desk block, then one line. Not in the lead's chat, once or
// twice (an older one was sent marked as another Desk's band and stayed, its fold repeating its one line); Activity
// lists it once.
for (const kind of ["answer", "peer"]) {
  test(`Cue's "whole Desk block" answer (${kind}) is not in the lead's chat; Activity lists it once`, async ({ page, cue }) => {
    await cue.open("desk");
    await noEarlier(cue);
    const whole = `${SUMMARY}Your whole Desk block, as you asked (SHOW: desk).`;
    await leadThread(cue, [
      { role: "you", text: `${SUMMARY}What's next on the Desk?` },
      { role: "agent", text: "Let me see the whole Desk.\n\nSHOW: desk" },
      { role: "you", text: whole, cue: true, kind },
      { role: "agent", text: "Then #d3 goes once #d2 lands." },
    ]);
    await openDesk(page);
    const chat = page.locator(".dk-chat");
    // The lead's reply after it took only Cue's message (#1338), an answer or an old band-marked one: in words, the
    // chat's (#1370). Cue's block is never a bubble or a card of its own there.
    await expect(chat.locator(".cv-agent", { hasText: "#d3 goes once #d2 lands" })).toHaveCount(1);
    await expect(chat.locator(".cv-agent", { hasText: "Let me see the whole Desk" })).toHaveCount(1);
    await expect(chat.locator(".cv-you", { hasText: "Your whole Desk block" })).toHaveCount(0);
    await expect(chat.locator(".cue-quiet, .dk-cue")).toHaveCount(0);
    await leadActivity(page);
    await expect(page.locator(".dk-moves .dk-mv", { hasText: "Your whole Desk block" })).toHaveCount(1);
  });
}

test("a quiet line of Cue's with nothing more than its one line has no + that repeats it", async ({ page, cue }) => {
  await cue.open("desk");
  const html = await page.evaluate(() => cueQuietHtml({ role: "you", text: "Your whole Desk block, as you asked (SHOW: desk).", cue: true, at_ms: Date.now() }, null, "k909"));
  expect(html).not.toContain("dk-cue-pm");
  expect(html).not.toContain("mg-full");
  const long = await page.evaluate(() => cueQuietHtml({ role: "you", text: "First line. And a second sentence with more.", cue: true, at_ms: Date.now() }, null, "k909b"));
  expect(long).toContain("dk-cue-pm");
});

// The lead's SHOW line (#1137): a Codex lead's chat draws its lines as a Claude lead's does. "SHOW: #d2" isn't left in
// the chat as written; Activity has it as one short line ("Looked at #d2"), as it has the ROUTE after it.
for (const harness of ["claude", "codex"]) {
  test(`a ${harness} lead's SHOW and ROUTE lines leave its chat for Activity as short lines`, async ({ page, cue }) => {
    await cue.open("desk");
    await noEarlier(cue);
    await cue.change((st, h) => { st.sessions.find((x) => x.session_id === "lead").harness = h; }, harness);
    await leadThread(cue, [
      { role: "you", text: "Are we good now?" },
      { role: "agent", text: "Partly. Cue shows a question on #d2, so I'll check.\n\nSHOW: #d2" },
      { role: "agent", text: "Then it goes to a new session.\n\nROUTE: #d2 -> new" },
    ]);
    await openDesk(page);
    const chat = page.locator(".dk-chat");
    await expect(chat).toContainText("so I'll check");
    await expect(chat).toContainText("Then it goes to a new session");
    await expect(chat).not.toContainText("SHOW:");
    await expect(chat).not.toContainText("ROUTE:");
    await leadActivity(page);
    await expect(page.locator(".dk-moves .dk-mv", { hasText: "Looked at" })).toHaveCount(1);
  });
}
