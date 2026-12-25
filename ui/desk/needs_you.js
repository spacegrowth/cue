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
  // An item whose ask is one of the lead's own is that ask's row already.
  const items = groups.asks.filter((i) => !own.has(i.ask?.item_id));
  const rows = [...asks.map((it) => nyAskRow(it, sid)), ...items.map(nyItemRow)];
  if (!rows.length) return "";
  const rowsHtml = rows.join("");
  return `<section class="ny" data-needs-you aria-label="Needs you"><div class="ny-h">Needs you <span class="ny-n">${rows.length}</span></div><div class="ny-rows">${rowsHtml}</div></section>`;
}
/** A row for the lead's ask `it`: its own card (askFoot), keyed apart from the Desk box under the strip, which is held
 *  while the question waits (desk/view.js deskRightChat), so the two never share a draft. */
function nyAskRow(it, sid) {
  const cardHtml = askFoot(it, sid, it.harness || "claude", "ny:" + it.id);
  // An item number in the question's own words opens that item; the choices and the box are as the card draws them.
  const linkedHtml = cardHtml.replace(/(<div class="qtext">)([\s\S]*?)(<\/div>)/g, (_, a, words, z) => a + deskRefs(words, { names: false }) + z);
  return `<div class="ny-r ny-ask dk-ask" data-ny="${esc(it.id)}">${linkedHtml}</div>`;
}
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
  const numHtml = `<a href="#" class="dk-ref dk-inum" data-desk-chk-item="${esc(i.id)}" data-desk-project="${esc(i.project || "")}">#${esc(i.id)}</a>`;
  return `<div class="ny-r ny-item" data-ny="${esc(i.id)}"><p class="ny-t">${numHtml} ${saidHtml}</p><span class="row-btns ny-b">${btnsHtml}</span></div>`;
}
