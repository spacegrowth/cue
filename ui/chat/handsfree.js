// Cue UI chat — Hands-free (#1890, option A of #1888), in every chat since #2091 (chat/handsfree_chats.js says which
// chat a box is): a headset at the right end of the slim line over a chat's box (box/markup.js: the lead's "To the
// Desk lead" band, the grey band that says who gets it). On, it reads each reply of that chat aloud
// (Listen, chat/listen.js), then listens: what you say comes into the box as the mic does (chat/compose.js
// dictation), through any pauses, and ending what you say with "send it" or "send it to Cue" sends it (without those words); then the
// reply is read and it listens again. Only a tap on the headset ends it (never a silence, however long, #1935: Only
// my voice keeps other people out), with a quiet "Hands-free ended" line in the lead's chat. It never listens while it reads. Off, the headset alone.
// Holding right ⇧ to talk (voice/talk.rs, cue-voice) is a thing of its own and stays as it was.
// Read only (#1902, option B of #1901): a speaker just left of the headset. On, it reads each new reply of the lead
// aloud and never turns the mic on, so a video playing isn't written down; that video pauses only while a reply is read
// (as Listen does), not the whole time. It stays on till a tap on its pill ends it ("Read only ended").
let handsFree = null;   // { sid, key, chat (hfChatOf), where (hfPlaceNow), ro (read only), phase: "listen" | "read" | "wait", since, read (reply keys done), mic (on), micBusy (its helper still running), pauseT, said (words heard since the last send), before (the box before them) }
const hfEnds = new Map();   // a chat's session → [{ at, why, ro, word }]: its "Hands-free ended" lines, while the window is open
// "That's all" heard at the end: sent once the recognizer has had a moment to settle its last words.
const HF_SETTLE_MS = 700;
/** The send phrase, Settings → Voice under Hands-free (voice.send_phrase, config.rs): "send it" until you set one,
 *  and when its field is emptied. */
const HF_PHRASE = "send it";
const hfPhrase = () => String(state.settings?.voice?.send_phrase || "").replace(/\s+/g, " ").trim() || HF_PHRASE;
/** What you said before the send phrase at its end ("send it", or the one set; "… to Cue" after it too), however the
 *  recognizer wrote it: any case, punctuation between its words, around or after it ("Send it to Cue.", "send it?"),
 *  either apostrophe, and Cue as it may spell it (Q, queue, cu, kew, que, cue's); null when it doesn't end so. "" when
 *  that's all there was. Only as the last words heard, so "send it to the team, then…" goes on listening. */
function hfBeforeSend(said, phrase = hfPhrase()) {
  const t = String(said || "").replace(/[\s.,;:!?…"'’”)\]-]+$/u, "");
  const words = phrase.replace(/[.,;:!?…"“”()]/gu, " ").split(/\s+/).filter(Boolean)
    .map((w) => w.replace(/[\\^$.*+?()[\]{}|/-]/g, "\\$&").replace(/['’]/g, "['’]"));
  if (!words.length) return null;
  // What separates it from your words is left out, but not your own sentence's end (". Send it to Cue" keeps the ".").
  const m = new RegExp(`(?:^|[\\s,;:—–"“‘'-]+)${words.join("[\\s,;:.!?—–-]+")}(?:\\s+to\\s+(?:cue|cue['’]s|q|queue|kew|que|cu))?$`, "iu").exec(t);
  return m ? t.slice(0, m.index).replace(/[\s,;:—–"“‘'-]+$/u, "").trim() : null;
}
const hfSaysSend = (said) => hfBeforeSend(said) != null;
const HEADSET_ICON = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3" y="14" width="4" height="7" rx="1.5"/><rect x="17" y="14" width="4" height="7" rx="1.5"/></svg>`;
const HF_SPEAKER_ICON = `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M11 5 6 9H3v6h3l5 4z"/><path d="M15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/></svg>`;
const MIC_OFF_ICON = `<svg class="hf-mo" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 9v2a3 3 0 0 0 5.1 2.1M15 10V6a3 3 0 0 0-5.7-1.3"/><path d="M5 11a7 7 0 0 0 11.5 5.4M19 11a7 7 0 0 1-.6 2.8M12 18v3M3 3l18 18"/></svg>`;

/** Settings → Voice → Hands-free (voice.hands_free): on until turned off (config.rs fills it in, true when nothing
 *  is saved, #1890), and still nothing listens or reads until its headset or speaker is pressed; off, there's neither. Only in Cue's main
 *  window, not the notch panel (body.mini). */
const handsFreeAllowed = () => state.settings?.voice?.hands_free === true && !document.body?.classList.contains("mini");
/** Its About, one short line with the send phrase that's set (#1917: how it works is in docs/hands-free-voice.md). */
const hfAbout = () => `A headset and a speaker over each chat's box. The headset reads that chat's replies aloud and listens; ${hfTurnsOn() ? "stop talking or " : ""}say “${hfPhrase()}” to send. The speaker only reads.`;
function handsFreeSettingsHtml() {
  const rowHtml = setRow("Hands-free and Read only", esc(hfAbout()), toggle("voice.hands_free", handsFreeAllowed()));
  // The send phrase (app/inputs.js saves it as you leave the field; emptied, it's "send it" again).
  const phraseHtml = setRow("Send phrase", `The last words you say that send it. Only counts at the very end. Empty: “${HF_PHRASE}”.`,
    `<input class="path-in hf-phrase" data-hf-phrase value="${esc(hfPhrase())}" maxlength="40" placeholder="${HF_PHRASE}" spellcheck="false" aria-label="Send phrase"/>`);
  return `<div class="set-group">Hands-free</div>${rowHtml}${hfTurnSettingsHtml()}${hfVoiceSettingsHtml()}${phraseHtml}`;
}
/** The headset on the line over box `key`, any chat's (#2091): alone while off; a solid "Listening" pill with level
 *  bars, an outlined "Reading 2/3" one while it reads, "Waiting" while the chat answers. A tap turns it on or ends it.
 *  A chat you can only read has the speaker alone; one with nothing to read, neither (chat/handsfree_chats.js). */
function handsFreeBtnHtml(key) {
  if (!handsFreeAllowed()) return "";
  const can = hfChatCan(key);
  if (can === "none") return "";
  const h = handsFree?.key === key ? handsFree : null;
  return hfSpeakerHtml(key, h?.ro ? h : null) + (can === "both" ? hfHeadsetHtml(key, h?.ro ? null : h) : "");
}
/** The speaker left of the headset (#1902): alone while read only is off; on, a dashed "Read only" pill with a
 *  crossed-out mic, an outlined "Reading 1/2" one with bars while it reads. A tap turns it on or ends it. Hover text on
 *  the lead's alone, as it was: the other chats' have none (#2091). */
function hfSpeakerHtml(key, h) {
  const lead = hfChatOf(key)?.kind === "lead";
  if (!h) return `<button class="hf-btn hf-spk" data-hfr="${esc(key)}" aria-pressed="false" aria-label="Read only: read ${lead ? "the lead's" : "this chat's"} new replies aloud, with the mic off"${lead ? ' title="Read new replies aloud · the mic stays off"' : ""}>${HF_SPEAKER_ICON}</button>`;
  const l = listening, reading = h.phase === "read" && l, of = reading && l.n ? [Math.min(l.i + 1, l.n), l.n].join("/") : "";
  const whatHtml = reading ? `Reading <span data-hf-of="1">${esc(of)}</span>` : "Read only";
  const tailHtml = reading ? `<span class="hf-bars${l.playing ? "" : " still"}" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>` : MIC_OFF_ICON;
  return `<button class="hf-btn hf-spk hf-on hf-read${reading ? "" : " hf-ro"}" data-hfr="${esc(key)}" aria-pressed="true" aria-label="Read only is on, the mic is off. End read only">${HF_SPEAKER_ICON}<span class="hf-what">${whatHtml}</span>${tailHtml}</button>`;
}
function hfHeadsetHtml(key, h) {
  if (!h) return `<button class="hf-btn" data-hf="${esc(key)}" aria-pressed="false" aria-label="Hands-free: read ${hfChatOf(key)?.kind === "lead" ? "the lead's" : "this chat's"} replies aloud and listen for yours">${HEADSET_ICON}</button>`;
  const l = listening, reading = h.phase === "read" && l, of = reading && l.n ? [Math.min(l.i + 1, l.n), l.n].join("/") : "";
  // Waiting for your answer to a permission prompt it read (#1918): "Allow?", listening.
  const ear = h.phase === "listen" || h.phase === "answer";
  const whatHtml = h.phase === "listen" ? (h.hold ? "Holding" : "Listening") : h.phase === "answer" ? "Allow?" : reading ? `Reading <span data-hf-of="1">${esc(of)}</span>` : "Waiting";
  // Bars while it listens, and while it reads (moving as it speaks, still while paused): the pill is alive both ways,
  // solid for listening, outlined for reading. The Mac's speech gives no level to follow, so they move as speech plays.
  const barsHtml = ear || reading ? `<span class="hf-bars${reading && !l.playing ? " still" : ""}" aria-hidden="true"><i></i><i></i><i></i><i></i><i></i></span>` : "";
  return `<button class="hf-btn hf-on hf-${ear ? "listen" : "read"}" data-hf="${esc(key)}" aria-pressed="true" aria-label="Hands-free is on. End hands-free">${HEADSET_ICON}<span class="hf-what">${whatHtml}</span>${barsHtml}</button>`;
}
/** A tap on the headset (`ro` false) or the speaker (`ro` true): on, or ended. The other one on goes over to this one. */
function handsFreeToggle(key, ro = false) {
  // Ended by you: what it heard and hasn't sent goes with it (#1914), so the next time starts with nothing from before.
  if (handsFree) hfForget(handsFree);
  if (handsFree?.key === key && !!handsFree.ro === ro) return handsFreeEnd(ro ? "you tapped it" : "you tapped the headset");
  const chat = hfChatOf(key), sid = chat?.sid;
  if (!chat) return toast("Nothing here answers to read aloud");
  // The headset and the speaker of one chat take over from each other quietly; another chat's (#2091) ends with its
  // line, saying where it went: one chat at a time.
  if (handsFree) handsFreeEnd(handsFree.key === key ? "" : `moved to ${hfChatName(chat)}`, handsFree.key === key);
  // What it already said isn't read again: only replies from now on.
  const read = new Set([...(sessionOf(sid) ? readerReplies(null, sessionOf(sid)) : []), ...hfChatReplies(chat)].map((r) => r.key));
  // Where it was turned on: the top bar's sign goes back there (chat/handsfree_chats.js hfChatOpen).
  const where = hfPlaceNow(), to = hfBoxTo(key);
  // Read only: the mic is never touched (a dictation of yours goes on), and nothing is held: Listen pauses what's
  // playing for each reply it reads and plays it again after (chat/listen.js).
  if (ro) { handsFree = { sid, key, chat, where, to, ro: true, phase: "wait", since: now(), read }; renderMain(); return handsFreeTick(); }
  if (dictating) { invoke("dictate_stop"); dictating = null; }
  // asked: the permission prompts it has read (chat/handsfree_asks.js, #1918); ask: the one it's on.
  hfTurnNo = 1;
  handsFree = { sid, key, chat, where, to, phase: "listen", since: now(), read, mic: false, micBusy: false, run: 0, pauseT: 0, said: false, before: draft(key).text, asked: new Set(), ask: null, askT: 0, tickT: setInterval(handsFreeTick, HF_TICK_MS) };
  hfLog("on");
  hfListen();
}
/** Hands-free `h` ended by a tap: the words it heard since the last send leave the box, which is again as it was
 *  before them (what you had typed there before turning it on; nothing, after a send). Ended any other way (the mic
 *  stopping), they stay in the box, to send, change or clear by hand. */
function hfForget(h) {
  if (h.ro || !h.said) return;
  if (dictating?.key === h.key) dictating.wrote = h.before;
  setBox(h.key, h.before);
}
document.addEventListener("input", (e) => { const key = e.target?.dataset?.text; if (key) { handsFreeTyped(key); hfvLiveDraw(key); } });
/** You typed in box `key` while it listens there: once you've changed what it heard, the box is no longer "what was there before, then what it heard": a tap to end it empties it
 *  (so a box you cleared never gets older words back). */
function handsFreeTyped(key) {
  const h = handsFree;
  if (!h || h.ro || h.key !== key) return;
  if (h.said) h.before = "";
  clearTimeout(h.turnT);   // changing it by hand: your turn isn't sent from under you (chat/handsfree_turns.js)
}
/** Ends it: the mic and the reading stop, and (with a reason) the lead's chat says why. */
function handsFreeEnd(why, quiet = false) {
  const h = handsFree;
  if (!h) return;
  handsFree = null;
  clearTimeout(h.pauseT); clearTimeout(h.askT); clearTimeout(h.turnT); clearTimeout(h.holdT); clearTimeout(h.micT); clearInterval(h.tickT);
  if (!h.ro) hfLog("off");
  if (h.mic) endDictation(h.key);
  if (h.phase === "read" && listening) listenStop();
  if (!h.ro) invoke("music_release").catch(() => {});   // read only held nothing: Listen's Stop played it again
  if (!quiet && why) hfLine(h, { why });
  // Ended by itself while its chat isn't on screen: said where you are too, never silently (#2091).
  if (!quiet && why && hfLineSid(h) && !why.startsWith("you ") && !why.startsWith("moved to ") && !hfBoxShown(h.key)) toast(`${h.ro ? "Read only" : "Hands-free"} ended · ${why}`);
  renderMain();
}
/** A chat's "Hands-free ended · <why>" and "Read only ended · <why>" lines (chat/render.js chatHtml), each where it
 *  ended; "Hands-free went with #131 to …" and "… followed #131 here" where it followed an item (`word`, #2091). */
function handsFreeEndRows(sid, K) {
  return (hfEnds.get(sid) || []).map((e) => ({ at: e.at, html: keyed(`<div class="hf-end"><span class="hf-end-w">${e.ro ? `${HF_SPEAKER_ICON}Read only` : `${MIC_ICON}Hands-free`} ${e.word ? esc(e.why) : `ended · ${esc(e.why)}`}</span></div>`, K(`hf:${e.at}`)) }));
}
/** Its turn to listen: the mic on into the box (once the last helper has quit), for as long as it takes. */
function hfListen() {
  const h = handsFree;
  h.phase = "listen";
  // Music or a video playing pauses each time it listens, as each reading does (Listen's listenPlay), so one you
  // played meanwhile pauses too (terminal/music.rs asks Now Playing each time) and isn't written down as yours.
  // It plays again only when hands-free ends.
  invoke("music_hold").catch(() => {});
  hfMicSoon(h);
  renderMain();
}
/** Whether its mic waits for a helper still quitting, whose end starts it (handsFreeMicDone). Not one that another mic
 *  has followed since: that one's end isn't told (onDictation drops an older run's), and waiting for it left hands-free
 *  deaf, "Listening" on its pill (#2057). */
const hfMicHeld = (h) => h.micBusy && h.run === dictRun;
/** Its mic on, to listen or for an answer: at once, or when the last helper has quit, at most HF_MIC_WAIT_MS from now.
 *  One told to stop has let go of the microphone by then, though it may go on for 20 s and more writing down a last
 *  text nobody reads; its late lines aren't taken for the new one's (#2057). */
const HF_MIC_WAIT_MS = 1000;
function hfMicSoon(h) {
  const on = () => (h.phase === "answer" ? hfAskMicOn(h) : hfMicOn());
  clearTimeout(h.micT);
  if (!hfMicHeld(h)) return on();
  h.micT = setTimeout(() => { if (handsFree === h && !h.mic && (h.phase === "listen" || h.phase === "answer")) on(); }, HF_MIC_WAIT_MS);
}
function hfMicOn() {
  const h = handsFree;
  if (dictating && !dictating.hf) return;   // you're dictating by hand: its end starts this one (handsFreeMicDone)
  h.mic = h.micBusy = true;
  h.late = undefined;
  hfLog("listening");
  dictating = dictationFor(h.key, true);
  // The box's own mic, as its button starts it (chat/compose.js): no voice processing, which on a Mac turns the mic
  // into five channels the recognizer hears nothing in (#1890: on, it never heard you). With the end-of-turn model
  // unless it's turned off (chat/handsfree_turns.js, #1921), and for your voice alone once it's learned
  // (chat/handsfree_voice.js, #1923).
  h.onlyMe = hfOnlyMe();   // the mic as started: Only my voice changed since, it starts again (handsfree_voice.js)
  const starting = dictateStart(hfTurnsOn(), h.onlyMe);
  h.run = dictRun;
  starting.catch((e) => { hfLog("mic-failed"); dictating = null; h.mic = h.micBusy = false; handsFreeEnd(`the mic couldn't start (${e})`); });
}
function hfMicOff() {
  const h = handsFree;
  clearTimeout(h.pauseT); clearTimeout(h.turnT); clearTimeout(h.holdT);
  if (h.mic) { h.mic = false; endDictation(h.key); }
}
/** The mic put new words in the box (chat/compose.js onDictation; the same words again isn't you talking, and doesn't
 *  get here): the box ending in "send it to Cue", it's sent in a moment (unless more comes); any pause otherwise just
 *  waits. Nothing of what was heard is kept here (#1914): the box has it, as you
 *  left it. */
function handsFreeHeard() {
  const h = handsFree;
  if (!h || h.phase !== "listen") return;
  if (!h.said) hfLog("words");
  h.said = true;
  if (h.unheard) { h.unheard = false; renderMain(); }   // you're heard again (chat/handsfree_voice.js, #2059)
  clearTimeout(h.pauseT);
  if (hfSaysSend(draft(h.key).text)) h.pauseT = setTimeout(hfSaidSend, HF_SETTLE_MS);
  hfHeardLate(h);   // words a moment behind the pause they came before (chat/handsfree_turns.js)
  hfHoldHeard(h);   // "hold on": nothing sent on the pause after it (chat/handsfree_turns.js)
}
/** The mic's helper quit (it was told to, or stopped by itself): listening again if it's still its turn. */
function handsFreeMicDone(error) {
  const h = handsFree;
  if (!h) return;
  if (error) { hfLog("mic-failed"); return handsFreeEnd("the mic stopped"); }
  const own = h.mic;
  h.mic = h.micBusy = false;
  if (h.phase === "answer") return hfAskMicDone(h, own);   // waiting for "allow" or "deny" (#1918)
  if (h.phase !== "listen") return;
  // Stopped by itself right after "send it to Cue": that's sent. Mid-sentence: it listens on, after what it has.
  if (own && hfSaysSend(draft(h.key).text)) return hfSaidSend();
  if (own) hfLog("mic-restart");
  hfMicOn();
}
/** "Send it to Cue" ended what you said: what came before it is sent (those words left out), and hands-free goes on:
 *  the reply is read, then it listens again. "Send it to Cue" alone sends nothing and it listens on. */
function hfSaidSend() {
  const h = handsFree;
  if (!h || h.phase !== "listen") return;
  const text = hfBeforeSend(draft(h.key).text.trim());
  if (text != null) hfSendText(h, text, "sent-phrase");
}
/** `text` is sent from the box (the phrase said, or your turn ended, chat/handsfree_turns.js): the reply is read,
 *  then it listens again. Nothing to send: it listens on. */
function hfSendText(h, text, how) {
  hfMicOff();
  h.said = false; h.before = ""; h.hold = false;
  setBox(h.key, text);
  if (!text) { hfLog("not-sent-empty"); return hfListen(); }
  if (!hfSend(h.key)) { hfLog("not-sent-no-box"); return handsFreeEnd("its box was closed"); }
  hfLog(how);
  hfTurnNo++;
  h.phase = "wait";
  h.sentAt = now();
  renderMain();
  handsFreeTick();
}
/** The box's own Send, as a click would: the Desk's lead box or the lead's chat box; with another page of Cue open, so
 *  no such box on screen, what that button calls (#2057: hands-free ended there instead, your words unsent). The send
 *  it makes carries HF_NOTE (box/send.js boxSend asks handsFreeNoted). */
function hfSend(key) {
  if (handsFree?.key === key) hfKeepBox(handsFree);   // a Desk box whose page is closed still sends (#2091)
  const b = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`)?.closest(".composer")?.querySelector(".btn.send");
  const own = b ? null : boxOwner(key), sid = !b && !own && key.startsWith("s:") ? key.slice(2) : "";
  if (b ? b.disabled : !own && !sid) return false;
  hfNoting = { key, at: now() };
  if (b) b.click(); else if (own) own.send(key); else sendTo(sid, false, key);
  return true;
}
/** The note after what hands-free sends the lead: the lead gets it, no chat shows it (thread.js deskSaid), and your
 *  message there has a headset instead. A change here goes to HF_NOTE_RE too. */
const HF_NOTE = "(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard. Read it for what I mean, and ask if it's unclear. Your reply is read aloud to me: keep what's to be heard short and plain.)";
/** HF_NOTE as it ends a message (every one: messages that reached a busy lead together come as one). */
const HF_NOTE_RE = /(^|\n)\n*\(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard\. Read it for what I mean, and ask if it's unclear\. Your reply is read aloud to me: keep what's to be heard short and plain\.\)[ \t]*(?=\n|$)/g;
let hfNoting = null;   // { key, at }: the box hands-free just pressed Send on; its send carries HF_NOTE
/** What box `key` sends, `typed`, with HF_NOTE after it when hands-free pressed its Send just now (once, and only for
 *  a few seconds: a send that didn't get that far leaves your next one alone). */
function handsFreeNoted(key, typed) {
  const n = hfNoting;
  if (!key || n?.key !== key) return typed;
  hfNoting = null;
  if (now() - n.at > 3000) return typed;
  // Only to a session that answers it (#2091, chat/handsfree_chats.js hfNoteFits): never a command, a crew member's
  // words its lead passes on, or a note kept on an item.
  return typed && hfNoteFits(key, typed) ? `${typed}\n\n${HF_NOTE}` : typed;
}
/** Whether your message's words `text`, as sent, came from hands-free (it has HF_NOTE). */
const handsFreeSaid = (text) => { HF_NOTE_RE.lastIndex = 0; const r = HF_NOTE_RE.test(String(text ?? "")); HF_NOTE_RE.lastIndex = 0; return r; };
/** Whether you're talking, or what you said waits to be sent: words in the box, or heard and not yet judged yours (Only
 *  my voice, dictating.live). A reply or a prompt waits then: read at once, it turned the mic off mid-sentence and what
 *  you were saying was lost (#2057). */
const hfMidTurn = (h) => h.phase === "listen" && !!(draft(h.key).text.trim() || (dictating?.key === h.key && dictating.live));
/** It also looks by itself this often, not only when something redraws the window: a turn of the lead's that ended with
 *  nothing to read, with no redraw after it, left hands-free on Waiting with the mic off (#2057). */
const HF_TICK_MS = 1000;
/** Each redraw: the lead's new replies are read, one by one, when it isn't your turn to talk (or you've said nothing
 *  yet); a reply is read once it's whole (the lead has stopped, or wrote on after it). */
function handsFreeTick() {
  const h = handsFree;
  if (!h) return;
  if (!handsFreeAllowed()) return handsFreeEnd("turned off in Settings");
  // Its chat closed or its session ended: ended, with why; its item taken by another session, or the Desk by a new
  // lead: it follows (chat/handsfree_chats.js, #2091).
  const moved = hfChatNow(h);
  if (moved?.end) return handsFreeEnd(moved.end);
  if (moved?.follow) hfChatFollow(h, moved.follow);
  const s = hfChatSession(h.chat);
  if (!s) return handsFreeEnd(h.chat.kind === "lead" ? "the lead ended" : "its session ended");
  if (h.ro) return hfReadOnlyTick(h, s);
  hfvMicFollows(h);
  if (h.phase === "listen" && listening?.playing && !hfMidTurn(h)) { hfMicOff(); h.phase = "read"; return; }   // Listen pressed by hand: not while it reads
  if (hfAskTick(h)) return;   // a permission prompt waiting: read, and answered by voice, before the next reply (#1918)
  if (h.phase === "read" && !listening) return handsFreeReadDone();   // it couldn't be read out: on to your turn
  if (h.phase === "read" || hfMidTurn(h)) return;
  const next = hfNextReply(h, s);
  if (next) return hfRead(next);
  // Sent, and the chat stopped without a reply to read (the lead's answer was only Desk lines): your turn again.
  if (h.phase === "wait" && !hfChatBusy(h.chat, s) && now() - (h.sentAt || 0) > 5000) hfListen();
}
/** The next new reply of `h`'s chat to read, once it's whole (the chat has stopped, or wrote on after it); null for none. */
function hfNextReply(h, s) {
  const all = hfChatReplies(h.chat, s), busy = hfChatBusy(h.chat, s);
  return all.find((r, n) => !h.read.has(r.key) && r.at_ms >= h.since && (!busy || n < all.length - 1)) || null;
}
/** Read only's turn: the next whole new reply is read, unless one is being read already (its own, or Listen pressed by
 *  hand, which it lets finish). What you type in the box meanwhile doesn't stop it. */
function hfReadOnlyTick(h, s) {
  if (h.phase === "read" || listening) return;
  const next = hfNextReply(h, s);
  if (next) hfRead(next);
}
/** The lead's replies hands-free reads (readerReplies' shape): only its answers to a turn with a message of yours in it.
 *  Never its turns Cue started (Activity: a notice, a session's question, Cue's own upkeep): the hub stamps who a
 *  reply answers (`answers`, sessions/answers.rs); one from before the stamp goes by what its turn took in
 *  (chat/who.js chatLeadTurns), and stays silent when that isn't known. */
function hfReplies(s) {
  const ex = conversation(null, s).map(deskSaidE), turns = chatLeadTurns(ex), shown = hfShown(s);
  const yours = (e, n) => e.answers ? e.answers === "you" : !!turns.at.get(n)?.turn?.some((k) => ex[k]?.role === "you" && chatFrom(ex[k]) !== "cue");
  const key = (e) => `${s.session_id}:${e.at_ms}`;
  return ex.flatMap((e, n) => (askLnSaid(e) && e.text.trim() && yours(e, n) && shown.has(key(e)) ? [{ key: key(e), text: e.text, at_ms: e.at_ms }] : []));
}
const hfShownMemo = new WeakMap();
/** The replies the lead's chat shows as replies, by key, as its chat draws them (desk/page.js deskChatRows): the same
 *  test the chat uses, so whatever it puts in Activity (an answer to Cue's notice, a "Reviewing … in the background."
 *  line, a teammate's review, a reply of only Desk lines) is never read, though its turn had a message of yours in it
 *  (#1890). Worked out again only when its thread changes. */
function hfShown(s) {
  const t = s.thread || [], was = hfShownMemo.get(t);
  if (was && was.n === t.length && was.team === s.team) return was.keys;
  const tpl = document.createElement("template");
  tpl.innerHTML = typeof deskChatRows === "function" ? deskChatRows(s, {}) : "";
  const keys = new Set([...tpl.content.querySelectorAll(".cv-agent[data-rkey]:not([data-dkr])")].map((a) => a.dataset.rkey));
  hfShownMemo.set(t, { n: t.length, team: s.team, keys });
  return keys;
}
/** What hands-free says of reply `text`: its short lines when it has a full reply folded under them (never the folded
 *  part), without the lead's Desk lines (ROUTE:, NOTE:, DECIDED:… desk/runs.js dkPlainWords); "" for nothing to say. */
function hfSpoken(text) {
  const said = addOn.plain(text), fold = replyFold(said);
  return dkPlainWords(fold.full == null ? said : fold.short);
}
function hfRead(r) {
  const h = handsFree;
  h.read.add(r.key);
  const words = hfSpoken(r.text);
  if (!words) return handsFreeTick();   // only Desk lines: nothing to hear, on to the next (or your turn)
  if (!h.ro) { hfMicOff(); hfLog("reading"); }
  h.phase = "read";
  listenPlay(h.sid, r.key, false, 0, md(words), true);
}
/** Listen stopped (read to its end, or its Stop): the next reply, else your turn. */
function handsFreeReadDone() {
  const h = handsFree;
  if (!h || h.phase !== "read") return;
  if (h.ask && hfAskReadDone(h)) return;   // "Allow?" said: it listens for your answer (#1918)
  h.phase = "wait";
  // Read only waits for the next reply; hands-free listens when there's none.
  queueMicrotask(() => { if (handsFree !== h) return; handsFreeTick(); if (h.phase === "wait" && !h.ro) hfListen(); });
}
