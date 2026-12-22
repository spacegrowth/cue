// Cue UI — the box at the top of Items (#1872, option A of #1871): it searches the Desk's lists as you type, and
// adds only when nothing matches ("+ Add '…' as an item", Enter) or on ⌘Enter. Esc clears it.

/** What's typed in project `project`'s box (lead.js deskQaKeys), trimmed: the Items list's search. */
const deskFindQ = (project = deskSelection()) => String(draft(deskQaKeys(project).line).text || "").trim();
/** Set while project's Items list draws with a search (deskFindDraw): deskOf (desk.js) hands that project only the
 *  items in `ids`. { project, ids, q }, or null. */
let deskFindOn = null;
/** Where an item stands, in the words you'd search for. */
const DESK_FIND_STATE = { you: "waiting on you asking you", work: "working in progress", idle: "working stalled", q: "up next queued", done: "done finished", held: "parked", stop: "stopped paused needs resume", fin: "finishing landing install" };
/** Everything item `i`'s row says, lower case: its number and kind, title, its words, where it stands, the session
 *  holding it, and the machine it runs on ("This Mac" for this one). */
function deskFindHay(i) {
  const m = deskMachOf(i);
  let st = "";
  try { st = deskB2Status(i)[0].replace(/<[^>]*>/g, " "); } catch { /* its state's words below still say it */ }
  return [deskNum(i), `#${i.id}`, i.alias ? `#${i.alias}` : "", i.kind, i.title, i.words, i.see, i.done_when,
    String(i.state || "").replace(/_/g, " "), DESK_FIND_STATE[deskStateOf(i)], st, deskHolderOf(i), i.crew,
    m ? `${m.shown} ${m.name}` : "This Mac"].filter(Boolean).join(" ").toLowerCase();
}
/** Item `i` matches search `q` when every word of it is somewhere in what its row says. */
const deskFindHit = (i, q) => { const h = deskFindHay(i); return q.toLowerCase().split(/\s+/).every((w) => h.includes(w)); };
/** Project's Items list as `draw` makes it, showing only the items that match what's in its box. Done items older
 *  than today don't count: the list doesn't show them. */
function deskFindDrawHtml(project, draw) {
  const q = deskFindQ(project);
  if (!q) return draw();
  const shown = deskOf(project).items.filter((i) => i.state !== "done" || deskDoneToday(i));
  // An item's number ("#1872", "1872") finds that item alone, not those that say they wait for it.
  const num = q.replace(/^#/, "").toLowerCase(), byNum = shown.filter((i) => [i.id, i.alias].some((x) => x && String(x).toLowerCase() === num));
  const ids = new Set((byNum.length ? byNum : shown.filter((i) => deskFindHit(i, q))).map((i) => i.id));
  deskFindOn = { project, ids, q };
  try { return draw(); } finally { deskFindOn = null; }
}
/** Under the Items line while you search: how many match and what Enter does; when none does, the row that adds
 *  what you typed, picked already (Enter). "" with nothing typed, and on a closed Desk `d` (it has no box). */
function deskFindHeadHtml(d) {
  const f = deskFindOn;
  if (!f || d?.closed) return "";
  const plusHtml = `<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="M8 3v10M3 8h10"/></svg>`;
  if (!f.ids.size) return `<button class="dk-find-add" data-desk-find-add="1"><span class="dk-find-pl">${plusHtml}</span><span class="dk-find-w">Add “${esc(f.q)}” as an item</span><kbd>↩</kbd></button>`;
  return `<div class="dk-find-hint">${f.ids.size} ${f.ids.size === 1 ? "item matches" : "items match"} · <b>↩</b> opens the first · <b>⌘↩</b> adds “${esc(f.q)}” as an item · <b>esc</b> clears</div>`;
}
/** The card's words when nothing in it is left to show: while searching, that nothing here matches. */
const deskFindEmptyHtml = (text) => `<div class="dk-empty">${deskFindOn ? `Nothing here matches “${esc(deskFindOn.q)}”.` : esc(text)}</div>`;
/** Keys in the box: Enter opens the first item that matches, or adds when none does; ⌘Enter always adds; Esc clears
 *  what you typed and the whole list comes back. True when it took the key. */
function deskFindKey(e) {
  const q = deskFindQ();
  if (e.key === "Enter") {
    const first = q && !e.metaKey ? document.querySelector(".dk-board .dkn-items [data-desk-item]") : null;
    if (first) first.click();
    else deskQaAdd();
    return true;
  }
  if (e.key === "Escape" && q && !e.metaKey && !e.ctrlKey && !e.altKey) {
    draft(deskQaKeys().line).text = "";
    saveDrafts();
    const el = deskQaEl("line");
    if (el) el.value = "";
    renderMain();
    deskQaFocusEl("line");
    return true;
  }
  return false;
}

deskClicks({ deskFindAdd: () => deskQaAdd() });
