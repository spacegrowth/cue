// Cue UI desk/tell_when — Tell me when these are done, from the Items list (#2089, option D of #2085). A row at work
// has its ⋯ as you point at it or move to it with the keys (desk-c.css .dkn-rwrap), and its menu reads Open, Tell me
// when it's done ⌘D, Open its chat, then Pause, Park and Drop as before; the second and third say they join the others, a watched one reads Stop
// telling me about this one. ⌘D on the row does the same without the menu. Each joins #2084's set
// (desk/hub/lead/desk_tell_pick.rs, desk_item_act "tell_done_on" / "tell_done_off"): a watched row carries a tiny
// tada after its number, and one small sign by the Items header counts finished of all ("1 of 3", a dot while one
// needs you); a click on it lists them with Stop telling me ("tell_done_stop"). A set made by words to the lead, or
// the whole Desk, shows the same. No hover text, no stripes.

const DESK_TADA_PATHS = '<path d="M5.8 11.3 2 22l10.7-3.79"/><path d="M4 3h.01"/><path d="M22 8h.01"/><path d="M15 2h.01"/><path d="M22 20h.01"/><path d="m22 2-2.24.75a2.9 2.9 0 0 0-1.96 3.12c.1.86-.57 1.63-1.45 1.63h-.38c-.86 0-1.6.6-1.76 1.44L14 10"/><path d="m22 13-.82-.33c-.86-.34-1.82.2-1.98 1.11-.11.7-.72 1.22-1.43 1.22H17"/><path d="m11 2 .33.82c.34.86-.2 1.82-1.11 1.98C9.52 4.9 9 5.52 9 6.23V7"/>';
/** The tada, `px` square; `fill` fills its cone. */
const deskTadaHtml = (px, fill = true) => `<svg width="${esc(String(px))}" height="${esc(String(px))}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${DESK_TADA_PATHS}<path d="M11 13c1.93 1.93 2.83 4.17 2 5-.83.83-3.07-.07-5-2-1.93-1.93-2.83-4.17-2-5 .83-.83 3.07.07 5 2Z"${fill ? ' fill="currentColor"' : ""}/></svg>`;

/** Desk `d`'s Tell me's that are on (#2084), each { id, whole, items, done, of, asks }. */
const deskTellsOf = (d) => d?.tell_done || [];
/** Whether item `i` is in a set of its Desk's you named or picked. */
const deskTellNamed = (i) => !!i && deskTellsOf(deskOf(i.project)).some((w) => !w.whole && (w.items || []).includes(i.id));
/** Whether item `i` is watched: in a set, or one the whole Desk's Tell me waits on. */
const deskTellOn = (i) => !!i && deskTellsOf(deskOf(i.project)).some((w) => (w.items || []).includes(i.id));
/** Whether item `i` can go in a set: it still has something to run (as the hub's desk_tell_pick takes it). */
const deskTellCan = (i) => !!i && !["to_check", "done", "dropped", "held"].includes(i.state) && !deskClosed(i.project);
/** The tiny tada after a watched row's number; "" for one not watched. */
const deskTellMarkHtml = (i) => (deskTellOn(i) ? `<span class="dkn-tada" role="img" aria-label="Telling you when it's done">${deskTadaHtml(11)}</span>` : "");

/** Whether item `i` is being worked on, its session going: a paused one, or one whose session stopped mid-turn, keeps
 *  its ⋯ as it was (Resume, Start now). */
const deskTellAtWork = (i) => i?.state === "working" && !i.paused && !deskCanRestart(i);

/** How many the picked set has besides item `i`: the one it would join (the last you named or picked). */
function deskTellJoins(i) {
  const sets = deskTellsOf(deskOf(i.project)).filter((w) => !w.whole);
  const last = sets.reduce((a, w) => (!a || w.at > a.at ? w : a), null);
  return last ? (last.items || []).filter((x) => x !== i.id).length : 0;
}

/** A row at work's ⋯ menu (#2089): Open, Tell me when it's done ⌘D (Stop telling me about this one once on), Open its
 *  chat, then Pause, Park and Drop as before. "" for a row not at work: its ⋯ keeps its own (page.js deskRowMoreItems). */
function deskTellRowMenu(i) {
  if (!deskTellAtWork(i)) return "";
  const icHtml = (pathsHtml) => `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${pathsHtml}</svg>`;
  // Only the whole Desk's waits on it: off turns that off, and says so.
  const on = deskTellOn(i), whole = on && !deskTellNamed(i), n = on ? 0 : deskTellJoins(i);
  const word = whole ? "Stop telling me when the Desk is done" : on ? "Stop telling me about this one" : "Tell me when it's done";
  const sid = deskHolderSid(i);
  const chatHtml = sid && sessionOf(sid) ? `<button role="menuitem" class="dk-mi-ic" data-desk-tell-go="chat" data-sid="${esc(sid)}">${icHtml('<path d="M4 5h16v11H9l-5 4z"/>')}<span>Open its chat</span></button>` : "";
  // Pause, Park and Drop as the row had them (#982, #1727, #847), under a line.
  const mHtml = (pathHtml) => (act, label) => `<button role="menuitem" class="dk-mi-ic" data-desk-act="${esc(act)}" data-id="${esc(i.id)}">${icHtml(pathHtml)}<span>${esc(label)}</span></button>`;
  const parkHtml = deskPauseMi(i, mHtml('<path d="M9 6v12M15 6v12"/>')) + deskParkMi(i, mHtml('<circle cx="12" cy="12" r="8" stroke-dasharray="3 2.6"/>')) + deskDropMi(i);
  return `<button role="menuitem" class="dk-mi-ic" data-desk-tell-go="item" data-id="${esc(i.id)}">${icHtml('<path d="M5 5h9l5 5v9H5z"/><path d="M14 5v5h5"/>')}<span>Open</span></button>`
    + `<button role="menuitemcheckbox" aria-checked="${esc(String(on))}" class="dk-mi-ic dk-mi-tell${on ? " on" : ""}" data-desk-act="${on ? "tell_done_off" : "tell_done_on"}" data-id="${esc(i.id)}">${deskTadaHtml(15, on)}<span>${esc(word)}</span><kbd class="dk-mi-k">⌘D</kbd></button>`
    + (n ? `<div class="dk-mi-note">Joins the other ${esc(String(n))}</div>` : "")
    + chatHtml + (parkHtml ? `<div class="dk-mi-sep" role="separator"></div>${parkHtml}` : "");
}

/** The Tell me the sign shows for Desk `d`: the whole Desk's when it's on, else the sets together. Null with none. */
function deskTellSum(d) {
  const ws = deskTellsOf(d);
  if (!ws.length) return null;
  const whole = ws.find((w) => w.whole), use = whole ? [whole] : ws;
  const items = [...new Set(use.flatMap((w) => w.items || []))];
  return { whole: !!whole, items, done: use.reduce((n, w) => n + (w.done || 0), 0), of: use.reduce((n, w) => n + (w.of || 0), 0), asks: use.some((w) => w.asks) };
}

/** Whether the sign's list is open, by Desk. */
let deskTellListFor = "";
/** The small sign by the Items header (#2089): the tada and "1 of 3", a dot while one needs you; open, the list of
 *  them with Stop telling me. "" with nothing watched. */
function deskTellSignHtml(d) {
  const s = deskTellSum(d);
  if (!s || d.closed) return "";
  const open = deskTellListFor === d.project;
  const say = `Telling you when ${s.whole ? "the Desk is" : "these are"} done: ${s.done} of ${s.of}${s.asks ? ", one needs you" : ""}. Show them`;
  const btnHtml = `<button class="dkn-tsign${s.asks ? " asks" : ""}" data-desk-tell-sign="${esc(d.project)}" aria-label="${esc(say)}" aria-expanded="${esc(String(open))}">${deskTadaHtml(13)}<span>${esc(String(s.done))} of ${esc(String(s.of))}</span>${s.asks ? '<i class="dkn-tdot" aria-hidden="true"></i>' : ""}</button>`;
  return `<span class="dkn-twrap">${btnHtml}${open ? deskTellListHtml(d, s) : ""}</span>`;
}
/** The sign's list: each item (a click opens it), then Stop telling me, which turns every one on the Desk off. */
function deskTellListHtml(d, s) {
  const rowHtml = (id) => {
    const it = deskItem(d.project, id);
    const st = !it || ["to_check", "done"].includes(it.state) ? "done" : deskStateOf(it) === "you" ? "needs you" : "";
    return `<button role="menuitem" class="dkn-trow" data-desk-tell-go="item" data-id="${esc(id)}"><span class="dkn-id">#${esc(id)}</span><span class="dkn-tt2">${esc(it?.title || "")}</span>${st ? `<em>${esc(st)}</em>` : ""}</button>`;
  };
  const head = s.whole ? "When the Desk is done" : `When ${s.of === 1 ? "this is" : `these ${s.of} are`} done`;
  return `<div class="dk-givemenu dkn-tlist" role="menu" aria-label="${esc(head)}"><div class="dk-mi-note dkn-thead">${esc(head)}</div>${s.items.map(rowHtml).join("")}<div class="dk-mi-sep" role="separator"></div><button role="menuitem" class="dkn-tstop" data-desk-act="tell_done_stop" data-id="${esc(s.items[0] || "")}"><span>Stop telling me</span></button></div>`;
}

/** ⌘D on a row of the Items list (#2089): that item in or out of the set, without its menu. The row is the one with
 *  the keys on it, or the one pointed at while nothing is being typed. False when no such row has an item that can be
 *  watched, so ⌘D goes on to the open chat's turn (chat/pane.js watchTurn). */
function deskTellKey() {
  if (view !== "desk") return false;
  const a = document.activeElement, typing = a && (a.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName));
  const sel = ".dkn-items [data-desk-item].dk-it";
  const row = a?.closest?.(sel) || (typing ? null : document.querySelector(`${sel}:hover`));
  const i = row ? deskItem(deskSelection(), row.dataset.deskItem) : null;
  if (!i || (!deskTellCan(i) && !deskTellOn(i))) return false;
  deskAct(i.id, deskTellOn(i) ? "tell_done_off" : "tell_done_on", row);
  return true;
}

deskClicks({
  // The sign by the Items header: its list, open or shut.
  deskTellSign: (el) => { deskTellListFor = deskTellListFor === el.dataset.deskTellSign ? "" : el.dataset.deskTellSign; renderMain(); },
  // Open and Open its chat in a row's menu, and an item in the sign's list: the menu shuts, then it opens.
  deskTellGo: (el) => {
    deskGiveFor = null;
    deskTellListFor = "";
    if (el.dataset.deskTellGo === "chat") return deskOpenChat(el.dataset.sid);
    deskShow({ kind: "item", id: el.dataset.id });
  },
});
