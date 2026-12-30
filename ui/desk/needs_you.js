// Cue UI desk/needs_you — the Desk lead chat's "Needs you" strip (#1625, option A of the lead-chat mocks): what waits
// on you, fixed just above the box, outside the scrolling chat. A row per thing, each with its own buttons; a row goes
// once it's answered, and with nothing waiting the strip isn't drawn at all. Loaded after desk/b2.js (index.html,
// mini.html); only the lead's chat draws it (desk/view.js deskRightChat).

/** The strip for Desk `d`, or "" when nothing waits on you. Its rows, in order:
 *  - the lead's own open asks (an ASK line's question, a push, release or delete Cue holds for your yes, a permission):
 *    each its ask card as it stood under the chat (chat/pane.js askFoot), so its choices and buttons are the same ones
 *    and answer the same way. Its chat doesn't draw an open ask (chat/render.js asksUp), so it shows here once;
 *  - the Desk's items that wait on you for an answer or a step of yours (list.js deskGroups' `asks`: Asking you, a
 *    pick, a release that's yours), each with its question and the way to answer it. What's ready to check is
 *    Items' own column, not here. */
function deskNeedsYou(d, groups, asks) {
  if (!d || d.closed || deskLeadEnded(d)) return "";
  const sid = deskLead(d)?.sid;
  const own = new Set(asks.map((it) => it.id));
  // An item whose ask is one of the lead's own is that ask's row already. One you dismissed (#2072) isn't drawn: the
  // hub keeps that only while it asks the same thing (desk/hub/core/dismiss.rs).
  const items = groups.asks.filter((i) => !own.has(i.ask?.item_id) && !i.dismissed?.ask);
  const shownAsks = asks.filter((it) => !nyAskDismissed(d, it));
  const rows = [...shownAsks.map((it) => nyAskRow(it, sid, nyAskItem(d, it))), ...items.map(nyItemRow)];
  if (!rows.length) return "";
  const rowsHtml = rows.join("");
  return `<section class="ny" data-needs-you data-arrive="ny" aria-label="Needs you"><div class="ny-h">Needs you <span class="ny-n">${rows.length}</span></div><div class="ny-rows">${rowsHtml}</div></section>`;
}
/** A row for the lead's ask `it`: its own card (askFoot), keyed apart from the Desk box under the strip, which is held
 *  while the question waits (desk/view.js deskRightChat), so the two never share a draft. */
function nyAskRow(it, sid, item) {
  const cardHtml = askFoot(it, sid, it.harness || "claude", "ny:" + it.id);
  // An item number in the question's own words opens that item; the choices and the box are as the card draws them.
  const linkedHtml = cardHtml.replace(/(<div class="qtext">)([\s\S]*?)(<\/div>)/g, (_, a, words, z) => a + deskRefs(words, { names: false }) + z);
  // Dismiss (#2072) only on an ask about an item, kept on that item. The lead's ask about nothing on the Desk has
  // none: its turn waits on the answer, and hidden it would hold the box with nothing to say why.
  const disHtml = item ? `<div class="ny-dis">${nyDismissHtml(item.id)}</div>` : "";
  return `<div class="ny-r ny-ask dk-ask" data-ny="${esc(it.id)}">${linkedHtml}${disHtml}</div>`;
}
/** Dismiss on a row (#2072): hides it, nothing more (desk_item_act "dismiss_ask"). `req`: the open request the row
 *  shows (a crew member's ask the window put on the item), which the hub keys it by while that request is open. */
const nyDismissHtml = (id, req = "") => `<button class="btn small ny-x" data-desk-act="dismiss_ask" data-id="${esc(id)}"${req ? ` data-on="${esc(req)}"` : ""}>Dismiss</button>`;
/** The Desk item the lead's ask `it` is about (its ASK line's `#id`), or null. */
const nyAskItem = (d, it) => {
  const id = it.tool_input?.desk_item;
  return (id && (d.items || []).find((i) => i.id === id)) || null;
};
/** You dismissed the lead's ask `it` (#2072): its item keeps the dismissal while that ask is the one it waits on. */
const nyAskDismissed = (d, it) => nyAskItem(d, it)?.dismissed?.ask?.key === `ask:${it.id}`;
/** A row for item `i` that waits on you: its number and what it asks, then its buttons. A permission its session waits
 *  on: that permission's own buttons (No, Always…, ↪, Allow). Anything else is answered on its page: Open. Its number,
 *  and any item's in its words, is a link to that item's page (lead_lines.js deskRefs, #1991); the rest of its words
 *  stay plain. */
function nyItemRow(i) {
  const req = deskItemRequest(i);
  const now = typeof deskItemNow === "function" ? deskItemNow(i) : null;
  const saidHtml = deskRefs(deskVerbHtml(i) || (now?.you ? esc(now.line) : "") || esc(i.title || ""), { names: false });
  const btnsHtml = req?.kind === "permission" && !inTerminal(req) ? permBtns(req, "No", "small")
    : `<button class="btn small primary" data-desk-chk-item="${esc(i.id)}">Open</button>`;
  // Dismiss after its own buttons (#2072).
  const allHtml = btnsHtml + nyDismissHtml(i.id, i.ask?.item_id || "");
  const numHtml = `<a href="#" class="dk-ref dk-inum" data-desk-chk-item="${esc(i.id)}" data-desk-project="${esc(i.project || "")}">#${esc(i.id)}</a>`;
  return `<div class="ny-r ny-item" data-ny="${esc(i.id)}" data-arrive="ny:${esc(i.id)}"><p class="ny-t">${numHtml} ${saidHtml}</p><span class="row-btns ny-b">${allHtml}</span></div>`;
}
