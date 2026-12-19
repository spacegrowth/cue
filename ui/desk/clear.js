// Cue UI desk/clear — Clear on Ready to check (#1785): "Clear N" at the right of the READY TO CHECK heading closes as
// Looks right every item to check that needs nothing more from you; the hub decides which (desk/hub/core/clear.rs:
// d.clear.ids), and keeps each that asks you something, has options to pick, or holds a plan or decision for you.
// Then a line under the heading says "Cleared 8 · kept 5 that need you · Undo"; Undo puts them all back to check.
// No hover text. Commands: desk_clear_checks, desk_clear_undo.

/** What the last Clear on each Desk did, while its line shows: project -> { ids, kept, at }. */
const deskClearDone = new Map();
/** How long "Cleared N" stays under the heading. */
const DESK_CLEAR_SHOWN_MS = 10 * 60_000;

/** The heading's "Clear N" for Desk `d`: only when something can be cleared, N what it closes. */
function deskClearHtml(d) {
  const n = (d?.clear?.ids || []).length;
  return n && !d.closed ? `<button class="btn small dkn-clear" data-desk-clear="${esc(d.project)}">Clear ${esc(String(n))}</button>` : "";
}

/** The line under the heading after a Clear: "Cleared 8 · kept 5 that need you · Undo". */
function deskClearLineHtml(d) {
  const c = d && deskClearDone.get(d.project);
  if (!c || Date.now() - c.at > DESK_CLEAR_SHOWN_MS) return "";
  const keptHtml = c.kept ? ` · kept ${esc(String(c.kept))} that ${c.kept === 1 ? "needs" : "need"} you` : "";
  return `<div class="dkn-cleared">Cleared ${c.ids.length}${keptHtml} ·<button class="dk-undo-c" data-desk-clear-undo="${esc(d.project)}">Undo</button></div>`;
}

/** Clear on Desk `project`: the hub closes what needs nothing from you, through Looks right's own path. */
async function deskClearGo(project) {
  try {
    const r = await invoke("desk_clear_checks", { project });
    const ids = r?.cleared || [];
    deskClearDone.set(project, { ids, kept: r?.kept || 0, at: Date.now() });
    toast(ids.length ? `Cleared ${ids.length}` : "Nothing to clear");
  } catch (e) { toast(String(e), 5000); }
  renderMain();
}

/** Undo on Clear: each item it closed back to check; nothing in the work changes. */
async function deskClearUndo(project) {
  const c = deskClearDone.get(project);
  if (!c) return;
  try {
    await invoke("desk_clear_undo", { ids: c.ids });
    deskClearDone.delete(project);
    toast("Back to check · nothing in the work changed", 4000);
  } catch (e) { toast(String(e), 5000); }
  renderMain();
}

deskClicks({
  deskClear: (el) => deskClearGo(el.dataset.deskClear),
  deskClearUndo: (el) => deskClearUndo(el.dataset.deskClearUndo),
});
