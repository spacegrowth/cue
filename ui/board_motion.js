// Cue UI board — its motion and fit: cards that glide where they moved, names fitted to their line, the lists'
// "more below" pills, the header chips, and answered cards folding away.
/** Cards that move between redraws (back into Waiting, into Need to decide, or up to
 *  close a gap) glide from where they were instead of jumping, so you can follow where they went.
 *  Keyed by what they show: an ask or turn by its id, a session card by its session, a Desk row by its item. */
/** The Desk's item rows too (#996): one that changes group (In progress → Waiting on you) glides there, and the rows
 *  it leaves or joins slide to make room. Not a feature's piece (its id is listed on its own too), nor while you drag
 *  the Queue (the drag moves its rows itself). */
const FLIP_SEL = ".board .col:not(.main) .nrow[data-big], .board .col:not(.main) .nrow[data-session], .board .col:not(.main) .working[data-session], body:not(.dk-dragging) .dk-items .dk-it[data-desk-item]:not(.pc)";
const flipKey = (el) => (el.dataset.deskItem ? `d:${el.closest("[data-scroll-key]")?.dataset.scrollKey}:${el.dataset.deskItem}` : el.dataset.big ? `i:${el.dataset.big}` : `s:${el.dataset.session}`);
const COL_SEL = ".board > .col";
const colKey = (el) => "col:" + (el.classList.contains("main") ? "main" : el.classList.contains("rail-col") ? "rail" : el.classList.contains("col-waiting") ? "waiting" : "sessions");
function flipRects() {
  const m = new Map();
  for (const el of document.querySelectorAll(FLIP_SEL)) m.set(flipKey(el), el.getBoundingClientRect());
  for (const el of document.querySelectorAll(COL_SEL)) m.set(colKey(el), el.getBoundingClientRect());
  return m;
}
function flipPlay(from) {
  // Not while the window is hidden (#1505): its page's clock stands still there, so a glide begun then stayed on its
  // first frame, a row drawn back where it was, over the one that came in. Hidden, nobody sees it move anyway.
  if (!from.size || document.visibilityState === "hidden" || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  for (const el of document.querySelectorAll(FLIP_SEL)) {
    const was = from.get(flipKey(el));
    if (!was) continue;
    const now = el.getBoundingClientRect(), dx = was.left - now.left, dy = was.top - now.top;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 340, easing: "cubic-bezier(.2,.8,.2,1)" });
  }
  // Columns glide when the board reflows (a section folds to the rail, or opens back out); a column
  // that just appeared (the rail, or a section re-opened) slides in from the right.
  for (const el of document.querySelectorAll(COL_SEL)) {
    const was = from.get(colKey(el));
    if (!was) { el.animate([{ opacity: 0, transform: "translateX(24px)" }, { opacity: 1, transform: "none" }], { duration: 240, easing: "ease-out" }); continue; }
    const now = el.getBoundingClientRect(), dx = was.left - now.left, dy = was.top - now.top;
    if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
    el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 340, easing: "cubic-bezier(.2,.8,.2,1)" });
  }
}
/** The top bar never pushes Settings off the edge (a usage file adds meters; chips come and go): when it
 *  doesn't fit, it gives up room step by step: the chips' extras ("· oldest 4m"), the meters' bars, the
 *  meters' labels, then the chips' words (the number and dot stay; the tooltip still says what they are), then the
 *  room between the icon buttons and inside the view switch (the icon buttons themselves never shrink: #680). */
const TOP_STEPS = ["tfit1", "tfit2", "tfit3", "tfit4", "tfit5"];
function fitTop() {
  const h = document.querySelector(".app > .top");
  if (!h) return;
  h.classList.remove(...TOP_STEPS);
  // Fits: Settings (the last button) ends inside the bar. Measured by it, so an open drop-down doesn't count.
  const fits = () => !h.lastElementChild || h.lastElementChild.getBoundingClientRect().right <= h.getBoundingClientRect().right + 1;
  for (const step of TOP_STEPS) {
    if (fits()) return;
    h.classList.add(step);
  }
}
/** The chat header's buttons never get cut off and its chips never run into each other: when they don't fit, it
 *  gives up room step by step (short labels, then the agent and model, then the "your turn" pill, then the
 *  "N agents" chip, then the role tag, then the other chips, and the name shortens). The CSS widths can't know how
 *  many buttons and chips a session has. */
const FIT_STEPS = ["fit1", "fit2", "fit3", "fit4", "fit5", "fit6"];
function fitHead() {
  const h = document.querySelector(".ap-head");
  if (!h) return;
  h.classList.remove(...FIT_STEPS);
  // Fits: the last button ends inside the header's right padding.
  const fits = () => {
    const last = [...h.children].filter((k) => k.offsetParent).at(-1);
    return !last || last.getBoundingClientRect().right <= h.getBoundingClientRect().right - parseFloat(getComputedStyle(h).paddingRight) + 1;
  };
  for (const step of FIT_STEPS) {
    if (fits()) return;
    h.classList.add(step);
  }
}

/** A list cut off at the bottom says so, quietly: "3 more" on its last card's bottom edge, counting
 *  the cards not in view below, and a click takes the list to its end. And no card shows half: the list
 *  ends on the last card that fits whole. The lists that scroll in the third column: Sessions, Starred,
 *  Recently answered, Parked (not Waiting and Need to decide: their column scrolls as one, every card in
 *  it, nothing cut short). `trim` re-fits the lists (a redraw, a resize); scrolling only recounts. The
 *  pill shows itself when it appears or its count changes, then fades after a few seconds so a still list
 *  stays clean; scrolling the list (`woke`) brings it back. */
const MORE_LISTS = ".sec-sessions .sec-body, .sec-starred .card.recent, .sec-recent .card.recent, .sec-parked .sec-body";
const moreCards = (sc) => [...sc.children].filter((c) => !c.matches(".col-sub, button"));
// Where a card ends inside its list, by layout (the list is its offsetParent), not by what's on screen:
// cards that moved slide to their new place after a redraw, and mid-slide they're elsewhere.
const cardEnd = (c) => c.offsetTop + c.offsetHeight;
function markMore(trim = true, woke = moreWoke) {
  const lists = [...document.querySelectorAll(MORE_LISTS)].map((sc) => ({ sc, host: sc.closest(".sec") }));
  if (trim) {
    // Lists share their column: trimming one gives the next more room, and a section can spill past
    // the column's bottom. So: from scratch, then a few passes until nothing changes, each list ending
    // on its last whole card above its own edge and the column's (less room for "N more").
    for (const { sc } of lists) sc.style.maxHeight = "";
    for (let pass = 0; pass < 4; pass++) {
      let changed = false;
      for (const { sc, host } of lists) {
        const r = sc.getBoundingClientRect(), colBottom = sc.closest(".col").getBoundingClientRect().bottom;
        if (sc.scrollHeight - sc.clientHeight <= 4 && r.bottom <= colBottom + 1) continue;
        const room = Math.min(r.bottom, colBottom) - r.top;   // the list's own height it can use
        const whole = moreCards(sc).filter((c) => cardEnd(c) - sc.scrollTop <= room + 1).at(-1);
        const h = whole ? cardEnd(whole) - sc.scrollTop + 2 : 0;
        if (h > 40 && (!sc.style.maxHeight || h < parseFloat(sc.style.maxHeight) - 0.5)) { sc.style.maxHeight = `${h}px`; changed = true; }
      }
      if (!changed) break;
    }
  }
  for (const { sc, host } of lists) {
    let pill = host.querySelector(":scope > .more-below");
    const bottom = sc.getBoundingClientRect().bottom;
    const n = sc.scrollHeight - sc.scrollTop - sc.clientHeight > 4 ? moreCards(sc).filter((c) => cardEnd(c) > sc.scrollTop + sc.clientHeight + 1).length : 0;
    // A redraw makes a new pill each time: when it was shown is kept by list, not by element.
    const key = [...host.classList].find((c) => c.startsWith("sec-")) || host.className;
    if (!n) { pill?.remove(); clearTimeout(moreShown.get(key)?.timer); moreShown.delete(key); continue; }
    if (!pill) {
      pill = document.createElement("button");
      pill.className = "more-below";
      host.append(pill);
    }
    pill.list = sc;
    const label = `${n} more ↓`;
    let shown = moreShown.get(key);
    // Scrolled: by you, to somewhere else. A redraw puts the list back where it was, which fires a scroll
    // too; that one isn't a move, or the pill would never fade while sessions work (a redraw a second).
    const moved = woke.has(sc) && Math.abs(sc.scrollTop - (shown?.top ?? sc.scrollTop)) > 1;
    if (!shown || shown.label !== label || moved) {
      clearTimeout(shown?.timer);
      shown = { label, until: Date.now() + MORE_SHOWN_MS, timer: setTimeout(() => markMore(false), MORE_SHOWN_MS + 20) };
      moreShown.set(key, shown);
    }
    shown.top = sc.scrollTop;
    pill.classList.toggle("quiet", Date.now() >= shown.until);
    pill.textContent = label;
    pill.style.top = `${bottom - host.getBoundingClientRect().top - 10}px`;   // on the last card's bottom edge
  }
  woke.clear();
}
// Each list's pill: what it said, until when it shows (then it fades, until the list scrolls or the count
// changes), and where its list was scrolled to when last looked at (`top`).
const MORE_SHOWN_MS = 4000;
const moreShown = new Map();
// Scrolling a list changes what's below it: once a frame at most, for the lists that scrolled (`moreWoke`).
let moreFrame = 0;
const moreWoke = new Set();

// ---------- header chips: what's asking (open the oldest); ← → step through what waits on you, or what asks ----------
/** Each kind's list, what ‹ › and ← → step through: waiting newest first, as the Board's Waiting shows it; asking
 *  oldest first. */
function chipList(kind) {
  const { yours, decide } = groups();
  // The add-on's that wait on you count here too, in among yours by when each came back.
  if (kind === "waiting") return [...yours.map((i) => ({ id: i.id, sid: i.session_id, project: i.project, since: i.created_ms })), ...addOn.waitingChips()].sort((a, b) => b.since - a.since);
  return decide.map((i) => ({ id: i.id, sid: i.session_id, project: i.project, since: i.created_ms }));
}
/** The header's "Asking you" chip, in words only: no numbers in the top bar (#950). What waits on you is listed on
 *  the Board's Waiting and on the Desk. */
function headerChips() {
  const list = chipList("asking");
  if (!list.length) return "";
  // The chip you're stepping through: ‹ Asking you › (← → do the same).
  const at = chipNav === "asking" ? chipAt(list) : -1;
  return at >= 0 && list.length > 1 ? `<span class="hchip nav"><button class="hstep" data-chip-step="asking:-1" aria-label="Previous">‹</button><button class="hnav" data-chip="asking"><span class="hdot ask"></span>Asking you</button><button class="hstep" data-chip-step="asking:1" aria-label="Next">›</button></span>`
    : `<button class="hchip" data-chip="asking"><span class="hdot ask"></span>Asking you</button>`;
}
/** Where the window sits in a chip's list (-1 when it's showing something else): a Desk's session where its Desk
 *  shows it (#492), any other in the Board's Active pane. */
const chipAt = (list) => list.findIndex((x) => (x.shown ? x.shown() : shownWhereItLives(x.sid) ?? (view === "board" && (x.id ? x.id === active?.id : x.sid === active?.sid && !isPending(findItem(active?.id))))));
/** A chip click opens the oldest of its kind; clicking again (or ›, →) steps to the next, ‹ or ← back; both wrap. */
function openFromChip(kind, dir = 1) {
  const list = chipList(kind);
  if (!list.length) return;
  const at = chipAt(list);
  const next = list[at < 0 ? (dir > 0 ? 0 : list.length - 1) : (at + dir + list.length) % list.length];
  chipNav = kind;
  slideDir = dir;
  if (next.open) return next.open();
  openWhereItLives(next.id, next.sid);
}

// ---------- boot ----------
const LINGER_MS = 1500;
/** The one timer for the "✓ answered" cards: set for the soonest one's time up (a timer per card per state
 *  would fold the same card, and draw the window, once for every state that came while it lingered). */
let ghostTimer = 0;
function watchGhosts() {
  clearTimeout(ghostTimer);
  ghostTimer = 0;
  if (!ghosts.size || folding) return;
  const soonest = Math.min(...[...ghosts.values()].map((g) => g.at));
  ghostTimer = setTimeout(leaveGhosts, Math.max(0, soonest + LINGER_MS - Date.now()) + 50);
}
/** A "✓ answered" card's time is up: it fades and folds away, and the cards below close the gap. One fold at a
 *  time: the cards whose time comes meanwhile fold after it. */
function leaveGhosts() {
  ghostTimer = 0;
  if (folding) return;
  const gone = [...ghosts].filter(([, g]) => Date.now() - g.at >= LINGER_MS).map(([id]) => id);
  if (!gone.length) return watchGhosts();
  const finish = () => { folding = false; heldDraw = false; gone.forEach((id) => ghosts.delete(id)); render(); watchGhosts(); };
  const els = gone.map((id) => document.querySelector(`.nrow.ghost[data-detail="${CSS.escape(id)}"]`)).filter(Boolean);
  if (!els.length || matchMedia("(prefers-reduced-motion: reduce)").matches) return finish();
  // Fades out first, then closes up, eating the column's 10px gap too, so nothing below jumps at the end.
  // Redraws wait meanwhile (sessions at work redraw often): one mid-fold would pop the row back.
  folding = true;
  for (const el of els) {
    const cs = getComputedStyle(el), h = `${el.offsetHeight}px`;
    el.style.overflow = "hidden";
    el.animate([
      { height: h, opacity: 0.6, paddingTop: cs.paddingTop, paddingBottom: cs.paddingBottom, marginBottom: "0px", offset: 0 },
      { height: h, opacity: 0, paddingTop: cs.paddingTop, paddingBottom: cs.paddingBottom, marginBottom: "0px", offset: 0.4 },
      { height: "0px", opacity: 0, paddingTop: "0px", paddingBottom: "0px", marginBottom: "-10px", offset: 1 },
    ], { duration: 420, easing: "ease-in-out", fill: "forwards" });
  }
  setTimeout(finish, 430);
}
