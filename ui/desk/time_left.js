// Cue UI desk — time left (#1748, option A of #1744's "Time left" canvas page; #1756): at the top right of each item
// row in Items (not the session rows) and of the Items card for the whole Desk, how much longer, in plain words on one
// line, always: "15–35 min left" within its usual time, "~15 min left" past it (worked out again from the step it's
// on), "~25 min to installed" after its DONE; "All in by 5:40pm" for the Desk.
// Cue works each one out from how long the same steps took on items finished lately (desk/hub/core/time_left.rs) and
// sends it as end times in its Desk's `left`; this counts down to them. When one runs out Cue sends it again, worked
// out afresh. Kept moving by tickAges (window.js) through deskTlTick, with no redraw of the list.
// Loaded after desk/progress.js (index.html, mini.html).

const DESK_TL_MIN = 60000;
/** "51m", "2h 15m". */
const deskTlDur = (m) => (m < 60 ? `${m}m` : `${Math.floor(m / 60)}h${m % 60 ? ` ${m % 60}m` : ""}`);
/** Minutes as words: "15 min", "2h 15m". */
const deskTlSay = (m) => (m < 60 ? `${m} min` : deskTlDur(m));
/** Rounded outward so a range never claims too much: by 1 under 10 minutes, 5 under an hour, then 15. */
const deskTlRound = (m, up) => { const s = m < 10 ? 1 : m < 60 ? 5 : 15; return (up ? Math.ceil(m / s) : Math.floor(m / s)) * s; };
/** Minutes from now to `at` (ms), never under 1: one still going is never said to be done. */
const deskTlTo = (at) => Math.max(1, Math.round((at - now()) / DESK_TL_MIN));

/** Item `i`'s estimate as Cue sent it, or null when there's none (waiting on you, queued, paused, ready to check). */
const deskTlOf = (i) => (i ? deskOf(i.project)?.left?.[i.id] || null : null);

/** What's left of item `i` for its corner, or null: { look: "left" | "after", big, small, end (ms) }. Shown on items
 *  at work, landing and waiting to install. */
function deskTimeLeft(i) {
  const l = deskTlOf(i), lane = i && deskLane(i);
  if (!l) return null;
  if (lane === "landing" || lane === "install") {
    const at = l.at || l.hi_at || 0;
    return at ? { look: "after", big: `~${deskTlSay(deskTlTo(at))}`, small: "to installed", end: at } : null;
  }
  if (i.state !== "working" || deskFinishing(i)) return null;
  if (l.look === "range") {
    const a = deskTlRound(Math.max(0, (l.lo_at - now()) / DESK_TL_MIN), false), b = Math.max(1, deskTlRound((l.hi_at - now()) / DESK_TL_MIN, true));
    const words = a < 1 || a >= b ? `up to ${deskTlSay(b)}` : b < 60 ? `${a}–${b} min` : `${deskTlSay(a)}–${deskTlSay(b)}`;
    return { look: "left", big: words, small: "left", end: l.hi_at };
  }
  return l.at ? { look: "left", big: `~${deskTlSay(deskTlTo(l.at))}`, small: "left", end: l.at } : null;
}

/** Its one line, for a row's top right corner (HTML inside the corner). */
const deskTlInnerHtml = (t) => `<b>${esc(t.big)}</b><span> ${esc(t.small)}</span>`;
/** The corner on item `i`'s row in Items, or "" when nothing is said. Ticks on its own (deskTlTick). */
function deskTlRowHtml(i) {
  const t = deskTimeLeft(i);
  return t ? `<span class="dkn-tl ${esc(t.look)}" data-tl-item="${esc(i.id)}" data-tl-project="${esc(i.project)}">${deskTlInnerHtml(t)}</span>` : "";
}

/** The Desk's line at the top right of Items: "All in by ~5:40pm", or "" with nothing under way. */
function deskTlDeskWords(project) {
  const ends = (deskOf(project)?.items || []).map((i) => deskTimeLeft(i)?.end || 0).filter(Boolean);
  return ends.length ? `All in by ~${clockAt(Math.max(...ends))}` : "";
}
/** The line, or nothing at all with nothing under way (estimates come with Cue's state, which draws the list again). */
function deskTlDeskHtml(project) {
  const w = deskTlDeskWords(project);
  return w ? `<span class="dkn-tl-all" data-tl-desk="${esc(project)}">${esc(w)}</span>` : "";
}

/** Called by tickAges: the corners and the Desk's line say what's left now, with no redraw of the list. */
function deskTlTick() {
  document.querySelectorAll("[data-tl-item]").forEach((el) => {
    const t = deskTimeLeft(deskItem(el.dataset.tlProject, el.dataset.tlItem));
    if (!t) return;
    const cls = `dkn-tl ${t.look}`, html = deskTlInnerHtml(t);
    if (el.className !== cls) el.className = cls;
    if (el.innerHTML !== html) el.innerHTML = html;
  });
  document.querySelectorAll("[data-tl-desk]").forEach((el) => {
    const w = deskTlDeskWords(el.dataset.tlDesk);
    if (el.textContent !== w) el.textContent = w;
    el.hidden = !w;
  });
}
