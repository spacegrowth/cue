// Cue UI desk — where an item stands once its holder's turn ended on it, in one place (#1147): the item's head, its
// row in Items (and the group it sits in, desk/desk.js deskWaits), its holder's row on the left, the line under its
// holder's chat and its Progress row all take their words from deskItemNow, so they never say four different things
// ("Stopped", "Stopped · the Desk lead is on it. Next: it commits", "idle", "Waiting on you for your reply" of one
// item pushed and waiting for your release).
// Loaded after desk/c_item.js (index.html, mini.html); called only as the window draws.
//
// SHORTCUT: no field on the item says it waits on your release; it's read from its holder's last words, as
// desk/hub/stall/stall.rs `waits_line` reads what a turn waits on. Narrow on purpose: only a release that waits on you
// (by your first name too) counts. Move to a flag set by the hub when it sees that wait.

/** What item `i`'s holder itself last said on it, in plain text: its turn's waits line and its newest reply on it, never
 *  your notes or the lead's in `said` (desk/cue_said.js). That reply only while it's the holder's latest: once its
 *  session has said something since, those words are old. */
function deskItemLastWords(i, s) {
  const sid = deskHolderSid(i), name = i?.holder?.name;
  const mine = (i?.said || []).filter((x) => (x.sid ? x.sid === sid : !!name && x.by === name));
  // Sent back since it (#2098): an older round's, never shown as where it stands now.
  const last = i?.answer_due ? null : mine.at(-1), later = last && (s?.thread || []).some((e) => e.role === "agent" && (e.at_ms || 0) > (last.at || 0) + 60000);
  return [i?.waiting || "", last && !later ? last.last || last.text || "" : ""].filter(Boolean).join("\n");
}
/** Its sentences, one by one (a line break ends one too). */
const deskItemSentences = (t) => String(t || "").replace(/[`*]/g, "").split(/(?<=[.!?;])\s+|\n+/).map((x) => x.trim()).filter(Boolean);
/** A sentence that says the work was pushed ("Pushed to main.", "Committed and pushed it to origin"), never one where
 *  it's still to push ("not pushed yet", "once it's pushed") or that's about something else ("pushed back"). */
const deskItemPushedSaid = (x) => /\bpushed\b/i.test(x) && !/\bpushed\s+(back|yet)\b/i.test(x)
  && !/(\b(not|never|before|once|until|after|when|if|to be|will be|needs? to be|ready to be)\b|n't\b)[^.]*\bpushed\b/i.test(x);
/** A sentence that says the work isn't pushed ("I haven't pushed yet", "Not pushed"). */
const deskItemNotPushedSaid = (x) => /(\b(not|never)\b|n't\b)\s+(\w+\s+){0,3}pushed\b|\bpushed\s+yet\b/i.test(x);
/** A sentence that says it waits on your release: "waiting for your release", "your OK to release", "for you to
 *  release", "until you release it", "the release is yours to cut", "Release waits on you". Never someone else's
 *  release ("waiting for Sam's release"), "no release needed", "release notes", "I'll release it", "not waiting for a
 *  release". */
const deskItemReleaseSaid = (x) => {
  // A no just before it ("no release needed", "not waiting for a release"); one further back is about something else
  // ("Pushed, no more work, waiting for your release").
  if (/(\b(no|not|without|never)\b|n't\b)\s+(\w+\s+){0,3}release\b/i.test(x) || /\brelease\s+(notes?|branch|build|mode|candidate)\b/i.test(x)) return false;
  // You by name too: the sessions are told to call you by your first name (Settings' owner.first, src-tauri/src/owner.rs).
  const n = String(state.settings?.owner?.first || "").replace(/[^\p{L}\p{N}'-]/gu, "");
  const your = n ? `(?:your|${n}'s|${n}’s)` : "your", you = n ? `(?:you|${n})` : "you", re = (s) => new RegExp(s, "i");
  return re(`\\b(wait(s|ing)?|held|holding|ready)\\s+(on|for)\\s+${your}\\s+(go-ahead\\s+(to|for)\\s+(the\\s+)?)?release\\b`).test(x)
    || re(`\\b${your}\\s+(ok|okay|approval|say-so|go-ahead)\\s+(to|for)\\s+(the\\s+)?release\\b`).test(x)
    || re(`\\brelease\\s+is\\s+(yours|${n ? `${n}'s|` : ""}up to ${you}|on ${you})\\b`).test(x)
    || re(`\\brelease\\s+(waits|is waiting)\\s+(on|for)\\s+${you}\\b`).test(x)
    || re(`\\b(for|until|once|when)\\s+${you}\\s+(to\\s+)?releases?\\b`).test(x)
    || re(`\\b(on|for)\\s+${you}\\s+to\\s+release\\b`).test(x)
    || re(`\\b(yours|up to ${you})\\s+to\\s+release\\b`).test(x);
};
/** Item `i`'s state when its holder's turn ended on it and the holder sits at its prompt, else null (its holder at work,
 *  or the item not at work: to check, asking you, done, finishing, paused… keep their own words). { short: the head's
 *  words, line: its row's sentence, its Progress row and the line under its holder's chat, sess: its holder's row on
 *  the left, look: "ask" when it waits on you ("amber" when it stopped), you: it waits on you (desk/desk.js deskWaits:
 *  Waiting on you, and every count of what waits on you) }. */
function deskItemNow(i) {
  // Not a crew member's item (its lead's row speaks for it), nor one on a machine that isn't answering (that comes first).
  if (!i || i.state !== "working" || i.holder?.kind === "crew" || deskFinishing(i) || deskClearable(i) || i.remote?.quiet_since > 0) return null;
  const sid = deskHolderSid(i), s = sid && sessionOf(sid);
  // Its holder at work, or asking you something (a permission, a question: its own line says what), or running on.
  if (!s || s.compacting_ms || deskSessWithHelpers(s)[0] !== "idle" || deskSessState(s)[0] === "ask") return null;
  const said = deskItemSentences(deskItemLastWords(i, s)), unpushed = said.some(deskItemNotPushedSaid);
  const pushed = !unpushed && said.some(deskItemPushedSaid), release = !unpushed && said.some(deskItemReleaseSaid);
  const of = (short, line, look = "", you = false) => ({ short, line, sess: line.charAt(0).toLowerCase() + line.slice(1), look, you });
  // Finished as far as its holder goes, out where it should be, and what's left is yours (#1147).
  if (pushed && release) return of("Pushed · waiting for your release", "Pushed · waiting for your release", "ask", true);
  if (release) return of("Waiting for your release", "Waiting for your release", "ask", true);
  if (i.stopped) return of("Stopped", "Stopped · the Desk lead is on it", "amber");
  if (i.waiting) return of("Waiting", `Waits: ${esc(firstLine(i.waiting))}`);
  return null;
}
/** The item session `sid` is on, as its row on the left has it (desk/sessions.js deskSessItem: working first, then
 *  asking you, then the newest), on whichever Desk has it; null when it holds none. */
function deskSessOn(sid) {
  // A Desk's lead: its row, head and chat speak of the Desk it leads, never of an item it holds (#1147).
  if ((state.desk?.projects || []).some((d) => deskLead(d)?.sid === sid)) return null;
  for (const d of state.desk?.projects || []) {
    const i = (d.items || []).some((x) => x.holder?.sid === sid) ? deskSessItem(d, sid) : null;
    if (i) return i;
  }
  return null;
}
/** deskItemNow of the item session `sid` is on (deskSessOn): its head, its row on the left. */
const deskSessNow = (sid) => deskItemNow(deskSessOn(sid));
/** The same for the line under its chat on the Desk: on an item's page, that page's item when `sid` holds it, so the
 *  line under the chat speaks of the item over it; else the item it's on. Null off the Desk (the Board's chats, a
 *  loop's) and for a Desk's lead: those keep their own line. */
function deskSessNowShown(sid) {
  if (typeof view === "undefined" || view !== "desk" || (state.desk?.projects || []).some((d) => deskLead(d)?.sid === sid)) return null;
  const o = typeof deskOpen !== "undefined" && deskOpen?.kind === "item" ? deskItem(deskOpen.project || deskSelection(), deskOpen.id) : null;
  return o && o.holder?.sid === sid ? deskItemNow(o) : deskSessNow(sid);
}
