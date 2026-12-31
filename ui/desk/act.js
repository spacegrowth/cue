// Cue UI desk — acting: open, send, send back, Looks right and the other item actions, undo, and the Desk's clicks and keys.
// Split from desk.js, which keeps the Desk's state and item basics; loaded after it (index.html, mini.html).
// ---------- acting ----------

/** Open `what` in the chat card (null: back to the lead's chat). */
function deskShow(what) {
  // The lead's chat is the chat card's own, so opening it goes back to it, rather than a second copy of it.
  if (what?.kind === "chat" && what.sid === deskLead(deskOf(deskSelection()))?.sid) {
    deskPick = null;
    deskOpen = null;
    deskTab = "lead";
    // "This turn in …" on the lead: its chat goes to that turn (desk/view.js deskSettle), not to its end.
    deskTurnLead = !!deskTurnAt;
    if (!deskTurnAt) { deskChatEnd = true; deskChatSent = true; }
    return renderMain();
  }
  if (what?.kind === "item") {
    // On the Desk it's on now (#1730): one moved to another Desk opens there, that Desk picked, never a page that
    // can't find it here (which shut at once, leaving you where you were).
    const home = deskItemHome(what.id, what.project);
    if (home && home !== deskSelection()) { deskSelect(home); deskPick = null; view = "desk"; }
    deskSeeItem(what.id);
  }
  deskOpen = what && { ...what, project: deskSelection() };
  if (what?.kind !== "chat") deskTurnAt = 0;
  deskTurnLead = false;
  deskDropArm = null;
  deskGiveFor = null;
  if (!what) deskChatEnd = true;
  // A chat opened (a session's, a crew member's, the lead's): at its end, and again a frame and a moment later, so what
  // draws late (its steps, a picture) doesn't leave it short of the end.
  if (!what || ["chat", "crew", "holder"].includes(what.kind)) { deskChatEnd = true; deskChatSent = true; }
  renderMain();
}
/** Send what's in box `key`: to the lead (naming the open item), or to the lead (naming its crew member). Only what's
 *  sent is named: the box keeps what you typed if it doesn't go. `sendNow` (⌘↵, as in a session's chat, #630): to a
 *  session or lead at work, it goes at once instead of being kept in Cue until its turn ends. */
async function deskSendBox(key, sendNow = false) {
  const to = deskBoxes.get(key);
  const text = draft(key).text.trim();
  const images = boxImages(draft(key).images);
  if (!to || (!text && !images.length)) return;
  // Sent from Away's "Before you go": that one is answered there (#618).
  deskAwayNoteSent(to);
  // From the lead's own box, however it goes (words, a "/" command, a "!" line): its chat goes to its end, to show
  // what you sent and follow the answer (#704).
  // From the open chat's own box (a session's, a crew member's, an item's page) too.
  if (deskLeadBoxTo(to) || document.querySelector(`.dk-right textarea[data-text="${CSS.escape(key)}"]`)) { deskChatEnd = true; deskChatSent = true; }
  // A "/" command or a "!" line in any box but the lead's own (below): every Desk box is a session's chat box (chat/
  // compose.js chatSendBox), its "/" menu that session's, so it goes as that session's box sends it, to the session it
  // writes to (deskBoxSid: an item's holder, a crew member's lead, the lead for an item nobody holds). Never as an item
  // note, "About <name>: …" or with the Desk's summary: it would reach the session as plain words.
  if (/^[/!]/.test(text) && !deskLeadBoxTo(to)) {
    const sid = deskBoxSid(key);
    if (sid) return sendTo(sid, sendNow, key);
  }
  // About an item, from its page or its row: where it goes is read now, from where the item stands, not from when the
  // box was drawn (#437).
  if (to.item) return deskSendItem(to, key, text, sendNow);
  if (to.sid) {
    // To a crew member: through its lead, named (the guards, "It's restarting" and the rest, look at the lead).
    if (!to.mate) await sendTo(to.sid, sendNow, key);
    else await deliver(to.sid, key, (typed, images) => boxToSession(to.sid, { now: sendNow, own: typed })(`About ${to.mate}: ${typed}`, images), true);
    return;
  }
  // A "/" command or a "!" line in the lead's own box (the Board's composer, #688): sent as a session's box sends it,
  // so it runs as one. desk_send would put the Desk's summary before it, and it would reach the lead as plain words.
  if (deskLeadBoxTo(to) && /^[/!]/.test(text)) {
    const sid = deskLead(deskOf(to.project))?.sid;
    if (sid) return sendTo(sid, sendNow, key);
  }
  return deskSendLead(to, key, text, sendNow);
}
/** What you wrote about item `to.item` from box `key` (#437). Held by a live session: to it, at any stage, as a note
 *  the hub keeps on the item's Thread before it goes and marks sent, queued or not sent (with Retry); ready to check,
 *  it goes back with your words, unless they ask a question (to check or done: a note it answers). Held by no one,
 *  or done: to the lead. Your words stay in the box until the hub has
 *  them, so a restart or a change of state can't lose them. `text`: what's in the box, trimmed. */
async function deskSendItem(to, key, text, sendNow = false) {
  const project = to.project || deskSelection(), it = deskItem(project, to.item);
  if (!it) return toast("That item isn't on this Desk any more.");
  // Its How to check folds to its line and stays while it's to check, whatever its session does with your words (#883).
  if (deskToCheck(it) || deskCHowKeep.has(it.id)) { deskCHowKeep.add(it.id); deskCHowFold.set(it.id, true); }
  // A question on an item to check or done (#475): its holder answers it, and the item stays where it is unless that
  // answer changes its code (the hub's desk/hub/turn/asked.rs).
  // A quick phrase on an item to check (#488, "Go ahead"): a note to its holder too, never a Send back.
  const phrase = phraseSending && deskToCheck(it);
  const asks = phrase || ((deskToCheck(it) || it.state === "done") && /\?\s*$/.test(text || ""));
  const hs = deskHolderSid(it), live = hs && (sessionOf(hs) || deskToCheck(it) || asks);
  // Nobody holds it yet (#1260): kept on it, marked waiting on its chat, and sent to the session that takes it.
  if (deskKeepsYours(it)) {
    return boxSend({}, key, {
      save: true,
      pending: (t, images) => deskPend(it.id, t || "(a picture)", "note", images.length, { key, images, act: "note" }),
      call: (t, images, p) => invoke("desk_item_act", { id: it.id, act: "note", text: p.text, images: p.images }),
      sent: () => renderMain(),
      failed: (e, p) => { p.failed = e; renderMain(); return true; },
    });
  }
  if (!it.holder || !live || (!asks && ["done", "dropped"].includes(it.state))) return deskSendLead({ project, item: it.id }, key, text, sendNow);
  if (deskToCheck(it) && !asks) {
    await deskSendBack(it.id, key);
    return renderMain();
  }
  // The guards look at its holder. The box empties at once and the note is on the Thread; the saved draft goes only
  // once the hub has the note.
  await boxSend({}, key, {
    guardSid: hs, save: true,
    // An answer: the page says what you answered (deskChain).
    before: (t) => { if (it.state === "needs_you") deskAnswers.set(it.id, { q: deskQuestion(it), a: t || "a picture", ask: it.ask?.item_id || "", at: now() }); },
    // ⌘↵ (#861): "note_now", so it reaches a holder at work at once, mid-turn.
    pending: (t, images) => deskPend(it.id, t || "(a picture)", "note", images.length, { key, images, act: phrase ? "phrase" : sendNow ? "note_now" : "note" }),
    call: (t, images, p) => invoke("desk_item_act", { id: it.id, act: p.act, text: p.text, images: p.images }),
    sent: () => renderMain(),
    // Didn't go: red on its Thread with why, Retry and Edit (#422). The saved draft keeps it till then, so a restart
    // brings it back to the box.
    failed: (e, p) => { p.failed = e; deskAnswers.delete(it.id); renderMain(); return true; },
  });
}
/** Pending note `p` on item `id` handed to the hub (act "note"): whether it took it; `p.failed` says why not. */
async function deskNote(id, p) {
  try { await invoke("desk_item_act", { id, act: p.act || "note", text: p.text, images: p.images || [] }); return true; }
  catch (e) { p.failed = String(e); return false; }
}
/** Words from box `key` (`text`: what's in it, trimmed) to the lead of `to.project`, about item `to.item` when there
 *  is one. */
async function deskSendLead(to, key, text, sendNow = false) {
  const { project, item: id } = to;
  const it = id && deskItem(project, id);
  // About an item ready to check: it's sent back with your words, to its holder, as Send back does (off Waiting on you).
  if (deskToCheck(it) && it.holder) {
    // Its page stays, as after anything you write about an item: the box empties and keeps the cursor.
    await deskSendBack(id, key);
    return renderMain();
  }
  let pend = null;
  // Saved without it only once it went: a restart in between leaves your words in the box.
  await boxSend({}, key, {
    save: true,
    pending: (t, images) => {
      const mine = { ...(it ? { own: t } : {}), text: it ? `About #${it.id} (${it.title}): ${t}` : t, images, at: now(), sent: 0, project };
      const list = deskSent.get(project) || [];
      list.push(mine);
      deskSent.set(project, list);
      // To the lead on its own: the chat shows it at once, Sending. From an item: its page stays, the box emptied and
      // the cursor still in it, so you can go on writing (it used to swap to the lead's chat once the message went,
      // seconds later, taking the box from under your typing); the lead's chat has it when you go back.
      if (!it) { deskTab = "lead"; deskChatEnd = true; }
      // About an item: on its Thread at once.
      pend = it && t ? deskPend(it.id, t, "lead", 0, { key, lead: mine }) : null;
      return mine;
    },
    // `t`, not mine.text: as sent, with hands-free's note when it sent it (box/send.js); the chat shows mine.text.
    call: (t, images, mine) => invoke("desk_send", { project, text: mine.hf ? `${it ? `About #${it.id} (${it.title}): ` : ""}${t}` : mine.text, images, ...(it ? { own: t } : {}), ...(sendNow ? { now: true } : {}) }),
    sent: (r, mine) => {
      mine.sent = now();
      if (it) { toast(`Sent to ${deskLeadName(deskOf(project)) || "the lead"}`); if (text) deskWrote(it.id, "wrote_lead", text); }
    },
    // Didn't go: red where you wrote it, the lead's chat and the item's Thread, with why, Retry and Edit (#422). A
    // picture on its own from an item's page shows only in the lead's chat: it says so here too.
    failed: (e, mine) => { mine.failed = e; if (pend) pend.failed = e; else if (it) toast(`Not sent: ${e}`); renderMain(); return true; },
  });
}
/** What you wrote on item `id`'s page, sent (`act`: to its lead or its holder): kept in its Steps (desk/hub/core/desk.rs act_on). */
// Starts on, on an item's page (#597): where its session starts, yours to pick until it starts.
document.addEventListener("click", (e) => {
  const b = e.target.closest?.("[data-desk-start-on]");
  if (!b || b.classList.contains("on")) return;
  e.stopPropagation();
  invoke("desk_item_act", { id: b.dataset.id, act: "start_on", text: b.dataset.deskStartOn }).then(() => renderMain(), (err) => toast(`Couldn't change where it starts: ${err}`, 5000));
}, true);
/** The session id of lead `lead`'s crew member `agent` when it's a session of its own (a Pi or Codex lead's, #1711). */
const deskOwnMember = (lead, agent) => (sessionOf(lead)?.team || []).find((t) => t.session && (t.agent_id === agent || t.call === agent))?.session || "";
const deskWrote = (id, act, text) => invoke("desk_item_act", { id, act, text }).catch((e) => console.error(e));
/** Whether item `id` is done (its Send back is a Reopen, #577). */
const deskDone = (id) => (state.desk?.projects || []).some((p) => (p.items || []).some((x) => x.id === id && x.state === "done"));
/** Item `id` sent back to its holder with what's in box `key`: the box emptied once it went (kept when it didn't).
 *  Whether it went. */
async function deskSendBack(id, key) {
  deskCHowKeep.delete(id);
  // A quick phrase (compose.js sendPhrase): the box holds what you typed, so it isn't emptied, whether it goes or not.
  const phrase = phraseSending, reopen = deskDone(id);
  let pend = null;
  const r = await boxSend({}, key, {
    clear: "sent",
    pending: (text, images) => (pend = text ? deskPend(id, text, "back", images.length, { key, images }) : null),
    draw: (p) => { if (p) renderMain(); },
    call: (text, images) => invoke("desk_item_act", { id, act: "send_back", text, images }),
    // Its session closed or busy on another item (#577): a fresh one takes it, with a hand-off.
    sent: (it) => toast(`${reopen ? "Reopened" : "Sent back"}${it?.holder?.name ? ` to ${it.holder.name}` : it && !it.holder ? " · a fresh session takes it" : ""}`),
    // Red on its Thread with why, Retry and Edit (#422), the box closed; a picture alone keeps its box and says why.
    failed: (e) => {
      if (!pend) { toast(`Not sent: ${e}`, 5000); return true; }
      pend.failed = e;
      if (!phrase) { delete drafts[key]; saveDrafts(); }
      if (deskBackFor === id) deskBackFor = null;
      return true;
    },
  });
  return !!r.ok;
}
/** Reopen on a closed item's page (#955): back on the Desk with one press, with the session that held it (a fresh
 *  one when that's closed or busy); what to change is written in its box once it's back. */
/** Undo on a change the lead saved at once (#1258, "Done: … Undo" in its chat): what was there put back (desk_lands_undo
 *  on the Desk shown), its line saying Undone. */
const deskLandsUndone = new Set();
/** The Desk whose change `id` Cue can still undo (its `lands_undo`), or undefined. */
const deskLandsUndoDesk = (id) => (state.desk?.projects || []).find((d) => (d.lands_undo || []).includes(id))?.project;
async function deskLandsUndo(id) {
  const desk = deskLandsUndoDesk(id);
  if (!id || !desk || deskLandsUndone.has(id)) return;
  try {
    await invoke("desk_lands_undo", { desk, id });
    deskLandsUndone.add(id);
    renderMain();
  } catch (e) { toast(String(e)); }
}

async function deskReopenClosed(id) {
  deskCHowKeep.delete(id);
  try {
    const it = await invoke("desk_item_act", { id, act: "send_back", text: "", images: [] });
    toast(`Reopened${it?.holder?.name ? ` · back with ${it.holder.name}` : it && !it.holder ? " · a fresh session takes it" : ""}`);
  } catch (e) { toast(`Couldn't reopen it: ${e}`, 5000); }
  renderMain();
}
/** Pending message `p` (deskPend, path "holder") sent to its holder session as about its item, from a box of its own
 *  so nothing in yours is touched: deliver's outcome ({ ok } | { error }; nothing when it never went). */
async function deskToHolder(p, k = p.key) {
  if (k !== p.key) Object.assign(draft(k), { text: p.text, images: (p.images || []).map((im) => ({ ...im })) });
  const res = await deliver(p.sid, k, boxToSession(p.sid, { about: p.about }));
  if (k !== p.key) { delete drafts[k]; saveDrafts(); }
  return res;
}
/** Item `id`'s message that couldn't go, at `at`. */
const deskFailedOf = (id, at) => (deskPending.get(id) || []).find((x) => String(x.at) === String(at) && x.failed != null);
/** The item Thread's copy of message `m` to the lead: [item id, its pending entry], or null. */
const deskPendOf = (m) => { for (const [id, list] of deskPending) { const p = list.find((x) => x.lead === m); if (p) return [id, p]; } return null; };
/** Retry on item `id`'s message that couldn't go: sent again from its own words, by the way it first went (#422).
 *  Red till it goes; the box isn't touched. */
async function deskMsgRetry(id, at) {
  const p = deskFailedOf(id, at);
  if (!p) return;
  if (p.why === "lead" && p.lead) return deskLeadRetry(p.lead);
  if (p.why === "note") {
    p.failed = null;
    renderMain();
    await deskNote(id, p);
    return renderMain();
  }
  if (p.why === "holder") {
    // The guards first: it stays red, and why, while its holder restarts or asks you something.
    const held = boxHeld(p.sid);
    if (held) return toast(held);
    p.failed = null;
    renderMain();
    const res = await deskToHolder(p, `retry:${id}:${p.at}`);
    if (res?.ok) deskWrote(id, "wrote_holder", p.text);
    else p.failed = res?.error || "";
    return renderMain();
  }
  // Sent back.
  p.failed = null;
  await boxSend({}, null, {
    text: p.text, images: p.images || [],
    call: () => invoke("desk_item_act", { id, act: "send_back", text: p.text, images: p.images || [] }),
    sent: (it) => { toast(`Sent back${it?.holder?.name ? ` to ${it.holder.name}` : ""}`); renderMain(); },
    failed: (e) => { p.failed = e; renderMain(); return true; },
  });
}
/** Retry on message `m` to the lead that couldn't go (its chat's, and its item's Thread's copy): sent again as it was. */
async function deskLeadRetry(m) {
  const pend = deskPendOf(m);
  m.failed = null;
  if (pend) pend[1].failed = null;
  // Its own words as they first went (the box isn't touched).
  await boxSend({}, null, {
    text: m.text, images: m.images || [],
    call: () => invoke("desk_send", { project: m.project, text: m.hf ? `${m.text}\n\n${HF_NOTE}` : m.text, images: m.images || [], ...(m.own ? { own: m.own } : {}) }),
    sent: () => { m.sent = now(); if (pend) deskWrote(pend[0], "wrote_lead", pend[1].text); renderMain(); },
    failed: (e) => { m.failed = e; if (pend) pend[1].failed = e; renderMain(); return true; },
  });
}
/** Send again on a message to the lead that couldn't go (its chat's, at `at`, in Desk `project`) (#422, #688: as a
 *  session's chat has it, no Edit). */
function deskLeadFailed(project, at) {
  const m = (deskSent.get(project) || []).find((x) => String(x.at) === String(at) && x.failed);
  if (m) return deskLeadRetry(m);
}
/** The box on item `id`'s page, as drawn now ("" for none). */
const deskItemBox = (id) => [...deskBoxes].filter(([, to]) => to.item === id).map(([k]) => k).find((k) => document.querySelector(`textarea[data-text="${CSS.escape(k)}"]`)) || "";
/** Item `id` of the project picked, open in the chat card (openInDesk). */
function deskOpenItem(id) {
  deskSeeItem(id);
  deskOpen = { kind: "item", id, project: deskSelection(), fresh: now() };
  deskDropArm = deskGiveFor = null;
}
/** The Desk on `project` (the header's project picked), item `itemId` open when given: a notification, a hand-off's
 *  item number, the lead's band and chip, a session opened where it lives (window.js openWhereItLives). */
function openInDesk(project, itemId = "") {
  // An item on the Desk it's on now (#1730), whatever Desk the link or record was made on.
  if (itemId) project = deskItemHome(itemId, project);
  if (project) deskSelect(project);
  view = "desk";
  if (itemId) deskOpenItem(itemId);
  renderMain();
}
async function deskAct(id, act, el = null) {
  // Looks right commits the item's files at once; Undo on a done item only puts it back to check (desk/commit.js).
  if (act === "looks_right") { deskCHowKeep.delete(id); return deskLooksRight(id); }
  if (act === "looks_undo") return deskLooksUndo(id);
  if (act === "reopen") return deskReopen(id);
  if (act === "reopen_closed") return deskReopenClosed(id);
  if (act === "msg_retry") return el?.dataset.step ? deskRetry(id, el.dataset.step) : deskMsgRetry(id, el?.dataset.at);
  // Edit or Cancel on a message Cue keeps for its holder: back in this page's box, as in every chat (#1349).
  if (act === "held_edit" || act === "held_cancel") return chatTakeBack(el?.dataset.sid, "held", deskItemBox(id));
  if (act === "lead_retry") return deskLeadFailed(id, el?.dataset.at);
  // Cancel beside Send again (#1657): the message that didn't go leaves the chat, never sent (desk/delivery.js).
  if (act === "msg_cancel") return el?.dataset.step ? deskStepCancel(id, el.dataset.step) : deskPendCancel(id, el?.dataset.at);
  if (act === "lead_cancel") return deskLeadCancel(id, el?.dataset.at);
  if (act === "land_fold") { if (!deskLandOpen.delete(id)) deskLandOpen.add(id); return renderMain(); }
  if (act === "log_all") { if (!deskFinLogOpen.delete(id)) deskFinLogOpen.add(id); return renderMain(); }
  // Drop, and Remove on a kept copy, take two clicks: the first arms it.
  if ((act === "drop" || act === "remove_kept") && deskDropArm !== id) { deskDropArm = id; return renderMain(); }
  deskDropArm = null;
  // Send back opens the item's own box for why (deskBackHtml); its Send sends that, to the item's holder only.
  if (act === "send_back") { deskBackFor = deskBackFor === id ? null : id; renderMain(); focusComposer(`back:${id}`, { end: false }); return; }
  // Send back to fix (#250): the same box, its why started with what stopped the landing.
  if (act === "fix_back") {
    const it = (state.desk?.projects || []).flatMap((p) => p.items || []).find((x) => x.id === id), d = draft(`back:${id}`);
    if (!d.text.trim() && it?.finish?.question) d.text = `The landing stopped: ${it.finish.question}. Fix it, then say DONE again.`;
    deskBackFor = id; renderMain(); focusComposer(`back:${id}`, { end: false }); return;
  }
  if (act === "back_cancel") { endDictation(`back:${id}`); deskBackFor = null; return renderMain(); }
  if (act === "back_go") {
    const key = `back:${id}`;
    if (!draft(key).text.trim() && !draft(key).images.length) { toast("Say why it goes back first", 4000); focusComposer(key, { end: false }); return; }
    // Its row stays where it was till you open something else (#791), from before it goes: its new state can come in
    // before the answer does.
    deskCStay.set(id, deskLooksPlace());
    if (await deskSendBack(id, key)) deskBackFor = null;
    else deskCStay.delete(id);
    return renderMain();
  }
  // Start now at the limit on items at once (#712): asked first, never past it unless you raise it.
  if (act === "start_now") {
    const f = (state.desk?.projects || []).flatMap((p) => p.items || []).find((x) => x.id === id)?.start_full;
    if (f) { deskFullAsk = { id, ...f }; renderMain(); return; }
  }
  if (act === "full_wait") { deskFullAsk = null; return renderMain(); }
  if (act === "full_raise") { deskFullAsk = null; act = "start_now_raise"; }
  try {
    const it = await invoke("desk_item_act", { id, act, text: el?.dataset.on || el?.dataset.path || "" });
    if (act === "drop") deskOpen = null;
    // Dismiss (#2072) too: the row or box goes at once, not at the Desk's next update.
    if (["pause", "resume", "park", "start_now", "notify_on", "notify_off", "dismiss_ask", "dismiss_check"].includes(act) && it?.state) deskActDrawn(id, it);
    // A plain retry that stopped once more: what stopped it this time, in git's own words when it said any.
    if (act === "rerun" && it?.finish?.question) toast(`Stopped again. ${it.finish.question}`, 8000);
    if (act === "clear_land" && it?.finish?.question) toast(`Cleared, and it stopped again. ${it.finish.question}`, 8000);
    if (act === "clear_lock") toast("Lock file cleared: what waited on it lands now", 5000);
  }
  catch (e) { toast(String(e), 5000); }
  renderMain();
}
/** Pause / Resume (#982), Park and Start (#1727) on item `id`: its new state `it` drawn now, so it moves to or from
 *  Paused or Parked without waiting for the Desk's next update. A mark the answer leaves out is gone. */
function deskActDrawn(id, it) {
  const had = (state.desk?.projects || []).flatMap((p) => p.items || []).find((x) => x.id === id);
  if (!had) return;
  for (const k of ["paused", "park_due", "parked_from", "held", "inbox_when", "dismissed"]) if (!(k in it)) delete had[k];
  Object.assign(had, it);
}
/** Start now's warning (#712): where the item waits already has as many of the Desk's items at work as its number
 *  there. Raise it by one and start now (Enter), or keep waiting (Esc); at the most it can take, only keep waiting. */
let deskFullAsk = null;
function deskFullHtml() {
  const f = deskFullAsk;
  if (!f) return "";
  const can = f.n < f.max, id = esc(f.id);
  const text = can ? `That's the most this Desk runs there at once. Raise it to ${f.n + 1} and #${id} starts now, or it waits its turn.` : `That's the most it can take, so #${id} waits its turn.`;
  const yes = can ? `<button class="btn primary" data-act="desk-full-raise" data-id="${id}">Raise to ${f.n + 1} and start <kbd>↵</kbd></button>` : "";
  return `<div class="move-scrim"><div class="move-dialog end-dialog" role="alertdialog" aria-labelledby="dk-full-title">
    <div class="move-title" id="dk-full-title">${esc(f.on)} already has ${f.n} item${f.n === 1 ? "" : "s"} working</div>
    <div class="end-text">${text}</div>
    <div class="row-btns"><span class="grow"></span><button class="btn" data-act="desk-full-wait" data-id="${id}">Keep waiting <kbd>Esc</kbd></button>${yes}</div>
  </div></div>`;
}
/** Item `id`'s Send back, open: "Why send it back?" and Cancel over a box of its own (never the lead's), as the Desk's
 *  boxes are: words, the mic, a picture, Send. Enter sends, ⇧Enter a new line, Esc closes it. */
function deskBackHtml(id) {
  const done = deskDone(id), key = `back:${id}`, label = done ? "Why reopen it?" : "Why send it back?";
  return boxHtml({ key, label, placeholder: done ? "What isn't right" : "What isn't right yet", head: { label, cancel: `data-desk-act="back_cancel" data-id="${esc(id)}"` }, send: { attrs: `data-desk-act="back_go" data-id="${esc(id)}"` } });
}
async function deskUndo(id) {
  try { toast((await invoke("desk_undo", { decisionId: id })) || "Asked to undo it"); }
  catch (e) { toast(String(e)); }
  renderMain();
}
/** A live session found with ⌘K on the Desk (#316): its chat in the middle, as its name on the left opens it (‹ back to
 *  the item or holder open). With All Desks shown, on the first Desk it's in. False when there's no Desk to show it on. */
function deskOpenFound(sid) {
  if (!sessionOf(sid)) return false;
  if (!deskSelection()) {
    const d = (state.desk?.projects || []).find((x) => deskHasSession(x, sid));
    if (!d) return false;
    deskSelect(d.project);
  }
  deskChatEnd = true;
  deskShow({ kind: "chat", sid, from: ["item", "holder"].includes(deskOpen?.kind) && deskOpen.project === deskSelection() ? { ...deskOpen } : null });
  return true;
}
/** What ⌘K finds on the Desk (#316): its items (a bug, a feature, a task: by title, number, kind, what it asks or who
 *  holds it) and, as `sids`, the sessions that work for it; the Desk picked, or every Desk with All Desks. Typed nothing:
 *  what's open now, the ones waiting on you first. */
function deskFindHere(q) {
  const ds = (state.desk?.projects || []).filter((d) => !deskSelection() || d.project === deskSelection());
  const sids = new Set(ds.flatMap((d) => [deskLead(d)?.sid, ...(d.members || [])]).filter(Boolean));
  const order = { you: 0, stop: 1, work: 2, fin: 3, q: 4, done: 5 };
  const all = ds.flatMap((d) => deskOf(d.project).items.map((i) => ({ i, d })));
  const hay = ({ i, d }) => [i.title, i.words, i.kind, deskNum(i), `#${i.id}`, deskHolderOf(i), deskStateOf(i) === "done" ? "done" : "", ds.length > 1 ? deskName(d) : ""].join(" ").toLowerCase();
  const hits = !q ? all.filter(({ i }) => i.state !== "done").sort((a, b) => order[deskStateOf(a.i)] - order[deskStateOf(b.i)] || deskMs(b.i.updated) - deskMs(a.i.updated)).slice(0, 8)
    : all.map((x) => ({ ...x, s: x.i.id === q.replace(/^#/, "") ? -1 : nameScore(x.i.title, q) ?? (q.split(/\s+/).every((w) => hay(x).includes(w)) ? 5 : null) }))
      .filter((x) => x.s !== null).sort((a, b) => a.s - b.s || (a.i.state === "done") - (b.i.state === "done") || deskMs(b.i.updated) - deskMs(a.i.updated)).slice(0, 20);
  const where = ds.length === 1 ? deskName(ds[0]) : "every Desk";
  return {
    title: `Items · ${where}`, sessions: `Sessions · ${where}`, sids, place: ds.length === 1 ? "on this Desk" : "on the Desks", ask: "Find an item, a session, or anything said on the Desk…",
    rows: hits.map(({ i, d, s: score }) => ({ weak: score === 5,
      html: `${deskStateIcon(i)}${deskKindIcon(i)}<span class="lv-name">${esc(i.title)}</span><span class="sx-branch">${esc(deskNum(i))}${ds.length > 1 ? ` · ${esc(deskName(d))}` : ""}</span>`,
      open: () => { if (deskSelection() !== d.project) deskSelect(d.project); deskShow({ kind: "item", id: i.id }); },
    })),
  };
}
/** The Desk's clicks, by attribute: each with its element (desk/clicks.js; the lead's are in desk/lead.js). Added in a few
 *  groups, in this order (the first rule an element has is the one taken). An item's page, its panels and boxes: */
deskClicks({
  // A click on who the box goes to (its "To …" band, #2066) puts the cursor in the box (#132), in either box look.
  deskPre: (el) => el.closest(".dk-box, .composer")?.querySelector("textarea")?.focus(),
  deskPanel: (el) => deskPanelToggle(el.dataset.deskPanel),
  // Clicking the open item's row again keeps it open (#1636): no toggle back to the lead's chat.
  deskItem: (el) => { if (deskOpen?.kind !== "item" || deskOpen.id !== el.dataset.deskItem) deskShow({ kind: "item", id: el.dataset.deskItem }); },
  deskHolder: (el) => deskShow({ kind: "holder", sid: el.dataset.deskHolder }),
  deskAwayFold: (el) => deskAwayFold(el.dataset.deskAwayFold),
  deskAwayLog: (el) => deskAwayLogToggle(el.dataset.deskAwayLog),
  deskHeld: (el) => deskHeldAnswer(el.dataset.deskHeld, el.dataset.allow === "1"),
  deskAddon: (el) => deskShow({ kind: "addon", key: el.dataset.deskAddon }),
  // Opened from All sessions (B2), its ‹ goes back there, its row lit, as a session's chat does.
  // A Pi or Codex lead's member is a session of its own (#1711): its own chat, not a steps view.
  deskCrew: (el) => deskOwnMember(el.dataset.lead, el.dataset.deskCrew) ? deskOpenChat(deskOwnMember(el.dataset.lead, el.dataset.deskCrew)) : deskShow({ kind: "crew", lead: el.dataset.lead, agent: el.dataset.deskCrew, ...(deskOpen?.kind === "sessions" ? { from: { kind: "sessions", crew: [el.dataset.lead, el.dataset.deskCrew] } } : {}) }),
  deskBack: (el) => deskShow(el.dataset.deskBack ? { kind: "holder", sid: el.dataset.deskBack } : null),
  deskLandsUndo: (el) => deskLandsUndo(el.dataset.deskLandsUndo),
  deskTab: (el) => { deskTab = el.dataset.deskTab; helperView = null; deskChatEnd = true; renderMain(); },
  // The lead chat's Show earlier and Hand-off note (#792, desk/earlier.js).
  deskEarlier: (el) => deskEarlierShow(el.closest("[data-desk-chat]")?.dataset.deskChat || deskSelection(), el.dataset.deskEarlier),
  deskEarlierNote: (el) => deskEarlierNote(el.closest("[data-desk-chat]")?.dataset.deskChat || deskSelection(), el.dataset.deskEarlierNote),
  deskMovesClear: (el) => deskMovesClear(el.dataset.deskMovesClear),
  deskMovesKeep: () => { deskMovesClearing = null; renderMain(); },
  deskSend: (el) => deskSendBox(el.dataset.deskSend),
  // A choice shuts its ⋯ menu, but Drop's first press (it arms) keeps it open, for its second (#847).
  deskAct: (el) => { if (!(el.dataset.deskAct === "drop" && deskDropArm !== el.dataset.id && el.closest(".dk-moremenu"))) deskGiveFor = null; deskAct(el.dataset.id, el.dataset.deskAct, el); },
  deskUndo: (el) => deskUndo(el.dataset.deskUndo),
  deskTick: (el) => { const id = el.dataset.deskTick; if (!deskTicked.delete(id)) deskTicked.add(id); if (!deskTicked.size) deskGoBackOpen = null; renderMain(); },
  deskShowAll: (el) => { const k = el.dataset.deskShowAll; if (!deskShowAll.delete(k)) deskShowAll.add(k); renderMain(); },
  deskGoBack: (el) => {
    const v = el.dataset.deskGoBack;
    if (v === "send") return deskGoBackSend();
    if (v === "clear") { deskTicked.clear(); deskGoBackOpen = null; }
    else deskGoBackOpen = v === "cancel" ? null : v;
    renderMain();
    if (deskGoBackOpen) document.querySelector('textarea[data-text="goback"]')?.focus();
  },
  deskAway: (el) => deskAwayOpen(el.dataset.deskAway),
  deskPause: (el) => deskPauseToggle(el.dataset.deskPause),
});
/** The items' List or Progress, and the rows on the left. */
deskClicks({
  // Items as a List or as Progress (#409, desk/progress.js); a Progress row opens its item's page.
  deskProgToggle: () => deskProgToggle(),
  deskProgOpen: (el) => deskProgOpen(el.dataset.deskProgOpen),
  deskProgNote: (el) => { const id = el.dataset.deskProgNote; if (!deskProgNoteOpen.delete(id)) deskProgNoteOpen.add(id); renderMain(); },
  deskLogRow: (el) => { const id = el.dataset.deskLogRow; if (!deskLogOpen.delete(id)) deskLogOpen.add(id); renderMain(); },
  // A session's name in a reply (desk/lead_lines.js deskRefs): its chat here on the Desk, never the Board (#1470).
  deskSession: (el) => deskOpenChat(el.dataset.deskSession),
  // B2: its chat is the left card already; from All sessions the list stays beside it, its card lit.
  deskLeadChat: () => { deskPick = null; deskTab = "lead"; readerView = null; deskShow(deskOpen?.kind === "sessions" ? { kind: "sessions" } : null); },
  // On the Desk it's on (#1730): the link's own Desk (desk/lead_lines.js deskRefs), else wherever it is now.
  deskChkItem: (el) => deskShow({ kind: "item", id: el.dataset.deskChkItem, project: el.dataset.deskProject || "" }),
  deskDecision: (el) => {
    const it = state.items.find((i) => i.id === el.dataset.id && i.kind === "permission" && i.status === "pending");
    if (it && !answering.has(it.id)) return el.dataset.deskDecision === "allow" ? allow(it) : deny(it);
  },
  deskRen: (el) => renameSession({ dataset: { rename: el.dataset.deskRen } }),
});
/** Where ‹ goes back to from session `sid`'s chat: the item's page, holder's or All sessions it was opened from (null:
 *  the lead's). Back in All sessions, `sid`'s row is the lit one, with its › (B2, #666: its chat took the list's place). */
/** Session `sid`'s chat in the Desk's middle, at its end; ‹ goes back to what was open. On All Desks (none picked), on
 *  the Desk it works for; on none, the Board's. */
function deskOpenChat(sid) {
  if (!deskSelection()) {
    const d = deskForSession(sid);
    if (!d) return openSession(sid);
    deskSelect(d.project);
  }
  deskChatEnd = true;
  deskShow({ kind: "chat", sid, from: deskChatFrom(sid) });
}
const deskChatFrom = (sid) =>(["item", "holder", "sessions"].includes(deskOpen?.kind) ? { ...deskOpen, ...(deskOpen.kind === "sessions" ? { was: sid } : {}) } : null);
/** Chats, sessions and files opened from the Desk. */
deskClicks({
  // Opened from an item's page or a holder's, it remembers that page so ‹ goes back to it (from the left list: the lead).
  // A reply's "This turn in …": that session, here in the middle as its name on the left opens it (#306; it was a
  // read-only pop-up, #276), at that reply; ‹ goes back to the item.
  deskTurn: (el) => {
    deskTurnAt = Number(el.dataset.at) || 0;
    deskChatEnd = !deskTurnAt;
    deskShow({ kind: "chat", sid: el.dataset.deskTurn, from: deskChatFrom(el.dataset.deskTurn) });
  },
  deskChatOf: (el) => deskOpenChat(el.dataset.deskChatOf),
  deskChatBack: () => deskShow(deskOpen?.from || null),
  deskAddSession: (el) => {
    const project = el.dataset.deskAddSession;
    deskAddingSession = deskAddingSession === project ? null : project;
    renderMain();
    document.querySelector("[data-desk-add-session]")?.focus();
  },
  // Older's offer (#485): close the sessions idle there over a day; nothing deleted, their chats kept to reopen.
  deskCloseIdle: async (el) => {
    const sids = el.dataset.deskCloseIdle.split(" ").filter(Boolean), failed = [];
    for (const sessionId of sids) { try { await invoke("close_session", { sessionId }); } catch (e) { failed.push(`${deskHolderName(sessionId)} (${e})`); } }
    const done = sids.length - failed.length;
    toast(failed.length ? `Closed ${done}. Couldn't close: ${failed.join(", ")}` : `Closed ${done} session${done === 1 ? "" : "s"} · their chats are kept`, failed.length ? 10000 : undefined);
    renderMain();
  },
  deskOlder: (el) => {
    const key = el.dataset.deskOlder;
    if (!deskOlderOpen.delete(key)) deskOlderOpen.add(key);
    renderMain();
    // Closed opened at the foot of the column (#834): its rows land below the fold, so the column glides up till the
    // heading sits near its top, only when the opened rows would be out of view.
    if (key.startsWith("closed:") && deskOlderOpen.has(key)) requestAnimationFrame(() => deskShowOpened(key));
  },
  deskGroup: (el) => deskGroupFold(el.dataset.deskGroup),
  deskDoneFold: (el) => {
    const sid = el.dataset.deskDoneFold;
    if (deskFoldOpen.has(sid)) deskFoldOpen.delete(sid); else deskFoldOpen.add(sid);
    try { localStorage.setItem("cue.deskFold", JSON.stringify([...deskFoldOpen])); } catch { /* kept for this window only */ }
    renderMain();
  },
  deskDiffFile: (el) => deskShowFile(el.dataset.deskDiffFile, +el.dataset.n),
  deskTurnFile: (el) => deskShowTurnFile(el.dataset.deskTurnFile, +el.dataset.n),
  deskSessDiff: (el) => { chatTabSetBoard(el.dataset.deskSessDiff, "files"); openSession(el.dataset.deskSessDiff); },
});
/** A Desk's own: Delete, the switcher, Home and the next Desk. */
deskClicks({
  deskDelete: (el) => { deskDeleteAsk = el.dataset.deskDelete; deskCloseSelected = new Set(deskDeleteSessions(deskOf(deskDeleteAsk)).filter((s) => !s.shared && !s.busy).map((s) => s.sid)); renderMain(); },
  deskDeleteCancel: () => { deskDeleteAsk = null; renderMain(); },
  deskDeleteConfirm: async () => {
    if (deskDeleting || !deskDeleteAsk) return;
    const id = deskDeleteAsk; deskDeleting = true; renderMain();
    try {
      const closeSessions = deskDeleteSessions(deskOf(id)).filter((s) => deskCloseSelected.has(s.sid) && !s.shared && !s.busy).map((s) => s.sid);
      const result = await invoke("desk_delete", { id, closeSessions });
      if (result?.kept?.length) toast(`Desk deleted. Couldn't close: ${result.kept.map((x) => `${deskHolderName(x.sid)} (${x.reason})`).join(", ")}`, 10000);
      const kept = new Set((result?.kept || []).map((x) => x.sid));
      deskGoneNow.desks.add(id);
      for (const sid of closeSessions) if (!kept.has(sid)) deskGoneNow.sessions.add(sid);
      deskGoneApply(state);
      deskDeleteAsk = null;
      if (deskSelection() === id) { deskSelect(""); deskOpen = null; deskPick = null; }
    } catch (e) { toast(`Couldn't delete the Desk: ${e}`); }
    deskDeleting = false; renderMain();
  },
  deskGo: (el) => { DESK_CLICKS.deskProject({ dataset: { deskProject: el.dataset.deskGo } }); },
  // All Desks' "Closed · N" (#1144): opened or folded.
  deskClosedFold: () => { deskClosedShown = !deskClosedShown; renderMain(); },
  deskHome: () => { if (!deskDeleting) deskDeleteAsk = null; deskSelect(""); deskOpen = null; deskPick = null; renderMain(); },
  deskProject: (el) => { deskSelect(el.dataset.deskProject); deskOpen = null; deskTab = "lead"; deskChatEnd = true; renderMain(); },
});
/** A click rule's attribute: deskItem → data-desk-item. */
const deskAttr = (k) => `data-${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`;
/** Every Desk click attribute as one selector, from the rules there are when it's asked. */
const deskSel = () => Object.keys(DESK_CLICKS).map((k) => `[${deskAttr(k)}]`).join(", ");
/** Element `el` (one with a Desk attribute, or null) clicked or pressed: an armed Drop disarms on anything else (as
 *  Remove does in the projects list); then `el` does its thing. True when it was the Desk's. */
function deskTake(el) {
  if (deskDropArm && !((el?.dataset.deskAct === "drop" || el?.dataset.deskAct === "remove_kept") && el.dataset.id === deskDropArm)) { deskDropArm = null; if (!el) renderMain(); }
  // A session's Decisions tab off the Desk (on the Board) is the Desk's list too: its Sort, Undo and ticks work there.
  if (!el || !el.closest(".dk-board, [data-chat-decs]")) return false;
  DESK_CLICKS[Object.keys(DESK_CLICKS).find((k) => k in el.dataset)](el);
  return true;
}
/** A click in the Desk: the innermost element with one of its attributes. */
function deskClick(e) {
  // Off the Desk, only a session's Decisions tab (chat/tabs.js): its list is the Desk's, its clicks too.
  if ((view !== "desk" && !e.target.closest?.("[data-chat-decs]")) || e.button > 0) return;
  // A logged call's Undo there is the chat's own (app/clicks_chat.js crew-back), not a click on its row.
  if (e.target.closest?.("[data-chat-decs] [data-act]")) return;
  if (deskAddingSession && !e.target.closest?.(".dk-add-anchor")) {
    deskAddingSession = null;
    queueMicrotask(renderMain);
  }
  // Progress (#409) closes on a click outside it.
  if (deskProgShown && !e.target.closest?.(".dk-prog, [data-desk-prog-toggle]")) { deskProgShown = false; queueMicrotask(renderMain); }
  // An item's ⋯ menu (#669) closes on a click outside it too.
  if (deskMoreAt(deskGiveFor?.at) && !e.target.closest?.(".dk-morewrap")) { deskGiveFor = null; queueMicrotask(renderMain); }
  // The Items sign's list (#2089) too.
  if (deskTellListFor && !e.target.closest?.(".dkn-twrap")) { deskTellListFor = ""; queueMicrotask(renderMain); }
  // The header's Desks menu (app/head_view.js) too: a Desk click stops here, before the window's own clicks see it.
  if (hvMenu && !e.target.closest?.(".hv-wrap")) { hvMenu = ""; delete drafts["hv-desk-find"]; queueMicrotask(renderMain); }
  // In a session's name box (✎ on its row): the click stays in the box, it doesn't open the row.
  if (e.target.closest?.(".dk-board .rename-in")) { e.stopPropagation(); return; }
  // A link in a row (an item's canvas, #436): it opens, not the row.
  if (e.target.closest?.(".dk-board a[data-href]")) return;
  // Hands-free's headset and speaker on a box's band (#2091): theirs, not the band's (its click puts you in the box).
  if (e.target.closest?.(".hf-pair")) return;
  if (deskTake(e.target.closest?.(deskSel()))) e.stopPropagation();
}
/** The Desk's box on screen that sends to session `sid` itself (a session's or holder's page, or the lead's chat for its
 *  lead), where Edit on a message Cue kept for it brings it back (#498); "" for none. */
function deskKeptBox(sid) {
  const shown = (k) => document.querySelector(`textarea[data-text="${CSS.escape(k)}"]`);
  const lead = (to) => !to.sid && !to.item && deskLead(deskOf(to.project))?.sid === sid;
  return [...deskBoxes].filter(([, to]) => (to.sid === sid && !to.mate && !to.item) || lead(to)).map(([k]) => k).find(shown) || "";
}
/** The session Desk box `key` writes to: a session's or holder's page's, an item's live holder, a crew member's lead,
 *  else the Desk's lead (the lead's own chat, an item nobody is at work on). Its ⌘↵ is that
 *  session's (#861). */
function deskBoxSid(key) {
  const to = deskBoxes.get(key);
  if (!to) return null;
  // An item ready to check goes back to its holder (deskSendItem): that session's.
  const it = to.item && !to.sid ? deskItem(to.project || deskSelection(), to.item) : null;
  if (deskToCheck(it) && it.holder && sessionOf(deskHolderSid(it))) return deskHolderSid(it);
  return to.sid || deskLead(deskOf(to.project || deskSelection()))?.sid || null;
}
// The Desk's boxes, on the window's shared box (box/send.js BOX_OWNERS): Enter and a quick phrase send them, ↑ ↓ bring
// back what went to their session, an item page's suggested reply, and the Desk's chat end for the reader.
BOX_OWNERS.push({
  owns: (key) => key.startsWith("back:") || deskBoxes.has(key),
  send: (key) => (key.startsWith("back:") ? deskAct(key.slice(5), "back_go") : deskSendBox(key)),
  // ↵ sends; ⌘↵ as in every chat's box (box/send.js boxEnter, #630, #861): what's typed goes now, and with nothing
  // typed, the message Cue kept for the session this box writes to goes now.
  enter(e, key) {
    if (key.startsWith("back:")) return this.send(key);
    return boxEnter(e, key, deskBoxSid(key), (now) => deskSendBox(key, now));
  },
  recall: (key) => deskRecall(key),
  // Send at (chat/compose.js sendAtKeep): kept for the session the box writes to, worded as its Send says who it's about.
  sendAt: (key, text) => deskSendAtText(key, text),
  view: "desk",
  chatEnd: (atEnd) => { deskChatEnd = atEnd; },
  keptBox: (sid) => deskKeptBox(sid),
  writesTo: (key) => (deskBoxes.has(key) ? deskBoxSid(key) : null),
});
/** What Send at keeps for box `key` (`text`: what's typed): to a crew member's lead "About <name>: …", about an item
 *  "About #<id> (<title>): …", as the lead hears what you write about one; "/" and "!" lines, and anything else, as typed. */
function deskSendAtText(key, text) {
  const to = deskBoxes.get(key);
  if (!to || /^[/!]/.test(text.trim())) return text;
  if (to.mate) return `About ${to.mate}: ${text}`;
  const it = to.item && deskItem(to.project || deskSelection(), to.item);
  return it ? `About #${it.id} (${it.title}): ${text}` : text;
}
// Go back on ticked decisions (desk/page.js): Enter sends it, as its Send button does (#522).
BOX_OWNERS.push({ owns: (key) => key === "goback", send: () => deskGoBackSend() });
/** Esc's session on the Desk (#494), as the Board's open session: the lead's in its chat, the session on a session's or
 *  holder's page (a crew member's: its lead), the item's holder on an item's page (its page is its holder's chat, #418).
 *  Handed to the Board's Esc (app/keys.js escSession) with the box at the foot: a message Cue kept for it comes back
 *  there (chat/compose.js chatTakeBack, as its Edit and Cancel do), and Esc twice stops it. */
function deskEscSession() {
  const d = deskOf(deskSelection()), o = deskOpen;
  if (!d) return false;
  // The open card's box (.dk-right).
  const boxIn = (q) => [...document.querySelectorAll(q)].map((t) => t.dataset.text).find((k) => deskBoxes.has(k));
  const key = boxIn(".dk-right textarea[data-text]") || boxIn("textarea[data-text]");
  if (o?.kind === "item") return escSession(deskHolderSid(deskItem(d.project, o.id)), key || deskItemBox(o.id));
  const lead = !o && deskTab === "lead" && deskPick !== d.project && deskLead(d) && !deskLeadEnded(d) ? deskLead(d).sid : "";
  return escSession(o?.kind === "crew" ? o.lead : o?.kind === "chat" || o?.kind === "holder" ? o.sid : lead, key);
}
/** Keys on the Desk: ⌘N goes to the quick-add line (a box's Enter is the window's, app/keys.js enterInBox), the quick-add line's keys
 *  (desk/lead.js), Esc closes a Give to… menu, then the picker (when changing), then takes back a message Cue kept for
 *  the open session or stops it (Esc twice, deskEscSession), then the open pane. */
function deskKey(e) {
  if (view !== "desk" || e.isComposing || e.keyCode === 229) return false;
  const key = e.target?.dataset?.text || "";
  // A row (an item, a holder, a crew member, a project's Desk): Enter or Space opens it as a click does, and it keeps
  // the keyboard where it is.
  const row = e.target?.matches?.('.dk-board [role="button"]') && e.target.matches(deskSel()) ? e.target : null;
  if (row && (e.key === "Enter" || e.key === " ") && !e.metaKey && !e.ctrlKey && !e.altKey && !e.shiftKey) {
    const at = Object.keys(DESK_CLICKS).find((k) => k in row.dataset), sel = `[${deskAttr(at)}="${CSS.escape(row.dataset[at])}"]`;
    deskTake(row);
    // An item opens in the lead chat's place and the list stays: the keyboard stays on its row (else the way back),
    // never in its box.
    (document.querySelector(`.dk-board ${sel}`) || document.querySelector(".dk-right .dk-ph [data-desk-back]"))?.focus();
    return true;
  }
  if (e.metaKey && !e.shiftKey && !e.altKey && !e.ctrlKey && e.key?.toLowerCase() === "n" && deskSelection() && !sheet) return deskQaFocus();
  if (deskQaKey(e, key)) return true;
  if (e.key === "Escape" && deskProgShown) { deskProgToggle(false); document.querySelector("[data-desk-prog-toggle]")?.focus(); return true; }
  if (e.key === "Escape" && key.startsWith("back:")) { deskAct(key.slice(5), "back_cancel"); return true; }
  // Esc: only when nothing over the Desk wants it (a sheet, search and the live list, the projects
  // list, a menu, a rename, a dialog: How work lands, Ask me before, quitting, trusting a folder).
  const over = sheet || lightbox || liveOpen || deleteAsk || deskCloseAsk || quitAsk || trustAsk || deskFullAsk || (typeof lands !== "undefined" && lands) || (typeof askBefore !== "undefined" && askBefore) || renaming || pjRenaming || pjOpen || pjNewOpen || newProjFor || btwFor || menuFor || redirectFor || (typeof moreFor !== "undefined" && moreFor);
  if (e.key === "Escape" && !e.metaKey && !e.ctrlKey && !e.altKey && !over) {
    if (deskAddingSession && deskAddingSession === deskSelection()) {
      deskAddingSession = null;
      renderMain();
      document.querySelector("[data-desk-add-session]")?.focus();
      return true;
    }
    if (deskDropArm) { deskDropArm = null; renderMain(); return true; }
    if (deskGiveFor) { deskGiveFor = null; renderMain(); return true; }
    if (deskPick && deskLead(deskOf(deskSelection()))) { deskPick = null; renderMain(); return true; }
    // Then the session the Desk has open, as on the Board (#494): a message Cue kept comes back, Esc twice stops it.
    // Not while the reader or a background agent's view is in the chat's place (the Board's Esc closes those first).
    const shown = readerShown() || (helperView && helperViewed(helperView.sid)) || (key && cmdMatches(key).length);
    if (!shown && deskEscSession(e.target)) return true;
    // The page on the right closes from its own card or the list's, not from the lead's box at the left.
    if (deskOpen && !(e.target.matches?.("textarea, input") && e.target.value)) { deskShow(deskOpen.kind === "crew" ? deskOpen.from || { kind: "holder", sid: deskOpen.lead } : deskOpen.kind === "chat" ? deskOpen.from || null : null); return true; }
  }
  return false;
}

if (typeof document !== "undefined") {
  document.addEventListener("click", deskClick, true);
  document.addEventListener("change", (e) => {
    const input = e.target.closest?.(".dk-add-option [data-desk-member]");
    if (input) deskMember(input.dataset.project, input.dataset.deskMember, input.checked);
  });
  // Leaving a session's name box (✎ on the Desk) drops the rename (Enter has kept it already). Checked a moment later:
  // a redraw puts the cursor back in the new box, and that isn't leaving it.
  document.addEventListener("focusout", (e) => {
    if (!e.target?.matches?.(".dk-board .rename-in")) return;
    const key = e.target.dataset.text;
    setTimeout(() => {
      if (!renaming || `rename:${renaming}` !== key || document.activeElement?.dataset?.text === key) return;
      renaming = null;
      delete drafts[key];
      renderMain();
    }, 0);
  }, true);
  // The lead's chat scrolled: whether it's at its end (new messages keep it there).
  // A scroll that comes just after Cue put it at its end, with no wheel, touch, key or click of yours in it (the page
  // settling under it: a box shrinking, a picture or a line coming in) leaves it following (#704).
  document.addEventListener("scroll", (e) => {
    const c = e.target;
    // Only the chat deskSettle keeps at its end (#1147): another .dk-chat's scroll (Loops' view, any chat drawn beside
    // it) said nothing about this one, and a "yes, at its end" from it pulled you back down as you read.
    if (!c?.matches?.(".dk-right .dk-chat")) return;
    const at = Date.now(), end = boxEndAfterScroll(c);
    if (!end && at - (c._pinAt || 0) < 400 && at - (c._youAt || 0) > 800) return;
    deskChatEnd = end;
  }, true);
  for (const type of ["wheel", "touchmove", "pointerdown", "keydown"]) document.addEventListener(type, (e) => { const c = e.target?.closest?.(".dk-chat"); if (c) c._youAt = Date.now(); }, { capture: true, passive: true });
  // The switcher's row under the pointer is its lit row, as ↑ ↓ light one: a redraw under a still pointer kept the row
  // but not its :hover, so it went dark (its long name stopped sliding) till the mouse moved.
  document.addEventListener("mouseover", (e) => {
    const row = e.target.closest?.(".dk-sw-menu .dk-sw-row");
    if (!row || row.classList.contains("at")) return;
    const rows = [...row.parentNode.children].filter((r) => r.matches(".dk-sw-row"));
    deskSwitchAt = rows.indexOf(row);
    for (const r of rows) r.classList.toggle("at", r === row);
  });
}
/** Brings an opened group's heading (data-desk-older=`key`) near the top of the list that scrolls it, smoothly, when
 *  the rows it opened end below what's in view (#834). */
function deskShowOpened(key) {
  const head = document.querySelector(`[data-desk-older="${CSS.escape(key)}"]`), box = head?.closest(".dkn-list, .dk-scroll");
  if (!box) return;
  let last = head;
  while (last.nextElementSibling) last = last.nextElementSibling;
  const view = box.getBoundingClientRect();
  if (last.getBoundingClientRect().bottom <= view.bottom) return;
  const top = box.scrollTop + head.getBoundingClientRect().top - view.top - 8;
  box.scrollTo({ top, behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth" });
}
