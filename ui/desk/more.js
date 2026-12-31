// Cue UI Desk — an item's ⋯ menu (#669): its button and menu, a row's choices in the item list (#839), and Drop this
// item in it (#847). Out of desk/page.js, which draws what goes in the page's own menu (deskMoreItems).

/** A row's ⋯ in the item list (#839, as asked): only Start now, Pause or Resume, Park, Start on a parked one, and
 *  Drop; the page's other choices (Put it before…, the install ones) stay on its page. Start now on every item nobody
 *  is at work on yet (new or queued, whatever it waits for), and to wake one whose session stopped mid-turn; Pause and
 *  Park on every item not done or parked, whatever its state (#982, #1727); Drop on any item not done. "" for a done one. */
function deskRowMoreItems(i) {
  if (i.state === "done" || i.state === "dropped") return "";
  // A row at work has Open, Tell me when it's done, Open its chat and Park (#2089, desk/tell_when.js).
  if (deskTellAtWork(i)) return deskTellRowMenu(i);
  const m = (act, label) => `<button role="menuitem" data-desk-act="${act}" data-id="${esc(i.id)}"><span>${esc(label)}</span></button>`;
  const start = i.state === "held" ? m("start_now", "Start")
    : i.state === "new" || i.state === "queued" ? m("start_now", "Start now")
    : deskCanRestart(i) && !i.paused ? m("start_now", "Start now") : "";
  return start + deskNotifyMi(i) + deskPauseParkMi(i) + deskDropMi(i);
}
/** Drop this item as a choice in an item's ⋯ (#847): two presses, as the button was; the first arms it ("Drop it",
 *  in red) and leaves the menu open (act.js deskAct). */
function deskDropMi(i) {
  const armed = deskDropArm === i.id;
  return `<button role="menuitem" class="dk-mi-drop${armed ? " armed" : ""}" data-desk-act="drop" data-id="${esc(i.id)}"><span>${armed ? "Drop it" : "Drop this item"}</span></button>`;
}
/** Whether `at` names an item's ⋯ menu: its page's ("more") or its row's in the item list ("rmore", #839); its way
 *  to land's menu ("way", #954) stays and shuts as those do. */
const deskMoreAt = (at) => at === "more" || at === "rmore" || at === "way";
/** An item's ⋯ button and, open, its menu of `items` (#669): placed as Give to…'s is (lead.js deskGivePlace), shut by
 *  Esc, a click outside it or any of its choices. "" with nothing in it. `at` "rmore" is a row's in the item list
 *  (#839): the quiet round ⋯, shown as you point at the row (desk-c.css). On a closed Desk (#1144) only Drop this item
 *  stays in it, so an item there can still be dropped from its page or its row. */
function deskMore(i, items, at = "more") {
  if (items && deskClosed(i.project)) items = items.includes('data-desk-act="drop"') ? deskDropMi(i) : "";
  if (!items) return "";
  const open = deskGiveFor?.id === i.id && deskGiveFor.at === at;
  if (open) queueMicrotask(deskGivePlace);
  const menu = open ? `<span class="dk-givemenu dk-moremenu" role="menu">${items}</span>` : "";
  const row = at === "rmore";
  const btn = row
    ? `<button class="dk-more-btn dkn-rmore" data-desk-more="${esc(i.id)}" data-at="rmore" aria-label="More" aria-haspopup="menu" aria-expanded="${open}"><svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg></button>`
    : `<button class="dk-more-btn dk-more" data-desk-more="${esc(i.id)}" aria-label="More" aria-haspopup="menu" aria-expanded="${open}"><svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg></button>`;
  return `<span class="dk-givewrap dk-morewrap${row ? " dkn-rwrap" : ""}">${btn}${menu}</span>`;
}
