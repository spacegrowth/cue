// Cue UI chat — the conversation: earlier messages, your bubbles and the agent's steps.
// ---------- earlier messages: a page at a time from Cue's log as you scroll up ----------
const OLDER_PAGE = 30;
// The agents whose own conversation file Cue reads for what came before its log: Claude Code's transcript, Pi's log,
// Codex's rollout (ipc/chat.rs transcript_page).
const LOGGED = ["claude", "pi", "codex"];
const older = new Map();   // session id -> { msgs (oldest first), anchor (the thread's first message when they loaded), done, tdone, busy }
/** The next page before the oldest message shown: from Cue's log as you scroll up; past its start, from
 *  the session's transcript, only when you click for it (`fromTranscript`: a heavier read). `pressed`: you asked
 *  with a button, so the chat shows the page it loaded (its top, the button above it again); scrolling up keeps your
 *  place instead, the page going in above what you were reading (#530: a press used to look like it did nothing). */
/** The chat of session `sid` as it shows now ({ it, s }): Active's, the Desk's (its lead's, or one opened there:
 *  desk.js deskShownChat), or one an add-on view draws (addOn.shownChatSid: a loop's lead's in Loops). Null when it
 *  doesn't show. */
function shownChat(sid) {
  const cur = current();
  if (cur && (cur.s?.session_id || cur.it?.session_id) === sid) return cur;
  const s = view === "desk" && typeof deskShownChat === "function" ? deskShownChat(sid) : sid && addOn.shownChatSid() === sid ? sessionOf(sid) : null;
  return s ? { it: null, s } : null;
}
/** The chat showing session `sid`'s earlier-messages row: on the Desk two chats show at once (B2: the lead's on the
 *  left, what's open on the right), so the row says whose it is, never the first chat on the page. */
function olderChat(sid, where) {
  const row = [...document.querySelectorAll(".cv-older[data-older-for]")].find((r) => r.dataset.olderFor === sid);
  return row?.closest(where) || (view === "desk" ? null : document.querySelector(where));
}
let holdChatSid = null;   // whose chat holdChat measured (desk/view.js deskSettle puts it back in that one)
async function loadOlder(sid, fromTranscript = false, pressed = false) {
  const o = older.get(sid) || { msgs: [], anchor: 0, done: false, tdone: false, busy: false };
  older.set(sid, o);
  const cur = shownChat(sid);
  if (o.busy || (fromTranscript ? !o.done || o.tdone : o.done) || !cur) return;
  // On the Desk, a chat whose thread is empty (Cue lost it) loads from now back: what it said last.
  const first = conversation(cur.it, cur.s)[0]?.at_ms ?? (!fromTranscript && !cur.it && view === "desk" ? Date.now() + 1 : 0);
  if (!first) return;
  o.busy = true;
  renderMain();
  let failed = false;
  let page = await invoke(fromTranscript ? "transcript_page" : "session_log_page", { sessionId: sid, beforeMs: first, limit: OLDER_PAGE })
    .catch((e) => { failed = fromTranscript; if (failed) toast(`Couldn't read its transcript: ${e}`); return []; });
  // A transcript that couldn't be read isn't the start of the conversation: the button stays, to try again.
  if (failed) { o.busy = false; renderMain(); return; }
  if (!Array.isArray(page)) page = [];
  if (!o.msgs.length) o.anchor = first;
  o.msgs = [...page, ...o.msgs];
  if (fromTranscript) o.tdone = page.length < OLDER_PAGE;
  else o.done = page.length < OLDER_PAGE;
  // Past the start of Cue's log: one message from its transcript says whether anything came before. A session that
  // started in Cue has nothing, so it ends here, without offering to load what isn't there (a failed look keeps it).
  // (The transcript's own copy of that first message doesn't count, by its side and words whatever its stamp: a hook's
  // and the transcript's can be far apart, a queued message, a slow hook. So by position: nothing, or that copy alone, is
  // the start; two messages, or one with other words, means something came before.)
  if (!fromTranscript && o.done && LOGGED.includes(cur.it?.harness || cur.s?.harness)) {
    const top = o.msgs[0] || conversation(cur.it, cur.s)[0];
    const probe = await invoke("transcript_page", { sessionId: sid, beforeMs: top.at_ms, limit: 2 }).catch(() => null);
    o.tdone = Array.isArray(probe) && (probe.length === 0 || (probe.length === 1 && sameMessage(probe[0], top)));
  }
  o.busy = false;
  // The Board's chat is a [data-chat]; the Desk's and a view's drawn as the Desk draws a chat (Loops), a .dk-chat.
  const where = view === "board" ? "[data-chat]" : ".dk-chat, .dk-ipane, [data-chat]", chat = olderChat(sid, where);
  // What you were reading stays where it was, scrolled into or pressed for: the page goes in above it.
  if (chat) { holdChat = boxScrollHeight(chat) - chat.scrollTop;   /* without a glide's transform (#2081) */ holdChatSid = sid; }
  renderMain();
  // Pressed: the chat moves down a little, so the newest of that page shows above what you were reading and you
  // scroll up for the rest (#530: put in out of view, a press looked like it did nothing). Moved by code, not you
  // (ui/box/end.js): this scroll loads nothing more (app/bind.js onChatScroll).
  const shown = pressed && olderChat(sid, where);
  if (shown) { shown._pinAt = Date.now(); shown.scrollTop = Math.max(0, shown.scrollTop - Math.round(shown.clientHeight / 4)); }
  // On the Desk, off its end now, before the scroll event says so: a draw in between would put it back at its end.
  // (The chat desk/view.js deskSettle keeps at its end: the right one while something is open, B2.)
  if (shown && view === "desk" && shown === document.querySelector(".dk-right .dk-chat")) deskChatEnd = false;
}
/** A chat drawn from a time on, while it's drawn: { sid, at, until } (desk/page.js deskChatRows, for an item's page whose
 *  earlier holders' stints are drawn above its holder's own, #1147); conversation leaves out what came before. `until`
 *  (#1903, a closed item whose session went on to its next item): what came from then on is left out too, steps and all. */
let convSince = null;
/** Whether time `at` is past the end of session `sid`'s chat as it's drawn now (convSince's `until`). */
const convPastUntil = (sid, at) => convSince?.sid === sid && convSince.until != null && at >= convSince.until;
/** Session `sid`'s step feed `turns` as its chat draws them now: up to convSince's `until` (#1903, a closed item's page),
 *  the turns and steps from then on being its session's next item's. */
const convTurnsUntil = (sid, turns) => turns.filter((t) => !convPastUntil(sid, t.at_ms)).map((t) => (t.items.some((x) => convPastUntil(sid, x.at_ms)) ? { ...t, items: t.items.filter((x) => !convPastUntil(sid, x.at_ms)) } : t));
/** Whether session `sid`'s chat, drawn from a time on, has what it has loaded reaching back past that time: there's
 *  nothing more of it to load. */
function olderPastSince(sid, at = convSince?.sid === sid ? convSince.at : 0) {
  const o = older.get(sid);
  return !!at && ((o?.msgs[0] ?? o?.seen?.[0])?.at_ms ?? Infinity) < at;
}
/** How many of a Desk chat's messages it wants drawn before it stops loading earlier pages by itself (fillOlder). */
const FILL_SHOWN = 6;
/** A Desk chat (chat/render.js chatHtml) that draws only `shown` of its messages, the rest being the Desk's own (they
 *  go to Activity, #789): the next page of Cue's log, loaded by itself, while it has more (#869). Whether it's still
 *  filling: its first page not in yet, or one more on the way. */
function fillOlder(sid, shown) {
  const o = older.get(sid);
  if (!o) return true;
  if (o.done || shown >= FILL_SHOWN || olderPastSince(sid)) return false;
  if (!o.busy) queueMicrotask(() => loadOlder(sid));
  return true;
}
/** The same message, from two records of it (Cue's log and the transcript): who said it and what. */
const sameMessage = (a, b) => a.role === b.role && String(a.text || "").trim() === String(b.text || "").trim();
/** How far apart two records of one message can be stamped (the thread's copy and the log's). */
const OLDER_SAME_MS = 5000;
/** Two records of one message: the same words from the same side, stamped within a few seconds. The same words said
 *  again earlier are a message of their own. */
const sameRecord = (a, b) => sameMessage(a, b) && Math.abs(a.at_ms - b.at_ms) < OLDER_SAME_MS;
/** Messages `a` and `b` (each oldest first) as one list, oldest first: one of `b`'s that `a` has already (the same
 *  words from the same side, stamped within a few seconds) is left out. */
function olderMerge(a, b) {
  const more = b.filter((m) => !a.some((x) => sameRecord(x, m)));
  return more.length ? [...a, ...more].sort((x, y) => x.at_ms - y.at_ms) : a;
}
/** The thread keeps only the last few messages, so once earlier ones are loaded, new messages push
 *  its oldest out: fetch those back from the log so nothing goes missing between the two. */
async function fillOlderGap(sid, o, upTo) {
  let page = await invoke("session_log_page", { sessionId: sid, beforeMs: upTo, limit: 200 }).catch(() => []);
  page = Array.isArray(page) ? page.filter((e) => e.at_ms >= o.anchor) : [];
  // The log's copy of the gap together with what the thread let go (conversation): the log can lag behind, so a message
  // it doesn't have yet stays as the thread had it.
  o.msgs = olderMerge(page, o.msgs);
  o.anchor = upTo;
  o.busy = false;
  renderMain();
}
/** The top of the chat: earlier messages to load, loading, or the start of what Cue has. */
function olderRow(sid, harness) {
  const o = older.get(sid);
  const row = `<div class="cv-older" data-older-for="${esc(sid)}">`;
  if (o?.busy) return `${row}Loading earlier messages…</div>`;
  if (o?.tdone) return `${row}Start of the conversation</div>`;
  // Cue's log starts when Cue first saw the session; anything before is only in Claude Code's transcript, Pi's log or
  // Codex's rollout.
  if (o?.done) return `${row}Start of the conversation in Cue${LOGGED.includes(harness) ?` · <button data-act="load-transcript" data-sid="${esc(sid)}">Load earlier from its transcript</button>` : ""}</div>`;
  return `${row}<button data-act="load-older" data-sid="${esc(sid)}">Earlier messages</button></div>`;
}

/** The conversation for the Active pane: the live session's thread, or the item's own copy once the session is gone. */
function conversation(it, s) {
  let ex = s ? [...(s.thread || [])] : [...(it?.thread || [])];
  const sid = s?.session_id || it?.session_id, o = older.get(sid);
  // Its recent thread is empty (Cue lost track of it a while, and it came back with a turn that said nothing):
  // what it said last comes from Cue's log at once, as Earlier messages would, rather than a bare "Finished".
  if (!ex.length && sid && !o && shownChat(sid)) queueMicrotask(() => loadOlder(sid));
  // Once Cue's log was read back to its start, even a page with nothing in it (all of it was in the thread then): the
  // messages the thread lets go as new ones come in are still the chat's (#1147: an item's chat went back to "Start of
  // the conversation" and its last few messages, then the full history, as the thread trimmed and grew).
  if (o?.msgs.length || o?.anchor) {
    const first = ex[0]?.at_ms ?? Infinity;
    if (first !== Infinity && first > o.anchor) {
      // What left the thread since the last draw stays at once, on every draw, a read of the log under way or not;
      // Cue's log fills in the rest (fillOlderGap).
      // Only when the thread was trimmed (its first message one it had before): a thread put in afresh, with none of
      // the old ones, isn't the same conversation going on, and its old messages aren't kept for it.
      const trimmed = (o.seen || []).some((e) => e.at_ms === first);
      const gone = trimmed ? o.seen.filter((e) => e.at_ms >= o.anchor && e.at_ms < first) : [];
      o.msgs = olderMerge(o.msgs, gone);
      if (!o.busy) { o.busy = true; queueMicrotask(() => fillOlderGap(s?.session_id || it?.session_id, o, first)); }
    }
    ex = [...o.msgs.filter((e) => e.at_ms < first), ...ex];
  }
  if (o && s?.thread?.length) o.seen = s.thread;
  // Drawn from a time on (an item's page whose earlier holders' stints are drawn above, #1147): nothing before it.
  if (convSince?.sid === sid) ex = ex.filter((e) => e.at_ms >= convSince.at && !convPastUntil(sid, e.at_ms));
  // What you queued shows once, as queued: not also as the thread's copy of it (recorded at about the
  // same time; Claude Code's own report of it may come first, or carry the same words with more around them).
  // Only the same words, or a long enough message inside more: a short one ("ok") or none at all (just an image)
  // would hide every message of yours that minute.
  // Under the same id, or with no words of its own sent at the same moment (queue_typed), it's that one (#2040).
  const sameOne = (e) => (e.msg_id && s.queued.msg_id ? e.msg_id === s.queued.msg_id : !s.queued.text.trim() && !e.text.trim() && e.at_ms === s.queued.at_ms);
  const isQueued = (e) => { const q = s.queued.text.trim(); return e.role === "you" && sameOne(e) || !!q && e.role === "you" && Math.abs(e.at_ms - s.queued.at_ms) < 60000 && (e.text.trim() === q || (q.length >= 20 && e.text.includes(q))); };
  if (s?.queued) ex = ex.filter((e) => !isQueued(e));
  // Sent later than you wrote it (kept in Cue while it worked, or queued): drawn where it went (its at_ms), after the
  // steps and reply it waited under, not where you wrote it.
  if (it?.kind === "waiting") {
    const msg = finishedText(it);
    if (!ex.some((e) => e.role !== "you" && e.text.trim() === msg.trim())) ex.push({ role: "agent", text: msg, at_ms: it.created_ms });
    // In time order: that card's message may have scrolled out of the session's last few exchanges
    // (Settings → Context) while you kept talking; appended, it would sit below your newer messages.
    ex.sort((a, b) => a.at_ms - b.at_ms);
  }
  // A pending decision is drawn as the action card below; drop the one-line note of it. Only a note of an ask: the hub
  // notes it a moment after the card comes, and until then the last message was the reply before it, which went while
  // the card was up and faded in again as new once it was answered (#2081).
  if (isPending(it) && it.kind !== "waiting" && askLnOf(ex.at(-1))) ex.pop();
  return ex;
}
/** What you forwarded from another session, as Cue typed it: an optional note, then the header and the message. */
const FORWARDED = /^(?:([\s\S]*?)\n\n)?\[Forwarded from the (.+?) session\]\n([\s\S]*)$/;
/** Cue's Desk block on a message to a lead (desk/hub/lead/run.rs `wrapped`): `<desk ` and any settings (id, name,
 *  project, changes="only", more later), then its lines and `</desk>` on a line of its own. Every such block goes, not only
 *  a leading one: messages sent while the lead was busy reach it as one, joined by a newline, each with its block (#627).
 *  Some back to back go together: a picture sent on its own has only its block, then the next message's (#2022).
 *  As desk/mod.rs `blocks` takes them, but for a bare `<desk>`, which Cue never writes: words of yours that start so stay. */
const DESK_BLOCK = /(^|\n)(?:<desk (?:[^\n">]|"[^"\n]*")*>\n[\s\S]*?\n<\/desk>(?:[ \t]*\n\s*|\s*$))+/g;
/** The Crew note Cue puts after your message to a hosted Claude lead (hub/team/out.rs `with_team`: TEAM_ON, TEAM_OFF,
 *  "at most N"): the agent gets it, your bubble never shows it (#1163). Every one goes: kept messages reach it as one. */
const CREW_NOTE = /(^|\n)\n*\(Crew: (?:on\. Split this into its independent parts and hand each to its own named background teammate, as your team instructions say\.(?: At most \d+ teammates? at once\.)?|off\. Do this yourself: start no teammates\.|at most \d+ teammates? at once\.)\)[ \t]*(?=\n|$)/g;
/** Hands-free's note after what it sent (chat/handsfree.js HF_NOTE) goes too: your message has a headset instead. */
// Cue's note after a moment you asked a sound for (#2182, hub/ring.rs RING_NOTE): the agent's, not your bubble's.
const RING_NOTE = /(^|\n)\n*\(Cue: when that happens, write a line of its own `RING: <what happened, in a few words>`; Cue plays the sound then\. Only then, once\.\)[ \t]*(?=\n|$)/g;
const deskSaid = (text) => String(text ?? "").replace(DESK_BLOCK, "$1").replace(CREW_NOTE, "$1").replace(RING_NOTE, "$1").replace(HF_NOTE_RE, "$1").replace(/\n+$/, "");
/** Message `e` as the chat shows it: your words without Cue's Desk blocks, which the lead still gets but no chat shows
 *  (#882: they happen behind the scenes); `hf` when hands-free sent it. */
const deskSaidE = (e) => (e.role === "you" ? { ...e, text: deskSaid(e.text), hf: !!e.hf || handsFreeSaid(e.text) } : e);
/** The line Cue adds after what you said by voice for a session whose hook can't add it (talk.rs ASK). */
const VOICE_ASK = /\n\n\(Voice: I'm listening, not reading\.[^\n]*\)$/;
/** That line, word for word, as the agent got it (talk.rs ASK): shown when you open it under a voice message. */
const VOICE_ASK_LINE = "(Voice: I'm listening, not reading. Answer in one or two short, plain sentences: no lists, code or file paths unless I ask for them. If there's a link I'll need, put it at the end: I'll see it on screen.)";
/** A message of yours as the chat shows it: said by voice (Cue added a line for the agent), and its words. */
function yourWords(e) {
  const text = deskSaid(e.text), asked = VOICE_ASK.test(text);
  return { voice: !!e.voice || asked, hf: !!e.hf || handsFreeSaid(e.text), text: asked ? text.replace(VOICE_ASK, "") : text };
}
/** A small note under your message: "+ <label>", which opens to `line`, what Cue (or a prompt hook) added for the
 *  agent, word for word. `key` says which note is open (openAsks). */
function addedNote(key, label, line) {
  const open = openAsks.has(key);
  return `<div class="cv-voice-note"><button class="cv-voice-ask" data-ask-open="${esc(key)}" aria-expanded="${open}">${open ? "−" : "+"} ${label}</button>${open ? `<div class="cv-voice-line">${esc(line)}</div>` : ""}</div>`;
}
/** Your message's bubble. Said by voice: a mic beside it, and inside it the line Cue added for the agent (or will
 *  add, `later`: kept in Cue or queued, it hasn't gone yet). A status list asked for by a prompt hook (`status_ask`)
 *  gets its own note. Each + opens its text (`key`). */
function yourBubble(e, key, style = "", later = false, head = "") {
  const said = yourWords(e);
  const notes = (said.voice ? addedNote(key, `Cue ${later ? "will ask" : "asked"} for a short spoken answer`, VOICE_ASK_LINE) : "")
    + (e.status_ask ? addedNote(`${key}:status`, "Status list asked for", e.status_ask) : "");
  const bubbleHtml = `<div class="cv-you-text mg-text"${style ? ` style="${style}"` : ""}>${head}${linkify(esc(said.text)).replace(/\n/g, "<br>")}${notes}</div>`;
  // Sent by hands-free (#1890): a plain headset beside it, as the mic is for a voice message.
  if (said.hf) return `<div class="cv-you-row"><span class="cv-mic cv-hf" role="img" aria-label="Sent hands-free">${HEADSET_ICON}</span>${bubbleHtml}</div>`;
  return said.voice ? `<div class="cv-you-row"><span class="cv-mic" role="img" aria-label="Said by voice">${MIC_ICON}</span>${bubbleHtml}</div>` : bubbleHtml;
}
// ---------- a message's state, the same words wherever it shows (#422) ----------
/** The one line under a message you, the Desk lead or Cue passed on: a session's chat, the Desk lead's chat, an item's
 *  thread all draw it with this. `m`: { st: "sending" | "held" | "queued" | "delivered" | "failed", to:
 *  who it's for, from: who wrote it when not you, at: when it was delivered (ms), why: why it couldn't send (html),
 *  by: who wrote it on a delivered line ("You" unless given; "" on Cue's own messages, whose head names it),
 *  note: Sending's own words when it says more (html), bare: no mark before the words (a message's step, #1345), say: a held or queued line's own words (html, an item's page's
 *  "Waiting: …", #419), acts: its controls (html), extra: after it all (html), sid: the
 *  session it goes to (a copy's progress updates the line in place, chat/send.js onUpload) }. */
function msgLine(m) {
  const to = esc(m.to || "it"), from = m.from ? `From <b>${esc(m.from)}</b> · ` : "";
  // Delivered reads as it did before #422: "You · 2m ago" (who wrote it, how long ago), no mark.
  const mark = m.bare ? "" : { delivered: "", failed: "!" }[m.st] ?? "◌";
  let words = {
    sending: m.note || "Sending…",
    held: "<b>Not sent yet</b> · Cue sends it when its turn ends",
    queued: `<b>Queued for ${to}</b> · it reads this after its current step`,
    delivered: [m.from ? "" : m.by ?? "You", m.at ? `<span data-ago="${m.at}">${ago(m.at)}</span> ago` : ""].filter(Boolean).join(" · "),
    failed: `<b>${m.head || "Couldn't send"}</b>${m.why ? ` · ${m.why}` : ""}`,
  }[m.st];
  if (m.say && (m.st === "held" || m.st === "queued")) words = m.say;
  // The foot of the message (#501, messages.css): how it went at the left (.mg-st), its actions at the right (.mg-acts).
  return `<div class="mg-f msg-line ml-${m.st}"${m.sid ? ` data-sid="${esc(m.sid)}"` : ""}><span class="mg-st${m.st === "failed" ? " failed" : ""}">${mark ? `<span class="mg-mark ml-mark" aria-hidden="true">${mark}</span> ` : ""}${from}<span class="ml-words">${words}</span>${m.acts ? "" : m.extra || ""}</span>${m.acts ? `<span class="mg-acts ml-acts"><span class="ml-sep" aria-hidden="true"> · </span>${m.acts}${m.extra || ""}</span>` : ""}</div>`;
}
/** How long a message says Sending… before Cancel shows beside it (#1790): a send that goes takes a moment, one past
 *  this may be stuck. */
const CANCEL_AFTER_MS = 5000;
const cancelTimers = new Set();   // the sends a redraw is due for, when their Cancel shows
/** Line `m` (msgLine's) of your message on its way to session `sid` (`text`, sent at `at`), with Cancel once it has
 *  said Sending… for CANCEL_AFTER_MS (#1790): never sent, it leaves the chat and its words go back in the box; one the
 *  session already has (`id`: Claude Code is asked to drop it) says so and stays (chat/send.js cancelSend). Not on Queued: handed to it mid-turn, it reads it at its next step. Before then,
 *  a redraw is set for when it shows. */
function withCancel(m, sid, text, at, id = "") {
  if (!sid || m.st !== "sending" || m.acts) return m;
  const wait = at + CANCEL_AFTER_MS - Date.now();
  if (wait > 0) {
    const k = `${sid}:${at}`;
    if (!cancelTimers.has(k)) { cancelTimers.add(k); setTimeout(() => { cancelTimers.delete(k); renderMain(); }, wait + 50); }
    return m;
  }
  return { ...m, acts: cancelSendHtml(sid, text, id) };
}
const cancelSendHtml = (sid, text, id) => `<button class="q-now" data-act="cancel-send" data-sid="${esc(sid)}" data-text="${esc(text)}" data-id="${esc(id)}"${takingOffHtml(sid, id || text)} title="Stop sending it, and put it back in the box">Cancel</button>`;
/** Your message typed into session `s`'s box while it's mid-turn (#531): its agent takes it in when it's free, so it
 *  says Queued, not Sending (that's for one still on its way to the box). Its line, as msgLine takes it; null when
 *  `s` isn't busy. */
// Compacting (Claude's own too, set off by the message, #1361): busy, and it reads it once that's done; never Send again.
const typedQueued = (s) => (s?.compacting_ms ? { st: "queued", say: "<b>Compacting</b> · reads it after", typed: true, bare: true } : s?.state === "working" ? { st: "queued", say: queuedSay(s), typed: true } : null);
/** What a message handed to busy session `s` waits for (#1868): the step it's on, which the agent finishes before it
 *  reads it ("waiting for its step to finish: Run the node tests"), else just its next step. `to`: who it's for. */
function queuedSay(s, to = "") {
  const head = `<b>Queued${to ? ` for ${esc(to)}` : ""}</b>`;
  const step = s?.state === "working" && typeof doingWords === "function" ? String(doingWords(s) || "").replace(/…$/, "").trim() : "";
  return step && !/^Thinking$/.test(step) ? `${head} · waiting for its step to finish: ${esc(step)}` : `${head} · goes in at its next step`;
}
/** Edit · Send now · Cancel on your message `e` queued in Claude Code session `sid` that Cue runs (#2023: it went under
 *  an id, so Claude Code can drop it, hub/take_back.rs); "" for any other (a terminal's, Codex's, Pi's), and until its
 *  copy in the chat says it's queued there (before then Claude Code has nothing to drop). */
function queuedActs(sid, e) {
  if (!sid || !e?.msg_id || !(sessionOf(sid)?.thread || []).some((x) => x.msg_id === e.msg_id && x.pending && x.step === "queued")) return "";
  const offHtml = takingOffHtml(sid, e.msg_id);
  const attrsHtml = `data-sid="${esc(sid)}" data-id="${esc(e.msg_id)}"${offHtml}`;
  return `<button class="q-now" data-act="queued-edit" ${attrsHtml}>Edit</button> · <button class="q-now" data-act="send-now" data-sid="${esc(sid)}">Send now</button> · <button class="q-now" data-act="queued-x" ${attrsHtml}>Cancel</button>`;
}
/** What a message Cue keeps for busy session `s` waits for (#1868, hub/send.rs keep_why): it compacting, your answer
 *  on its prompt, or its turn's end. */
function heldSay(s) {
  if (s?.compacting_ms) return "<b>Not sent yet</b> · waiting for it to finish compacting";
  if (s?.state === "deciding") return "<b>Not sent yet</b> · waiting for your answer on its prompt, then for its turn to end";
  return "<b>Not sent yet</b> · Cue sends it when its turn ends";
}
/** Your message `e`, on its way to session `s` while it's mid-turn on work this chat doesn't show (#1463, chat/who.js
 *  chatBusyElsewhere, `ex` the chat's thread, `chat` which chat): delivered (all in its input) or queued, and `who` is
 *  busy with something else. Its line, as
 *  msgLine takes it; null when it isn't. Once that turn ends it reads as any other (typedQueued, slowSending). */
function busyElsewhereLine(s, e, ex, chat, who) {
  if (!chatBusyElsewhere(s, ex, chat)) return null;
  const all = e?.step === "delivered" || !!e?.all_in, say = `${all ? "<b>Delivered</b>" : "<b>Queued</b>"} · ${esc(who || "It")} is busy with something else`;
  return { st: all ? "sending" : "queued", note: say, say, bare: true };
}
/** A message drawn as the chat's "you" bubble with its one line under it: `inner` is the bubble (yourBubble's), `m`
 *  msgLine's, `after` anything under its line. Dashed on the panel till it's with them, filled once delivered, outlined
 *  red when it couldn't go. */
const msgRow = (m, inner, cls = "", attrs = "", after = "") => `<div class="cv-you mg-you msg-${m.st}${cls ? ` ${cls}` : ""}"${attrs}${MSG_TRACED.has(m.st) ? ` style="--qd:-${Date.now() % 4000}ms"` : ""}>${inner}${msgLine(m)}${after}</div>`;
/** The states whose bubble has the drifting arc (messages.css): each draw starts it where the clock has it, so a redraw
 *  doesn't send it back to the start. */
const MSG_TRACED = new Set(["sending", "held", "queued"]);
const fwdMsgs = new Map();  // chat key -> { text, from, fromSid }: what "Send to another session" sends
/** A message from another session (#501, messages.css): the family's card, who it's from as its chip in the head, then
 *  the message (a forward quotes the original under it, as the full text). */
function peerBubble(from, how, at, body, quote) {
  return `<div class="mg peer-msg"><div class="mg-h"><span class="mg-chip">${esc(from)}</span>${how ? `<span class="mg-to">${esc(how)}</span>` : ""}<span class="mg-tag">${quote ? "Forwarded" : "From a session"}</span><span class="mg-age">${ago(at)} ago</span></div>
    ${body ? `<div class="msg mg-text cv-text">${md(body)}</div>` : ""}${quote ? `<div class="mg-full msg">${md(quote)}</div>` : ""}</div>`;
}
/** The session that sent message `e` to session `sid` straight (#1171: Claude Code's SendMessage, its
 *  <cross-session-message from-name=…>, or Cue handing it to a resting one): by its id when the hub noted it, else the
 *  session Cue shows by that name. "" for one it sent, or one from a teammate of its own (no session of its own). */
function peerSender(sid, e) {
  if (e?.role !== "peer" || e.to) return "";
  const from = e.from_sid || (e.from ? (state.sessions || []).find((x) => nameOf(x.session_id, x.project) === e.from)?.session_id : "");
  return from && from !== sid ? from : "";
}
/** A message between this session `sid` and another (peer messages, option B with To and From): the Desk's band
 *  across the chat (styles desk-lead.css .dk-band, desk/lead.js deskBand), its two-arrow tile, then the head, tinted
 *  as a message from another Desk is (#1171). One it got: "From <sender> · <project> → <this session>", the words,
 *  "<this session> answers it below; you don't need to.", its answer under it in the chat. One it sent
 *  (`to`, the .out band): "To <recipient>", the words, and how it went (Sending…, Waiting for its answer, Answered ·
 *  <age>, Didn't send: <why>). "Open its chat" when the other session is one Cue knows. To or from a Desk's lead it is
 *  the lead's band (.dk-band-lead); between two sessions the grey one (.dk-band-peer, #1824). */
function peerMsgBand(sid, e) {
  const out = !!e.to;
  const other = out ? e.to_sid : e.from_sid;
  const known = other && other !== sid && sessionOf(other) ? other : "";
  const who = (known && nameOf(known, out ? e.to : e.from)) || (out ? e.to : e.from) || "another session";
  const tile = `<span class="dk-band-tile" aria-hidden="true"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 8h14l-3-3"/><path d="M20 16H6l3 3"/></svg></span>`;
  const proj = e.project && e.project !== who ? `<span class="dk-band-by">· ${esc(e.project)}</span>` : "";
  const meHtml = esc(nameOf(sid, sessionOf(sid)?.project) || "This session");
  // Where it went (#1171, as #1123's band says it): "→ <this session>" after who sent it.
  const whereHtml = out ? "" : `<span class="dk-band-to">→ <b>${meHtml}</b></span>`;
  const head = `${tile}<span class="dk-band-desk">${out ? "To" : "From"} ${esc(who)}</span>${proj}${whereHtml}${e.at_ms != null ? `<span class="dk-band-age">${ago(e.at_ms)}</span>` : ""}`;
  const st = !out ? `<span class="dk-band-st">${meHtml} answers it below; you don't need to.</span>`
    : e.sent === "answered" ? `<span class="dk-band-ok"><i></i>Answered${e.answered_ms ? ` · ${ago(e.answered_ms)} ago` : ""}</span>`
    : e.sent === "failed" ? `<span class="dk-band-st dk-band-fail">Didn't send${e.why ? `: ${esc(e.why)}` : ""}</span>`
    : e.sent === "waiting" ? `<span class="dk-band-st">Waiting for its answer</span>`
    : `<span class="dk-band-st">Sending…</span>`;
  const open = known ? `<button class="dk-band-open" data-peer-open="${esc(known)}">Open its chat</button>` : "";
  // Its kind (#1824): with a Desk's lead on either side, the lead's deeper moss; between two sessions, the grey band.
  const otherSid = other || (out ? "" : peerSender(sid, e));
  const withLead = typeof isDeskLead === "function" && (isDeskLead(sid) || isDeskLead(otherSid));
  return `<div class="dk-band ${withLead ? "dk-band-lead" : "dk-band-peer"} peer-band${out ? " out" : ""}" data-peer="${out ? "sent" : "got"}"${out ? ` data-sent="${esc(e.sent || "sending")}"` : ""}><div class="dk-band-h">${head}</div><div class="dk-band-t dk-md">${md(e.text || "")}</div><div class="dk-band-f">${st}${open}</div></div>`;
}
// ---------- steps: what the agent did between your message and its reply ----------
// Read from the session's transcript by Cue on demand (only for the session open here), never saved.
// Settings → Steps: one line each (open a step for its output or diff), everything open, or hidden.
const stepFeeds = new Map();   // sid -> { version, turns, at }
const stepFlip = new Set();    // "sid|id": steps you opened (or, where Show all opened every step, closed)
const turnFold = new Map();    // "sid|turn" -> open? (your choice over the default)
const turnAll = new Set();     // "sid|turn": turns where "Show all" opened every step
const hookOpen = new Set();    // "sid|turn": its "After a stop hook" part, opened
/** A turn a Stop hook sent back to work (steps/model.rs `hooked_ms`): what it did and wrote from then on is the
 *  hook's follow-up, not its answer. */
const hookedPart = (turn, x) => !!turn.hooked_ms && x.at_ms >= turn.hooked_ms;
const stepDetail = new Map();  // "sid|id" -> { full, output | diff } | "loading"
// Words and steps that come in while you watch fade in, once: patchKids gives a new line the `reveal` class as it goes
// in (a full draw gives nothing that class), styles/chat.css fades it on the design system's timing (#2081).
/** The working light along the chat's top edge: brisk while steps land (a brighter flick for each new
 *  one, from patchChat), calmer after a quiet spell (a long think), still and amber once Cue thinks it's
 *  stuck. The element outlives the redraws (drawAround keeps it, by its session: another session's starts its own
 *  pass), so its pass never starts over. */
const SWEEP_MS = 1600, CALM_MS = 4200, QUIET_MS = 30000;
/** The pulsing dot's cycle (.dot-live in the CSS). */
const PULSE_MS = 1400;
function sweep(sid, s) {
  if (!(s?.state === "working" || s?.compacting_ms)) return "";
  if (s.stuck_ms && !s.compacting_ms) return `<i class="sweep stalled"></i>`;
  const lastStep = stepFeeds.get(sid)?.turns?.at(-1)?.items?.at(-1)?.at_ms || 0;
  const calm = now() - Math.max(s.doing_ms || 0, lastStep, s.compacting_ms || 0, s.since_ms || 0) > QUIET_MS;
  return `<i class="sweep ${calm ? "calm" : ""}" style="animation-duration:${calm ? CALM_MS : SWEEP_MS}ms" data-sweep="${esc(sid || "")}"></i>`;
}
const itemKey = (turn, x, i) => (x.t === "step" ? x.id : `${turn.at_ms}:${i}`);
let stepsBusy = false;
const stepsMode = () => state.settings?.steps?.mode || "line";
const STEP_ICON = { read: "R", search: "?", edit: "E", run: "$", web: "W", agent: "A", todo: "✓", ask: "?", other: "•" };
async function loadSteps(sid) {
  if (stepsBusy || !sid) return;
  stepsBusy = true;
  const f = stepFeeds.get(sid);
  try {
    const r = await invoke("session_steps", { sessionId: sid, version: f?.version || 0 });
    // Its first feed: what was already there when the chat opened, not steps landing while you watch. `live`: the
    // feed's own turns (its last few); `past`: older ones the chat asked for (loadPastSteps); `turns`: both, drawn.
    const live = r.turns ?? f?.live ?? [];
    const g = { version: r.version, live, partial: r.turns ? !!r.partial : !!f?.partial, past: r.turns ? stepsLetGo(f, live) : f?.past || [], pastFrom: f?.pastFrom, pastTo: f?.pastTo,
      meta: r.turns ? r.meta : f?.meta, helpers: (r.turns ? r.helpers : f?.helpers) || [], at: Date.now(), fresh: !f };
    g.turns = stepsWithPast(g.past, live);
    stepFeeds.set(sid, g);
    // Nothing to draw when it's still empty: a session with no steps of its own answers "none" at version 0 every
    // time, and redrawing the whole window for that, twice a second, rebuilt everything on it while you used it.
    const same = f && r.version === f.version && !r.turns?.length && !f.turns.length;
    if (r.turns && !same) { renderMain(); wantDetails(sid); }
  } catch {} finally { stepsBusy = false; }
}
/** Feed `f`'s past turns, with those of its own that its new feed (`live`) let go: the feed holds only the log's end,
 *  so a new turn pushes its oldest out, and their steps, already in the chat, went from it (the chat shrank and its
 *  turns' heads were drawn anew, #2081). Kept, they stay where they are. */
function stepsLetGo(f, live) {
  const head = live[0]?.at_ms, past = f?.past || [];
  const gone = head == null ? [] : (f?.live || []).filter((t) => t.at_ms < head);
  return gone.length ? [...past.filter((t) => t.at_ms < gone[0].at_ms), ...gone] : past;
}
/** A session's older turns (`past`, oldest first) before its feed's own (`live`). The feed can start inside the newest
 *  of them (it reads only the end of the log): that turn is drawn once, whole. */
function stepsWithPast(past, live) {
  if (!past?.length) return live;
  const head = live[0];
  if (!head) return past;
  const older = past.filter((t) => t.at_ms < head.at_ms), last = older.at(-1);
  const inside = !!last && (last.items.at(-1)?.at_ms ?? last.at_ms) >= head.at_ms;
  if (!inside) return [...older, ...live];
  // The feed's part of it is newer while it's still the turn at work (its only turn): that part stays.
  return live.length > 1 ? [...older, ...live.slice(1)] : [...older.slice(0, -1), ...live];
}
const pastStepsBusy = new Set();
/** A chat showing replies from before the turns its session's feed keeps (it keeps its last few; a restart, or a
 *  busy Desk lead, pushes the earlier ones out): their steps, read from the session's whole log, from `from` (the
 *  chat's first message) up to the feed's first turn. Asked again only when the chat reaches further back or the
 *  feed lets more turns go. */
async function loadPastSteps(sid, from) {
  const f = stepFeeds.get(sid), before = f?.live?.[0]?.at_ms;
  if (!f?.partial || !before || from >= before || pastStepsBusy.has(sid)) return;
  if (f.pastTo === before && f.pastFrom <= from) return;
  const lo = Math.floor(Math.min(from, f.pastFrom ?? from));
  pastStepsBusy.add(sid);
  let got = null;
  try { got = await invoke("session_steps_before", { sessionId: sid, fromMs: lo, beforeMs: before }); } catch {}
  pastStepsBusy.delete(sid);
  const g = stepFeeds.get(sid);
  if (!g) return;
  // Not read (a failed call): not asked again for the same span.
  Object.assign(g, { pastFrom: lo, pastTo: before });
  if (!Array.isArray(got)) return;
  g.past = got;
  g.turns = stepsWithPast(got, g.live);
  renderMain();
  wantDetails(sid);
}
/** Fetch the output / diff of every step that's open and not fetched yet (one call). */
async function wantDetails(sid) {
  const f = stepFeeds.get(sid);
  if (!f) return;
  const ids = [];
  for (const t of f.turns) {
    const all = turnAllOpen(`${sid}|${t.at_ms}`);
    for (const x of t.items) {
      const k = `${sid}|${x.id}`;
      if (x.t === "step" && x.done && all !== stepFlip.has(k) && !stepDetail.has(k)) ids.push(x.id);
    }
  }
  const want = ids.slice(-60);
  if (!want.length) return;
  want.forEach((id) => stepDetail.set(`${sid}|${id}`, "loading"));
  let got = null;
  try { got = await invoke("step_detail", { sessionId: sid, ids: want }); } catch {}
  // Couldn't be read now: asked again next time, not kept as "No output".
  want.forEach((id) => (got ? stepDetail.set(`${sid}|${id}`, got[id] || {}) : stepDetail.delete(`${sid}|${id}`)));
  renderMain();
}
/** "read 3 files · 2 edits · 4 commands · 1 failed": a folded turn in a few words. */
function turnSummary(steps) {
  const n = (k) => steps.filter((x) => x.kind === k).length;
  const bad = steps.filter((x) => x.bad).length;
  return [[n("read"), "read %", "file"], [n("search"), "%", "search", "searches"], [n("edit"), "%", "edit"], [n("run"), "%", "command"], [bad, "% failed"]]
    .filter(([c]) => c).map(([c, f, one, many]) => f.replace("%", one ? `${c} ${c === 1 ? one : many || one + "s"}` : c)).join(" · ");
}
/** "Read 4 files, edited 3, ran the tests 3 times": what a finished turn did, in one sentence (#1299, option J). A file
 *  read or edited twice counts once; a run that tests is "the tests", other runs are commands. Failures aren't in it:
 *  the caller adds them in red. */
const TEST_RUN = /\b(test|tests|spec|pytest|jest|vitest|playwright|mocha|rspec)\b|run\.sh|cargo t\b|\bcheck\b/i;
function didSentence(steps) {
  const of = (k) => steps.filter((x) => x.kind === k);
  const files = (xs) => new Set(xs.map((x, i) => x.subject || `#${i}`)).size;
  const n = (c, one, many = `${one}s`) => `${c} ${c === 1 ? one : many}`;
  const times = (c) => (c === 1 ? "once" : c === 2 ? "twice" : `${c} times`);
  const runs = of("run"), tests = runs.filter((x) => TEST_RUN.test(`${x.verb} ${x.subject}`)).length;
  const reads = files(of("read")), edits = files(of("edit"));
  const parts = [];
  if (reads) parts.push(`read ${n(reads, "file")}`);
  // "edited 3" right after "read 4 files": the word files said once.
  if (edits) parts.push(reads ? `edited ${edits}` : `edited ${n(edits, "file")}`);
  if (of("search").length) parts.push(`searched ${times(of("search").length)}`);
  if (tests) parts.push(`ran the tests ${times(tests)}`);
  if (runs.length - tests) parts.push(`ran ${n(runs.length - tests, "command")}`);
  if (of("web").length) parts.push(`looked at ${n(of("web").length, "web page")}`);
  if (of("agent").length) parts.push(`started ${n(of("agent").length, "helper")}`);
  if (of("ask").length) parts.push(`asked you ${times(of("ask").length)}`);
  const rest = steps.length - steps.filter((x) => ["read", "edit", "search", "run", "web", "agent", "ask"].includes(x.kind)).length;
  if (rest) parts.push(parts.length ? `${n(rest, "other step")}` : `took ${n(rest, "step")}`);
  const s = parts.join(", ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}
function stepResult(x) {
  if (!x.done) return `<span class="dot-live"></span>`;
  const m = /^\+(\d+) −(\d+)$/.exec(x.result);
  if (m) return `<span class="add">+${m[1]}</span> <span class="del">−${m[2]}</span>`;
  return esc(x.result);
}
function stepDetailHtml(k, x) {
  const d = stepDetail.get(k);
  if (!d || d === "loading") return `<div class="stx-detail"><span class="dim">Loading…</span></div>`;
  // The whole command (or pattern, URL) when the line had to cut it; a file's full path, small.
  const cutShort = d.full && d.full.trim() !== x.subject.replace(/^“|”$/g, "").trim();
  const full = !d.full ? "" : x.kind === "edit" || x.kind === "read" ? `<div class="stx-path mono">${esc(d.full)}</div>` : cutShort ? `<div class="stx-full mono">${esc(d.full)}</div>` : "";
  let body = "";
  if (d.diff) {
    body = `<div class="stx-diff mono">${d.diff.map(([op, t]) => op === "…" ? `<div class="gap">⋯</div>` : `<div class="${op === "+" ? "a" : op === "-" ? "d" : ""}"><i>${op === " " ? "" : op}</i>${esc(t) || " "}</div>`).join("")}${d.skipped ? `<div class="gap">${d.skipped} more lines</div>` : ""}</div>`;
  } else if (d.output?.length) {
    const rows = d.output.map((l) => `<div>${esc(l) || " "}</div>`);
    if (d.skipped) rows.splice(d.gap_at || 0, 0, `<div class="gap">⋯ ${d.skipped} lines skipped ⋯</div>`);
    body = `<div class="stx-out mono">${rows.join("")}</div>`;
  } else if (x.kind !== "read") body = `<div class="dim">No output.</div>`;
  return `<div class="stx-detail">${full}${body}</div>`;
}
/** The chat's rows and a turn's items each carry a `data-key`, so patchChat can tell what's new, what
 *  changed and what's untouched between draws: this puts the key on `html`'s outer element. */
const keyed = (html, k) => html.replace(/^<([a-z]+)/i, `<$1 data-key="${esc(String(k))}"`);
/** Keys for one chat: a second row with the same key gets a suffix, so no two rows share one. */
const keyer = () => { const seen = new Map(); return (k) => { const n = (seen.get(k) || 0) + 1; seen.set(k, n); return n > 1 ? `${k}#${n}` : k; }; };
/** One step as 0.1.86 drew it (#897): one line; open (a click, or its turn's Show all), its output or diff under it. */
function stepLine(sid, x, all, plain = false) {
  const k = `${sid}|${x.id}`;
  const open = !plain && x.done && all !== stepFlip.has(k);
  return `<button class="stx-line ${x.bad ? "bad" : ""} ${open ? "open" : ""}" data-key="${esc(x.id)}" ${x.done && !plain ? `data-step="${esc(k)}"` : "disabled"}>
    <i class="stx-ic k-${esc(x.kind)}">${STEP_ICON[x.kind] || "•"}</i><span class="stx-what">${esc(x.verb)}${x.subject ? ` <span class="${x.mono ? "mono" : ""}">${esc(x.subject)}</span>` : ""}</span>
    <span class="stx-res">${stepResult(x)}</span><span class="stx-chev">${x.done && !plain ? (open ? "⌄" : "›") : ""}</span></button>${open ? keyed(stepDetailHtml(k, x), `d:${x.id}`) : ""}`;
}
/** The open session's steps (or a quiet one's), every 0.5 s while it works, else every 2 s (only new lines are read;
 *  nothing new answers with just a version). Both windows tick it (app.js, mini.js). */
function followSteps() {
  const cur = current();
  const q = quietOpen && (state.live || []).find((x) => x.session_id === quietOpen);
  // The Desk showing its lead's chat: the lead's steps (desk.js).
  // A view's own chat drawn as the Desk draws one (addOn.shownChatSid: a loop's lead's in Loops): its steps too.
  const desk = view === "desk" && typeof deskFollowSid === "function" ? deskFollowSid() : addOn.shownChatSid();
  const sid = desk || (q ? q.session_id : cur?.s?.session_id || cur?.it?.session_id);
  if (!sid || document.hidden) return;
  const f = stepFeeds.get(sid);
  const working = desk ? sessionOf(desk)?.state === "working" : q ? q.status === "busy" : cur?.s?.state === "working";
  // Not "working" can still be working: a stop hook or a finished background task sends it back to
  // work without a new prompt. So it's checked every 2 s anyway (nothing new costs next to nothing).
  if (!f || working || Date.now() - f.at > 2000) loadSteps(sid);
}
