// Cue UI desk — time left (#1748, option A of #1744's "Time left" canvas page): at the top right of each item row in
// Items, of each working session's row on the left, and of the Items card for the whole Desk, how long is left, in plain
// words. Worked out here from the step times Cue already keeps (progress.js deskProgStamps) and #1743's measurements
// of about 450 items: no tokens, never a session's or the lead's guess.
//   at work: that kind's usual range less the time so far ("15–35 min" over "left"); past its top, amber "Running long"
//            over "past 51m";
//   after its DONE: a countdown to installed from the usual time through landing and install ("~25 min" over "to
//            installed");
//   the Desk: "All in by 5:40pm" (when the slowest item with a range ends) and the ones running long ("#3 long").
// Kept moving by tickAges (window.js) through deskTlTick: the words change each minute with no redraw of the list.
// Loaded after desk/progress.js (index.html, mini.html).

/** How long an item of each kind takes from picked up to its DONE (minutes), from #1743: [fastest usual, slowest usual]. */
const DESK_TL_WORK = { bug: [9, 42], feature: [16, 51], task: [12, 135], mock: [4, 10] };
/** After its DONE: on main in 1–3 minutes, then installed 18–34 minutes later (30 usual); [usual, slowest]. */
const DESK_TL_AFTER = [2 + 30, 3 + 34];
const DESK_TL_MIN = 60000;

/** Item `i`'s kind for its range: mocks (a title starting "Mocks"/"Designs"), else bug, feature or task. */
const deskTlKind = (i) => (/^\s*(mocks?|designs?)\b/i.test(i?.title || "") ? "mock" : DESK_TL_WORK[i?.kind] ? i.kind : "task");
/** "51m", "2h 15m". */
const deskTlDur = (m) => (m < 60 ? `${m}m` : `${Math.floor(m / 60)}h${m % 60 ? ` ${m % 60}m` : ""}`);
/** When its current round of work began (ms): picked up, or building again after it was sent back (steps.rs stamp). */
const deskTlWorkFrom = (i) => { const st = deskProgStamps(i); return (i.backs?.length ? st[1] : st[0] || st[1]) || deskMs(i.created) || 0; };
/** When it said DONE (ms): its Commit step's stamp, else when its finishing step began. */
const deskTlDoneAt = (i) => deskProgStamps(i)[3] || i.finish?.at || 0;

/** What's left of item `i`, or null when nothing is said (waiting on you, queued, paused, ready to check):
 *  { look: "left" | "long" | "after", big, small, end (ms, the end of its range; 0 when running long) }. */
function deskTimeLeft(i) {
  if (!i) return null;
  const lane = deskLane(i);
  if (lane === "landing" || lane === "install") {
    const from = deskTlDoneAt(i);
    if (!from) return null;
    const gone = (now() - from) / DESK_TL_MIN, [usual, top] = DESK_TL_AFTER;
    if (gone > top) return { look: "long", big: "Running long", small: `past ${deskTlDur(top)}`, end: 0 };
    const left = Math.max(1, Math.round(usual - gone));
    return { look: "after", big: `~${left} min`, small: "to installed", end: now() + left * DESK_TL_MIN };
  }
  if (i.state !== "working" || deskFinishing(i)) return null;
  const from = deskTlWorkFrom(i);
  if (!from) return null;
  const gone = (now() - from) / DESK_TL_MIN, [lo, hi] = DESK_TL_WORK[deskTlKind(i)];
  if (gone >= hi) return { look: "long", big: "Running long", small: `past ${deskTlDur(hi)}`, end: 0 };
  // Rounded to 5 minutes (to 1 under 10), the low end down and the high end up, so the range never claims too much.
  const to5 = (m, up) => (m < 10 ? (up ? Math.ceil(m) : Math.floor(m)) : (up ? Math.ceil(m / 5) : Math.floor(m / 5)) * 5);
  const a = to5(Math.max(0, lo - gone), false), b = Math.max(1, to5(hi - gone, true));
  return { look: "left", big: a < 1 || a >= b ? `up to ${b} min` : `${a}–${b} min`, small: "left", end: now() + (hi - gone) * DESK_TL_MIN };
}

/** Its two lines, for a row's top right corner (HTML inside the corner). */
const deskTlInnerHtml = (t) => `<b>${esc(t.big)}</b><span>${esc(t.small)}</span>`;
/** The corner on item `i`'s row in Items, or "" when nothing is said. Ticks on its own (deskTlTick). */
function deskTlRowHtml(i) {
  const t = deskTimeLeft(i);
  return t ? `<span class="dkn-tl ${esc(t.look)}" data-tl-item="${esc(i.id)}" data-tl-project="${esc(i.project)}">${deskTlInnerHtml(t)}</span>` : "";
}

/** The Desk's line at the top right of Items: "All in by 5:40pm · #3 long", or "" with nothing under way. */
function deskTlDeskWords(project) {
  const d = deskOf(project);
  if (!d) return "";
  const ts = (d.items || []).map((i) => [i, deskTimeLeft(i)]).filter(([, t]) => t);
  if (!ts.length) return "";
  const end = Math.max(0, ...ts.map(([, t]) => t.end)), long = ts.filter(([, t]) => t.look === "long").map(([i]) => `#${i.id}`);
  const longWords = long.length ? `${long.join(", ")} ${end ? "long" : "running long"}` : "";
  return [end ? `All in by ~${clockAt(end)}` : "", longWords].filter(Boolean).join(" · ");
}
function deskTlDeskHtml(project) {
  const w = deskTlDeskWords(project);
  return `<span class="dkn-tl-all" data-tl-desk="${esc(project)}"${w ? "" : " hidden"}>${esc(w)}</span>`;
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
