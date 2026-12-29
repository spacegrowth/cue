// Cue UI chat — the reply box: sending, dictation, images, the "/" menu, recall and quick phrases.
const reply = (it) => deliver(it.session_id, `s:${it.session_id}`, (text, images) => {
  insSent(it.session_id, text, false);
  answered(it.id);
  return invoke("reply", { id: it.id, text, images }).catch((e) => { answered(it.id, false); throw e; });
});
/** The text field: a reply on a finished card, "do this instead" on a permission, your own answer on a question. */
/** Dictation: the mic in a text box. Your words land in the box as you talk (after anything already
 *  typed); click the mic again, or send, to stop. Apple's on-device recognition, via cue-listen. */
function toggleDictation(key) {
  if (dictating?.key === key) { dictating.stopping = true; invoke("dictate_stop"); return renderMain(); }
  if (dictating) invoke("dictate_stop");
  dictating = dictationFor(key);
  dictateStart().catch((e) => { dictating = null; toast(`Can't dictate: ${e}`); renderMain(); });
  renderMain();
  document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`)?.focus();
}
/** The mic into box `key` (`hf`: hands-free's). The box is what counts (#1914): `wrote` is the box as the mic last
 *  left it, only to tell when you changed it since; `base`, `segs` and `last` are what it's adding this time
 *  (dictationInto), dropped as soon as the box differs. */
const dictationFor = (key, hf = false) => ({ key, hf, stopping: false, base: draft(key).text.trimEnd(), wrote: draft(key).text, segs: [], raw: [], last: null, cut: 0, edited: false });
let dictRun = 0;   // the mic's run this window started last: only its words and its end count (onDictation)
/** The mic's helper started, under a run of its own (terminal/dictation.rs stamps each of its lines with it); `turns`:
 *  hands-free's, which also says at each pause whether you've finished (chat/handsfree_turns.js, #1921); `onlyMe`:
 *  hands-free's, which writes down only your voice (chat/handsfree_voice.js, #1923). Each sent only when asked for, named
 *  as Tauri reads it (camelCase: sent as only_me it was dropped, and hands-free heard everyone, #1925). */
function dictateStart(turns = false, onlyMe = false) {
  dictRun = Math.max(dictRun + 1, Date.now() * 1000 + Math.floor(Math.random() * 1000));   // never one this window, or another, used
  return invoke("dictate_start", { run: dictRun, ...(turns ? { turns: true } : {}), ...(onlyMe ? { onlyMe: true } : {}) });
}
/** Sending ends dictation: what's in the box is what goes. */
function endDictation(key) {
  if (dictating?.key !== key) return;
  invoke("dictate_stop");
  dictating = null;
  if (typeof hfvLiveDraw === "function") hfvLiveDraw(key);   // words not judged yet go with it
}
function onDictation(p) {
  // Hands-free (chat/handsfree.js) is told too: its mic quit, or words came.
  const hf = typeof handsFreeMicDone === "function";
  // A mic that was stopped still sends its last words and its end a moment later (#1914: stopped and started again,
  // hands-free got the words from before, and the old mic's end closed the new one): not the one listening now.
  if (p.run != null && p.run !== dictRun) return;
  if (p.error) { toast(p.error); dictating = null; renderMain(); if (hf) handsFreeMicDone(p.error); return; }
  if (p.done) { dictating = null; renderMain(); if (hf) handsFreeMicDone(); return; }
  // A pause judged finished or not, or talking again (hands-free's end of a turn, chat/handsfree_turns.js).
  // Only my voice: words heard and not yet judged yours (chat/handsfree_voice.js, #1986): shown, never the box's.
  if (p.live != null && typeof hfvLive === "function") hfvLive(p.live);
  if (p.unheard && typeof hfvUnheard === "function") hfvUnheard();   // one voice keeps being left out (#2059)
  if (p.turn) { if (dictating?.hf && !dictating.ask && typeof handsFreeTurn === "function") handsFreeTurn(p.turn); return; }
  if (p.text == null || !dictating) return;
  // Hands-free waiting for "allow" or "deny" (chat/handsfree_asks.js, #1918): the words are its answer, not the box's.
  if (dictating.ask) return handsFreeAskHeard(p.text);
  const d = dictating, was = draft(d.key).text, next = dictationInto(d, was, p.text);
  d.wrote = next;
  if (next === was) return;   // the same words again (a recognizer going over what it has): nothing new
  setBox(d.key, next);
  if (d.hf) handsFreeHeard();
}
const DICT_WORD = /[\p{L}\p{N}]+(?:['’][\p{L}\p{N}]+)*/gu;
/** Recognizer text `t` after its first `n` words (and what separates them from the next). */
function dictAfter(t, n) {
  if (!n) return t;
  const m = [...String(t).matchAll(DICT_WORD)];
  return m.length <= n ? "" : t.slice(m[n - 1].index + m[n - 1][0].length).replace(/^[\s.,;:!?…'’"”)\]-]+/u, "");
}
/** Box `box` with the recognizer's text `t` in it: what the box becomes. The box is the one place your words are
 *  (#1914: the mic kept everything it heard and wrote it all back on each new word, over what you changed or cleared).
 *  Changed since the mic last wrote (words typed, changed, taken out, all cleared), the box as it is now is what the
 *  mic adds after, and only the words that come from here on are added: the ones it already gave are yours to keep or
 *  not (`cut`: how many of the recognizer's current text those are).
 *  Each update is the recognizer's whole text so far, but after a pause Apple's starts over with only the words since it
 *  (#1890: what came before a gap was lost): an update that doesn't go on from the last one (another first word, or
 *  much shorter) leaves the last in the box and adds after it. One that goes on from the very start (a whole text again
 *  at the end, as NVIDIA's gives) takes all their place, unless you changed the box since: then it stays as you left it. */
function dictationInto(d, box, t) {
  const words = (s) => String(s || "").toLowerCase().match(/[\p{L}\p{N}]+/gu) || [];
  const goesOn = (a, b) => { const x = words(a), y = words(b); return !x.length || (y[0] === x[0] && y.length >= x.length - 2); };
  if (box !== d.wrote) {
    d.base = box.trimEnd(); d.segs = [];
    if (d.last != null) { d.cut = (d.last.match(DICT_WORD) || []).length; d.edited = true; }
  }
  if (d.last == null || goesOn(d.last, t)) d.last = t;
  else if (d.raw.length && goesOn([...d.raw, d.last].join(" "), t)) {
    if (d.edited) return box;
    d.raw = []; d.segs = []; d.last = t;
  } else { d.segs.push(dictAfter(d.last, d.cut)); d.raw.push(d.last); d.last = t; d.cut = 0; }
  const said = [...d.segs, dictAfter(d.last, d.cut)].filter((s) => s.trim()).join(" ");
  return !said ? box : d.base ? `${d.base} ${said}` : said;
}
/** A text box's words, kept as its draft and put in the box in place (no full redraw), caret at the end. */
function setBox(key, text) {
  draft(key).text = text;
  saveDrafts();
  const el = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  if (el) {
    el.value = text;
    el.selectionStart = el.selectionEnd = text.length;
    if (typeof hfvLiveDraw === "function") hfvLiveDraw(key);
    grow(el);
    const b = el.closest(".composer")?.querySelector(".btn.send");
    if (b) b.disabled = !text.trim();
  }
  return el;
}
/** Text an add-on puts in a chat's box ("fill"), after what's typed there, to send or edit from. */
function onFill({ id, text }) {
  if (!id || !text) return;
  const had = draft(id).text.trimEnd();
  const el = setBox(id, had ? `${had} ${text}` : text);
  if (el) el.focus();
  else renderMain();
}
function submitText(it) {
  endDictation(it.id);
  const text = draft(it.id).text.trim();
  if (it.kind === "waiting") return reply(it);
  if (!text) return;
  // A question's own answer is never a "!" line to run (#1556): "! not that one" answers it.
  if (it.kind === "question") {
    const qs = questions(it);
    // One pick-one question: your words are its answer, sent at once (the Desk lead's cards are all like this).
    if (qs.length <= 1 && !qs[0]?.multiSelect) return respond(it, { behavior: "allow", answers: Object.fromEntries(qs.map((q) => [q.question, text])) });
    // Several questions, or a pick-any one (#1556): your typed answer is for the one whose tab is open (stepOf), next to
    // what you ticked there, and its tab stays open (#461); it goes with the rest when you press Send.
    const cur = stepOf(it), q = qs[cur], d = qDraft(it);
    d.choices[q.question] = qTypedChoice(it, q, text);
    qStep[it.id] = cur;
    d.text = "";
    redirectFor = null;
    return renderMain();
  }
  if (isBang(text)) { delete drafts[it.id]; return runLine(it.session_id, text); }
  return deny(it, text);
}
/** Say something to a live session from the Active pane (it may be mid-turn). */
// now (Ctrl+Enter): if it's mid-turn, stop it first so this is handled right away.
/** How the last message to `sid` went ("kept in Cue"), forgotten: it goes another way now. */
const forgetSent = (sid) => { if (lastSent?.sid === sid) lastSent = null; };
/** Send now (the button on a queued message, or ⌘↵ with nothing new typed): stopping the turn makes the
 *  agent read what you queued straight away. */
function sendQueuedNow(sid) {
  invoke("send_queued_now", { sessionId: sid })
    .then(() => toast(`Sent now: ${nameOf(sid, sessionOf(sid)?.project || "it")} stopped its current turn and reads your message next`))
    .catch((e) => toast(`Couldn't send it now: ${e}`));
}
/** Send now on the message Cue kept for a working session (its button, or ⌘↵ as for a queued one): it
 *  stops the turn and the message goes straight away. */
const sendHeldNow = (sid) => forgetSent(sid) || invoke("send_held_now", { sessionId: sid }).then(() => toast("Asked it to stop its turn: your message goes in once it does")).catch((e) => toast(`Couldn't send it now: ${e}`));
/** ⌘↵ with nothing new typed: what's waiting to go (queued in its agent, or kept in Cue) goes now. False when there's nothing. */
function sendWaitingNow(sid) {
  const s = sessionOf(sid);
  if (s?.queued) sendQueuedNow(sid);
  else if (s?.held) sendHeldNow(sid);
  else return false;
  return true;
}
/** `key`: the draft that goes (the session's box, or one of its own). */
const sendTo = (sid, now = false, key = `s:${sid}`) => deliver(sid, key, boxToSession(sid, { now }), true);
// ---------- Taking back a message that hasn't gone yet: one way for every chat (#1349) ----------
// Edit, Cancel and Esc on your message that waits (kept in Cue till the turn ends, or kept for later) all come here,
// in every chat: a session's on the Board, the mini window, the Desk's lead, a session's or an item's page, a loop's
// lead, a crew's lead. The words go back in the box under that chat, ahead of what's typed there, the cursor at their end.
/** The box on screen that writes to session `sid`: the one you're typing in when it does, else the one the view keeps
 *  for it (box/send.js keptBox: the Desk's), else any box drawn that writes to it (a loop's, an item's), else its own. */
function chatBoxFor(sid) {
  const writes = (k) => k === `s:${sid}` || boxOwner(k)?.writesTo?.(k) === sid;
  const typing = document.activeElement?.matches?.("textarea[data-text]") ? document.activeElement.dataset.text : "";
  if (typing && writes(typing)) return typing;
  const kept = boxViewOwner(view)?.keptBox?.(sid);
  if (kept) return kept;
  const drawn = [...document.querySelectorAll("textarea[data-text]")].map((t) => t.dataset.text).find(writes);
  return drawn || `s:${sid}`;
}
/** The cursor in box `key`, after its words: the box itself when it's drawn, else the open chat's (focusComposer). */
function chatFocusBox(key) {
  const el = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  if (!el) return focusComposer(key);
  el.focus();
  el.selectionStart = el.selectionEnd = el.value.length;
  return true;
}
/** Message `text` of yours without what Cue always adds the same way: the Desk's summary before a message to its lead
 *  (#498), the Crew and hands-free notes after one (deskSaid). What an item's page or the Desk put around your words the
 *  hub has taken off already: it stored which are yours (#2040, sessions/own_words.rs), so nothing is guessed here. */
const typedWords = (text) => deskSaid(text);
/** Your own words in message `e` of a chat: each part Cue put words around (`wrapped`: { sent, words }) as you wrote it, the
 *  rest as it is (sessions/own_words.rs own_words does the same for what the hub hands back). */
function ownWords(e) {
  let out = "", rest = String(e?.text ?? "");
  for (;;) {
    const next = (e?.wrapped || []).map((w) => ({ w, at: rest.indexOf(w.sent) })).filter((x) => x.at >= 0).sort((a, b) => a.at - b.at || b.w.sent.length - a.w.sent.length)[0];
    if (!next) return typedWords(out + rest);
    out += rest.slice(0, next.at) + next.w.words;
    rest = rest.slice(next.at + next.w.sent.length);
  }
}
/** Words you sent session `sid` back in a box (`key`, else its chat's, chatBoxFor), pictures after the box's own, ready
 *  to change: yours only (typedWords). */
function chatPutBack(sid, text, images = [], key = "") {
  return boxPutBack(key || chatBoxFor(sid), typedWords(text), images, { imagesLast: true, focus: chatFocusBox });
}
/** Take back what waits for session `sid` (Edit, Cancel, Esc): the message Cue kept till its turn ends (`what`
 *  "held"), or the one kept for later ("later"); back in the chat's box (`key`, else chatBoxFor). Too late (it went
 *  already): a toast says so. */
async function chatTakeBack(sid, what = "held", key = "") {
  if (!sid) return;
  if (what === "later") {
    const text = await invoke("send_at_drop", { sessionId: sid }).catch(() => null);
    if (text) chatPutBack(sid, text, [], key);
    return;
  }
  forgetSent(sid);
  const h = await invoke("unhold_message", { sessionId: sid }).catch(() => null);
  if (!h) { toast("Too late: it had already gone"); return renderMain(); }
  // Taken back: this window's copy says so now, so an Esc before Cue's next update arms Stop rather than pulling again.
  const s = sessionOf(sid);
  if (s) delete s.held;
  chatPutBack(sid, h.text, await boxHeldImages(h.images), key);
}
/** Your messages being taken back now (chatTakeBackQueued, chat/send.js cancelSend), each by session and id: a second
 *  press meanwhile does nothing (#2040: it found the message gone and said it had been read), and its buttons are off. */
const takingBack = new Set();
/** The attribute that turns off the buttons of message `id` of session `sid` while it's being taken back. */
const takingOffHtml = (sid, id) => (takingBack.has(`${sid}|${id}`) ? " disabled" : "");
/** `ask` (the hub's take-back of message `id` of session `sid`), once at a time: its answer, or null (being taken back
 *  already, or it couldn't be: `late` when the session has it, else why, as a toast). */
async function takeBackOnce(sid, id, ask, late) {
  const k = `${sid}|${id}`;
  if (takingBack.has(k)) return null;
  takingBack.add(k);
  renderMain();
  try { return await ask(); }
  catch (e) { toast(/^too late/.test(String(e)) ? late : `Couldn't take it back: ${e}`); return null; }
  finally { takingBack.delete(k); renderMain(); }
}
/** Edit (`edit`) or Cancel on your message `id` queued in Claude Code session `sid` (#2023, hub/take_back.rs): Claude
 *  Code drops it from its queue and it leaves the chat; Edit puts your own words back in the box (chatPutBack, #2022)
 *  with their pictures and files, Cancel drops them. Read already: a toast says it's too late, and it stays as it is.
 *  The add-on calls this too. */
async function chatTakeBackQueued(sid, id, edit = true, key = "") {
  if (!sid || !id) return;
  const h = await takeBackOnce(sid, id, () => invoke("take_back_queued", { sessionId: sid, id }), "Too late: it had already read it");
  if (!h) return;
  const s = sessionOf(sid);
  if (s?.queued?.msg_id === id) delete s.queued;
  if (s?.thread) s.thread = s.thread.filter((x) => x.msg_id !== id);
  if (edit) chatPutBack(sid, h.text, await boxHeldImages(h.images), key);
  else renderMain();
}
/** Stop a working session mid-turn (Esc in its terminal; Pi aborts directly). */
async function interrupt(sid) {
  try { toast(`Stopped ${sessionOf(sid)?.project || "it"}: ${(await invoke("interrupt_session", { sessionId: sid })).replace(/^stopped via /, "via ")}`); return true; }
  catch (e) { toast(`Couldn't stop it: ${e}`); return false; }
}
/** What you sent session `s` that it was still on when you stopped it, as you wrote it: your last message, when no
 *  reply came after it (and it isn't Cue's own). Only a hosted session's: one in a terminal has Claude Code give it back
 *  in its own input there, so it's never lost (#832). null for none. */
function stoppedWords(s) {
  if (!s?.hosted) return null;
  const ex = s.thread || [], n = ex.findLastIndex((e) => e.role === "you");
  if (n < 0 || ex.slice(n + 1).some((e) => e.role === "agent")) return null;
  const t = ex[n].text || "";
  if (cueSaid(t) || (typeof cueMsgOf === "function" && cueMsgOf(t)) || (typeof cueBackOf === "function" && cueBackOf(t))) return null;
  return ownWords(ex[n]).trim() || null;
}
const box_ = (key, placeholder, label, attrs, alt = "", extra = "", quick = true) => box(key, placeholder, label, attrs, true, alt, extra, quick);

/** Remember how the last message went out ("typed via tmux", "queued"), shown in the Active pane. */
function sent(sid, text, images, via) {
  lastSent = { sid, text, images, via: String(via || "").replace(/^sent via /, ""), at: Date.now() };
  setTimeout(() => { if (lastSent && Date.now() - lastSent.at >= 8000) { lastSent = null; render(); } }, 8100);
}

async function goTo(it) {
  try { toast(`Jumped to ${await invoke("focus_session", { id: it.id })}`); }
  catch (e) { toast(`Couldn't jump: ${e}`); }
}

/** Thumbnails of sent images; click to open full size (← → between them). */
function thumbs(paths) {
  if (!paths?.length) return "";
  // A file you attached (a CSV…, #2014) shows by its name and opens as a path does, never as a broken picture.
  const pics = paths.filter((p) => !isFileUpload(p)), files = paths.filter(isFileUpload);
  const srcs = pics.map(fileSrc);
  const shownHtml = srcs.map((src, n) => `<button class="thumb" data-lightbox='${esc(JSON.stringify({ srcs, i: n }))}' aria-label="Open image ${n + 1}"><img src="${esc(src)}" alt=""/></button>`).join("");
  const namedHtml = files.map((p) => `<a class="thumb-file" href="#" data-path="${esc(p)}">${FILE_ICON}<span>${esc(uploadName(p))}</span></a>`).join("");
  return `<div class="thumbs">${shownHtml}${namedHtml}</div>`;
}
/** A box's upload ({ name, mime }) is a picture (else a file, shown by its name). */
const isPictureUpload = (im) => String(im?.mime || "").startsWith("image/");
/** A path Cue saved what you attached at is a file, not a picture: by its extension (one with none is a picture, as
 *  Cue's pictures always have one). */
const isFileUpload = (p) => { const ext = /\.([^./]+)$/.exec(String(p))?.[1]?.toLowerCase(); return !!ext && !["png", "jpg", "jpeg", "gif", "webp", "svg", "heic"].includes(ext); };
/** The name a saved upload shows as: its file name without the stamp Cue put before it ("msg-1797…-0-sales.csv" → "sales.csv"). */
const uploadName = (p) => String(p).split("/").pop().replace(/^msg-/, "").replace(/^\d{6,}-\d+-/, "");

/** A picture opened full size (← → between its set), over the window; "" when none is. */
const lightboxHtml = () => !lightbox ? "" : `<div class="lightbox" data-act="close-lightbox"><img src="${esc(lightbox.srcs[lightbox.i])}" alt=""/>${lightbox.srcs.length > 1 ? `<div class="lb-count">${lightbox.i + 1} / ${lightbox.srcs.length} · ← →</div>` : ""}</div>`;

/** Images a message names by absolute path (`in backticks`, which may hold spaces, or bare),
 *  shown under it. The window can't load them itself; image_data hands them over. */
const localImgs = new Map();   // path -> data: URL, null while loading, false if unreadable
const IMAGES_PER_MSG = 12;                 // past it a message shows the path instead
const IMAGE_HOLD_BYTES = 64 * 2 ** 20;     // no more loaded while this much is held (trimCaches thins it)
const imgHeld = () => [...localImgs.values()].reduce((n, v) => n + sizeOf(v), 0);
function imagePaths(text) {
  const IMG = String.raw`\.(?:png|jpe?g|gif|webp)`;
  const found = [...String(text ?? "").matchAll(new RegExp(String.raw`\`(\/[^\`\n]+?${IMG})\`|(?:^|[\s(])(\/[^\s\`'"<>()]+${IMG})(?![\w/])`, "gi"))].map((m) => m[1] || m[2]);
  return [...new Set(found)];
}
function localImages(text) {
  const all = imagePaths(text).filter((p) => localImgs.get(p) !== false);
  // The first dozen load (while what's held fits); the rest are named, never fetched.
  const paths = all.slice(0, IMAGES_PER_MSG).filter((p) => localImgs.has(p) || imgHeld() < IMAGE_HOLD_BYTES);
  const named = all.filter((p) => !paths.includes(p));
  for (const p of paths) {
    if (localImgs.has(p)) continue;
    localImgs.set(p, null);
    invoke("image_data", { path: p }).then((d) => localImgs.set(p, d), () => localImgs.set(p, false)).then(render);
  }
  if (!all.length) return "";
  const shots = paths.length ? `<div class="thumbs shots">${paths.map((p, n) => `<button class="thumb" data-local-lb='${esc(JSON.stringify({ paths, i: n }))}'>${localImgs.get(p) ? `<img src="${localImgs.get(p)}" alt=""/>` : ""}</button>`).join("")}</div>` : "";
  return shots + (named.length ? `<div class="shots-named">${named.map((p) => `<code>${esc(p)}</code>`).join(" ")}</div>` : "");
}

/** The "/" menu: the commands Claude Code has enabled for a session (its built-ins, your skills,
 *  plugins'), read by the Mac per folder. sid -> list; null while it's being read. */
const cmdLists = new Map();
const cmdMissed = new Map();   // sid -> when its list last failed to come: not asked again for a minute
const CMD_RETRY_MS = 60000;
const BTW_CMD = { name: "btw", kind: "cue", desc: "Ask on the side: answered in a panel here, never added to the chat" };
let cmdSel = 0, cmdShut = null;           // highlighted row; the box whose menu Esc closed (until you type)
/** The session's "/" commands, read once per session (Cue keeps a folder's list a week). `fresh`: you
 *  pressed Refresh, so every list the window holds goes and this one is read from Claude Code again.
 *  While Cue reads a newer list it gives the one it had, and the newer one takes its place when it's in. */
function cmdList(sid, fresh) {
  if (!sid) return [];
  if (fresh) { cmdLists.clear(); cmdMissed.clear(); }
  if (!cmdLists.has(sid) && Date.now() - (cmdMissed.get(sid) || 0) > CMD_RETRY_MS) {
    cmdLists.set(sid, null);
    const missed = () => { cmdLists.delete(sid); cmdMissed.set(sid, Date.now()); };
    const ask = (n) => invoke("session_commands", { sessionId: sid, fresh: !!fresh && n === 0 }).then(({ list, reading }) => {
      if (list && JSON.stringify(list) !== JSON.stringify(cmdLists.get(sid))) { cmdLists.set(sid, list); cmdMissed.delete(sid); refreshCmdOf(sid); }
      if (list && !reading) return;
      if (n < 40) setTimeout(() => ask(n + 1), 600); else if (!list) missed();
    }).catch(missed);
    ask(0);
  }
  const list = cmdLists.get(sid) || [];
  // Cue's own: a side question, answered in a panel (Claude Code's /btw answers only in its terminal).
  // A hosted lead's /team (team_send.js).
  const harness = sessionOf(sid)?.harness;
  if (harness === "claude") return [BTW_CMD, ...teamCmds(sid, list), ...list.filter((c) => c.name !== "btw")];
  return btwWorks(harness) ? [BTW_CMD, ...teamCmds(sid, list), ...list.filter((c) => c.name !== "btw")] : [...teamCmds(sid, list), ...list];
}
/** Whether "By the way" (a side question, btw.rs) works for a session of this agent: Claude Code, Pi and Codex. */
function btwWorks(harness) { return harness === "claude" || harness === "pi" || harness === "codex"; }
/** The session box `key` writes to: a session's own box ("s:<sid>"), or a box of the window's own drawn as one (BOX_OWNERS
 *  sid: the Desk lead's, desk/view.js), so its "/" menu, Send at and suggestion are that session's. "" for none. */
const sidOfKey = (key) => {
  if (key.startsWith("s:")) return key.slice(2);
  for (const o of BOX_OWNERS) { const sid = o.sid?.(key); if (sid) return sid; }
  return "";
};
// ---------- ↑ / ↓ in a session's box: the last messages you sent it, like a shell's history ----------
// ↑ on the box's first line puts the message before into the box (older with each press, the last ten);
// ↓ on the last line comes forward again and ends on what you were typing. Typing, or sending, starts over.
const RECALL = 10;
let recall = null;   // { key, list, idx, typed, set }: where you are in the list, and the text the last step put in
/** Is the caret on the box's first shown row (up) or its last (down)? Rows as wrapped on screen, not "\n"s:
 *  a copy of the box, laid out the same, says which row the caret sits on. */
function onEdgeRow(ta, up) {
  const v = ta.value, at = up ? ta.selectionStart : ta.selectionEnd;
  if (up ? at === 0 : at === v.length) return true;
  if (up ? v.lastIndexOf("\n", at - 1) !== -1 : v.indexOf("\n", at) !== -1) return false;
  const cs = getComputedStyle(ta), m = document.createElement("div");
  for (const p of ["fontFamily", "fontSize", "fontWeight", "fontStyle", "letterSpacing", "wordSpacing", "lineHeight", "textTransform", "textIndent", "tabSize", "wordBreak", "overflowWrap"]) m.style[p] = cs[p];
  const width = ta.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
  Object.assign(m.style, { position: "absolute", visibility: "hidden", left: "-9999px", top: "0", boxSizing: "content-box", width: `${width}px`, padding: "0", border: "0", whiteSpace: "pre-wrap" });
  const mark = () => { const s = document.createElement("span"); s.textContent = "​"; return s; };
  const a = mark(), c = mark(), z = mark();
  m.append(a, v.slice(0, at), c, v.slice(at), z);
  document.body.appendChild(m);
  const rowH = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.2;
  const same = Math.abs((up ? a : z).offsetTop - c.offsetTop) < rowH / 2;
  m.remove();
  return same;
}
/** For ↑ ↓ (#1453): what you typed in message `e`, when you typed it in this box; null for anything else. Not Cue's: by
 *  its tags (chat/who.js chatFrom: a notice, a route, another Desk's message, all sent to the session as user messages),
 *  and for one saved before the tags, by Cue's known wordings (cueSaid, cueMsgOf, cueBackOf). Not how you answered an
 *  ask. Your words about an item go with that item's box (`item`, its page's): there only those, as you typed them
 *  (without "About #12 (…): "); in any other box none of them. */
function recallWords(e, item = null) {
  if (e?.role !== "you" || chatFrom(e) !== "you" || e.unsent || askLnAnswer(e)) return null;
  const t = deskSaid(e.text).trim();
  if (!t) return null;
  if ((typeof cueSaid === "function" && cueSaid(t)) || (typeof cueMsgOf === "function" && cueMsgOf(t)) || (typeof cueBackOf === "function" && cueBackOf(t))) return null;
  const about = typeof deskYourWords === "function" ? deskYourWords(t) : null;
  if (!item) return about ? null : t;
  return about && (String(about.id) === String(item) || about.it?.id === item) && about.words ? about.words : null;
}
function recallSent(e) {
  const ta = e.target, key = ta.dataset.text;
  // A box of the window's own (box/send.js BOX_OWNERS: a Desk's): what you sent to the session it goes to, as its chat shows it.
  const desk = !key.startsWith("s:") ? boxOwner(key)?.recall?.(key) || null : null;
  const sid = key.startsWith("s:") ? sidOfKey(key) : desk?.s?.session_id;
  if (!sid) return false;
  const up = e.key === "ArrowUp";
  const v = ta.value;
  // Only from the box's first row (↑) or last row (↓), as you see them, wrapped lines too: elsewhere the
  // arrows move the caret as usual.
  if (!onEdgeRow(ta, up)) return false;
  if (!recall || recall.key !== key || recall.set !== v) {
    const cur = desk ? { it: null, s: desk.s } : current();
    if ((cur?.s?.session_id || cur?.it?.session_id) !== sid) return false;
    const seen = new Set();
    const list = conversation(cur.it, cur.s).map((x) => recallWords(x, desk?.item)).filter((t) => t && !seen.has(t) && seen.add(t)).slice(-RECALL);
    if (!list.length) return false;
    recall = { key, list, idx: list.length, typed: v, set: v };
  }
  const { list } = recall;
  if (up ? recall.idx === 0 : recall.idx >= list.length) return up;   // nothing older: the key is spent; nothing newer: the caret moves
  recall.idx += up ? -1 : 1;
  const text = recall.idx === list.length ? recall.typed : list[recall.idx];
  recall.set = text;
  ta.value = text;
  draft(key).text = text;
  saveDrafts();
  grow(ta);
  ta.setSelectionRange(text.length, text.length);
  const b = ta.closest(".composer")?.querySelector(".btn.send");
  if (b && !b.dataset.held) b.disabled = !text.trim() && !draft(key).images.length;
  refreshCmd(key);
  return true;
}
/** "/comp": the command name being typed (no space yet), else null. A leading space means a message. */
const typingCmd = (text) => (/^\/[^\s]*$/.test(text) ? text.slice(1).toLowerCase() : null);
/** "/model so": the command and the value being typed for it (one word, no space after yet), else null. */
const typingArg = (text) => { const m = /^\/(\S+) (\S*)$/.exec(text); return m ? { name: m[1], q: m[2].toLowerCase() } : null; };
/** Matches for what's typed: names that start with it first, then names that contain it. After a command
 *  that takes a set of values (/model, /effort…), those values, as "model sonnet" (what follows the "/"). */
/** A command's values to pick. /model's are each model with its 1M-token context first (`opus[1m]`, as
 *  + New's 1M context passes it), then Claude Code's list. No 1M one for Default, a model that already
 *  carries a bracket, or one the list names itself. */
function argsOf(c) {
  const args = c?.args || [];
  if (c?.name !== "model" || c.kind === "cue") return args;
  const big = args.filter((v) => v.value !== "default" && !/\[.*\]$/.test(v.value) && !args.some((w) => w.value === `${v.value}[1m]`));
  return [...big.map((v) => ({ value: `${v.value}[1m]`, label: `${v.label || v.value}, 1M context`, desc: "" })), ...args];
}
function cmdMatches(key) {
  if (cmdShut === key) return [];
  const mates = atMatches(key);
  if (mates.length) return mates;
  const list = cmdList(sidOfKey(key));
  const a = typingArg(draft(key).text);
  if (a) {
    const c = list.find((x) => x.name === a.name);
    const hits = argsOf(c).filter((v) => [v.value, v.label].some((t) => t.toLowerCase().includes(a.q)));
    // Typed out in full: nothing left to pick.
    if (hits.length === 1 && hits[0].value.toLowerCase() === a.q) return [];
    return hits.map((v) => ({ name: `${c.name} ${v.value}`, label: v.label !== v.value ? v.label : "", desc: v.desc, arg: true }));
  }
  const q = typingCmd(draft(key).text);
  if (q === null) return [];
  const starts = list.filter((c) => c.name.toLowerCase().startsWith(q) || c.name.toLowerCase().split(":").pop().startsWith(q));
  return [...starts, ...list.filter((c) => !starts.includes(c) && c.name.toLowerCase().includes(q))];
}
function cmdMenu(key) {
  const m = cmdMatches(key);
  // The session's list is still being read (the first "/" in a session): say so rather than show nothing.
  if (!m.length && typingCmd(draft(key).text) !== null && cmdShut !== key && cmdLists.get(sidOfKey(key)) === null) return `<div class="cmd-menu"><div class="cmd-row cmd-wait">Loading commands…</div></div>`;
  if (!m.length) return "";
  cmdSel = Math.min(cmdSel, m.length - 1);
  // A command that takes a value: its hint ("[name]"); one with values to pick says so (→ shows them).
  const after = (c) => c.arg ? (c.label ? ` <em>${esc(c.label)}</em>` : "") : c.args?.length ? ` <em>…</em>` : c.hint ? ` <em>${esc(c.hint)}</em>` : "";
  // Under the rows: Claude Code's list is read once and kept; Refresh asks again (a new skill or plugin).
  // Pi's comes from its extension. Codex's model choices come from its app server.
  const h = sessionOf(sidOfKey(key))?.harness;
  const foot = ["claude", "pi", "codex"].includes(h) ? `<div class="cmd-foot"><span>${h === "codex" ? "From Codex" : h === "pi" ? "From Pi" : "Read once, kept a week"}</span><button data-cmd-refresh="${esc(key)}">Refresh</button></div>` : "";
  if (m[0].mate) return atMenu(key, m);
  return `<div class="cmd-menu" role="listbox">${m.map((c, n) => `<button class="cmd-row ${n === cmdSel ? "on" : ""}" data-cmd-pick="${esc(key)}" data-cmd-name="${esc(c.name)}" role="option"><b>/${esc(c.name)}${after(c)}</b>${c.desc ? `<span>${esc(c.desc)}</span>` : ""}${c.kind === "skill" ? `<i>skill</i>` : c.kind === "terminal" ? `<i>in a terminal</i>` : c.kind === "cue" ? `<i>in Cue</i>` : c.kind === "unavailable" ? `<i>terminal only</i>` : ""}</button>`).join("")}${foot}</div>`;
}
/** The command a box's text runs ("/compact now" -> compact), from the session's list; undefined when
 *  it isn't a command, null when it's one the session doesn't have (or the list isn't in yet: then unknown). */
function cmdOf(key) {
  const t = draft(key).text;
  if (!t.startsWith("/")) return undefined;
  const name = t.slice(1).split(/\s/)[0];
  const sid = sidOfKey(key), list = sid ? cmdList(sid) : [];
  if (!list.length) return { name, desc: "" };
  return list.find((c) => c.name === name) || null;
}
/** Under the box: what the command does, or that it isn't one here (with Send as a message). */
function slashHint(key) {
  const t = draft(key).text;
  if (bangTyped(t)) { const s = sessionOf(sidOfKey(key)); const c = s?.cwd; return `<div class="slash-hint"><b>!</b> Cue runs this in ${esc(homeless(c || draft("new-cwd").text || "the folder"))}${s?.machine || newMachine ? ` on ${esc(machName(s?.machine || newMachine))}` : ""}, in your shell. The agent doesn't see it unless you send it the result.</div>`; }
  if (!t.startsWith("/") || cmdMatches(key).length || cmdLists.get(sidOfKey(key)) === null) return `<div class="slash-hint" hidden></div>`;
  const c = cmdOf(key), name = t.slice(1).split(/\s/)[0];
  const asText = `<button data-astext="${esc(key)}">Send as a message instead</button>`;
  if (c === null) return `<div class="slash-hint bad">“/${esc(name)}” isn't a command in this session. ${asText}</div>`;
  const agent = agentName(sessionOf(sidOfKey(key))?.harness);
  if (c.kind === "terminal") return `<div class="slash-hint"><b>/${esc(c.name)}</b>: one of ${esc(agent)}'s own screens, which only its terminal shows. Cue says what to run there.</div>`;
  if (c.kind === "cue") return `<div class="slash-hint"><b>/${esc(c.name)}</b>: ${esc(c.desc)}</div>`;
  if (c.kind === "unavailable") return `<div class="slash-hint bad"><b>/${esc(c.name)}</b> is one of ${esc(agent)}'s own commands, which a session in Cue doesn't have. Move to terminal to use it.</div>`;
  return `<div class="slash-hint">${c.desc ? `<b>/${esc(c.name)}${c.hint ? ` ${esc(c.hint)}` : ""}</b>: ${esc(c.desc)}` : `Starts with “/”, so the agent runs it as a command. ${asText}`}</div>`;
}
/** Redraw the menu and hint of every box drawn that writes to session `sid` (its own, and the Desk lead's box for a lead). */
const refreshCmdOf = (sid) => { const keys = new Set([...document.querySelectorAll("textarea[data-text]")].map((el) => el.dataset.text)); keys.forEach((k) => sidOfKey(k) === sid && refreshCmd(k)); };
/** Redraw just a box's menu and hint (typing never rebuilds the box, so the caret stays put). */
function refreshCmd(key) {
  const el = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  const f = el?.closest(".field");
  if (!f) return;
  const menu = f.querySelector(".cmd-slot");
  if (menu) menu.innerHTML = cmdMenu(key);
  f.querySelector(".slash-hint")?.replaceWith(document.createRange().createContextualFragment(slashHint(key)));
  // The button beside it says Run for a "!" line (and its own word again once that's gone).
  f.classList.toggle("bang", bangTyped(draft(key).text));
  const btn = f.querySelector(".btn.send");
  if (btn) { btn.dataset.label ??= btn.textContent; btn.textContent = bangTyped(draft(key).text) ? "Run" : btn.dataset.label; }
  f.querySelector(".cmd-row.on")?.scrollIntoView({ block: "nearest" });
}
/** Pick a command: Tab or a click puts "/name " in the box for its arguments; Enter runs it. One with
 *  values to pick (/model) never runs bare (that opens a picker in its terminal): it shows its values.
 *  A value ("model sonnet"): Tab or a click puts it in the box, Enter runs it. */
function pickCmd(key, name, run) {
  if (/^[@#]/.test(name)) return atPick(key, name);
  const c = cmdList(sidOfKey(key)).find((x) => x.name === name);
  if (c?.args?.length) run = false;
  draft(key).text = `/${name}${run || name.includes(" ") ? "" : " "}`;
  cmdSel = 0;
  saveDrafts();
  const el = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  if (el) { el.value = draft(key).text; el.focus(); el.selectionStart = el.selectionEnd = el.value.length; }
  refreshCmd(key);
  if (run) el?.closest(".composer")?.querySelector(".btn.send")?.click();
}
// "@" and "#" in a box (names and items to pick): chat/mention.js.
/** Quick phrases (Settings → Quick phrases): chips that send their text as its own message; the box keeps what's typed. */
const phrases = () => state.settings?.quick?.phrases || [];
/** The words a message asks you to reply with (Reply "commit and install", Reply “merge”): its last such line's, or "". */
function replyAsked(text) {
  const all = [...String(text || "").matchAll(/\breply\s+(?:with\s+)?["“]([^"”\n]{1,120})["”]/gi)];
  return all.length ? all[all.length - 1][1].trim() : "";
}
/** The suggested reply in a session's empty box once its turn has ended: the words its latest message asks you to
 *  reply with (#186), else Claude's own suggestion. A box of the window's own (BOX_OWNERS: an item page's "item:…") has its own. */
const suggestionFor = (sid) => {
  for (const o of BOX_OWNERS) { const own = o.suggestion?.(sid); if (own != null) return own; }
  const s = sid && sessionOf(sid);
  if (s?.state !== "waiting") return "";
  const last = [...(s.thread || [])].reverse().find((e) => e.role === "agent" || e.role === "you");
  return (last?.role === "agent" && replyAsked(last.text)) || s.suggestion || "";
};
/** Which quick phrases each kind of chat shows (#840), the one place that says so: null is all of yours (Settings →
 *  Quick phrases), a list only those, [] none. Every chat has all of them but a crew member's and an item's page. */
// An item's page has none (#883: its box is for words about the item; Looks right and Send back are in its Try bar).
const QUICK_BY_CHAT = { session: null, lead: null, item: [], crew: [] };
/** Chat kind `kind` (session, lead, item, crew) for session `sid`: a session that runs a Desk is its lead's chat,
 *  wherever its box is. */
const quickKind = (kind, sid) => (kind === "session" && sid && (state.desk?.projects || []).some((d) => d.lead?.sid === sid) ? "lead" : kind);
/** The quick phrases chat kind `kind` shows. */
const phrasesFor = (kind) => QUICK_BY_CHAT[kind] ?? phrases();
/** The quick phrases of chat kind `kind`, with (at the right) where the session runs when it's a terminal app's; nothing
 *  at all (no row, no space) when there's neither. */
const quickRow = (attrs, sid = "", kind = "session") => {
  const place = placeTab(sid), list = phrasesFor(quickKind(kind, sid));
  return list.length || place ? `<div class="quick">${list.map((p) => `<button class="qp" ${attrs} data-phrase="${esc(p)}">${esc(p)}</button>`).join("")}${place}</div>` : "";
};
/** Claude's suggestion laid over an empty box's first line: "Suggested", the text, a Tab keycap and `tail`; `attrs` on
 *  the line. Empty when there's none. */
const sugLineHtml = (sug, tail = "", attrs = "") => `<div class="sug-line" ${attrs} aria-hidden="true">${sug ? `<span class="sug-k">Suggested</span><span class="sug-t">${esc(sug)}</span><kbd>Tab</kbd>${tail}` : ""}</div>`;
/** Tab in an empty box with a suggestion: the suggestion, typed in for you (Enter sends it, or edit it first). `sid`
 *  for a box whose draft isn't the session's own; `el` that box, when it's known. */
function takeSuggestion(key, sid = sidOfKey(key), el = null) {
  const sug = suggestionFor(sid);
  const d = draft(key);
  if (!sug || d.text.trim()) return false;
  d.text = sug;
  saveDrafts();
  el ||= document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
  if (el) { el.value = sug; el.selectionStart = el.selectionEnd = sug.length; el.dispatchEvent(new Event("input", { bubbles: true })); }
  return true;
}
/** Settings → Quick phrases as you type them (redraws keep them); saved as you type (app/inputs.js) and when you leave. */
let qpEdit = null;
let qpSaveAt = 0;
/** What's in the quick phrase fields, saved (empty ones left out); nothing while none is being edited. */
function saveQuickPhrases() {
  clearTimeout(qpSaveAt);
  if (!qpEdit) return;
  const list = qpEdit.map((p) => p.trim()).filter(Boolean);
  if (JSON.stringify(list) !== JSON.stringify(phrases())) setSetting("quick.phrases", list);
}
/** The quick phrase last sent, by box and phrase: a second click on it straight after (a double click) sends nothing. */
let phraseLast = { key: "", phrase: "", at: 0 };
/** True while a quick phrase is on its way from a box (the senders read it at once): what didn't go isn't put back
 *  in the box, and the box isn't emptied when it goes. What you'd typed there is the box's own. */
let phraseSending = false;
/** A quick phrase clicked under box `key`: sent at once as its own message, the way that box's Send sends (#477).
 *  Anything typed in the box stays there as it was; a repeat click on the same phrase straight after is ignored.
 *  `button` finds the box's Send when it isn't a Desk box. */
function sendPhrase(key, phrase, button = (k) => document.querySelector(`textarea[data-text="${CSS.escape(k)}"]`)?.closest(".composer")?.querySelector(".btn.send")) {
  const t = Date.now();
  if (phraseLast.key === key && phraseLast.phrase === phrase && t - phraseLast.at < 1500) return;
  phraseLast = { key, phrase, at: t };
  const typed = drafts[key], mine = { text: phrase, choices: {}, images: [] };
  drafts[key] = mine;
  phraseSending = true;
  try {
    const own = boxOwner(key);
    if (own) own.send(key);
    else {
      renderMain();
      const b = button(key);
      // A box held for an answer first ("Answer first"): nothing goes yet.
      if (!b || b.matches("[data-held]")) toast("Answer above first, then send.");
      else { b.disabled = false; b.click(); }
    }
  } finally {
    phraseSending = false;
    if (typed) drafts[key] = typed; else delete drafts[key];
    saveDrafts();
    renderMain();
  }
}
/** A box's pictures and files, before they're sent: a picture opens large, a file shows by its name (#2014); × takes
 *  either off. */
function draftChips(key) {
  const d = draft(key);
  if (!d.images.length) return "";
  const chipsHtml = d.images.map((im, n) => isPictureUpload(im)
    ? `<span class="chip"><button class="chip-img" data-draft-lightbox="${esc(key)}:${n}" aria-label="Open ${esc(im.name)}"><img src="${im.data}" alt="${esc(im.name)}"/></button><button class="chip-x" data-unattach="${esc(key)}:${n}" aria-label="Remove image">×</button></span>`
    : `<span class="chip chip-file">${FILE_ICON}<span class="chip-name">${esc(im.name)}</span><button class="chip-x" data-unattach="${esc(key)}:${esc(n)}" aria-label="Remove ${esc(im.name)}">×</button></span>`).join("");
  const countHtml = d.images.length < 2 ? "" : `<span class="chip-count">${d.images.length} ${d.images.every(isPictureUpload) ? "images" : "attached"}</span>`;
  return `<div class="chips">${chipsHtml}${countHtml}</div>`;
}
/** Every chat's box (docs/chat-surfaces-inventory.md, step 6): a text box that grows as you type (Shift+Enter = new line, Enter = send),
 *  with pictures, the mic, the "/" menu, Send at (the clock) and Queue while the session it writes to works, wherever
 *  the chat is drawn: the Board's, the mini window's, and the Desk's (the lead's, a session's, an item's, a crew
 *  member's). Only where Send goes differs. `o`:
 *  - key: its draft key. The session it writes to is chat/compose.js sidOfKey's: "s:<sid>", or a Desk box's
 *    (desk/view.js BOX_OWNERS sid), so its "/" menu, Send at and Queue are that session's.
 *  - send: where Send goes. "session" (the default): to the session, by `attrs` (the Board's). The Desk's Send
 *    (desk/act.js deskSendBox) for the rest: "desk" to the session, "lead" to the lead with the Desk's summary
 *    (desk_send), "item" as a note on the item, "crew" to a crew member's lead, "About <name>"; there "/" and "!" lines
 *    go to the session as a session's box sends them.
 *  - kind: its quick phrases' chat kind (QUICK_BY_CHAT; false: none). Left out: `send`'s ("desk": "session").
 *  - placeholder, label (Send's word; left out: Queue while that session works, else Send), attrs (Send's attributes;
 *    left out on the Desk: data-desk-send), images (pictures, the mic's row and the session's tools; true by default),
 *    pre (who it goes to, a grey band on the box's top edge, #2066), held ("Answer first", inert), alt (beside Send once something's
 *    typed), extra (always beside it), sug and sugSid (the suggested reply and its session, when not the session's). */
function chatSendBox(o) {
  const key = o.key, d = draft(key), sid = sidOfKey(key), images = o.images !== false, held = !!o.held;
  const desk = !!o.send && o.send !== "session";
  const ready = d.text.trim() || (images && d.images.length);
  const bang = bangTyped(d.text) && !d.images.length;
  const kind = o.kind ?? (["item", "crew", "lead"].includes(o.send) ? o.send : "session");
  const label = o.label ?? (sessionOf(sid)?.state === "working" ? "Queue" : "Send");
  // The "/" menu's slot, which "@" and "#" (chat/mention.js) draw in too: a box with a session, or one on a Desk.
  const slot = !!sid || !!mentionDesk(key);
  if (slot) mentionBoxes.add(key);
  // Claude's suggestion in the empty box: "Suggested", the text and a Tab keycap, laid over the box (a placeholder
  // can't style its parts) and hidden by CSS once anything's typed; Tab types it in. The wrapper and the line are
  // always drawn, so a redraw never swaps out the box you're typing in. Send sits inside the box, at the end of its
  // row, so the box spans the full width (as the terminal dock does).
  return boxHtml({
    key, look: "composer", rows: o.rows || 2, placeholder: o.placeholder, pre: o.pre, drop: images, held,
    // The Desk lead's own box, on the Desk and in the notch: "To the Desk lead · <name>" inside its top edge, with an
    // accent border (#1789, option C). Not a Desk box that only goes through it (an item, a crew member).
    lead: typeof deskLeadNameOf === "function" && (o.send === "lead" || (!desk && key === `s:${sid}`)) ? deskLeadNameOf(sid) : null,
    sug: "sug" in o ? o.sug : images ? suggestionFor(sid) : "", sugSid: "sugSid" in o ? o.sugSid : key.startsWith("s:") ? "" : sid,
    bang: bangTyped(d.text),
    cmd: slot ? `<div class="cmd-slot">${cmdMenu(key)}</div>` : "",
    // A Desk box to a session, an item or a crew member keeps its own chat kind's phrases (not the lead's).
    top: images && kind !== false ? quickRow(`data-quick="${esc(key)}"`, desk && o.send !== "lead" ? "" : sid, kind) : "",
    // No quick phrases (kind false): no row at all, so no Loop chip
    // either (loops.js adds it to the row).
    noQuick: kind === false,
    clock: images && sid ? `<button class="icon-btn ${sendAtFor === key ? "on" : ""}" data-send-at-open="${esc(key)}" aria-label="Send at a time">${CLOCK_ICON}</button>` : "",
    extra: `${o.extra || ""}${ready ? o.alt || "" : ""}`,
    send: { attrs: o.attrs ?? (desk ? `data-desk-send="${esc(key)}"` : ""), label: bang ? "Run" : label, disabled: !ready },
    below: `${sendAtFor === key ? sendAtBar(key) : ""}${slashHint(key)}`,
  });
}
/** chatSendBox by place (the Board's callers): `images` false is a box without pictures or the session's tools (a parked
 *  session's Resume & send); `quick` its quick phrases' kind (true: the session's, false: none). */
// A function, not a const: ui/loops/clicks.js wraps it for a loop's chat.
function box(key, placeholder, label, attrs, images, alt = "", extra = "", quick = true, held = false) {
  return chatSendBox({ key, placeholder, label, attrs, images: !!images, alt, extra, held, kind: quick === true ? "session" : quick });
}
/** The box whose "Send at…" bar is open (its clock button), and the time picked there ("HH:MM"). */
let sendAtFor = null, sendAtTime = "08:01";
/** "Send at…" under a session's box: what's typed goes at that time (tomorrow if it has passed today), sent by Cue. */
const sendAtBar = (key) => `<div class="send-at-bar">Send at <input type="time" data-send-at-time value="${esc(sendAtTime)}"><span class="grow"></span><button class="btn sm" data-send-at-x>Cancel</button><button class="btn sm primary" data-send-at-go="${esc(key)}">Send ${esc(sendAtWhen(sendAtTime).words)}</button></div>`;
/** "HH:MM" as the next time it comes: today, or tomorrow once it's passed. */
function sendAtWhen(hm) {
  const [h, m] = hm.split(":").map(Number), at = new Date();
  at.setHours(h || 0, m || 0, 0, 0);
  if (at.getTime() <= Date.now()) at.setDate(at.getDate() + 1);
  const today = at.toDateString() === new Date().toDateString();
  return { ms: at.getTime(), words: `${today ? "today" : "tomorrow"} at ${hm}` };
}
/** "Send tomorrow at 08:01": the box's text goes to Cue, which sends it then; the box is emptied. */
function sendAtKeep(key) {
  const d = draft(key), sid = sidOfKey(key);
  if (!d.text.trim()) return toast("Type what to send first");
  if (d.images.length) return toast("Pictures can't wait for a time yet: send them now");
  const when = sendAtWhen(sendAtTime);
  // A box of the window's own words it as its Send would (a Desk item's or crew member's: about whom, BOX_OWNERS sendAt).
  const text = boxOwner(key)?.sendAt?.(key, d.text) ?? d.text;
  invoke("send_at", { sessionId: sid, text, atMs: when.ms, ...(text !== d.text ? { own: d.text } : {}) }).then(() => {
    d.text = ""; sendAtFor = null; saveDrafts(); renderMain(); toast(`Cue sends it ${when.words}`);
  }, (e) => toast(`Couldn't keep it: ${e}`));
}
