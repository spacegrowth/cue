// Cue UI desk — where things are (#1625, step 3 of docs/reviews/desk-lead-chat-plan.md, mock A of the lead chat page):
// one quiet line under the Desk lead's chat header, fixed (the chat scrolls under it): the first item at work and the
// step it's on, how many more are at work, landing and ready to check, and the item that comes to you next.
// Taken only from the items' own data, as Items groups them (desk/list.js deskGroups) and as their step strips read
// their steps (desk/progress.js deskProgAt, DESK_PROG_STEPS); never from the lead's words. No time: the steps carry
// when each began, not how long one will take. With nothing at work and nothing waiting it says "Nothing at work",
// so the line keeps its place and the chat under it doesn't move.
// Loaded after desk/progress.js and desk/list.js (index.html, mini.html); drawn by desk/view.js deskRightChat.

/** Item `i`'s step, as its strip says it: "Tests, step 3 of 6", or "starting" before its first step. */
function deskWlStep(i) {
  const at = deskProgAt(i);
  return at < 0 ? "starting" : `${DESK_PROG_STEPS[at]}, step ${at + 1} of ${DESK_PROG_STEPS.length}`;
}
/** What the first item at work says: its title and step; a big feature its pieces ("3 of 5 done"). HTML. */
function deskWlFirst(i) {
  const what = deskFeat(i) ? `${deskFeatDone(i)} of ${i.pieces.length} done` : deskWlStep(i);
  return `<b>${esc(i.title || deskNum(i))}:</b> ${esc(what)}`;
}
/** The line (HTML) from a Desk's Items groups `g` (deskGroups): `<div class="dk-wl">`, its parts joined by " · ".
 *  What asks you isn't on it: Needs you, over the box, lists that. Items waiting only for the install are on main
 *  already, so they're neither landing nor next to check. */
function deskWlHtml(g) {
  const working = g.working, landing = g.landing;
  const parts = [];
  if (working.length) {
    // The one named: the first with steps to show (a feature's pieces are their own items), else the first.
    const first = working.find((i) => !deskFeat(i)) || working[0];
    parts.push(deskWlFirst(first));
    if (working.length > 1) parts.push(`${working.length - 1} more at work`);
  } else parts.push("Nothing at work");
  if (landing.length) parts.push(`${landing.length} landing`);
  if (g.check.length) parts.push(`${g.check.length} ready to check`);
  // The next to come to you: the first in the landing line (it's ready to check once it lands).
  if (landing.length) parts.push(`next to check: ${esc(landing[0].title || deskNum(landing[0]))}`);
  if (!working.length && !landing.length && g.queued.length) parts.push(`${g.queued.length} up next`);
  const on = working.length > 0, partsHtml = parts.join(" · ");
  return `<div class="dk-wl${on ? " on" : ""}" data-desk-where><i class="dk-wl-ring" aria-hidden="true"></i><span class="dk-wl-t">${partsHtml}</span></div>`;
}
/** A last change of item `i`'s session that isn't in the project, and why (#2103): over its bar, in place of "Done:",
 *  while the item is to check or closed; "" when there's none. */
function deskLeftOutLine(i) {
  if (!i?.late?.off || !(deskToCheck(i) || i.state === "done")) return "";
  return `<div class="dk-landok" data-desk-leftout="${esc(i.id)}"><b>Not all in:</b><span> ${esc(i.late.off)}</span></div>`;
}
