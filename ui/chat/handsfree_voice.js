// Cue UI chat — Hands-free listens only to your voice (#1923). Settings → Voice → Hands-free → Only my voice: you read
// one line aloud once (Learn my voice: cue-voice enroll, voice/print.rs, its lines "voice-enroll" events here), and from
// then on hands-free's mic (cue-voice listen --only-me) writes down only speech in your voice, not a TV or someone
// nearby. Your voice print stays on this Mac (voiceprint.json in Cue's folder; settings' voice.enrolled says it's
// there). On by default once learned (voice.only_me); until then hands-free hears everyone, as before.

/** The line you read aloud to Learn my voice: long enough for the 8 s cue-voice records, words you'd say to Cue. */
const HFV_LINE = "Cue, read me what's left on the board today, then run the tests again and tell me when they pass.";
let hfvLearn = null;   // learning under way: { phase: "loading" | "room" | "talking" | "listening" | "error", level (0-1), until (ms), error }
let hfvTick = 0;       // its countdown, while it listens
const hfvEnrolled = () => state.settings?.voice?.enrolled === true;
/** Hands-free's mic for your voice alone: learned, and Only my voice not turned off. */
const hfOnlyMe = () => hfvEnrolled() && state.settings?.voice?.only_me !== false;

function hfVoiceSettingsHtml() {
  if (hfvLearn) return setRow("Only my voice", hfvLearnHtml(hfvLearn), hfvLearnBtnsHtml(hfvLearn));
  if (!hfvEnrolled()) {
    return setRow("Only my voice", "Read a short line once, so hands-free writes down only you, not a TV or someone nearby. Your voice print stays on this Mac.",
      `<button class="btn" data-hfv-learn>Learn my voice</button>`);
  }
  // Learned before Cue checked that it heard one voice alone: it may be partly a TV's (#2059).
  const old = state.settings?.voice?.voice_checked === false;
  const whatHtml = old ? "Your voice was learned before Cue checked that nothing else was talking, so it may miss you. Learn it again." : "Hands-free writes down only you; a TV or someone else talking isn't sent.";
  const subHtml = `${whatHtml} <span class="hfv-acts"><button class="vp-link" data-hfv-learn>Learn again</button> · <button class="vp-link" data-hfv-forget>Forget my voice</button></span>`;
  return setRow("Only my voice", subHtml, toggle("voice.only_me", hfOnlyMe()));
}
/** What the row says while it learns: where it is, then the line to read. */
function hfvLearnHtml(l) {
  const sayHtml = `<div class="hfv-say">“${esc(HFV_LINE)}”</div>`;
  if (l.phase === "error") return `<span class="hfv-err">${esc(l.error)}</span>`;
  // The line isn't shown yet: read as soon as it was, it was taken for someone else talking (#2059).
  if (l.phase === "room") return `<span data-hfv-state>Checking that nothing else is talking… Stay quiet; the line to read comes next.</span>`;
  if (l.phase === "talking") return `<span data-hfv-state>Heard talking. Stay quiet for a moment; the line to read comes next.</span>`;
  if (l.phase !== "listening") return `<span data-hfv-state>Getting ready… The line to read comes next.</span>`;
  return `<span data-hfv-state>Read the line aloud now</span> <span class="kk-bar hfv-meter"><span class="kk-fill" data-hfv-level style="width:${Math.round(hfvPct(l.level))}%"></span></span> <span class="hfv-left" data-hfv-left>${Math.round(hfvLeft(l))} s</span>${sayHtml}`;
}
const hfvPct = (level) => Math.round(Math.min(1, Math.max(0, +level || 0)) * 100);
function hfvLearnBtnsHtml(l) {
  const againHtml = l.phase === "error" ? `<button class="btn" data-hfv-learn>Try again</button>` : "";
  return `<span class="hfv-btns">${againHtml}<button class="btn" data-hfv-cancel>Cancel</button></span>`;
}
const hfvLeft = (l) => Math.max(0, Math.ceil((l.until - Date.now()) / 1000));

/** Each redraw while hands-free listens (handsFreeTick): its mic was started with Only my voice on or off; learned,
 *  forgotten or toggled since, the mic starts again the new way (its helper quitting starts it, handsFreeMicDone). */
function hfvMicFollows(h) {
  if (!h.mic || h.phase !== "listen" || h.onlyMe === hfOnlyMe()) return;
  h.onlyMe = hfOnlyMe();
  hfMicOff();
}

/** Learn my voice (or again, or Try again): cue-voice listens for the line; learned, the toggle shows, on. Hands-free
 *  listening ends first: one mic at a time, and the line you read isn't written into its box. */
function hfvLearnStart() {
  if (hfvLearn && hfvLearn.phase !== "error") return;
  if (handsFree) handsFreeEnd("learning your voice");
  const mine = (hfvLearn = { phase: "loading", level: 0, until: 0, error: "" });
  renderMain();
  invoke("voice_enroll").then((learned) => {
    if (hfvLearn !== mine) return;
    hfvDone();
    if (!learned) return renderMain();
    // Cue redraws with voice.enrolled as it is now; the window's copy flips at once, so the row doesn't go back first.
    Object.assign((state.settings.voice ||= {}), { enrolled: true, voice_checked: true });
    toast("Learned your voice");
    renderMain();
  }, (e) => {
    if (hfvLearn !== mine) return;
    clearInterval(hfvTick);
    hfvLearn = { ...mine, phase: "error", error: mine.error || String(e) };
    renderMain();
  });
}
/** Cancel while it learns (nothing is saved), or closing what it said went wrong. */
function hfvLearnCancel() {
  const was = hfvLearn;
  hfvDone();
  if (was && was.phase !== "error") invoke("voice_enroll_cancel").catch(() => {});
  renderMain();
}
function hfvDone() {
  clearInterval(hfvTick);
  hfvLearn = null;
}
/** Forget my voice: the print goes, and hands-free writes down whoever it hears again. */
function hfvForget() {
  invoke("voice_forget").then(() => {
    (state.settings.voice ||= {}).enrolled = false;
    toast("Forgot your voice");
    renderMain();
  }, (e) => toast(`Couldn't forget your voice: ${e}`));
}

/** A line from cue-voice enroll (the "voice-enroll" event): {"status": "loading"}, {"status": "room"}, {"status": "talking"}, {"listening": true, "seconds"},
 *  {"level"}, {"enrolled": true}, {"error"}. Its level moves the meter in place (many a second: no redraw). */
function onVoiceEnroll(p) {
  const l = hfvLearn;
  if (!l || !p) return;
  if (p.level != null) {
    l.level = +p.level || 0;
    const bar = document.querySelector("[data-hfv-level]");
    if (bar) bar.style.width = `${hfvPct(l.level)}%`;
    return;
  }
  if (p.error) { clearInterval(hfvTick); hfvLearn = { ...l, phase: "error", error: String(p.error) }; return renderMain(); }
  if (p.listening) {
    l.phase = "listening";
    l.until = Date.now() + (+p.seconds || 8) * 1000;
    clearInterval(hfvTick);
    hfvTick = setInterval(hfvCountdown, 250);
    return renderMain();
  }
  if (["loading", "room", "talking"].includes(p.status) && l.phase !== "listening") { l.phase = p.status; renderMain(); }
}
function hfvCountdown() {
  const l = hfvLearn, left = document.querySelector("[data-hfv-left]");
  if (!l || l.phase !== "listening") return clearInterval(hfvTick);
  if (left) left.textContent = `${hfvLeft(l)} s`;
}

// ---- One voice left out again and again (#2059): cue-voice says {"unheard": true} once it has dropped several seconds of
// one steady voice with none of yours between. It may be you, so a line under the box says so instead of the words just
// going. It stays until words of yours are kept or hands-free ends.
function hfvUnheard() {
  if (!handsFree || handsFree.ro || handsFree.unheard) return;
  handsFree.unheard = true;
  renderMain();
}
/** The line, for box `key`: "" with nothing to say. */
function hfvUnheardHtml(key) {
  if (handsFree?.key !== key || !handsFree.unheard) return "";
  return `<div class="slash-hint hfv-unheard" role="status">Leaving out a voice that doesn't sound like yours. If it's you, <button data-hfv-relearn>learn your voice again</button>.</div>`;
}
/** Its button: Settings → Voice, learning. */
function hfvRelearn() {
  setTab = "voice";
  sheet = "settings";
  hfvLearnStart();
}

// ---- The words you're saying now (#1986). With Only my voice on, words go in the box only once the stretch of talking
// they're from is judged yours, at the pause after it. Till then cue-voice sends them as {"live": words} and they show
// lighter after the box's own. They're kept only on the mic (dictating.live), never in the box's draft, so nothing that
// sends, reads or saves the box ever has them. Judged yours, the checked words go in the box in their place; someone
// else's just go.

/** Words heard and not yet judged ("" once they are). Not while a permission prompt waits for its answer (#1918). */
function hfvLive(words) {
  if (!dictating?.hf || dictating.ask) return;
  dictating.live = String(words).trim();
  hfvLiveDraw(dictating.key, true);
}
/** Box `key`'s live words, laid over it: the box's own words, then the live ones lighter; "" with none. */
function hfvLiveHtml(key) {
  const live = dictating?.key === key && dictating.live;
  if (!live) return "";
  const own = draft(key).text;
  return `<div class="live-words" aria-hidden="true">${esc(own)}${own && !/\s$/.test(own) ? " " : ""}<span>${esc(live)}</span></div>`;
}
/** They changed, or the box did: drawn again in place. `size`: the box's height too. */
function hfvLiveDraw(key, size = false) {
  const el = document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`), wrap = el?.closest(".ta-wrap");
  if (!wrap) return;
  const was = wrap.querySelector(":scope > .live-words"), liveHtml = hfvLiveHtml(key);
  if (!was && !liveHtml) return;
  was?.remove();
  if (liveHtml) wrap.insertAdjacentHTML("beforeend", liveHtml);
  if (size || !liveHtml) grow(el);
  const now = wrap.querySelector(":scope > .live-words");
  if (now) now.scrollTop = now.scrollHeight;   // taller than the box gets: its end, where the new words are
}
