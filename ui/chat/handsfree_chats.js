// Cue UI chat — Hands-free and Read only in every chat (#2091), not just the Desk lead's: the headset and the speaker
// sit at the right end of the slim line over a chat's box (box/markup.js: the lead's band, the grey band that says who
// gets it, and on a box that has neither, a grey band of their own naming the session), and work on that chat. This file
// says which chat a box is, whose replies it reads, what its name is, where it opens, and how it follows an item to
// another session or ends with a plain line; chat/handsfree.js does the rest, by box key, for any of them.
// One chat at a time: on in another, it moves there. It stays with its chat as you go to other pages; the top bar's
// small sign (hfSignHtml) names that chat, opens it, and ends it.

/** Whether session `sid` runs a Desk (its replies are read as the lead's, chat/handsfree.js hfReplies). */
const hfLeads = (sid) => !!sid && (state.desk?.projects || []).some((d) => d.lead?.sid === sid);
/** The chat box `key` is: { kind, sid, item?, mate? }, `kind` one of "lead" (the Desk lead's box, or a box to the
 *  session that runs a Desk), "session" (a session's own box: the Board's, a Desk session's, a loop's), "item" (an item's
 *  page, whose words go to whoever holds it) and "crew" (a crew member's, whose words go through its lead). `sid`: the
 *  session whose replies come back. null for a box with no session behind it (an item nobody holds yet: nobody replies),
 *  or a box that answers a prompt. */
function hfChatOf(key) {
  if (!key) return null;
  // A quiet session (chat/render.js quietPane): Cue can show what it says but can't write to it, a chat to read only.
  // Once it reports in (/hooks typed there), it's a session like any other, read on as one.
  if (key.startsWith("q:")) { const sid = key.slice(2); return hfQuiet(sid) ? { kind: "quiet", sid } : sessionOf(sid) ? { kind: "session", sid } : null; }
  const to = typeof deskBoxes !== "undefined" ? deskBoxes.get(key) : null;
  // A chat's box: a session's own ("s:"), a Desk box, or a Board card's. Not another page's box that writes to a
  // session (Read's Ask about a doc): that's no chat of the session's.
  if (!key.startsWith("s:") && !to && !(typeof findItem === "function" && findItem(key))) return null;
  const sid = sidOfKey(key);
  if (!sid || !sessionOf(sid)) return null;
  if (to && deskLeadBoxTo(to)) return { kind: "lead", sid };
  // An item first, whoever holds it (a crew member too): it's the item's page, and follows the item.
  if (to && (to.item || to.kept)) {
    const it = to.item && deskItem(to.project || deskSelection(), to.item);
    // Nobody holds it yet: what you say waits on it, and no one answers.
    if (it && deskKeepsYours(it)) return null;
    return { kind: "item", sid, item: to.item || to.kept };
  }
  if (to?.mate) return { kind: "crew", sid, mate: to.mate };
  return { kind: hfLeads(sid) ? "lead" : "session", sid };
}
/** What hands-free can do in box `key`'s chat: "both" (the headset and the speaker), "read" (a chat you can only read:
 *  the speaker alone) or "none". */
function hfChatCan(key) {
  const c = hfChatOf(key);
  if (!c) return "none";
  if (c.kind === "quiet") return "read";
  // A crew member nobody can reach any more (its lead's crew dropped it): its chat only reads back.
  if (c.kind === "crew" && !deskMate(c.sid, c.mate)) return "none";
  return "both";
}
/** The chat's name, as the top bar's sign and the ended lines say it: the item ("#131"), the crew member, the session. */
function hfChatName(c) {
  if (!c) return "";
  if (c.kind === "item") return `#${c.item}`;
  if (c.kind === "crew") return c.mate;
  if (c.kind === "quiet") { const q = hfQuiet(c.sid); return q?.name || baseName(q?.cwd || "") || "session"; }
  const s = sessionOf(c.sid);
  return s ? nameOf(c.sid, s.project) : c.sid;
}
/** Box `key`'s grey band when it has none of its own (the Board's chat, a loop's): who gets what you type, as the Desk's
 *  bands say it. Only while hands-free can sit there; "" for none. */
function hfOwnPre(key) {
  if (!handsFreeAllowed() || hfChatCan(key) === "none") return "";
  const c = hfChatOf(key);
  return [`To ${hfChatName(c)}`, ""];
}

/** Every reply chat `c` shows, oldest first ({ key, text, at_ms }): the lead's as before (hfReplies), a crew member's
 *  its own words, a session's its answers to you (never one to a message only Cue sent: that one is in Activity). */
function hfChatReplies(c, s = hfChatSession(c)) {
  if (!s) return [];
  if (c.kind === "crew") return hfCrewReplies(c);
  if (c.kind === "quiet") return hfQuietReplies(c.sid);
  if (hfLeads(c.sid)) return hfReplies(s);
  return conversation(null, s).filter((e) => askLnSaid(e) && e.text.trim() && (!e.answers || e.answers === "you"))
    .map((e) => ({ key: `${s.session_id}:${e.at_ms}`, text: e.text, at_ms: e.at_ms }));
}
/** A crew member's replies: what it said in its run (its lead's feed), and its last words once it's done. */
function hfCrewReplies(c) {
  const t = deskMate(c.sid, c.mate);
  if (!t) return [];
  const id = t.agent_id || t.call || t.name, h = t.agent_id ? helpersOf(c.sid).find((x) => x.id === t.agent_id) : null;
  const said = (h?.items || []).filter((i) => i.t === "say" && i.role !== "you" && !i.cue && String(i.text || "").trim())
    .map((i) => ({ key: `${c.sid}:crew:${id}:${i.at_ms}`, text: i.text, at_ms: i.at_ms || 0 }));
  const last = crewLastWords(t);
  if (last && t.ended_ms && !said.some((r) => r.text.trim() === last.trim())) said.push({ key: `${c.sid}:crew:${id}:end`, text: last, at_ms: t.ended_ms });
  return said;
}
/** A quiet session's record (state.live), while it runs and hasn't reported in. */
const hfQuiet = (sid) => (sessionOf(sid) ? null : (state.live || []).find((x) => x.session_id === sid) || null);
/** The session behind chat `c`: Cue's own, or a quiet one's record. */
const hfChatSession = (c) => (c.kind === "quiet" ? hfQuiet(c.sid) : sessionOf(c.sid)) || null;
/** A quiet session's replies, from its transcript as its chat shows them (chat/render.js quietTurn): each turn's last
 *  words after its last step. */
function hfQuietReplies(sid) {
  return (stepFeeds.get(sid)?.turns || []).flatMap((t) => {
    const tail = [];
    for (let k = t.items.length - 1; k >= 0 && t.items[k].t === "say"; k--) tail.unshift(t.items[k]);
    const text = tail.map((x) => x.text).join("\n\n");
    return text.trim() ? [{ key: `${sid}:q:${t.at_ms}`, text, at_ms: tail.at(-1).at_ms || t.at_ms }] : [];
  });
}
/** Whether chat `c` is still writing its reply (its last one isn't whole yet). */
const hfChatBusy = (c, s) => (c.kind === "crew" ? deskMate(c.sid, c.mate)?.state === "working" : c.kind === "quiet" ? s?.status === "busy" : s?.state === "working");

/** Where chat `c` is now, from box `key`: the same, a new session (an item taken by another, a Desk handed to a new
 *  lead), or why it has ended. Called on each look (handsFreeTick): followed or ended there, never silently. */
function hfChatNow(h) {
  hfKeepBox(h);
  const c = hfChatOf(h.key);
  if (!c) {
    if (h.chat.kind === "lead") return { end: "the lead ended" };
    if (h.chat.kind === "item") return { end: `#${h.chat.item} has no session now` };
    if (h.chat.kind === "crew") return { end: `${h.chat.mate} has left the crew` };
    return { end: "its session ended" };
  }
  if (h.chat.kind === "crew" && !deskMate(c.sid, c.mate)) return { end: `${h.chat.mate} has left the crew` };
  // A quiet session that reported in: the same session, read on as Cue's own from here (what it has said isn't read again).
  if (c.sid === h.sid && c.kind !== h.chat.kind) { h.chat = c; for (const r of hfChatReplies(c)) h.read.add(r.key); }
  if (c.sid === h.sid) return null;
  // The item went to another session, or the Desk to a new lead: it follows, the old chat saying where it went.
  if (c.kind === "item" || c.kind === "lead") return { follow: c };
  return { end: "its session ended" };
}
/** Hands-free `h` follows its box to chat `c` (another session): a line in the chat it left and one in the new, and only
 *  that session's replies from now on are read. */
function hfChatFollow(h, c) {
  const word = h.ro ? "Read only" : "Hands-free", where = hfChatName(c), was = h.sid, to = nameOf(c.sid, sessionOf(c.sid)?.project);
  hfLine(h, { why: c.kind === "item" ? `went with ${where} to ${to}` : `went to the new lead, ${to}`, word: "moved" });
  if (h.phase === "read" && listening) listenStop();
  h.sid = c.sid; h.chat = c; h.since = now();
  h.read = new Set(hfChatReplies(c).map((r) => r.key));
  hfLine(h, { why: c.kind === "item" ? `followed ${where} here` : "followed the Desk to this lead", word: "on" });
  if (!hfBoxShown(h.key)) toast(`${word} followed ${where}`);
  renderMain();
}
/** Where a Desk box sends (desk/view.js deskBoxes), as it was when hands-free was turned on in it: each draw of the Desk
 *  notes again only the boxes it draws, so with its page closed `h`'s box is noted here again, and still sends and
 *  follows its item. */
const hfBoxTo = (key) => (typeof deskBoxes !== "undefined" ? deskBoxes.get(key) || null : null);
function hfKeepBox(h) {
  if (!h?.to || typeof deskBoxes === "undefined") return;
  if (deskBoxes.has(h.key)) { h.to = deskBoxes.get(h.key); return; }   // drawn: as the Desk has it now
  // An item's box, not drawn: who it goes to is worked out again from where the item stands now, as its page would
  // (desk/view.js deskBoxItem), so a new holder is followed and its replies read, not the one from when it was on screen.
  const d = h.to.item && deskOf(h.to.project), it = d && deskItem(d.project, h.to.item);
  if (it) h.to = deskBoxItem(d, { id: it.id }, deskLeadName(d), "").to;
  deskBoxes.set(h.key, h.to);
}
/** Where `h`'s chat shows its lines (handsFreeEndRows): a chat drawn with chatHtml. A crew member's chat and a quiet
 *  session's are drawn otherwise, so theirs come as a toast; never in the lead's chat behind the crew member. */
const hfLineSid = (h) => (h.chat?.kind === "crew" || h.chat?.kind === "quiet" ? null : h.sid);
/** A line `e` ({ why, word }) for `h`'s chat: in it, or a toast when it has no place for one. */
function hfLine(h, e) {
  const sid = hfLineSid(h), word = h.ro ? "Read only" : "Hands-free";
  if (sid) hfEnds.set(sid, [...(hfEnds.get(sid) || []), { at: now(), ro: !!h.ro, ...e }]);
  else toast(`${word} ${e.word ? e.why : `ended · ${e.why}`}`);
}
/** Box `key` is on screen. */
const hfBoxShown = (key) => !!document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);

/** Where to go back to chat `c`: the page it was turned on in (app/goback.js goPlace), and the loop picked then. */
const hfPlaceNow = () => ({ place: typeof goPlace === "function" ? goPlace() : null, lp: view === "loops" && typeof lpPicked !== "undefined" ? lpPicked : null });
/** The top bar's sign: its chat opened, where it was turned on (an item that moved: its page still). */
function hfChatOpen() {
  const h = handsFree;
  if (!h) return;
  // A quiet session's chat opens as its row on the Board does (sessions.js "quiet").
  if (h.chat.kind === "quiet") { view = "board"; setActive(null, null); quietOpen = h.sid; loadSteps(h.sid); return renderMain(); }
  if (h.where?.lp) { view = "loops"; lpPick(h.where.lp); return renderMain(); }
  if (h.where?.place) return goApply(h.where.place);
  setActive(null, h.sid);
}
/** The small sign in the top bar while hands-free or read only is on: its icon and its chat's name (a press opens that
 *  chat), and × (ends it, with the line in that chat). The one place that always says which chat it's on for. */
function hfSignHtml() {
  const h = handsFree;
  if (!h || !handsFreeAllowed()) return "";
  const word = h.ro ? "Read only" : "Hands-free", name = hfChatName(h.chat);
  const openLabel = `${word} is on for ${name}. Open it`, endLabel = `End ${word.toLowerCase()}`;
  return `<span class="hchip nav hf-sign${h.ro ? " ro" : ""}"><button class="hnav" data-hf-open="1" aria-label="${esc(openLabel)}">${h.ro ? HF_SPEAKER_ICON : HEADSET_ICON}<span class="hf-sign-n">${esc(name)}</span></button><button class="hstep" data-hf-off="1" aria-label="${esc(endLabel)}">×</button></span>`;
}
/** The sign's ×: ended as a tap on its pill ends it, what it heard and hadn't sent leaving the box. */
function hfSignEnd() {
  const h = handsFree;
  if (!h) return;
  hfForget(h);
  handsFreeEnd("you ended it from the top bar");
}
/** Whether the note hands-free adds to what it sends (HF_NOTE) fits where box `key` sends `typed`: a session that
 *  answers it, whose reply is read aloud. Not a "/" command or a "!" line, not words a crew member's lead passes on, not
 *  a note kept on an item for whoever takes it. */
function hfNoteFits(key, typed) {
  if (/^[/!]/.test(String(typed || "").trim())) return false;
  const c = hfChatOf(key);
  return !!c && c.kind !== "crew";
}
