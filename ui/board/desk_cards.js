// Cue UI board/desk_cards — a Desk's work is never on the Board, its lead's included (nor a session running a loop,
// which is the Loops view's): the Desk shows it with its items
// and Activity around it. The Board leaves out every session that works for a Desk (onDeskCard); its Desks drawer
// (beside Starred and Recently answered) lists each Desk, a click opening it; the header's Desk tab counts what waits.

/** Whether session `sid` works for a Desk (its lead or one of its sessions): then it's the Desk's, not the Board's. */
const onDeskCard = (sid) => typeof deskForSession === "function" && !!deskForSession(sid);
/** Whether session `sid` is running a loop now (a run at work, paused or waiting on you): then it's the Loops view's,
 *  not the Board's, until the run ends. */
const loopsOwn = (sid) => typeof loopRuns !== "undefined" && typeof lpLive === "function" && (loopRuns || []).some((r) => r.session_id === sid && (lpLive(r) || (typeof lpNeeds === "function" && lpNeeds(r))));
/** Whether session `sid` is left off the Board: a Desk's, or one running a loop. */
const offBoard = (sid) => onDeskCard(sid) || loopsOwn(sid);
/** Whether session `sid` is a crew member that's a session of its own (a row in a lead's crew, `session` set): its
 *  lead's crew list shows it, never a card of its own on the Board (#1954). What it asks you still shows. */
const crewSession = (sid) => !!sid && (state.sessions || []).some((s) => (s.team || []).some((t) => t.session === sid));
/** Whether session `sid`'s card is left off the Board's Sessions columns: off the Board, or a crew member's. */
const offBoardCard = (sid) => offBoard(sid) || crewSession(sid);

/** What Desk `d` has waiting on you, from `needs` (the Board's asks, needsYou order): `asks`, its sessions' asks
 *  (the lead's too), newest first; `items`, its items that ask you something with no ask of theirs among those, then
 *  those to check; `n`, all of them; `atWork` and `toCheck`, its counts; `at`, when the newest of them came. */
function deskWaitsOf(d, needs) {
  const asks = needs.filter((i) => i.kind !== "waiting" && deskForSession(i.session_id)?.project === d.project)
    .sort((a, b) => b.created_ms - a.created_ms);
  const g = deskGroups(d.project, deskTaskApprovals(d));
  const askIds = new Set(asks.map((i) => i.id));
  const items = [...g.asks.filter((i) => !askIds.has(i.ask?.item_id)), ...g.check];
  const at = Math.max(0, ...asks.map((i) => i.created_ms || 0), ...items.map((i) => deskMs(i.updated) || 0));
  return { d, asks, items, n: asks.length + items.length, atWork: g.working.length, toCheck: g.check.length, at };
}

/** What waits on you across every Desk (their sessions' asks, the lead's too, and items to answer or check): the
 *  header's Desk tab says it. */
const deskWaitingN = () => (state.desk?.projects || []).reduce((n, d) => n + deskWaitsOf(d, needsYou()).n, 0);

/** The Desks the Board lists: every Desk, or with a project picked in the header, that project's. */
const boardDesks = () => (state.desk?.projects || []).filter((d) => inProj(deskWorkspace(d)) || inProj(d.project));
/** A Desk's line in the Board's Desks drawer: the tray, its name, what waits on you and what's at work, ›. A click
 *  opens the Desk (desk/lead.js [data-desk-hand]), a closed one opened again (#1218). */
function deskLine(d) {
  const w = deskWaitsOf(d, needsYou());
  const counts = [w.n ? `<b>${w.n}</b> waiting on you` : "", w.atWork ? `${w.atWork} at work` : ""].filter(Boolean).join(" · ");
  return `<button class="dkw-line" data-desk-hand="${esc(d.project)}" data-desk-wake>${deskKindIcon("tray")}${nameDot("desk", d.project)}<b class="dkw-nm">${esc(deskName(d))}</b>`
    + `<span class="dkw-line-n">${counts || "nothing at work"}</span><span aria-hidden="true">›</span></button>`;
}
/** When Desk `d` last moved: its newest item change, or its lead's or a session's latest turn. */
const deskTouched = (d) => Math.max(0, ...(d.items || []).map((i) => deskMs(i.updated) || 0),
  ...[d.lead?.sid, ...(d.members || [])].filter(Boolean).map((sid) => sessionOf(sid)?.since_ms || 0));
/** The Board's Desks drawer, under Sessions with Starred and Recently answered: the latest few Desks (drawerRecent),
 *  each a line that opens it. */
function desksDrawer() {
  const desks = boardDesks();
  if (!desks.length) return "";
  if (!drawerOpen("desks")) drawerForget("desks");
  return drawerHtml("desks", "DESKS", String(desks.length), () => {
    const shown = drawerRecent("desks", desks, (d) => d.project, deskTouched);
    return `<div class="dkw-lines">${shown.map(deskLine).join("")}${drawerMore(desks.length - shown.length, "desk", "in Desk")}</div>`;
  });
}
