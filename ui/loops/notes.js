/** Loops: what the Loops view shares about a loop: a moment past in words, its four rules, a round's cost, and its
 *  notes (each with Edit and ×, a box to add or edit one). Loaded after loops/form.js (index.html, mini.html). */

const LP_MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** A day as the block says it: "Nov 3". */
const lpDay = (ms) => { const t = new Date(ms); return `${LP_MONTHS[t.getMonth()]} ${t.getDate()}`; };
/** A moment past, as a person would say it: "today 14:10", "last night 02:00", "yesterday 02:00", "Nov 3 02:00";
 *  `bare`: the day alone ("today", "last night", "Nov 3"). */
function lpPast(ms, bare = false) {
  const t = new Date(ms), n = new Date(now()), hm = lpHhmm(t.getHours() * 60 + t.getMinutes());
  const day = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(n) - day(t)) / 86400000);
  const words = days === 0 && t.getHours() < 6 && n.getHours() >= 6 ? "last night" : days === 0 ? "today" : days === 1 ? "yesterday" : lpDay(ms);
  return bare ? words : `${words} ${hm}`;
}
/** The four rules: [key, label, text]. Its own words when you gave them; else what its goal, "done when" and settings
 *  already say (scope, check, on green, which decisions wait for you). */
function lpRulesOf(l, r, own = true) {
  const x = l || r, cmd = x.check_cmd ? `\`${x.check_cmd}\`` : "its check";
  const where = (x.scope || []).length ? x.scope.map((s) => `\`${s}\``).join(", ") : "its folder";
  const alone = `Edit ${where}, run ${cmd}${x.on_green === "commit" ? ", commit on its branch" : ""}`;
  const asks = { every: "Every decision before it acts", none: "Nothing: it decides and logs it; Cue still stops before a push or a deploy" }[x.decide]
    || `Anything one-way: a push, a deploy, deleting data, a file outside ${where}`;
  return [["goal", "The job", x.goal || ""], ["done_when", "Done well when", x.done_when || ""], ["alone", "May do alone", (own && x.alone) || alone], ["asks", "Asks you first", (own && x.asks) || asks]];
}
/** The most characters a note keeps (src-tauri/src/ipc/loops.rs, db NOTE_MAX): each goes to its lead every run. */
const LP_NOTE_MAX = 300;
/** A round's work time and spend, once Cue keeps them (books 1): "8m working · $0.70"; "" on an older run. */
const lpRdCost = (r, rd) => ((r.books || 0) >= 1 ? [`${lpDur(rd.work_ms || 0)} working`, (rd.usd || 0) + (rd.review_usd || 0) ? lpUsd((rd.usd || 0) + (rd.review_usd || 0)) : ""].filter(Boolean).join(" · ") : "");
/** The note being edited or added: { loop, id ("" for a new one), text }, or null. */
let lpNoteEdit = null;
/** A note's who and when: "you · Nov 2", "it learned · this run", "it learned · Nov 3 run". */
function lpNoteFrom(r, n) {
  if (n.by !== "lead") return `you · ${lpDay(n.at_ms)}`;
  return `it learned · ${n.run_id === r.id ? "this run" : `${lpDay((loopRuns || []).find((x) => x.id === n.run_id)?.created_ms || n.at_ms)} run`}`;
}
/** A note's words, "new" before one it learned this run. */
const lpNoteWords = (r, n) => `${n.by === "lead" && n.run_id === r.id ? `<span class="lb-new">new</span>` : ""}<q>${crewCode(n.text)}</q>`;
/** The box for a note being added or edited (Enter or Save keeps it, Esc or Cancel leaves it). */
const lpNoteBox = () => `<div class="lb-note edit"><input class="lp-f lb-in" data-lp-note-text="1" maxlength="${LP_NOTE_MAX}" value="${esc(lpNoteEdit.text)}" placeholder="What every run should keep in mind" aria-label="Note" autocomplete="off"/>`
  + `<button class="btn small primary" data-lp-note-save>Save</button><button class="btn small" data-lp-note-cancel>Cancel</button></div>`;
/** A note on The loop page: whole, who and when, Edit and ×; edited, its box. */
function lpPageNote(l, r, n) {
  if (lpNoteEdit?.loop === l.id && lpNoteEdit.id === n.id) return lpNoteBox();
  return `<div class="lb-note lpg-note" data-key="lb-note:${esc(n.id)}"><span class="lb-nt">${lpNoteWords(r, n)} <span class="lb-from">${esc(lpNoteFrom(r, n))}</span></span>`
    + `<button class="mt-lk" data-lp-note="${esc(`${l.id}|${n.id}`)}">Edit</button><button class="lb-x" data-lp-note-del="${esc(`${l.id}|${n.id}`)}" aria-label="Remove">×</button></div>`;
}
/** The note being edited or added, kept (or a new one); empty words keep nothing. */
async function lpNoteSave() {
  const e = lpNoteEdit;
  if (!e?.text.trim()) return;
  try {
    await invoke("loop_note", { loopId: e.loop, id: e.id || null, text: e.text.trim() });
    if (lpNoteEdit === e) lpNoteEdit = null;
  } catch (x) { toast(`Couldn't keep it: ${x}`); }
  loopsRead();
}
