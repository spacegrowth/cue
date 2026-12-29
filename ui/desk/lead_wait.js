// Cue UI desk — what the lead's reply to you is waiting for, and what it did (#1534, #1624, #1874, #2064). While the lead
// finds something out for you, one live line at the foot of its chat, with its working line, says what it waits for:
// "Checking #1514…", "Checking with cue-1604…". It's never a message in the chat: it's worked out from the thread as it
// is now, so it goes when the answer comes, when what it waited on ends, or when the lead's turn ends with nothing
// left to wait for. A reply that was only Desk lines says once, in its place, what it did ("Started Bug #12").
// Loaded after desk/runs.js (index.html, mini.html).

/** How long a session's answer is waited for: past a day Cue tells the lead it never came (desk/hub/turn/for_you.rs). */
const DK_WAIT_MS = 24 * 3600000;
/** The requests of yours reply `e` serves, by their moments: its tags, else the messages its turn took in. */
const dkReqs = (e) => (e?.reqs?.length ? e.reqs : e?.took || []);
const dkSameReq = (a, b) => { const of = dkReqs(b); return dkReqs(a).some((r) => of.includes(r)); };
/** Reply text `text`'s Desk lines, in order: [{ word, body, line }], a line's further lines joined to it. */
function dkLeadLines(text) {
  return mdJoinDeskLines(String(text || "")).split("\n").filter((l) => l.trim()).map((line) => {
    const m = DESK_SAY.exec(line.trim());
    return { word: m?.[1] || "", body: m?.[2] || "", line };
  });
}
/** Whether NOTE words `body` ("#12 | <words>") ask something, not only tell it. */
const dkNoteAsks = (body) => /\?/.test(body.replace(/^[^|]*\|/, ""));
/** The item NOTE words `body` are about: { id, i: it on this Desk, or undefined }. */
function dkNoteItem(body) {
  const id = (/#(\w+)/.exec(body)?.[1] || "").toLowerCase();
  return { id, i: id ? deskItemAny(typeof deskSelection === "function" ? deskSelection() : "", id) : undefined };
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
/** Whether NOTE words `body`, sent with reply `n` of `ex`, still wait for their session's answer: they ask, and it hasn't
 *  written back, its turn on them isn't over, it's still there, and its item is still at work. */
function dkNoteWaits(ex, n, body) {
  const { id, i } = dkNoteItem(body);
  if (!i?.holder?.name || !dkNoteAsks(body) || ["to_check", "done", "dropped"].includes(i.state)) return false;
  if (now() - (ex[n].at_ms || 0) > DK_WAIT_MS || !(sessionOf(i.holder.sid) || sessionOf(i.holder.lead_sid))) return false;
  const st = dkNoteState(ex, n, i, id);
  return !st.back && !st.ended;
}
/** Whether lead `s` still has Cue's answer to reply `n`'s SHOW to take in or to answer: it's at work, and that answer
 *  (tagged with the reply's request) came after it. A turn that ended with nothing written loses the tag. */
const dkShowWaits = (s, ex, n) => s?.state === "working" && ex.slice(n + 1).some((x) => x.role !== "agent" && chatFrom(x) === "cue" && !x.unsent && dkSameReq(x, ex[n]));
/** What reply `n` of `ex` of lead `s` still waits for: { with: the sessions' names, ids: the items it looks up, look };
 *  null for nothing. */
function dkReplyWaits(s, ex, n) {
  const names = new Set(), ids = new Set();
  let look = false;
  for (const { word, body } of dkLeadLines(ex[n].text)) {
    if (word === "NOTE" && dkNoteWaits(ex, n, body)) names.add(dkNoteItem(body).i.holder.name);
    if (word !== "SHOW") continue;
    look = true;
    for (const [, id] of body.matchAll(/#(\w+)/g)) ids.add(id);
  }
  look = look && !ex.slice(n + 1).some((x) => x.role === "agent" && dkSameReq(x, ex[n])) && dkShowWaits(s, ex, n);
  return names.size || look ? { with: [...names], ids: look ? [...ids] : [], look } : null;
}
/** What lead `s` waits for now, for your newest request still waiting: { at, with, ids, look }; null for nothing. A
 *  request is answered once a reply to it has words and asks nothing more (as the hub has it, for_you.rs lead_answered). */
function dkWaitingFor(s) {
  if (!s || !isDeskLead(s.session_id)) return null;
  const ex = conversation(null, s).map(deskSaidE), answered = new Set();
  let best = null;
  for (let n = ex.length - 1; n >= 0; n--) {
    const e = ex[n];
    if (now() - (e.at_ms || 0) > DK_WAIT_MS) break;
    if (e.role !== "agent" || e.answers !== "you") continue;
    const open = dkReqs(e).filter((r) => !answered.has(r));
    if (!open.length) continue;
    const w = dkReplyWaits(s, ex, n), req = Math.max(...open);
    if (w && (!best || req > best.req)) best = { ...w, req, at: e.at_ms };
    const asksOn = dkLeadLines(e.text).some((l) => /^(NOTE|ROUTE|TELL DESKS?|CREW|CREW TO|SHOW)$/.test(l.word));
    if (!asksOn && dkPlainWords(e.text)) open.forEach((r) => answered.add(r));
  }
  return best;
}
/** The line under lead `s`'s chat, `where` (chat/render.js whereNow's), with what it's checking for you: in place of a
 *  bare "Thinking" while it looks something up, and of "Waiting on you for your reply" while a session's answer is on
 *  its way; else over it. At work on your words, its working line alone. `where` as it is with nothing to wait for. */
function dkWithWait(s, where) {
  const w = dkWaitingFor(s);
  if (!w || (s.state === "working" && s.turn_answers === "you" && !w.look)) return where;
  const and = (xs) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs.at(-1)}`);
  const words = w.with.length ? `Checking with ${and(w.with)}…` : w.ids.length ? `Checking ${and(w.ids.map((id) => `#${id}`))}…` : "Checking the Desk…";
  const line = `<div class="mg-status cv-status dk-wait"><span class="dot-live"></span><span class="cv-what">${esc(words)}</span><span class="dim"> · <span data-ago="${esc(w.at)}">${ago(w.at)}</span></span></div>`;
  const plain = s.state === "working" ? w.look && !["doing", "retry", "unheard", "stuck_ms", "compacting_ms"].some((k) => s[k]) && s.turn_answers !== "cue"
    : s.state === "waiting" && where.includes("Waiting on you for your reply");
  return plain ? line : line + where;
}
/** The quiet line under the lead's reply `n` of `ex` to you, in words of its own, for each session its NOTE lines told
 *  (#1624, #1874), once settled. A NOTE that asks: nothing while it waits (the live line says it, dkWithWait), then
 *  "cue-1604 answered", "Asked cue-1604" (its turn ended, or the item was dropped) or "cue-1604 finished it" (on to
 *  Ready to check or Done). One that only tells: "Sent to cue-1604", gone once that session's turn takes it up. "" for none. */
function dkNotesSettled(ex, n) {
  const e = ex[n], seen = new Set(), out = [];
  if (e?.answers !== "you") return "";
  for (const { word, body } of dkLeadLines(e.text)) {
    if (word !== "NOTE") continue;
    const { id, i } = dkNoteItem(body), name = i?.holder?.name;
    if (!name || seen.has(name)) continue;
    seen.add(name);
    const st = dkNoteState(ex, n, i, id);
    const words = st.back ? `${name} answered`
      : !dkNoteAsks(body) ? (st.taken ? "" : `Sent to ${name}`)
      : ["to_check", "done"].includes(i.state) ? `${name} finished it`
      : dkNoteWaits(ex, n, body) ? "" : `Asked ${name}`;
    if (words) out.push(words);
  }
  return out.map((w) => `<div class="cv-rv dk-checking"><span class="cv-rv-w">${esc(w)}</span></div>`).join("");
}
/** What Desk line `l` (dkLeadLines) of the lead's did, in plain words (html), as Activity words it: "Started Bug #12",
 *  "Gave Task #2 to cue-1604", "Sent to cue-1604"; "" for one the chat shows as a card of its own (a question, a loop). */
function dkDidHtml({ word, body, line }) {
  if (word === "ASK" || word === "LOOP") return "";
  if (word === "NOTE") {
    const { id, i } = dkNoteItem(body);
    return id ? `${dkNoteAsks(body) ? "Asked" : "Sent to"} ${esc(i?.holder?.name || `#${id}'s session`)}` : "";
  }
  if (DESK_UNSHOWN.test(line.trim())) return /INBOX DONE/.test(line) ? "Cleared it from your Inbox" : "You'll get it in your Inbox";
  if (DECIDED_LINE.test(line)) return "Made a decision, in Activity";
  // A START, PARK, CLOSE… Cue has done is Activity's row already (lead_lines.js deskLineAct draws none): its words here.
  const at = DESK_ACTS[word] && /^\W*#(\w+)/.exec(body)?.[1];
  if (at) { const { i } = dkNoteItem(`#${at}`); return deskRefs(`${esc(DESK_ACTS[word])} ${esc(i ? deskNum(i) : `#${at}`)}`); }
  const html = deskLineHtml(line, (t) => esc(t));
  // Its words alone, its items links as in the lead's words (deskRefs), not Activity's chips.
  if (html && html !== MD_DROP) return deskRefs(dkRowLine(html).replace(/<[^>]*>/g, "").replace(/\s+/g, " ").trim());
  // Any other line the hub reads (ANSWER, SPLIT, INSTALL…): Activity has what came of it.
  return mdDeskLineStart(line) ? "Updated the Desk" : "";
}
/** The row in place of reply `n` of `ex` of lead `s` to you that was only Desk lines (#1534, #2064): what it did, each
 *  thing said once for a request however many replies did it. One that only looked something up has no row while it's
 *  being checked or once another reply came; left at that, "Looked at Bug #12", so your message is never met with
 *  silence. "" for no row. */
function dkDidRow(s, ex, n) {
  const e = ex[n], did = (x) => dkLeadLines(x.text).filter((l) => l.word !== "SHOW").map(dkDidHtml).filter(Boolean);
  const before = new Set(ex.slice(0, n).filter((x) => x.role === "agent" && x.answers === "you" && dkSameReq(x, e) && !dkPlainWords(x.text)).flatMap(did));
  let out = [...new Set(did(e))].filter((h) => !before.has(h));
  const looks = dkLeadLines(e.text).filter((l) => l.word === "SHOW");
  if (!out.length && looks.length === dkLeadLines(e.text).length && !ex.slice(n + 1).some((x) => x.role === "agent" && dkSameReq(x, e)) && !dkShowWaits(s, ex, n)) out = [...new Set(looks.map(dkDidHtml).filter(Boolean))];
  if (!out.length) return "";
  const didHtml = out.slice(0, 3).join(" · ") + (out.length > 3 ? ` and ${out.length - 3} more` : "");
  return `<div class="cv-rv dk-checking dk-did" data-at="${esc(e.at_ms)}"><span class="cv-rv-w">${didHtml}</span></div>`;
}
