// Cue UI — Cue's hand-off of a session, as a band across its chat (#1132), the Desk lead's hand-off band's look
// (desk/earlier.js deskEarlierBand): Cue asked it for a hand-off note ("Hand off: write a short note…",
// hub/hand_off_note.rs), why, and where the work went: the fresh session it goes on in (or will, for work it holds).
// Never your bubble. What it says comes from the hub's hand-off record
// (state.skill_handoffs: next, ahead, note) and the message's own words (the note's file), so any window drawing
// Cue's state can say the same. Loaded after chat/render.js (index.html, mini.html).

/** How near the hand-off record's sent time Cue's ask is, to be that hand-off's (an older ask has no record left). */
const HOFF_BAND_NEAR = 10 * 60000;
/** Why Cue asked, by who asked ahead (hub/hand_off_note.rs AHEAD_*: 0 asked now, 1 you, 2 the session's own "Hand off if
 *  I don't come back", 3 Settings, 4 the Desk's rule, 5 the Desk's context mark or a failed compact). */
const HOFF_BAND_WHY = ["you asked for it", "you asked ahead of its cache running out", "its cache ran out", "its cache ran out", "its cache ran out", "its context grew too big"];

/** Whether session `sid` holds an open Desk item (as its holder, or its crew's lead). */
function hoffBandHolds(sid) {
  return (state.desk?.projects || []).some((d) => (d.items || []).some((i) => !["done", "dropped"].includes(i.state) && i.holder && (i.holder.lead_sid || i.holder.sid) === sid));
}

/** The band for message `e` of session `s`'s chat when it's Cue's hand-off ask, else "". */
function handoffBandHtml(s, e) {
  if (!s || e?.role !== "you" || chatFrom(e) !== "cue" || !/^Hand off: write a short note so a fresh session can carry on/.test(e.text || "")) return "";
  const sid = s.session_id, name = nameOf(sid, s.project) || "this session";
  const rec = state.skill_handoffs?.[sid];
  const ho = rec && Math.abs((rec.sent_ms || 0) - e.at_ms) < HOFF_BAND_NEAR ? rec : null;
  // The note: where Cue saw it written, else the file the ask named.
  const note = ho?.note || /Put it in (\S+) at the project root/.exec(e.text)?.[1] || "";
  const next = ho?.next ? sessionOf(ho.next) : null;
  const to = ho?.next ? nameOf(ho.next, next?.project || s.project) || "a fresh session" : "";
  const why = ho ? HOFF_BAND_WHY[ho.ahead] || HOFF_BAND_WHY[2] : "";
  const hm = typeof deskEarlierHm === "function" ? deskEarlierHm(e.at_ms) : "";
  // Only a real hand-off gets the band: one that went on in a fresh session, or is on its way to one for work it holds.
  // Any other (an older ask Cue has no record of, a note for a session holding nothing) stays Cue's line.
  if (!to && !(ho && hoffBandHolds(sid))) return "";
  const [a, where] = to ? [`Handed off from ${name} to ${to}`, `the work goes on in ${to}`]
    : [`Handing ${name} off to a fresh session`, "a fresh session takes its work once the note is written"];
  const b = [hm, `Cue did it${why ? `: ${why}` : ""}`, where].filter(Boolean).join(" · ");
  const btn = note ? `<button class="dk-hoff-note" data-act="hoff-note" data-note="${esc(note)}" data-sid="${esc(sid)}">Hand-off note</button>` : "";
  return `<div class="dk-hoff hoff-sess" data-key="hoff:${esc(sid)}:${e.at_ms}"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 12h13"/><path d="m13 7 5 5-5 5"/><path d="M20 5v14"/></svg><div class="dk-hoff-w"><div class="dk-hoff-a">${esc(a)}</div><div class="dk-hoff-b">${esc(b)}</div></div>${btn}</div>`;
}
