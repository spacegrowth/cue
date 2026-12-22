// Cue UI desk — the boxes that send (deskBox), the right card, the lead's NOW, deskView, and what keeps the view settled after a draw.
// Split from desk.js, which keeps the Desk's state and item basics; loaded after it (index.html, mini.html).
/** The draft key of the box that sends to `to` ({ project, item } or { sid, mate }), noted with where it sends. */
function deskBoxKey(to) {
  // An item's box keeps one key whoever it goes to (#437): a change of state mid-typing used to swap the box, and
  // what was in it was never sent.
  const key = to.item ? `desk:${JSON.stringify([to.project || deskSelection(), to.item])}` : to.sid ? `desk-to:${JSON.stringify([to.sid, to.mate || "", ...(to.item ? [to.item] : [])])}` : to.kept ? `desk-kept:${JSON.stringify([to.project, to.kept])}` : `desk:${JSON.stringify([to.project, to.item || ""])}`;
  deskBoxes.set(key, to);
  return key;
}
/** An item page's box: a tag at the left of the input, two lines as a crew member's (#803): who gets it, small, over
 *  the item, bold ("To cue-131" / "#131"; "Lead" for the lead's own), and the item's short title in the empty box. */
const deskToLine = (who, i) => ({ pre: [`To ${who || "the lead"}`, i ? `#${i.id}` : "Lead"], ph: i ? `${deskShort(i.title)}…` : "" });
// The old one-line tag (away.js): the two lines side by side.
const deskPreHtml = (pre) => (pre ? `<span class="dk-pre" data-desk-pre="">${esc([].concat(pre).join(" · "))}</span>` : "");
/** Whether what you type into item `i`'s chat is kept on it for whoever takes it (#1260): nobody holds it, and it isn't
 *  closed or waiting on your answer to the lead (the hub's act.rs keeps_yours). */
function deskKeepsYours(i) { return !!i && !i.holder && !i.kept && !["done", "dropped", "needs_you"].includes(i.state); }
/** An item chat's empty box when nobody holds it (#1260). */
const DESK_NO_SESS_PH = "No session yet. Your message goes to whoever takes this item";
/** deskBox for an open item: who gets what you type (its holder, its lead or a kept copy's old session), the tag over
 *  the box, its placeholder, and whose suggested reply it shows. `ph`: the lead's placeholder, kept when nothing else fits. */
function deskBoxItem(d, o, lead, ph) {
  let to = { project: d.project, item: o.id }, pre = "", sugItem = "";
  // Who gets it, as deskSendBox sends it: ready to check, it goes back to its holder; begun by a live session, straight
  // to it, sent as about the item, and the lead gets no copy (#276); else (no holder, not begun yet, or done) to the lead.
  const it = deskItem(d.project, o.id), hs = deskHolderSid(it);
  // A dropped item's kept copy (#608): to the session that held it, as its own chat's box (the item is off the Desk).
  if (it?.kept && hs && sessionOf(hs)) {
    to = { sid: hs };
    pre = [`To ${deskHolderName(hs, it.holder.kind === "crew" ? "" : it.holder.name)}`, `Held #${o.id}`];
    ph = "Write to it here…";
  }
  // No live holder: to the lead, in a box of its own (B2 shows the lead's box beside this page: never one draft for two).
  else if (it?.kept) { to = { project: d.project, kept: o.id }; ({ pre, ph } = deskToLine(lead, null)); }
  else if (it && hs && sessionOf(hs) && !deskToCheck(it) && !["done", "queued", "new", "dropped"].includes(it.state)) {
    to = it.holder.kind === "crew" ? { project: d.project, sid: hs, mate: it.holder.name, item: it.id } : { project: d.project, sid: hs, item: it.id };
    // Its chat is its holder's (#744), and this goes to it: the suggested reply is that session's.
    sugItem = hs;
    // Two lines as a crew member's chip (#803): who gets it, over the item it's sent as.
    pre = [`To ${it.holder.name}`, `#${it.id}`];
    ph = "Write to it here…";
  }
  // Nobody holds it yet (#1260): kept on it, waiting, for the session that takes it; the empty box says so.
  else if (deskKeepsYours(it)) return { to, pre: ["To whoever takes it", `#${it.id}`], ph, sugItem, hint: DESK_NO_SESS_PH };
  else {
    ({ pre, ph } = deskToLine(deskToCheck(it) && it.holder ? it.holder.name : lead, it));
    // Ready to check, it goes back to its holder: that session's suggested reply.
    if (deskToCheck(it) && hs && sessionOf(hs)) sugItem = hs;
  }
  return { to, pre, ph, sugItem };
}
/** The box at the foot: to the Desk's lead (about the open item, named, when one is), or to an open holder (about its
 *  crew member, when one is). None without a live lead; a holder whose session has ended has none either. `o` what's
 *  open (null: the lead's own box, as B2's chat card always shows it, desk/b2.js). */
function deskBox(d, o = deskOpen, answerFirst = false) {
  // A closed Desk is only looked through (#1144): no box to anyone on it.
  if (d.closed) return "";
  const lead = deskLeadName(d);
  // No lead, or one that has ended: no box to it (a holder's own box stays).
  // An item nobody holds keeps its box (#1260): what you type waits on it, not for the lead.
  const keeps = o?.kind === "item" && deskKeepsYours(deskItem(d.project, o.id));
  if ((!deskLead(d) || deskLeadEnded(d)) && (!o || (o.kind === "item" && !keeps) || o.kind === "addon")) return "";
  let to = { project: d.project }, ph = `Tell ${lead}: a bug, a feature, or a question…`, pre = "", sugItem = "", hint = "";
  if (o?.kind === "item") ({ to, pre, ph, sugItem, hint = "" } = deskBoxItem(d, o, lead, ph));
  else if (o?.kind === "holder" || o?.kind === "crew" || o?.kind === "chat") {
    const sid = o.kind === "crew" ? o.lead : o.sid;
    if (!sessionOf(sid)) return `<div class="dk-ended">Its session has ended.</div>`;
    if (o.kind !== "crew") { to = { sid }; ph = `Talk to ${deskHolderName(sid, d.items.find((i) => i.holder?.kind !== "crew" && i.holder?.sid === sid)?.holder.name)}…`; }
    else {
      const t = deskMate(o.lead, o.agent);
      to = { sid, mate: t?.name || "" };
      ph = `Tell ${deskHolderName(sid)} about ${t?.name || "it"}…`;
      // A crew member has no box of its own: what you type goes to its lead, said over the box.
      // Two lines: whose box it is, small; "Lead" under it, larger.
      pre = [`To ${deskHolderName(sid)}`, "Lead"];
    }
  }
  const key = deskBoxKey(to);
  // The lead's own box is a session's chat box, as on the Board (#688, chat/compose.js box): two lines, Queue while the
  // lead is at work, the "/" menu, Send at, and Listen's line over it while a reply is read out. Its Send is the Desk's.
  if (deskLeadBoxTo(to)) {
    const s = deskLeadSession(d), busy = s?.state === "working";
    // Handing off to a new lead (#841, desk/earlier.js): the box held, saying so, till the new lead is ready.
    // The lead's own question open in Needs you (#1625, `answerFirst`): held too, till it's answered.
    const h = deskHanding(d), handing = !!h && !h.over, held = handing || answerFirst;
    // Its empty text as every chat's (box/send.js boxPlaceholder): "Reply…".
    const say = handing ? "Handing off to a new lead…" : answerFirst ? "Answer first: its question is just above" : boxPlaceholder();
    return `${listenLine(s?.session_id)}<div class="foot">${chatSendBox({ key, send: "lead", placeholder: say, label: busy ? "Queue" : "Send", held })}</div>`;
  }
  // Pictures pasted, dropped or added, and the mic, as in a session's chat box (app/inputs.js, chat/compose.js); its
  // quick phrases over the text, and Claude's suggested reply in the empty box (Tab types it in) from the session it
  // talks to: the lead, the open holder, or the holder of the open item (not a crew member: those words are Cue's).
  const sugSid = to.mate ? "" : to.item ? sugItem : to.sid || deskLead(d)?.sid || "";
  return deskChatBox(key, to, pre, suggestionFor(sugSid), sugSid, hint);
}
/** A Desk box to anyone but the lead: every chat's box (chat/compose.js chatSendBox: the "/" menu, Send at, Queue while the
 *  session it writes to works), with who it goes to ("To cue-744", "Lead") in a tag at the left of where you type. Its
 *  Send is the Desk's, by `to`: a note on the item, through a crew member's lead, or to the session. Its quick phrases
 *  are its chat kind's (QUICK_BY_CHAT): none to a crew member. Its empty text is every chat's (box/send.js
 *  boxPlaceholder): "Reply…". */
const deskChatBox = (key, to, pre, sug = "", sugSid = "", ph = "") => `<div class="foot">${chatSendBox({ key, send: to.mate ? "crew" : to.item ? "item" : "desk", pre, placeholder: ph || boxPlaceholder(), sug, sugSid })}</div>`;
/** Box `to` is the lead's own: about no item, crew member, kept copy or other session. */
const deskLeadBoxTo = (to) => !!to && !to.item && !to.sid && !to.mate && !to.kept;
// Every Desk box writes to a session (chat/compose.js sidOfKey, deskBoxSid): the lead's, an item's holder, a session's,
// a crew member's lead; its "/" menu, Send at, Queue and suggestion are that session's. It claims no box (act.js's
// entry sends it).
BOX_OWNERS.push({ owns: () => false, sid: (key) => (deskBoxes.has(key) ? deskBoxSid(key) : null) });
/** Permission cards you just answered on the Desk (#793), by ask id: { at, h: { place: its height then }, it, item,
 *  held, desk }. Each folds shut where it was (an item page's foot, a held step, an ask under Blocked on you) with the
 *  rows' fold (commit.js deskLeaveMs, desk-c.css dkn-leave), while your answer has already gone; at once with reduced
 *  motion. Places: "foot" (.dk-ask), "list" (.dk-request), "held" (its .dk-prows). */
const deskAskFolds = new Map();
/** Card `id` answered: its places' heights now, then it folds; `extra` says what it is (it, item, held, desk). */
function deskAskFold(id, extra) {
  if (typeof deskLeaveMs !== "function" || !deskLeaveMs() || deskAskFolds.has(id)) return;
  const h = {}, sel = { foot: `.dk-ask [data-id="${CSS.escape(id)}"]`, list: `[data-desk-request="${CSS.escape(id)}"]`, held: `[data-held-row="${CSS.escape(id)}"]` };
  const box = { foot: ".dk-ask", list: ".dk-request", held: ".dk-prows" };
  for (const [place, q] of Object.entries(sel)) { const el = document.querySelector(q)?.closest(box[place]); if (el) h[place] = el.offsetHeight; }
  if (!Object.keys(h).length) return;
  deskAskFolds.set(id, { at: Date.now(), h, ...extra });
  setTimeout(() => { deskAskFolds.delete(id); renderMain(); }, deskLeaveMs() + 20);
}
/** A permission card answered from its item's page or Blocked on you: it folds (board.js respond calls this). */
function deskPermAnswered(it) {
  if (it?.kind !== "permission") return;
  const item = (state.desk?.projects || []).flatMap((p) => p.items || []).find((x) => x.ask?.item_id === it.id);
  deskAskFold(it.id, { it, item: item?.id });
}
/** Folds of `place` still under way, oldest first. */
const deskAskFolding = (place) => !deskAskFolds.size ? [] : [...deskAskFolds.entries()].filter(([, f]) => f.h[place] != null && Date.now() - f.at < deskLeaveMs()).map(([id, f]) => ({ id, ...f }));
/** The class and style a folding card draws with in `place`, as commit.js deskLeaveStyle: its fold `now - at` in. */
const deskAskLeave = (f, place) => ` dk-leave" style="--h:${f.h[place]}px;animation-delay:-${Math.min(Date.now() - f.at, deskLeaveMs())}ms`;
/** An item page's foot: while its holder asks you, the answer goes there, so you stay on its page. Its ask's card
 *  (choices, Decline, Type answer…) as under a chat; a turn that ended on it, a box to its holder. Else the box. */
function deskItemFoot(i, d) {
  // The permission you just answered on it folds shut over what comes next (#793).
  const f = i && deskAskFolding("foot").find((x) => x.item === i.id);
  const was = f ? `<div class="dk-ask${deskAskLeave(f, "foot")}" aria-hidden="true">${askFoot(f.it, f.it.session_id, f.it.harness || "claude", `fold:${f.id}`)}</div>` : "";
  return was + deskItemFootNow(i, d);
}
function deskItemFootNow(i, d) {
  // Closed (done, dropped or picked, #955): no box, as words there would go nowhere it shows; Reopen in its place.
  if (i?.state === "done" || i?.state === "dropped") return deskClosedFoot(i);
  if (i?.state !== "needs_you") return deskBox(d);
  const it = deskItemRequest(i);
  if (it) return `<div class="dk-ask">${askFoot(it, it.session_id, it.harness || "claude", deskBoxKey({ project: d.project, item: i.id }))}</div>`;
  if (!i.holder) return deskBox(d);
  const sid = i.ask?.sid || (i.holder.kind === "crew" ? i.holder.lead_sid : i.holder.sid);
  if (!sessionOf(sid)) return `<div class="dk-ended">Its session has ended.</div>`;
  const to = i.holder.kind === "crew" && !i.ask ? { project: d.project, sid, mate: i.holder.name, item: i.id } : { project: d.project, sid, item: i.id };
  const key = deskBoxKey(to), line = deskToLine(i.holder.name, i);
  // An item's chat, or a crew member's when one holds it (no quick phrases to a crew member).
  return deskChatBox(key, to, line.pre);
}
/** A closed item's foot (#955): "Closed" and how, and Reopen, which puts it back on the Desk with the session that
 *  held it (a fresh one when that's closed or busy), its box back once it's at work. Picked: what builds it, and the
 *  same Reopen (#1008: the build item carries on as it is; the pick is cleared on the reopened one); with no holder,
 *  back to check once the build is gone. Dropped: Reopen picks its kept copy up again. */
function deskClosedFoot(i) {
  const id = esc(i.id), built = !!i.picked && !!i.built_as && !!deskItemAnywhere(i.built_as);
  const why = i.state === "dropped" ? "dropped" : i.picked ? (built ? `you picked ${esc(i.picked)}; #${esc(i.built_as)} builds it` : `you picked ${esc(i.picked)}`) : "done";
  const act = i.state === "dropped" ? (i.kept ? "pickup_kept" : "") : i.holder ? "reopen_closed" : i.picked && !built ? "reopen" : "";
  const btn = act ? `<button class="btn small" data-desk-act="${act}" data-id="${id}">Reopen</button>` : "";
  return `<div class="dk-closed"><span><b>Closed</b> · ${why}</span>${btn}</div>`;
}
function deskRight(project, taskApprovals) {
  return deskOpenCard(project, taskApprovals) || deskRightChat(deskOf(project), taskApprovals);
}
/** What's open on the Desk (an item's page, a session's chat, a holder's, a crew member's, an add-on's pane) as its
 *  card, or null with nothing open (or an item just added that Cue's state doesn't have yet). Both Desk pages show it in
 *  the chat card's place, the list staying beside it. */
function deskOpenCard(project, taskApprovals) {
  const d = deskOf(project);
  const o = deskOpen;
  // B2's All N sessions: the Desk's sessions, as the old left column listed them (desk/sessions.js).
  if (o?.kind === "sessions") return deskSessions(project);
  let body;
  // Each page takes its foot, the box under its own column (#200); the add-on's pane has it under the whole card.
  const item = o?.kind === "item" ? deskItemsWithRequests(d, taskApprovals).find((i) => deskIdIs(i, o.id)) || deskItem(project, o.id) : null;
  const foot = () => (o?.kind === "item" ? deskItemFoot(item, d) : deskSessionRequestFoot(d, o));
  let tail = "";
  if (o?.kind === "item") {
    const i = item;
    // An item is its session's chat, its bar on top (#744); one no session has yet, its bar over what it's about (#748).
    // A reply of its holder's open in Read: read-only in the chat's place, as on a session's page (Reply brings it back).
    if (i) { delete o.fresh; const hs = deskHolderSid(i); body = (hs && deskReader(sessionOf(hs))) || deskCItemChat(i, d, foot()) || deskCItemNoSess(i, d, foot()); }
    // Just added: it opens once Cue's state has it (the chat shows till then); not there in a few seconds, it won't.
    else if (o.fresh && now() - o.fresh < 5000) return null;
  }
  else if (o?.kind === "holder") body = deskHolderPane(o.sid, d, foot());
  // A reply open in Read: read-only, as in a session's chat, so no box under it (Reply brings it back).
  else if (o?.kind === "chat") { const rd = deskReader(sessionOf(o.sid)); body = rd || deskCSessChat(o.sid, o.from, d, foot()); }
  else if (o?.kind === "crew") body = deskCrewPane(o.lead, o.agent, d, foot());
  else if (o?.kind === "addon") {
    const h = deskGroups(project).extra.find((x) => (x.key || x.name) === o.key);
    let html = "";
    try { html = (h && addOn.deskPane?.(h)) || ""; } catch (e) { console.error(e); }
    body = h ? `<div class="dk-pane" data-scroll-key="addon:${esc(o.key)}">${deskBack(deskLeadName(d) || "Back")}${html || `<h1>${esc(h.name)}</h1><div class="dk-state">${esc(h.sub || "")}</div>`}</div>` : null;
    if (body) tail = foot();
  }
  if (o && !body) deskOpen = null;
  if (deskOpen) return `<div class="dk-card dk-right dk2b-open">${body}${tail}</div>`;
  return null;
}
/** The chat card with nothing open: who runs the Desk (no lead yet, or Change), else the lead's chat (or the line
 *  saying it ended), or Decisions. */
function deskRightChat(d, taskApprovals) {
  if (d.closed && !deskLead(d)) return `<div class="dk-card dk2b-chat dk-right">${deskClosedLine(d)}</div>`;
  if (!deskLead(d) || deskPick === d.project) return deskPicker(d);
  const ask = deskLeadEnded(d) || d.closed ? null : deskLeadAsk(d);
  // In its chat, a reply open in Read or an agent opened in full; in its Agents or Scripts tab, the agent opened from it.
  const ls = deskLeadEnded(d) || d.closed ? null : deskLeadSession(d);
  const rd = ls && (deskTab === "lead" || (["agents", "scripts"].includes(deskTab) && helperViewed(ls.session_id))) ? deskReader(ls, ask) : null;
  // B2 (desk/b2.js): the chat card, its place taken by what's open (deskOpenCard).
  const card = "dk-card dk2b-chat dk-right";
  if (rd) return `<div class="${card}">${rd}</div>`;
  // Closed (#1144): its chat as Cue kept it, to look through, with no box under it.
  const ended = deskLeadEnded(d) && !d.closed;
  // The one tab row (chat/tabs.js): Chat (its id "lead"), Decisions, Activity (its id "moves": the whole Desk's),
  // Agents and Scripts (its own session's background work, as the Board's tabs list it), Away.
  const tabs = chatTabs(CHAT_TAB_LEAD, [{ id: "lead", as: "chat", page: () => (ended ? deskEndedLine(d) : deskChat(d)) }, "decisions", { id: "moves", as: "activity", page: () => deskMoves(d) }, chatTabDeskPane("agents"), chatTabDeskPane("scripts"), "away"], { d, sid: deskLead(d)?.sid || "" }, { look: "lead" });
  const main = tabs.page();
  // Items' groups, worked out once for the line, Needs you and the strip's waits.
  const groups = deskGroups(d.project, taskApprovals);
  // Where things are (#1625, desk/where_line.js): one quiet line under the header, over its chat only.
  const whereHtml = deskTab === "lead" && !ended && !d.closed ? deskWlHtml(groups) : "";
  // One page (#200): the Desk's name for back (it's where you are), "Dispatcher · " and its lead's name; its chat and
  // Decisions at the left, the box (or the lead's ask) under them; in the panel its state and Activity (the columns
  // either side show what waits and who works).
  const open = d.items.filter((i) => i.state !== "done" && i.state !== "dropped").length;
  const working = deskWorkingFor(d), atWork = deskAtWorkItems(d).length;
  // At the quiet line's right end (#1030), leaving its start to the model, context and cache. Its count is Items'
  // Working's (#1444).
  const meta = ["The Desk lead", `${open} ${open === 1 ? "item" : "items"}`, atWork ? `${atWork} working` : "", deskTryWaitWords(d)].filter(Boolean).join(" · ");
  // What Items' WAITING ON YOU holds (questions, then what's ready to check), so the strip matches it.
  const waits = deskWaitSorted([...groups.asks, ...groups.check]);
  // Its agents and crew on the box, as every chat has them (agents.js boardAgents, #1285); not while Agents or Scripts lists them.
  const agentsOnBox = ls && deskTab === "lead" ? boardAgents(ls.session_id) : "";
  // Needs you (#1625, desk/needs_you.js): the lead's open asks and the items that wait on you, a row each over the box;
  // the box stays under it.
  const lsid = deskLead(d)?.sid;
  const leadAsks = lsid && !d.closed && !ended ? deskSessionRequests(lsid) : [];
  const nyHtml = d.closed || ended || deskTab !== "lead" ? "" : deskNeedsYou(d, groups, leadAsks);
  // While the lead asks you something the hub won't take a message over (hub/send.rs send_state: not a Desk ASK card,
  // which takes your words, #651, nor a permission, which keeps them for the turn's end), the box is held, saying so:
  // what you type stays in it till you've answered (chat/compose.js data-held).
  const hold = leadAsks.some((a) => !a.desk && a.kind !== "permission");
  const foot = d.closed ? (deskTab === "lead" ? deskClosedLine(d) : "") : ended || deskTab !== "lead" ? "" : agentsOnBox + nyHtml + deskBox(d, null, hold);
  // B2: with the panel hidden (Hide panel; it opens shown), Now and Waits on you are the strip over the chat (deskB2Strip).
  const strip = deskPanelHidden("dispatcher");
  // Activity at the panel's foot (#688): its last 3 rows, the rest a click away.
  const activity = deskPanelActivity(deskActivity(d), d);
  // At its header's right, a session chat's own buttons (#1200): ⋯ with its menu, btw, Stop while it works, Close when it
  // can; none for a closed or ended lead.
  // The gear before them opens the Desk's Settings (#1734, option A1 of #1733).
  const acts = ls ? deskSetGearBtn(d) + chatHeadActs(ls.session_id, ls, svClosable({ sid: ls.session_id, st: ls.state || "idle" })) : "";
  // "Getting ready" on a new Desk, on the line under the tabs (#1734).
  const readyHtml = ended || d.closed ? "" : deskReadyLine(d, ls);
  // ✎ by its name renames it, as a session's page does (#1495): while its session is live and the Desk open.
  const renSid = !d.closed && sessionOf(deskLead(d)?.sid) ? deskLead(d).sid : null;
  return `<div class="${card}">${deskPage({ page: "dispatcher", kind: "desk", activity, back: "", mark: "Dispatcher · ", title: esc(deskLeadName(d)), meta: chatMetaLine(deskLead(d)?.sid), side: esc(meta), ...deskLeadHeadState(d),
    now: strip ? deskB2Strip(d, waits, working, ask, taskApprovals) : deskLeadNow(d, waits, working, ask), panel: "", acts, main: `${tabs.row}${readyHtml}${whereHtml}${main}`, foot, renSid, coverHtml: ls ? restartCoverOf(ls.session_id, deskLeadName(d)) : "" })}</div>`;
}
/** What's at work for Desk `d`: [{ sid, name, on }], `on` the item each is on (list.js deskAtWork, #1444, so the strip,
 *  the header and Items' Working agree). Not a session whose turn is over with only its background work left: its row
 *  says "your turn" (#867). */
const deskWorkingFor = (d) => deskAtWork(d);
/** The Dispatcher's NOW (Lead chats pick 1 + D, as a panel since #200): its state's dot and word; a sentence: what it
 *  routes ("Routing #125"), what waits on you, how many items are with sessions; Check #131 opening the first that
 *  waits on you. Folded: "· 4 items · 6 sessions working". */
function deskLeadNow(d, waits, working, ask = null) {
  const resume = d.items.filter((i) => i.state === "needs_resume").length, paused = d.items.filter((i) => i.state === "paused").length;
  const fold = `${waits.length + (ask ? 1 : 0)} waiting · ${working.length} ${working.length === 1 ? "session" : "sessions"} working${resume ? ` · ${resume} to resume` : ""}${paused ? ` · ${paused} paused` : ""}`;
  if (d.closed) return deskPnow({ dot: "stop", word: "Closed", say: "Nothing runs here until you open it again.", fold });
  if (deskLeadEnded(d)) return deskPnow({ dot: "stop", word: "Ended", say: "Items stay here: resume it or pick another.", fold });
  const lead = deskLead(d), s = sessionOf(lead.sid);
  const [dot, word] = deskPstate(s);
  const fresh = d.items.filter((i) => i.state === "new" && !i.holder);
  const routing = word === "Working" && fresh.length === 1 ? fresh[0] : null;
  const held = d.items.filter((i) => i.holder && (deskMoving(i) || i.stopped || i.state === "queued" || i.state === "needs_resume" || i.state === "paused") && deskGroupKey(i.holder) !== lead.sid).length;
  const num = (i) => `${deskKindIcon(i)}<b class="dk-inum">#${esc(i.id)}</b>`;
  const say = [ask ? "It asks you something: its question is in Needs you, over the box." : "", routing ? `Routing ${num(routing)} to a session.` : "", waits.length === 1 ? `${num(waits[0])} waits on you.` : waits.length ? `${waits.length} items wait on you.` : "",
    resume ? `${resume} ${resume === 1 ? "item needs" : "items need"} to resume.` : "",
    paused ? `${paused} ${paused === 1 ? "item is" : "items are"} paused.` : "",
    held ? `${held} ${held === 1 ? "item is" : "items are"} with sessions.` : ""].filter(Boolean).join(" ") || "Nothing to route right now.";
  const check = waits.length ? `<button class="btn small primary dk-pgo" data-desk-chk-item="${esc(waits[0].id)}">Check #${esc(waits[0].id)}</button>` : "";
  return deskPnow({ dot, word, say, acts: check, fold });
}
/** The lead's own open ask (an ASK line's question, a permission, a prompt), not a crew member's (those are in its
 *  crew's Needs you): while it's open the lead takes no message, so its card (choices, Decline, Type answer…) stands
 *  in the box's place, as under a session's chat. Null when none. */
function deskLeadAsk(d) {
  const sid = deskLead(d)?.sid;
  return (sid && deskSessionRequests(sid)[0]) || null;
}

// ---------- All projects: every Desk (desk/home.js) ----------

/** The Desk view: the project picked (its items, and its lead beside them), or with All projects every Desk. */
function deskView() {
  // What was open belongs to the project it was opened in.
  if (deskOpen && deskOpen.project !== deskSelection()) { deskOpen = null; deskChatEnd = true; }
  if (deskPick && deskPick !== deskSelection()) deskPick = null;
  const given = deskGiveFor && deskItem(deskSelection(), deskGiveFor.id);
  // Give to… goes once it has a holder; its ⋯ menu (#669) stays open with one.
  if (deskGiveFor && (!given || (given.holder && !deskMoreAt(deskGiveFor.at)))) deskGiveFor = null;
  if (deskDropArm && !deskItem(deskSelection(), deskDropArm) && !(deskProjOf({ project: deskSelection() })?.kept || []).some((k) => k.id === deskDropArm)) deskDropArm = null;
  deskBoxes.clear();   // the boxes drawn now note theirs again
  if (!deskSelection()) return deskAll();
  deskLastSet(deskSelection());
  queueMicrotask(deskSettle);
  const project = deskSelection();
  const taskApprovals = deskTaskApprovals(deskOf(project));
  // Progress (#409): over the Desk while open, the table of every item under way.
  const prog = deskProgShown ? deskProgress(project, taskApprovals) : "";
  // Three columns (#738, desk/c.js): the Desk's sessions at the left, the lead's chat (or what's open in its place) in
  // the middle, Items as one white card with Up next and Done today under it on the green.
  // The grip between the chat and Items trades their width (board/columns.js deskColDrag, styles/desk-cols.css).
  return `<div class="board dk-board dk-b2 dk-cols dk-c" style="${deskColStyle()}">${deskCSessions(project)}${deskAwayBackIn(deskRight(project, taskApprovals))}${deskAwayBackIn(deskFindDrawHtml(project,() => deskCList(project, taskApprovals)))}${deskColGrip()}${prog}</div>${deskAwayHtml()}`;
}
/** After the draw: the lead's chat at its end, as a chat opens (unless you'd scrolled up in it); an item's Thread at
 *  a message that just came. */
/** What's open on the Desk when its box last had the chance to take the cursor ("desk|{open}"), null off the Desk. */
let deskBoxShown = null;
/** When a key was last pressed: a row opened with Enter after it keeps the keys (pointedAt: the last click, chat/patch.js). */
let deskKeyAt = 0;
/** Every key the views' steps leave on (app/keys.js KEY_FIRST) notes when it was pressed. */
function deskKeyNote() { deskKeyAt = Date.now(); return false; }
/** A chat opened on the Desk (the Desk itself, the lead's chat, an item's page, a session's or a crew member's): its
 *  text box takes the cursor, so you can just type (#154), as a chat on the Board does. Not over your choice: not
 *  while you're writing in another box, a sheet is open, or you're moving through the list with the keys. */
function deskFocusOpened() {
  const k = view === "desk" ? `${deskSelection()}|${JSON.stringify(deskOpen)}` : null;
  if (k === deskBoxShown) return;
  deskBoxShown = k;
  const a = document.activeElement;
  if (!k || sheet || a?.matches?.("input, textarea, select, [contenteditable]")) return;
  // Keys, not a click: a row, or the way back an open chat gives the keyboard (desk/act.js deskKey).
  if (a?.closest?.(".dk-board") && a.matches('[role="button"], [data-desk-back]') && deskKeyAt > pointedAt) return;
  focusComposer(undefined, { home: "desk", scroll: false });
}
function deskSettle() {
  deskDoneWatch();
  deskMovesWatch();
  deskFocusOpened();
  // The chat of the card that shows what's open.
  const c = document.querySelector(".dk-right .dk-chat");
  // Earlier messages just went in above (chat/thread.js loadOlder): what you were reading stays put, in the chat
  // they went into.
  const held = holdChat != null ? olderChat(holdChatSid, ".dk-chat") : null;
  if (held) held.scrollTop = held.scrollHeight - holdChat;
  if (holdChat != null) { holdChat = null; holdChatSid = null; }
  if (c && c === held) return;
  // A turn in the lead's chat (B2: at the left while a page is open on the right) is found in that chat.
  const tc = deskTurnLead ? document.querySelector(".dk2b-chat .dk-chat") : c;
  if (tc && deskTurnAt && tc.querySelector(".cv-agent[data-at]")) {
    // The reply "This turn in …" was on: its session's last reply at or before that time (the reply's own time can
    // come a moment after its message); not in what's loaded, the end. Its messages not drawn yet: on the next draw.
    const at = deskTurnAt, msgs = [...tc.querySelectorAll(".cv-agent[data-at]")];
    const hit = msgs.filter((m) => Number(m.dataset.at) <= at + 5_000).at(-1);
    deskTurnAt = 0;
    deskTurnLead = false;
    if (hit) { tc.scrollTop += hit.getBoundingClientRect().top - tc.getBoundingClientRect().top - 12; if (tc === c) deskChatEnd = false; } else tc.scrollTop = tc.scrollHeight;
  }
  // Just after you sent in the lead's chat, again a frame and a moment later (ui/box/end.js): what comes in late (a
  // picture, the Working line) mustn't leave your message just under the edge (#704).
  else {
    // You scrolled it (a wheel, touch, key or click of yours since Cue last put it at its end) and it's not at its end:
    // you're reading, even when this draw comes before the scroll event that would have said so (#782).
    if (c && deskChatEnd && !deskChatSent && (c._youAt || 0) > (c._pinAt || 0) && !boxAtEnd(c)) deskChatEnd = false;
    if (c && deskChatEnd) { boxStickToEnd(c, deskChatSent); deskChatSent = false; }
  }
}

/** The Dispatcher header's state (#948): "Giving out #946" with Cue's turning mark while the lead gives items out,
 *  else its session's word ("Working", "Idle"); nothing without a live lead. */
function deskLeadHeadState(d) {
  const s = deskLead(d) && sessionOf(deskLead(d).sid);
  if (!s) return { state: "" };
  const giving = deskSessWithHelpers(s, false)[0] === "" ? deskGivingOut(d) : "";
  return giving ? { state: `Giving out ${giving}`, turn: true } : { state: deskHeadWord(s) };
}
