// Cue UI chat — Hands-free knows when you've finished talking (#1921). While the headset listens, its mic (cue-voice
// listen --turns, voice/Sources/cue-voice/Dictate.swift) puts each pause after you talk to the Smart Turn model on the
// Mac, which judges from the sound whether you've finished: {"turn": {"done": true | false | null}} (null while the
// model isn't downloaded yet), and {"turn": {"talking": true}} when you go on. Finished: what the box says is sent a
// moment later, once the recognizer's last words are in. Not finished (a pause to think): it waits, and sends only if
// you stay quiet for HF_TURN_WAIT_MS. Talking again cancels either. The send phrase works as before, alongside it.
// Off in Settings → Voice (voice.smart_turn), the mic is started without it and only the send phrase sends.
// "Hold on" at the end of what you say holds through the pause that follows, however long: nothing is sent while you
// think. Once you talk again it's as before, sent when you've finished (or on the send phrase). "Hold on" itself
// leaves the box.

/** Finished: sent this long after the pause, so the recognizer's last words are in the box. */
const HF_TURN_SETTLE_MS = 400;
/** Not finished, or no model yet: sent anyway after this much more quiet (the mic already waited 0.6 s for the pause). */
const HF_TURN_WAIT_MS = 4000;
/** Settings → Voice → Hands-free → Send when I've finished (voice.smart_turn): on unless turned off. */
const hfTurnsOn = () => state.settings?.voice?.smart_turn !== false;

function hfTurnSettingsHtml() {
  return setRow("Send when I've finished", "Sends once you stop and sound done; a pause to think waits, and so does a long one after “hold on”. Off: only the send phrase sends.",
    toggle("voice.smart_turn", hfTurnsOn()));
}

/** A pause, or talking again, from hands-free's mic (chat/compose.js onDictation). */
function handsFreeTurn(t) {
  const h = handsFree;
  if (!h || h.ro || h.phase !== "listen" || !hfTurnsOn()) return;
  clearTimeout(h.turnT);
  h.turnT = 0;
  h.late = undefined;
  if (!t?.talking) hfLog(t?.other ? "pause-other" : t?.done === true ? "pause-finished" : t?.done === false ? "pause-thinking" : "pause-unjudged");
  if (t?.talking && h.hold) hfHoldOff(h);   // talking again after "hold on": sent on a pause as usual
  if (t?.talking) return;   // going on
  if (h.hold) return hfLog("not-sent-hold");
  // Nothing said yet, or the recognizer is behind the sound (hfHeardLate).
  if (!h.said || !draft(h.key).text.trim()) { hfLog("not-sent-no-words"); if (!t?.other) h.late = t?.done === true; return; }
  h.turnT = setTimeout(hfTurnSend, t?.done === true ? HF_TURN_SETTLE_MS : HF_TURN_WAIT_MS);
}
/** Words after the pause that ended them was judged, with no talking since: a short "Yes, do it" is over before the
 *  recognizer has written any of it. They're sent as if they had come first (#2057: nothing was, till you talked again). */
function hfHeardLate(h) {
  if (h.late === undefined) return;
  clearTimeout(h.turnT);
  h.turnT = setTimeout(hfTurnSend, h.late ? HF_TURN_SETTLE_MS : HF_TURN_WAIT_MS);
}

/** Your turn ended: the box is sent (the send phrase left out, if you said it too). */
function hfTurnSend() {
  const h = handsFree;
  if (!h || h.phase !== "listen" || h.hold) return;
  const said = draft(h.key).text.trim();
  if (hfBeforeSend(said, HF_HOLD) != null) return;   // "hold on" just said: it holds instead (hfHoldOn)
  if (said) hfSendText(h, hfBeforeSend(said) ?? said, "sent-pause");
}

/** The words that hold through the pause after them. */
const HF_HOLD = "hold on";
/** New words in the box (handsFreeHeard): words after "hold on" end the hold (as talking again does); ending in
 *  "hold on", it holds once no more words follow for a moment, so "hold on to the old copy" said straight on is just
 *  words. */
function hfHoldHeard(h) {
  clearTimeout(h.holdT);
  if (h.hold) hfHoldOff(h);
  if (!hfTurnsOn() || hfBeforeSend(draft(h.key).text, HF_HOLD) == null) return;
  h.holdT = setTimeout(hfHoldOn, HF_SETTLE_MS);
}
function hfHoldOff(h) {
  h.hold = false;
  renderMain();
}
/** "Hold on" said: it leaves the box (the mic takes that as a change of yours, so it doesn't come back), and nothing
 *  is sent on this pause till you talk again (or say the send phrase). The headset says Holding. */
function hfHoldOn() {
  const h = handsFree;
  if (!h || h.phase !== "listen") return;
  const before = hfBeforeSend(draft(h.key).text, HF_HOLD);
  if (before == null) return;
  clearTimeout(h.turnT);
  h.hold = true;
  setBox(h.key, before);
  renderMain();
}

// ---- The voice log (#2057): each of your turns, by number, from its start to its end, sent or why not, in voice.log
// beside cue-voice's own lines. Only the names below ever go there, never what you said: Cue's side writes no other
// (voice/turn_log.rs EVENTS, the same names).
let hfTurnNo = 1;   // your turn since the headset was tapped on
function hfLog(event) { invoke("hands_free_log", { event, turn: hfTurnNo }).catch(() => {}); }
