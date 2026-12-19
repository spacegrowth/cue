// Cue UI desk/notify — "Tell me when it lands" (#1761): an item with an Inbox notice waiting on it (yours, set by Cue
// from your words to the lead or by this toggle, or the lead's INBOX: when) shows a small bell before its title, on
// its row and its page's head (nothing to press there: #865); its page's ⋯ and its row's ⋯ turn it on or off (desk_item_act "notify_on" / "notify_off"); and the lead's chat says once, as one
// line with Undo, each time Cue set one from your words (a decision, act "notify": desk/hub/lead/notify.rs).

const DESK_BELL_PATH = "M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9M13.7 21a2 2 0 0 1-3.4 0";
/** The bell, `px` square. */
const deskBellHtml = (px = 12) => `<svg width="${esc(String(px))}" height="${esc(String(px))}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${DESK_BELL_PATH}"/></svg>`;
/** Whether item `i` has a notice waiting on it: you hear in your Inbox when it lands. */
const deskNotifyOn = (i) => (i?.inbox_when || []).length > 0;
/** Whether item `i` can still take one: not landed, to check, closed or dropped (those have gone, or go at once). */
const deskNotifyCan = (i) => !!i && !["to_check", "done", "dropped"].includes(i.state);
/** The bell on item `i`'s row, beside its title: "" without a notice. */
const deskRowBellHtml = (i) => (deskNotifyOn(i) ? `<span class="dkn-bell" role="img" aria-label="You'll hear in your Inbox when it lands">${deskBellHtml(11)}</span>` : "");
/** Tell me when it lands in item `i`'s ⋯ menus, ticked while on: "" once it can't take one. */
function deskNotifyMi(i) {
  if (!deskNotifyCan(i)) return "";
  const on = deskNotifyOn(i);
  return `<button role="menuitemcheckbox" aria-checked="${esc(String(on))}" class="dk-mi-notify${on ? " on" : ""}" data-desk-act="${on ? "notify_off" : "notify_on"}" data-id="${esc(i.id)}">${deskBellHtml(12)}<span>Tell me when it lands</span></button>`;
}
/** The lines Cue set a notice from your words (decisions, act "notify"), each once in the lead's chat at when it was
 *  set: the bell, what it said ("You'll hear in your Inbox when #12 lands"), the time, and Undo while it can, Undone
 *  after. Items' numbers open them (deskRefs). */
const deskNotifyRows = (d) => (d?.decisions || []).filter((x) => x.act === "notify").map((x) => {
  const at = (x.at || 0) * 1000;
  const undoHtml = x.undo === "can" ? `<button class="btn small dk-ntrow-undo" data-desk-undo="${esc(x.id)}">Undo</button>`
    : x.undo === "undone" ? `<span class="dk-ntrow-done">Undone</span>` : "";
  const wordsHtml = typeof deskRefs === "function" ? deskRefs(esc(x.text)) : esc(x.text);
  return { at, html: keyed(`<div class="dk-ntrow">${deskBellHtml(13)}<span class="dk-ntrow-t">${wordsHtml}</span><span class="dk-ntrow-m"><span class="mg-age">${esc(bgClock(at))}</span>${undoHtml}</span></div>`, `notify:${x.id}`) };
});
