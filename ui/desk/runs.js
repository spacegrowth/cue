// Cue UI — the Desk's own lines out of its chats (#688; #789: gone from the chats altogether): what the lead gave,
// added, closed, noted; Cue's messages to the lead and its sessions (hand-offs, sent back, landed, stopped); Ready to
// check… None of them shows in a chat: the chat is only the conversation, and every one of them is in the Desk's
// Activity tab (desk/page.js deskActivity), and an item's on its own page. Lines meant for you stay (DK_FOR_YOU).

/** The Desk's lines that stay in a chat: How to check, For you to try, Not done (an IF PICKED line is md's one quiet
 *  "N options to pick from" line in every chat, the lead's too, #1671);
 *  the band between Desks (TELL DESK, TELL DESKS, FINDING), your picks ("You picked B2 on #d5") and your words Cue passed on
 *  (chat/render.js) aren't the Desk's own either; nor a loop the lead drafted for you to start (its card's Start loop). */
const DK_FOR_YOU = new Set(["check", "if-picked", "user-verify", "not-done", "tell-desk", "tell-desks", "finding", "picked", "yours", "loop"]);
/** `html` with the Desk's mark on its first element: `kind` (route, cue, act…) and the item it's about. Kept as it is
 *  when it has one already. */
function dkMark(html, kind, id = "") {
  const s = String(html || "");
  if (!s || /^\s*<[a-z0-9]+\b[^>]*\bdata-dk="/i.test(s)) return s;
  return s.replace(/^(\s*)<([a-z0-9]+)/i, `$1<$2 data-dk="${esc(kind)}"${id ? ` data-dk-id="${esc(id)}"` : ""}`);
}
/** Whether a chat's row is wholly the Desk's and leaves the chat: its first element marked with a kind not meant for
 *  you, or a reply of nothing but such lines (data-dkr). */
function dkRow(html) {
  const m = /^\s*<[a-z0-9]+\b[^>]*?\bdata-dk(?:="([^"]*)"|r\b)/i.exec(String(html || ""));
  return !!m && !DK_FOR_YOU.has(m[1]);
}
/** Whether message `e` in session `sid`'s chat is from another Desk (#1143): its lead's TELL DESK, TELL DESKS, HOLD or
 *  FINDING as Cue delivered it, or a message one of its sessions sent this lead (desk/lead.js); in any chat but a lead's,
 *  one any other session sent it straight (#1171, chat/thread.js peerSender): the chat's band, its answer under it.
 *  In a lead's chat only messages between Desks are its bands (#1199): what passed between the lead and its own
 *  sessions is Activity's. */
const dkFromDesk = (sid, e) => (e?.role === "peer"
  ? ((state.desk?.projects || []).some((d) => deskLead(d)?.sid === sid) ? !e.to && typeof deskPeerBand === "function" && !!deskPeerBand(sid, e) : !!peerSender(sid, e))
  : e?.role === "you" && ((typeof deskToldBand === "function" && !!deskToldBand(sid, e))
    // TO LEAD words another Desk's session sent this lead, Cue passed on (#1172): the lead's chat's band, its answer under it.
    || (typeof deskRelayBands === "function" && !!deskRelayBands(sid, e))
    // Another item's question Cue handed this session, or the answer it passed back (#1824): the chat's, not Activity's.
    || (typeof deskPeerAskRow === "function" && deskPeerAskRow(sid, e) != null)));
// (The lead's NOTE to a session, #1847, is the chat's band, desk/lead.js deskLeadNoteRow, and still Activity's line too:
// Activity keeps every message Cue passed to the session.)
/** A row of yours (your bubble), which ends a run. */
const dkYours = (html) => /^\s*<[a-z0-9]+\b[^>]*\bclass="[^"]*\bmg-you\b/i.test(String(html || ""));
/** The Desk's lines a reply's body gave up (dkReplyTake), kept in its row for dkFoldRows. */
const DK_TAKEN = /<template class="dk-taken">([\s\S]*?)<\/template>/g;
/** A Desk chat's rows (chatHtml's) with the Desk's own rows taken out (#789: no count line in their place either), and
 *  a reply's own Desk lines (dkReplyTake) dropped from it; a reply of nothing but those leaves whole. Drawing a chat
 *  changes nothing else: Activity works its rows out from the session's messages (dkActivityOf). */
const dkFoldRows = (rows) => rows.filter((r) => r && !dkRow(r)).map((r) => (r.includes('<template class="dk-taken">') ? r.replace(DK_TAKEN, "") : r));
/** The kind a line's mark gives it (dkMark's), "" for an unmarked one. */
const dkKindOf = (html) => /^\s*<[a-z0-9]+\b[^>]*?\bdata-dk="([^"]*)"/i.exec(String(html || ""))?.[1] || "";
/** A block md drew with `lines` (`h`; an own-lines block brings its lines, `own`): what stays in the reply, and the Desk's
 *  lines taken out of it, each its own Activity row. Lines meant for you (or unmarked) stay, in place. */
function dkTake(h, own) {
  if (!own) return { keep: "", taken: [h] };
  const kept = [], taken = [];
  for (const l of own) {
    const k = dkKindOf(l);
    if (!k || DK_FOR_YOU.has(k)) kept.push(l);
    else taken.push(`<div class="own-lines">${l}</div>`);
  }
  return { keep: kept.length ? `<div class="own-lines">${kept.join("")}</div>` : "", taken };
}
/** An agent's reply with md's blocks of the Desk's lines (own-lines, decided) taken out as they're drawn (md `run`,
 *  dkTake): those meant for you stay. Each taken line rides along in its own <template> (dkFoldRows reads them); `all`
 *  when the reply was nothing but such lines (its row then leaves whole). */
function dkReplyTake(draw) {
  const taken = [];
  let forYou = false;
  const html = draw((h, own) => {
    const t = dkTake(h, own);
    taken.push(...t.taken);
    if (t.keep && /\bdata-dk="/.test(t.keep)) forYou = true;
    return t.keep;
  });
  const acts = taken.some(dkActs);
  // Nothing left to read once its Desk lines are out (#837): it leaves whole, never an empty reply in the chat.
  const all = !html.replace(/<[^>]*>/g, "").trim() && !/<(?:img|svg|button|pre|table)\b/i.test(html);
  if (!taken.length) return { html, all, acts, forYou };
  const tpl = taken.map((x) => `<template class="dk-taken">${x}</template>`).join("");
  return all ? { html: tpl, all: true, acts, forYou } : { html: html + tpl, all: false, acts, forYou };
}
/** The quiet line in the lead's chat for its reply to your request that was only Desk lines (#1534, `text` its words):
 *  "Checking #1514…" from the items its SHOW and ROUTE lines name, else "Checking…". */
function dkCheckingWords(text) {
  const ids = [];
  for (const l of String(text || "").split("\n")) {
    const m = DESK_SAY.exec(l.trim());
    if (m && (m[1] === "SHOW" || m[1] === "ROUTE")) for (const [, id] of m[2].matchAll(/#(\w+)/g)) if (!ids.includes(id)) ids.push(id);
  }
  return ids.length ? `Checking ${ids.map((id) => `#${id}`).join(", ")}…` : "Checking…";
}
/** Whether a Desk line taken out of a reply acts on something (#816: ROUTE, ITEM, DONE, START, NOTE…), not only a call
 *  it made (DECIDED) or a look it asked for (SHOW). */
const dkActs = (h) => { const k = dkKindOf(h) || dkKindOf(String(h).replace(/^\s*<div class="own-lines">/, "")); return !!k && k !== "decided" && k !== "minor" && k !== "show"; };
/** Whether your-side message `e` (the `n`th) of session `s`'s chat is wholly Cue's notice, out of the chat for Activity
 *  (#816): not your words, not your words that went with a session's (#812), not your answer to a question. */
function dkNotice(s, e, n, page) {
  if (e.role !== "you" || e.decision) return false;
  if (chatFrom(e) !== "cue" && typeof deskRelaySplit === "function" && deskRelaySplit(e.text)?.yours) return false;
  return dkLinesOf(s, e, n, page).length > 0;
}
/** Reply `n` of `ex` (session `s`'s messages, their Desk summaries dropped) when the turn it answers was only Cue's
 *  notices (#816): { turn: those notices' indexes, oldest first; stays: it stays in the chat (it says something to you,
 *  #1370), else it goes to Activity under its last notice }. null for any other reply: a turn with your words in it
 *  stays as it is. */
function dkNoticeReply(s, ex, n, page) {
  const e = ex[n];
  if (e?.role !== "agent") return null;
  // Any other session's chat (a Desk session's, an item's, the Board's): only its replies to Cue's upkeep leave (#1644).
  if (page?.you !== deskLeadNote) return dkChoreReply(s, ex, n);
  // The lead's, stamped by the hub as it was noted (#1439): who it answers is known, never guessed. (A Desk session's
  // reply to Cue's hand-off is its work, and stays its chat's.)
  if (e.answers && page?.you === deskLeadNote) return dkStampedReply(s, ex, n, page);
  // What the reply took in, paired as the lead took it (chat/who.js chatLeadTurns, #1338): a message of the thread's
  // order isn't the lead's. A reply with a message of yours still waiting behind it stays: it may be the one that
  // answers it.
  const t = chatLeadTurns(ex).at.get(n), turn = t?.turn || [];
  if (!turn.length || t.waiting) return null;
  // An answer to a message from another Desk (#1143): the chat's, under that message's band.
  if (turn.some((k) => dkFromDesk(s.session_id, ex[k]))) return null;
  // A new lead's answer to the hand-off that started it (#962): the chat's, under the band, like any reply to you.
  if (page?.band && turn.some((k) => page.band(ex[k]))) return null;
  // A turn of only Cue's messages: marked Cue's (#837, #1338), or unmarked notices read by their words (saved before
  // Cue marked its messages, #836, as #816 had them).
  const tagged = turn.every((k) => chatFrom(ex[k]) === "cue");
  if (!tagged && !turn.every((k) => dkNotice(s, ex[k], k, page))) return null;
  // Its reply is decided by what it says, whatever kind of message it took (#1370): one with words for you (anything
  // left once its Desk lines are out, a picture, an add-on's part) stays in the chat, by itself: Cue's messages are
  // Activity's alone (#1199). One that is only Desk lines, or nothing, goes to Activity under its last notice. The lead
  // says nothing on a routine notice, so the chat holds what it tells you.
  return { turn, stays: dkSays(s, e) };
}
/** dkNoticeReply for reply `n` the hub stamped with who it answers (#1439, sessions/answers.rs). One that answers you
 *  is the chat's, whole: never Activity's. One that answers only Cue's messages is Activity's, whole, under the last
 *  of them, as `only`: nothing of it stays in the chat (#1624: no TO YOU line, no line for you; a question for you is
 *  its ASK card). An answer to another Desk's message, or a new lead's to its hand-off, stays the chat's as before.
 *  Its messages not loaded (an earlier page): the turn as paired, and with none, it stays (never lost from both). */
function dkStampedReply(s, ex, n, page) {
  const e = ex[n];
  if (e.answers !== "cue") return null;
  const turn = chatTook(ex, n) || chatLeadTurns(ex).at.get(n)?.turn || [];
  if (!turn.length) return null;
  if (turn.some((k) => dkFromDesk(s.session_id, ex[k]))) return null;
  if (page?.band && turn.some((k) => page.band(ex[k]))) return null;
  if (dkHelloReply(s, e)) return null;
  return { turn, stays: false, only: true };
}
/** Whether reply `e` is a new Desk's first lead's first reply (#1762): the hello its chat showed till it came (desk/page.js
 *  deskHelloRowHtml) gives way to it, so it's the chat's like a new lead's answer to its hand-off, though its turn took
 *  only Cue's start message (the hub stamps it as answering Cue). In Activity, the hello went with nothing in its place. */
function dkHelloReply(s, e) {
  const d = (state.desk?.projects || []).find((x) => x.lead?.sid === s?.session_id);
  return !!d?.hello && typeof deskFirstSaid === "function" && deskFirstSaid(s)?.at_ms === e.at_ms;
}
/** Cue's kinds that only keep a session's work on its item going (#1644): a "Done?" or carry-on nudge, a DONE or CHECK
 *  line to write again, a Desk change, a hand-off note to write. Its hand-off, the lead's notes (your answers ride on
 *  them), a route back to it, a question, crew requests and your answers are its work, not upkeep. */
const DK_CHORES = new Set(["nudge", "followup", "desk", "handoff"]);
/** dkNoticeReply for reply `n` of a session's chat that isn't a lead's (#1644, as #1624 did for the lead's): one the hub
 *  stamped as answering only Cue (#1439), whose turn took only Cue's upkeep (DK_CHORES), is Activity's whole, under
 *  the message it answers; any other reply stays the chat's. A loop's session never: its rounds come as nudges. */
function dkChoreReply(s, ex, n) {
  const e = ex[n];
  if (e?.answers !== "cue" || (typeof lpLeads === "function" && lpLeads(s?.session_id))) return null;
  const turn = chatTook(ex, n);
  if (!turn || !turn.every((k) => DK_CHORES.has(chatCueKind(ex[k])))) return null;
  // One that wrote to the lead or another item's session (#1847: TO LEAD, ASK ITEM) stays: its band is the chat's.
  if (dkSaysToOthers(e.text)) return null;
  return { turn, stays: false, only: true };
}
/** Whether reply text `text` has a line that is a band in its chat (#1847): TO LEAD, ASK ITEM (core/md.js cueLineOf). */
const dkSaysToOthers = (text) => mdJoinDeskLines(String(text || "")).split("\n").some((l) => { const w = cueLineOf(l)?.word; return w === "TO LEAD" || w === "ASK ITEM"; });
/** Reply text `text` with the "TO YOU:" mark a lead once put on a line taken off (#1624: never drawn as text), its
 *  words kept where they are. */
const dkNoToYou = (text) => String(text ?? "").replace(/^([-*+ ]*)\**TO YOU\**\s*:\**\s*/gm, "$1");
/** Whether the lead's reply `e` says something to you (#1370): words left once its Desk lines are out (dkPlainWords,
 *  lines for you kept), a picture, or an add-on's part. */
function dkSays(s, e) {
  const said = addOn.reply(s.session_id, e.text, e.at_ms);
  return !!(dkPlainWords(addOn.plain(e.text)) || said.after || e.images?.length);
}
/** A reply's plain words with its Desk lines left out (#873), as the lead chat takes them out (deskLineHtml, dkTake):
 *  DECIDED, ASK, and each line marked the Desk's own; lines meant for you stay. */
function dkPlainWords(text) {
  let fence = false;   // a fold line inside a ``` block is the code's, kept (as replyFold and md() keep it)
  return mdJoinDeskLines(String(text || "")).split("\n").filter((l) => {
    if (/^\s*```/.test(l)) fence = !fence;
    else if (!fence && REPLY_FOLD_LINE.test(l)) return false;
    if (DECIDED_LINE.test(l)) return false;
    const h = deskLineHtml(l, esc);   // its words only classify the line here; plain escaping is enough
    if (!h) return true;
    if (h === MD_DROP) return false;
    const k = dkKindOf(h);
    return !k || DK_FOR_YOU.has(k);
  }).map((l) => l.replace(MD_JOIN_G, "\n")).join("\n").replace(/\n{3,}/g, "\n\n").trim();
}
/** Whether the lead's reply `n` of thread `ex` goes on with its answer just above (#1624): it looked something up
 *  between them (SHOW, a refusal), with nothing of yours in between, so the two read as one answer, not two. Not one
 *  a session's answer started (dkAboutYours marks that), and not after an answer with no words here. */
function dkGoesOn(ex, n) {
  const e = ex[n];
  if (e?.role !== "agent" || e.answers !== "you" || !e.reqs?.length) return false;
  for (let i = n - 1; i >= 0; i--) {
    const x = ex[i];
    if (x.role === "agent") return x.answers === "you" && (x.reqs || []).some((r) => e.reqs.includes(r)) && !!dkPlainWords(x.text);
    if (chatFrom(x) === "you" || x.kind === "question") return false;
  }
  return false;
}
/** Cue's kinds that bring back what the lead asked someone while answering you (#1624, #2027): a session's answer or
 *  word that it stopped (question), its crew member's report or stop (crew), another Desk's lead's answer (peer). */
const DK_ANSWER_BACK = new Set(["question", "crew", "peer"]);
/** The words of your question the lead's reply `n` of `ex` answers, when a session's, a crew member's or another
 *  Desk's answer brought it back (#1624, #2027: the lead asked it while answering you, and its answer carried your
 *  question): "" for any other reply. */
function dkAboutYours(ex, n) {
  const e = ex[n];
  if (e?.answers !== "you" || !e.reqs?.length) return "";
  const took = chatTook(ex, n) || [];
  if (!took.some((i) => DK_ANSWER_BACK.has(ex[i].kind)) || took.some((i) => chatFrom(ex[i]) === "you")) return "";
  const q = ex.find((x) => x.role === "you" && !x.cue && e.reqs.includes(x.at_ms));
  const w = q ? deskSaid(q.text).replace(/\s+/g, " ").trim() : "";
  return w.length > 80 ? `${w.slice(0, 79)}…` : w;
}
/** Where the lead's NOTE about item `i`, sent with reply `n` of `ex`, stands with its holder (#1874): `back`, its
 *  holder wrote back ("From <name> on #id" in the lead's thread after the reply); `taken`, the note is in the holder's
 *  own chat (a teammate's: its lead's) and its turn took it up; `ended`, it answered or its turn ended after that. */
function dkNoteState(ex, n, i, id) {
  const name = i.holder.name, at = (ex[n].at_ms || 0) - 60000;
  const back = ex.slice(n + 1).some((x) => x.role === "you" && (x.kind === "question" || x.cue)
    && (String(x.text || "").startsWith(`From ${name} on #${id} `) || (x.kind === "question" && String(x.text || "").includes(`on #${id} `))));
  const s = typeof sessionOf === "function" ? sessionOf(i.holder.sid) || sessionOf(i.holder.lead_sid) : null;
  const t = s?.thread || [], note = new RegExp(`^(For your teammate [^:]*: )?Note from .* on (Desk item )?#${id}\\b`);
  const k = t.findIndex((x) => x.role === "you" && !x.unsent && (x.at_ms || 0) >= at && note.test(String(x.text || "")));
  const taken = k >= 0 && !t[k].pending;
  return { back, taken, ended: taken && (t.slice(k + 1).some((x) => x.role === "agent") || s.state !== "working") };
}
/** The quiet line under the lead's reply `n` of `ex` to you for each session its NOTE lines told (#1624, #1874). A
 *  NOTE that asks (its words have a "?") waits for an answer: "Checking with cue-1604…" till that session answers
 *  ("cue-1604 answered"), its turn ends after the note or the item is dropped ("Asked cue-1604"), or the item is on
 *  to Ready to check or Done ("cue-1604 finished it"). A NOTE that only tells: "Sent to cue-1604", gone once that
 *  session's turn takes it up, unless `keep` (a reply that is only Desk lines keeps its settled line, never a bare
 *  "Checking…"); "cue-1604 answered" once it writes back. Never an in-progress line for good. "" for none. */
function dkCheckingWith(ex, n, keep = false) {
  const e = ex[n];
  if (e?.answers !== "you") return "";
  const p = typeof deskSelection === "function" ? deskSelection() : "";
  const seen = new Set(), out = [];
  for (const l of mdJoinDeskLines(String(e.text || "")).split("\n")) {
    const m = DESK_SAY.exec(l.trim());
    const id = m?.[1] === "NOTE" && /#(\w+)/.exec(m[2])?.[1];
    const i = id && deskItemAny(p, id.toLowerCase()), name = i?.holder?.name;
    if (!name || seen.has(name)) continue;
    seen.add(name);
    const st = dkNoteState(ex, n, i, id), asks = /\?/.test(m[2].replace(/^[^|]*\|/, ""));
    const words = st.back ? `${name} answered`
      : !asks ? (st.taken && !keep ? "" : `Sent to ${name}`)
      : ["to_check", "done"].includes(i.state) ? `${name} finished it`
      : i.state === "dropped" || st.ended ? `Asked ${name}` : `Checking with ${name}…`;
    if (words) out.push(words);
  }
  return out.map((w) => `<div class="cv-rv dk-checking"><span class="cv-rv-w">${esc(w)}</span></div>`).join("");
}
/** Lead session `s`'s name, as its Desk shows it (an earlier lead's: its session's name). "" with no session. */
function dkLeadWho(s) {
  if (!s) return "";
  const d = (state.desk?.projects || []).find((x) => deskLead(x)?.sid === s.session_id);
  return d ? deskLeadName(d) : nameOf(s.session_id, s.project);
}
/** The lead's reply `e` to a notice-only turn, under its last notice in Activity (#816): its name, then its words, folded. */
function dkNoticeAnswer(s, e) {
  const text = dkPlainWords(dkNoToYou(addOn.plain(e.text))), who = dkLeadWho(s);
  // One with more than words (#837: lines for you with their buttons, pictures, an add-on's part): drawn in full as the
  // chat would, its Desk lines left out (they're Activity's rows of their own).
  const said = addOn.reply(s.session_id, dkNoToYou(e.text), e.at_ms);
  const t = dkReplyTake((run) => md(said.text, { runIn: s.session_id, lines: deskLineHtml, refs: deskRefs, run }));
  if (t.forYou || said.after || e.images?.length) {
    const body = t.html.replace(DK_TAKEN, "");
    return `<div class="dk-ans full" data-dk-ans="${e.at_ms}"><b class="mg-who">${esc(who)}</b><div class="msg mg-text cv-text">${body}</div>${said.after}${thumbs(e.images)}</div>`;
  }
  return `<div class="dk-ans" data-dk-ans="${e.at_ms}"><b class="mg-who">${esc(who)}</b>${deskCut(`ans:${s.session_id}:${e.at_ms}`, "mg-full", esc(text).replace(/\n/g, "<br>"), text)}</div>`;
}
/** Session `s`'s Desk lines, drawn now (`page`: its Desk chat's way, the lead's with its short lines, deskLeadNote):
 *  Cue's card or message for your-side message `e`, or each Desk line taken out of reply `e`, in order. `review`: when
 *  `e` is Cue's review request, the lead's reply that is the review (chat/render.js reviewFolds), folded into its bubble
 *  as the chat folded it: that reply is drawn nowhere else. */
function dkLinesOf(s, e, n, page, answer = null, review = null) {
  const sid = s.session_id;
  // The lead's answers to it (`answer`: one, or each reply of its turn), when they left the chat: under it, in order.
  const said = [].concat(answer || []).map((a) => dkNoticeAnswer(s, a)).join("");
  const withAnswer = (h) => (said ? h.replace(/<\/div>\s*$/, `${said}</div>`) : h);
  // A message from another Desk is the chat's, never Activity's (#1143): the lead's chat shows it.
  if (dkFromDesk(sid, e)) return [];
  // A teammate's message, marked Cue's (#837): Activity's, the lead's answer under it.
  if (chatFrom(e) === "cue" && chatPlace(e, page?.you === deskLeadNote ? "lead" : "session") === "activity") {
    const band = e.role === "peer" && peerMsgBand(sid, e);
    // The answers under the band, not inside it (its tint is that Desk's words only).
    if (band) return [`<div data-dk="peer" class="dk-peer-row">${band}${said}</div>`];
  }
  if (e.role === "you") {
    // Marked Cue's (#837, chat/who.js): Cue's whatever its words say; unmarked, a send-back of yours stays yours.
    const h = !(typeof deskToldBand === "function" && deskToldBand(sid, e)) && (chatFrom(e) === "cue" || !youBack(e)) && chatCueRow(page, s, sid, e, n, new Map(review ? [[n, review]] : []));
    // A row that stays in the chat with the Desk's part of it riding along (#917, a pick's hand-off): that part.
    if (h && !dkRow(h)) return [...h.matchAll(DK_TAKEN)].map((m) => withAnswer(m[1]));
    if (!h) return [];
    // The lead's answer to it, when that answer left the chat (#816): under it, in the same row.
    return [withAnswer(h)];
  }
  if (e.role !== "agent") return [];
  const out = [];
  md(addOn.reply(sid, e.text, e.at_ms).text, { runIn: sid, at: e.at_ms, lines: deskLineHtml, run: (h, own) => { const t = dkTake(h, own); out.push(...t.taken); return t.keep; } });
  return out;
}
/** Which of session `s`'s messages give Activity rows, worked out from its messages, never from a drawing of its chat
 *  (a page folded to one item's turns can't change them): [{ at: its message's time, key, e, n, k: its line in it,
 *  calls: a DECIDED block's words }], oldest first. Each row's html is drawn as it's read, so it's never stale. */
function dkActivityRows(s) {
  const ex = conversation(null, s).map(deskSaidE), out = [];
  const { asks, answers, decided } = chatAsks(ex);
  const page = dkActivityPage(s.session_id);
  // A crew member's review folds into Cue's request for it, here as in the chat (#872 moved those requests here).
  const { reviews, reviewAt } = reviewFolds(ex, s.team || []);
  // A new lead's answer to its hand-off stays in its chat (#962), so it isn't Activity's too.
  const d = (state.desk?.projects || []).find((x) => deskLead(x)?.sid === s.session_id);
  if (d && typeof deskHandoffBand === "function") page.band = deskHandoffBand(d, s);
  // A lead's answers that left its chat (#816), by the notice they go under: its turn's last; every reply of that turn,
  // in order (#837). One the hub stamped as answering only Cue (#1439) is here whole, its lines for you in the chat too.
  // Any other session's replies to Cue's upkeep alone (#1644, dkChoreReply) the same way.
  const answered = new Map();
  // A review folded into Cue's request isn't an answer under it too (the chat skips it the same way, reviews.has).
  ex.forEach((e, n) => { const r = e.role === "agent" && !asks.has(n) && !reviews.has(n) && dkNoticeReply(s, ex, n, page); if (r && (!r.stays || r.only)) answered.set(r.turn.at(-1), [...(answered.get(r.turn.at(-1)) || []), e]); });
  ex.forEach((e, n) => {
    if (answers.has(n) || decided.has(n) || asks.has(n)) return;
    const answer = answered.get(n) || null, review = reviewAt.get(n) || null;
    dkLinesOf(s, e, n, page, answer, review).forEach((h, k) => out.push({ at: e.at_ms, key: `${e.role[0]}:${e.at_ms}:${k}`, e, n, k, answer, review,
      calls: [...h.matchAll(/<span class="dec-what">([\s\S]*?)<\/span>/g)].map((m) => m[1].replace(/<[^>]*>/g, "")) }));
  });
  return out;
}
/** How session `sid`'s Desk chat draws Cue's messages: the lead's with its short lines (deskChat, deskCSessChat). */
const dkActivityPage = (sid) => ({ lines: deskLineHtml, you: (state.desk?.projects || []).some((x) => deskLead(x)?.sid === sid) ? deskLeadNote : deskCueNote });
/** dkActivityRows by session, kept till its messages change: { sig, rows }. */
const dkActivity = new Map();
/** A message's lines as last drawn this turn (dkLinesOf), so its rows draw it once. */
const dkDrawn = new Map();
/** Activity for session `sid`, newest first, one reply's lines in their own order: [{ at, key, sid, calls, html }]. */
function dkActivityOf(sid) {
  const s = typeof sessionOf === "function" && sessionOf(sid);
  if (!s) return [];
  const msgs = conversation(null, s), last = msgs.at(-1), page = dkActivityPage(sid);
  // A crew member's review folds into Cue's request (reviewFolds): its words arriving or changing redraw it too.
  const reviewed = (s.team || []).map((m) => `${m.name}\u0001${m.review || ""}`).join("\u0002");
  const sig = `${msgs.length}:${last?.at_ms ?? 0}:${String(last?.text ?? "").length}:${page.you === deskLeadNote}:${reviewed}`;
  let hit = dkActivity.get(sid);
  if (!hit || hit.sig !== sig) {
    const rows = dkActivityRows(s).map((x) => ({ ...x, sid, get html() {
      if (!dkDrawn.size) queueMicrotask(() => dkDrawn.clear());
      const id = `${sid}:${x.n}:${x.e.at_ms}`;
      if (!dkDrawn.has(id)) dkDrawn.set(id, dkLinesOf(s, x.e, x.n, dkActivityPage(sid), x.answer, x.review));
      return dkDrawn.get(id)[x.k] || "";
    } })).sort((x, y) => y.at - x.at);
    hit = { sig, rows };
    dkActivity.set(sid, hit);
  }
  return hit.rows;
}
/** A row taken from a chat (dkActivity's) as one line for a panel: its head's words (a line's .mg-lh, a card's who, tag
 *  and item), its item links kept. */
function dkRowLine(html) {
  if (typeof document === "undefined") return esc(String(html).replace(/<[^>]*>/g, " ").replace(/\s+/g, " ").trim());
  const t = document.createElement("template");
  t.innerHTML = html;
  const el = t.content.firstElementChild;
  if (!el) return "";
  el.querySelectorAll(".mg-age, .mg-mk, .dk-sg, .mg-f, svg:not(.dk-ki svg)").forEach((x) => x.remove());
  const lh = el.querySelector(".mg-lh");
  if (lh) return lh.innerHTML;
  const h = el.querySelector(".mg-h");
  const body = (el.querySelector(".mg-t, .mg-line, .mg-full, .dec-what, .mg-text") || el).textContent.replace(/\s+/g, " ").trim();
  const cut = body.length > 90 ? `${body.slice(0, 89)}…` : body;
  return `${h ? `${h.innerHTML} · ` : ""}${esc(cut)}`;
}
/** Opens the open Desk's Activity tab (the panel's "N more in Activity ›"). */
function deskOpenActivity() {
  // Whatever is open (an item, a session's chat) takes the lead's card's place (deskOpenCard): close it to show the tab.
  deskOpen = null;
  deskTab = "moves";
  renderMain();
}
/** What Cue's kinds of message are, for the lead's line while it handles one with no item or words of its own. */
const DK_KIND_WORDS = { desk: "the Desk's changes", answer: "Cue's answer to its lines", question: "a question for it", crew: "its crew", nudge: "a nudge", followup: "a follow-up", handoff: "a hand-off", route: "a route", note: "a note", brief: "an item", saved: "a saved change" };
/** Message `e` that the lead's turn took in, as its line says it (#1848): "Answering #1847's session, cue-1847" for a
 *  session's words, "Answering <name>" for another Desk's, else "Handling Cue's message on #1840 · not done: …". The
 *  item number opens the item. */
function dkTurnWhatHtml(sid, e) {
  const item = (id) => (id ? cueItemLink(id, sid) : "");
  const r = typeof deskRelaySplit === "function" ? deskRelaySplit(e.text)?.relays?.[0] : null;
  if (r) return r.id ? `Answering ${item(r.id)}'s session, ${esc(r.who)}` : `Answering session ${esc(r.who)}`;
  if (e.role === "peer" || e.kind === "peer") return `Answering ${esc(e.from || "another Desk's lead")}`;
  const c = typeof cueMsgOf === "function" ? cueMsgOf(e.text) : null;
  const id = c?.id || /#([\w.-]*\d[\w.-]*)/.exec(deskSaid(String(e.text || "")).split("\n")[0])?.[1] || "";
  const what = c?.what ? plain(c.what) : DK_KIND_WORDS[e.kind] || "";
  return `Handling Cue's message${id ? ` on ${item(id)}` : ""}${what ? ` · ${esc(what.length > 70 ? what.slice(0, 70).replace(/\s+\S*$/, "") + "…" : what)}` : ""}`;
}
/** The line under the lead's chat while it works on a turn Cue or a session started (#1848), in place of "Thinking"
 *  (that's for a turn on your words): quietly, what it's handling, which item and from whom, and for how long. Whose
 *  the turn is comes from the hub, as it will stamp the reply (sessions/answers.rs live). "" for any other turn or
 *  session. */
function deskLeadOnCueLine(s) {
  if (s?.turn_answers !== "cue" || !isDeskLead(s.session_id)) return "";
  const took = (s.thread || []).filter((e) => e.role !== "agent" && (s.turn_took || []).includes(e.at_ms));
  const more = took.length > 1 ? ` <span class="dim">and ${took.length - 1} more</span>` : "";
  const whatHtml = took.length ? dkTurnWhatHtml(s.session_id, took[0]) + more : "Carrying on with Cue's message";
  return `<div class="mg-status cv-status dk-lead-on" data-lead-on="cue"><span class="cv-what">${whatHtml}</span><span class="dim"> · <span data-ago="${s.since_ms}">${ago(s.since_ms)}</span></span></div>`;
}
/** In a Desk chat, whether turn `t` of session `sid`'s steps left the chat with its messages (#914): what started it
 *  (chat/who.js chatTurnOf; Cue's hand-off ask, a notice, a failed run) and every reply in it gone to Activity (`rows`,
 *  the chat's message rows, dkRow). Its steps go too, or they'd sit in the chat with no words under them; a turn of
 *  yours keeps its steps, whatever its reply does. `lead`: the Desk lead's chat. (Moved from chat/render.js, #1644.) */
function dkTurnLeft(sid, ex, rows, t, lead) {
  const turns = stepFeeds.get(sid)?.turns || [];
  const start = t.items[0]?.at_ms ?? t.at_ms, next = turns[turns.indexOf(t) + 1]?.at_ms ?? Infinity;
  const replies = ex.flatMap((e, n) => (e.role === "agent" && e.at_ms >= start && e.at_ms < next ? [n] : []));
  // No reply yet: only the lead's chat knows its turn is Activity's from what started it (a Desk session at work on
  // Cue's hand-off keeps its steps in view).
  if (!replies.length && !lead) return false;
  // Its turn by its first reply (the thread's copy of what started it can be stamped a moment after the step feed's);
  // no reply yet, the newest messages. The lead's, paired as it takes them (chat/who.js chatLeadTurns, #1338): a
  // reply's own turn, or what it takes next. A reply the hub stamped (#1439, any session's since #1644): what its turn
  // took in, as stamped.
  const first = replies[0] ?? ex.length;
  const left = (n) => !rows[n] || dkRow(rows[n]);
  // The lead's turn at work now (#1848): whose it is as the hub will stamp its reply (sessions/answers.rs live), not
  // guessed from the thread's order. Guessed, a busy Desk's queue paired it with the wrong message, so its words were
  // drawn here as they came, then moved to Activity once the reply was stamped.
  const live = lead && !replies.length && t === turns.at(-1) ? sessionOf(sid) : null;
  if (live?.state === "working" && live.turn_answers) return live.turn_answers === "cue" && ex.every((e, n) => !(live.turn_took || []).includes(e.at_ms) || e.role === "agent" || left(n));
  // The lead at work on nothing new (its background work, a crew member's report, woke it): its reply goes as the reply
  // before went (#1762, as the hub stamps it, sessions/answers.rs), so its steps and words go there now, not drawn in
  // the chat and then moved to Activity as its reply comes in.
  if (lead && !replies.length && !chatLeadTurns(ex).next.length) {
    const prev = ex.findLastIndex((e) => e.role === "agent" && e.at_ms < start);
    return prev >= 0 && ex[prev].answers === "cue" && left(prev);
  }
  const from = lead ?(replies.length ? chatTook(ex, first) || chatLeadTurns(ex).at.get(first)?.turn || [] : chatLeadTurns(ex).next) : (replies.length && chatTook(ex, first)) || chatTurnOf(ex, first);
  return from.length > 0 && from.every(left) && replies.every(left);
}
