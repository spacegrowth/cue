/** Loops: a loop's ⋯ menu in its chat header (#1508): what its page offers, by where it stands, and Close (as a Desk is closed: it stops first,
 *  nothing is deleted, it sits under Closed at the bottom of the list), Open again on a closed one, Delete. */
// Loaded after loops/clicks.js (index.html, mini.html).

/** The loop (its list key) whose ⋯ menu is open, or null. */
let lpMoreOpen = null;
/** The loop Close asks about, in a dialog as Close Desk does (Esc no, Enter yes), or null. */
let lpCloseAsk = null;
/** Whether loop `l` is closed. */
const lpIsClosed = (l) => !!l?.closed_ms;

/** A choice in the menu: its data attributes as [[name, value]…] (each the same one the loop's page uses for it), its
 *  words, a quiet line under them ("" none), red for one that throws something away. */
const lpMiHtml = (attrs, label, sub = "", deny = false) => `<button role="menuitem"${deny ? ' class="lpv-mi-deny"' : ""}${attrs.map(([k, v]) => ` ${esc(k)}="${esc(v)}"`).join("")}>${esc(label)}${sub ? `<span>${esc(sub)}</span>` : ""}</button>`;

/** What a loop's ⋯ offers, by where it stands, each doing what the same button on its page does:
 *  running: Pause or Resume, Stop; stopped where Resume goes on: Resume; once it has run: Set aside, Discard (a second
 *  press says what it undoes); a scheduled one: Pause or Resume schedule; then Close or Open again, and Delete (a
 *  second press). */
function lpvMoreItemsHtml(l, r) {
  const act = (a, label, sub = "", deny = false) => lpMiHtml([["data-lp-act", a], ["data-lp-id", r.id]], label, sub, deny);
  const out = [];
  if (r && lpLive(r)) {
    if (r.status === "paused") out.push(act("resume", "Resume"));
    else if (r.status === "working" || r.status === "limited") out.push(act("pause", "Pause"));
    out.push(act("stop", "Stop", "Ends this run now; its changes stay in the folder", true));
  } else if (r && lpvResumable(r)) out.push(act("more", "Resume"));
  if (r && ["green", "stopped"].includes(r.status) && !lpWaitsOnYou(r)) out.push(act("aside", "Set aside", "Its changes stay in the folder"));
  if (r && ["green", "stopped", "aside"].includes(r.status) && !lpDiscardLater(r)) {
    out.push(lpDiscArm === r.id ? act("discard", lpDiscardLabel(r), "", true) : lpMiHtml([["data-lp-disc", r.id]], "Discard", "Undo what it changed in its folder", true));
  }
  if (l?.schedule?.every && !lpIsClosed(l)) out.push(lpMiHtml([["data-lp-sched", l.id]], l.schedule.paused ? "Resume schedule" : "Pause schedule"));
  if (l) out.push(lpIsClosed(l) ? lpMiHtml([["data-lp-reopen", l.id]], "Open again", "It runs on its schedule and Start again")
    : lpMiHtml([["data-lp-close-loop", l.id]], "Close", "It runs no more; kept under Closed in the list"));
  if (l) out.push(lpMiHtml([["data-lp-del", l.id]], lpDelArm === l.id ? "Delete it" : "Delete", lpDelArm === l.id ? "Gone for good: press again" : "", true));
  return out.join("");
}

/** A draft's ⋯ (a chat drafting a loop, `sid`): Not now (off the list) and Delete… (its chat, as a session's Delete…). */
const lpvDraftMoreHtml = (sid) => lpMiHtml([["data-lp-ask-drop", sid]], "Not now", "Off this list; its chat stays")
  + lpMiHtml([["data-delete-ask", sid]], "Delete…", "Its chat, gone for good", true);

/** The ⋯ at the right of a loop's (or draft's, key `ask:<sid>`) chat header, as a session chat's header has it, and its
 *  menu while open. "" with nothing in it. */
function lpvMoreHtml(key, itemsHtml) {
  if (!itemsHtml) return "";
  const open = lpMoreOpen === key;
  return `<span class="more-wrap lpv-more"><button class="btn more-btn" data-lp-more="${esc(key)}" aria-label="More" aria-haspopup="menu" aria-expanded="${open ? "true" : "false"}">⋯</button>${open ? `<div class="more-menu lpv-moremenu" role="menu">${itemsHtml}</div>` : ""}</span>`;
}

/** Close's dialog: what closing does, then Cancel or Close loop. */
function lpCloseDialogHtml() {
  const l = lpCloseAsk && (loopsList || []).find((x) => x.id === lpCloseAsk);
  if (!l) return "";
  const live = (loopRuns || []).some((r) => r.loop_id === l.id && lpLive(r));
  return `<div class="move-scrim"><div class="move-dialog end-dialog" role="alertdialog" aria-labelledby="lpc-title">
    <div class="move-title" id="lpc-title">Close ${esc(lpName(l))}?</div>
    <div class="end-text">${live ? "Its run stops first. " : ""}It runs no more, by its schedule or Start. Nothing is deleted: it stays in Loops under Closed, where you can open it, look through its runs and chat, and open it again.</div>
    <div class="row-btns"><span class="grow"></span><button class="btn" data-lp-close-no>Cancel <kbd>Esc</kbd></button><button class="btn deny" data-lp-close-yes>Close loop <kbd>↵</kbd></button></div>
  </div></div>`;
}

/** Close's dialog answered (yes closes it), or Open again (`open`). */
async function lpCloseLoop(id, open = false) {
  lpCloseAsk = null;
  renderMain();
  if (!id) return;
  try { toast(await invoke("loop_close", { id, open })); }
  catch (x) { toast(`Couldn't ${open ? "open" : "close"} it: ${x}`); }
  loopsRead();
}

// ---------- Close, Open again and Delete… on each row of the list (#1526), as the Desks list has Delete… ----------

/** The loop whose row asks "Delete it?" under it, or null. */
let lpRowDelAsk = null;
/** A loop's own buttons on its row, at the right of its quiet line: Close (Open again once closed) and Delete…. Shown
 *  on the open row, the row under the pointer or keys, and a row asking (styles/loops.css). */
function lpvRowActsHtml(l) {
  const btnHtml = (attr, label, deny = false) => `<button class="lpv-ract${deny ? " deny" : ""}" data-lp-row-act ${esc(attr)}="${esc(l.id)}" aria-label="${esc(label.replace("…", ""))} ${esc(lpName(l))}">${esc(label)}</button>`;
  return `<span class="lpv-racts">${lpIsClosed(l) ? btnHtml("data-lp-reopen", "Open again") : btnHtml("data-lp-row-close", "Close")}${btnHtml("data-lp-row-del", "Delete…", true)}</span>`;
}
/** Delete…'s ask under its row, as the Desks list's: what goes and what stays, then Cancel or Delete loop. */
function lpvRowDelHtml(l) {
  if (lpRowDelAsk !== l.id) return "";
  const live = (loopRuns || []).some((r) => r.loop_id === l.id && lpLive(r));
  return `<div class="set-confirm lpv-rconfirm" role="alertdialog" aria-label="Delete ${esc(lpName(l))}"><div class="end-text">Delete ${esc(lpName(l))} for good? ${live ? "Its run stops first. " : ""}Its past runs stay in the list.</div><div class="row-btns"><span class="grow"></span><button class="btn small" data-lp-row-act data-lp-row-del-no>Cancel</button><button class="btn small deny" data-lp-row-act data-lp-row-del-yes="${esc(l.id)}">Delete loop</button></div></div>`;
}
/** Delete's ask answered: `id` deleted (null: Cancel). A deleted loop that was open leaves the middle empty. */
async function lpRowDelete(id) {
  lpRowDelAsk = null;
  if (id && lpPicked === id) lpPick(null);
  renderMain();
  if (!id) return;
  try { toast(await invoke("loop_delete", { id })); }
  catch (x) { toast(`Couldn't delete it: ${x}`); }
  loopsRead();
}
/** A click on a row's own buttons or its Delete ask: true when it took it. */
function lpRowActClick(on) {
  const close = on("[data-lp-row-close]"), del = on("[data-lp-row-del]"), yes = on("[data-lp-row-del-yes]");
  if (close) { lpRowDelAsk = null; lpCloseAsk = close.dataset.lpRowClose; renderMain(); return true; }
  if (del) { lpRowDelAsk = lpRowDelAsk === del.dataset.lpRowDel ? null : del.dataset.lpRowDel; renderMain(); return true; }
  if (yes) { lpRowDelete(yes.dataset.lpRowDelYes); return true; }
  if (on("[data-lp-row-del-no]")) { lpRowDelete(null); return true; }
  return false;
}

// After clicks.js's own handler (Stop's loop_act, Delete's arm), so the menu shuts or stays as that left it.
document.addEventListener("click", (e) => {
  const on = (sel) => e.target.closest?.(sel);
  if (lpRowActClick(on)) return;
  if (on("[data-lp-close-no]")) return lpCloseLoop(null);
  const yes = on("[data-lp-close-yes]");
  if (yes) return lpCloseLoop(lpCloseAsk);
  const more = on("[data-lp-more]");
  if (more) { lpMoreOpen = lpMoreOpen === more.dataset.lpMore ? null : more.dataset.lpMore; lpDelArm = null; lpDiscArm = null; return renderMain(); }
  // Open again: in the menu, or on This loop's right in place of Start.
  const reopen = on("[data-lp-reopen]");
  if (reopen) { lpMoreOpen = null; return lpCloseLoop(reopen.dataset.lpReopen, true); }
  if (lpMoreOpen === null) return;
  const close = on("[data-lp-close-loop]"), del = on(".lpv-moremenu [data-lp-del]"), disc = on(".lpv-moremenu [data-lp-disc]");
  // Delete's and Discard's first press arms them (their second words, in red) and leaves the menu open; anything else
  // shuts it.
  if ((del && lpDelArm === del.dataset.lpDel) || (disc && lpDiscArm === disc.dataset.lpDisc)) return;
  lpMoreOpen = null;
  if (close) { lpCloseAsk = close.dataset.lpCloseLoop; return renderMain(); }
  if (!on(".lpv-moremenu")) { lpDelArm = null; lpDiscArm = null; }
  renderMain();
});
// Esc shuts the menu; with Close's dialog up, Esc is Cancel and Enter is Close loop.
document.addEventListener("keydown", (e) => {
  if (e.isComposing || (lpCloseAsk === null && lpMoreOpen === null && lpRowDelAsk === null)) return;
  // A row's Delete ask: Esc is Cancel.
  if (lpCloseAsk === null && lpMoreOpen === null) {
    if (e.key === "Escape") { e.preventDefault(); e.stopImmediatePropagation(); lpRowDelete(null); }
    return;
  }
  if (lpCloseAsk !== null && (e.key === "Escape" || e.key === "Enter")) {
    e.preventDefault(); e.stopImmediatePropagation();
    return lpCloseLoop(e.key === "Enter" ? lpCloseAsk : null);
  }
  if (lpMoreOpen !== null && e.key === "Escape") { e.preventDefault(); e.stopImmediatePropagation(); lpMoreOpen = null; lpDelArm = null; renderMain(); }
}, true);
