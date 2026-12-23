// Cue UI chat — Hands-free knows when you've finished talking (#1921). While the headset listens, its mic (cue-voice
// listen --turns, voice/Sources/cue-voice/Dictate.swift) puts each pause after you talk to the Smart Turn model on the
// Mac, which judges from the sound whether you've finished: {"turn": {"done": true | false | null}} (null while the
// model isn't downloaded yet), and {"turn": {"talking": true}} when you go on. Finished: what the box says is sent a
// moment later, once the recognizer's last words are in. Not finished (a pause to think): it waits, and sends only if
// you stay quiet for HF_TURN_WAIT_MS. Talking again cancels either. The send phrase works as before, alongside it.
// Off in Settings → Voice (voice.smart_turn), the mic is started without it and only the send phrase sends.

/** Finished: sent this long after the pause, so the recognizer's last words are in the box. */
const HF_TURN_SETTLE_MS = 400;
/** Not finished, or no model yet: sent anyway after this much more quiet (the mic already waited 0.6 s for the pause). */
const HF_TURN_WAIT_MS = 4000;
/** Settings → Voice → Hands-free → Send when I've finished (voice.smart_turn): on unless turned off. */
const hfTurnsOn = () => state.settings?.voice?.smart_turn !== false;

function hfTurnSettingsHtml() {
  return setRow("Send when I've finished", "Sends once you stop and sound done; a pause to think waits. Off: only the send phrase sends.",
    toggle("voice.smart_turn", hfTurnsOn()));
}

/** A pause, or talking again, from hands-free's mic (chat/compose.js onDictation). */
function handsFreeTurn(t) {
  const h = handsFree;
  if (!h || h.ro || h.phase !== "listen" || !hfTurnsOn()) return;
  clearTimeout(h.turnT);
  h.turnT = 0;
  if (t?.talking || !h.said || !draft(h.key).text.trim()) return;   // going on, or nothing said yet
  h.turnT = setTimeout(hfTurnSend, t?.done === true ? HF_TURN_SETTLE_MS : HF_TURN_WAIT_MS);
}

/** Your turn ended: the box is sent (the send phrase left out, if you said it too). */
function hfTurnSend() {
  const h = handsFree;
  if (!h || h.phase !== "listen") return;
  const said = draft(h.key).text.trim();
  if (said) hfSendText(h, hfBeforeSend(said) ?? said);
}
