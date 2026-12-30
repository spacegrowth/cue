// Cue UI box — a chat's end: whether you're reading at it, and keeping it there. One test for every chat (the pane,
// the Desk's, the mini window's), where each wrote its own "within 24px of the
// bottom" (docs/refactor-plan.md, Phase 3).

/** Whether `el` is scrolled to its end, give or take `px` (24 by default): you're reading the newest. False for none. */
const boxAtEnd = (el, px = 24) => !!el && boxScrollHeight(el) - el.scrollTop - el.clientHeight < px;
/** `el`'s scroll height without a glide's transform (#2081): while it glides (boxGlide) its rows' transform adds to its
 *  scroll height, so it's the height measured as the glide began, and what its last row's end has moved since in its
 *  layout (which a transform doesn't move). */
function boxScrollHeight(el) {
  const g = el._glide, l = el.lastElementChild;
  return g && l ? g.h + (l.offsetTop + l.offsetHeight - g.end) : el.scrollHeight;
}
/** `el` scrolled to its end by code, not you (`_pinTop`, `_pinAt` say where and when, so the scroll events of it can be
 *  told from yours). Unless `settle` is false, again on the next frame and after 250ms, while it's still there (what's
 *  below loading late, a picture or a table, would leave the end just out of view). `el`. */
function boxStickToEnd(el, settle = true) {
  if (!el) return el;
  // A fold opening or closing in it (#1757): its button kept where it was, whenever the draw that would pin it comes.
  if (boxHolding(el)) { boxHold.put(); return el; }
  const pin = () => boxPin(el);
  pin();
  if (settle) {
    const again = () => { if (el.isConnected && !boxHolding(el) && (el.scrollTop === el._pinTop || boxAtEnd(el))) pin(); };
    requestAnimationFrame(again);
    setTimeout(again, 250);
  }
  return el;
}

// ---------- a chat at its end glides to its new end (#2081) ----------
// Put at its end at once, it jumped by what came in (20 to 140 px in one frame for each step, paragraph or reply). Now
// its scrollTop still goes to the end at once (so where it is, and "you scrolled up", read as before), and its rows on
// screen are moved back by a transform to where they were and glide from there to their place: on the compositor, so
// a draw that holds the page for a few frames doesn't stall it. A new pin while it glides starts from where they are
// seen then. The first pin of a chat just drawn (opened, switched to) and reduced motion: at once, no glide.
/** Chat `el` put at its end, gliding there when it was on screen already. */
function boxPin(el) {
  // Gliding to the end it still has (nothing came in or grew since, the view the same height): it goes on as it is.
  if (el._glide && boxSameEnd(el, el._glide)) { el._pinAt = Date.now(); el._wasEnd = true; return; }
  // From where it was seen as the draw began (boxDrawStart), once: not where the draw cut its scroll short meanwhile.
  const was = el._drawTop ?? el.scrollTop, g = el._glide, seen = boxSeenRows(el, was), atEnd = el._drawEnd ?? boxEndAfterScroll(el);
  el._drawTop = el._drawEnd = null;
  boxGlideStop(el);   // measured without the glide's transform
  el.scrollTop = el.scrollHeight;
  const moved = el.scrollTop - was;
  el._pinTop = el.scrollTop;
  el._pinAt = Date.now();
  el._wasEnd = true;
  // Scrolled away from its end, more than a screen up (reading back, a picture in it pressed): put back at its end at
  // once, as before #2081. A glide is for a chat at its end following what comes in; from there, every row on screen
  // was moved a screen's way and still gliding when you scrolled again (a scroll then landed off by the glide's way).
  const away = !atEnd && Math.abs(moved) > el.clientHeight;
  if (el._shown && !away && !cmoStill()) boxGlide(el, seen ? boxRowMoves(el, seen) : moved, moved ? null : g);
  // Shown once a frame has painted it: pins until then (the draws that open it) don't glide.
  else if (el._shown == null) { el._shown = false; requestAnimationFrame(() => requestAnimationFrame(() => { el._shown = true; })); }
  el._lay = boxLayout(el);   // what's seen now: a pin again before it's drawn (the same draw's size change) glides from here
}
/** A window draw begins (app/render.js renderMain): each chat's scroll as it's seen now, which a pin in the draw glides
 *  from. Mid-draw the browser can cut a chat's scroll short (its box drawn anew, short for a moment; a turn's steps
 *  taken out at its end), and a pin measuring from there glided the rows back by that much: a glide of nothing, or a
 *  jump the glide didn't cover (#2081). boxDrawEnd: the draw is over. */
function boxDrawStart() { for (const c of boxFollowed) { c._drawTop = c.scrollTop; c._drawEnd = boxEndAfterScroll(c); c._drawAt = c.getBoundingClientRect().top; c._lay = boxLayout(c); } }
// Each row glides from where it was seen (#2081): moved all alike by how far the scroll went, the rows below where the
// chat grew (your message, the status line), already in place, were pushed down that far in one frame and glided back.
// So where each row near the view is in the chat's layout is noted as a draw begins and after each change of size
// (boxLayout), and a pin moves each row back by its own way: where it was seen less where it is now.
const boxRowShift = (r) => new DOMMatrixReadOnly(getComputedStyle(r).transform).m42 || 0;
/** Chat `c`'s rows near its view: where each is in its layout (px from its content's top, a glide's transform left
 *  out) and how far a glide showed it from there, by element and by key. */
function boxLayout(c) {
  const box = c.getBoundingClientRect().top, g = c._glide, byEl = new Map(), byKey = new Map();
  for (let r = c.lastElementChild; r; r = r.previousElementSibling) {
    const b = r.getBoundingClientRect(), shift = g?.rows.includes(r) ? boxRowShift(r) : 0, top = b.top - shift - box + c.scrollTop;
    if (top + b.height < c.scrollTop - 2 * c.clientHeight) break;
    const e = { top, shift };
    byEl.set(r, e);
    if (r.dataset.key) byKey.set(r.dataset.key, e);
  }
  return { byEl, byKey };
}
/** Where each row of chat `c` was seen (px below its top), its scroll then `was`: by its place noted in its layout
 *  (boxLayout; a row drawn anew under the same key, by its key) and where its glide shows it now. A new row: none. */
function boxSeenRows(c, was) {
  const lay = c._lay, out = new Map(), g = c._glide;
  if (!lay) return null;
  for (const r of c.children) {
    const same = lay.byEl.get(r), e = same || (r.dataset.key ? lay.byKey.get(r.dataset.key) : null);
    if (e) out.set(r, e.top - was + (same ? (g?.rows.includes(r) ? boxRowShift(r) : 0) : e.shift));
  }
  return out;
}
/** Each row of chat `c` on screen (now, or where it was seen: `seen`) and how far it's to glide from (px, down). */
function boxRowMoves(c, seen) {
  const box = c.getBoundingClientRect().top, h = c.clientHeight, out = new Map();
  for (const [r, was] of seen) {
    if (!r.isConnected) continue;
    const b = r.getBoundingClientRect(), now = b.top - box;
    if ((now < h && now + b.height > 0) || (was < h && was + b.height > 0)) out.set(r, was - now);
  }
  return out;
}
function boxDrawEnd() { for (const c of boxFollowed) c._drawTop = c._drawAt = c._drawEnd = null; }
/** Where `el` in chat `c` was seen as the draw began (px from the window's top), measured mid-draw: by its place in the
 *  chat's content, which the draw hasn't moved yet, from the chat's scroll and place then (boxDrawStart). */
function boxSeenTop(c, el) {
  const now = el.getBoundingClientRect().top, box = c.getBoundingClientRect().top;
  return c._drawAt == null ? now : now - box + c.scrollTop - (c._drawTop ?? c.scrollTop) + c._drawAt;
}
/** How far chat `c`'s glide shows `el` (in it) from its place now (px, down). */
function boxGlideShift(c, el) {
  if (!c._glide) return 0;
  let r = el;
  while (r && r.parentElement !== c) r = r.parentElement;
  return r ? new DOMMatrixReadOnly(getComputedStyle(r).transform).m42 || 0 : 0;
}
/** Chat `el`'s glide stopped where it is: how far its rows were still from their place (px, down). */
function boxGlideStop(el) {
  const g = el._glide;
  if (!g) return 0;
  el._glide = null;
  const row = g.rows.find((r) => r.isConnected);
  const off = row ? new DOMMatrixReadOnly(getComputedStyle(row).transform).m42 || 0 : 0;
  for (const a of g.anims) a.cancel();
  return off;
}
/** Chat `el`'s rows on screen moved down by `from` px (up when below 0), all alike, or each by its own way (`from`: a
 *  Map, row → px; boxRowMoves), and gliding to their place. `was`: the glide this one takes over from, the end unmoved
 *  (its time left, not a new glide's). */
function boxGlide(el, from, was) {
  if (typeof from === "number" && Math.abs(from) < 1) return;
  const t = cmoTime();
  // A long way: from a screen away. The screen as it was seen (`_seenH`, before a card or strip under it took room,
  // #2081): every row on it then glides, none jumps.
  const lim = Math.max(el.clientHeight, el._seenH || 0), clamp = (d) => Math.max(-lim, Math.min(lim, d));
  const moves = typeof from === "number" ? boxGlideRows(el, clamp(from)) : from;
  const ms = was ? Math.max(t.quick, was.ms - (performance.now() - was.at)) : t.slow;
  const rows = [...moves.keys()].filter((r) => Math.abs(moves.get(r)) >= 1);
  if (!rows.length) return;
  const h = el.scrollHeight, last = el.lastElementChild;
  const anims = rows.map((r) => r.animate({ transform: [`translateY(${clamp(moves.get(r))}px)`, "translateY(0)"] }, { duration: ms, easing: t.ease }));
  const g = (el._glide = { rows, anims, h, ms, at: performance.now(), last, end: last.offsetTop + last.offsetHeight, ch: el.clientHeight });
  // Ended, or cancelled by anything but boxGlideStop (a row taken out mid-glide): the chat is not gliding any more.
  const over = () => { if (el._glide === g) el._glide = null; };
  anims[0].finished.then(over, over);
}
/** Chat `el`'s rows seen at some point of a glide of them all by `from` px, from the last up (between the view's top
 *  less the way, and its bottom): row → `from`. */
function boxGlideRows(el, from) {
  const view = el.getBoundingClientRect(), out = new Map();
  for (let r = el.lastElementChild; r; r = r.previousElementSibling) {
    const b = r.getBoundingClientRect();
    if (!b.height) continue;
    if (b.bottom < view.top - Math.max(0, from)) break;
    if (b.top <= view.bottom - Math.min(0, from)) out.set(r, from);
  }
  return out;
}
/** Chat `el` ends where it did as glide `g` began, and is still where that put it: its last row the same, ending at
 *  the same place in its layout (a transform doesn't move that), the view as tall. Read without stopping the glide. */
function boxSameEnd(el, g) {
  const l = el.lastElementChild;
  return !!l && l === g.last && l.offsetTop + l.offsetHeight === g.end && el.clientHeight === g.ch && el.scrollTop === el._pinTop;
}

// ---------- a fold opening in a chat keeps your place (#1757) ----------
// A reply's "Full reply" (and any fold drawn with data-ask-open in a chat) opens under its button. A chat at its end
// follows what grows at its end (below, #795), and each view's draw pins a chat that was at its end, so opening the last
// reply's fold scrolled to the end of the full reply and its short lines went up out of sight. Opening or closing one,
// its button is put back where it was on screen for a moment while the draw and what lays out after it settle, and the
// chat stops counting as at its end unless it still is; opened, it then comes up into view (boxFoldReveal, #1793).
// Held from the click on, not only after its draw: a draw can be held back a moment (app/render.js renderMain waits out a press), and the late one pinned the chat to its end (#1771).
const BOX_HOLD_MS = 1500;
/** The fold being kept in place now: its key, where its button was, until when, and `put` to put it back. */
let boxHold = null;
/** The fold's button in the window now (in a chat), or null. */
const boxHoldButton = (h) => [...document.querySelectorAll("[data-ask-open]")].find((x) => x.dataset.askOpen === h.key && x.closest(BOX_CHATS)) || null;
/** Chat `c` holds the fold being kept in place, while that lasts. */
const boxHolding = (c) => !!boxHold && Date.now() < boxHold.until && !!c && boxHoldButton(boxHold)?.closest(BOX_CHATS) === c;
/** Fold button `btn` (its data-ask-open key) is about to open or close: kept where it is now from here on, and the
 *  function that puts it back, run after the draw too; null when it isn't in a chat. */
function boxFoldHold(btn) {
  if (!btn.closest(BOX_CHATS)) return null;
  boxGlideStop(btn.closest(BOX_CHATS));   // its button where it is, not where a glide shows it (#2081)
  const hold = boxHold = { key: btn.dataset.askOpen, top: btn.getBoundingClientRect().top, until: Date.now() + BOX_HOLD_MS, was: btn.getAttribute("aria-expanded") };
  hold.put = () => boxFoldPut(hold);
  return () => { hold.put(); requestAnimationFrame(hold.put); };
}
/** Fold `hold`'s button put back where it is to be on screen (by the chat's layout, not where its glide shows it). */
function boxFoldPut(hold) {
  if (boxHold !== hold) return;
  const b = boxHoldButton(hold), c = b?.closest(BOX_CHATS);
  if (!c) return;
  let d = b.getBoundingClientRect().top - boxGlideShift(c, b) - hold.top;
  const moved = !hold.done && b.getAttribute("aria-expanded") !== hold.was, open = moved && b.getAttribute("aria-expanded") === "true";
  if (open) d += boxFoldReveal(c, b, d);   // one scroll: back where it was and up into view at once
  if (Math.abs(d) >= 1) c.scrollTop += d;
  if (moved) boxFoldMoved(c, b, hold, open);
  c._pinTop = null;
  c._wasEnd = boxAtEnd(c);
  if (c._wasEnd) c._endTop = c.scrollTop;
  // The Desk's lead chat pins itself on its next draw while it's at its newest (desk/view.js): not any more.
  else if (c.matches(".dk-chat") && typeof deskChatEnd !== "undefined") deskChatEnd = false;
}
/** The fold (button `b` in chat `c`) just drawn opened or closed: its one move (#2081), from where its button was. Opened,
 *  its text fades in, and a reply running past the bottom glides up into view (boxFoldReveal); closed at the chat's
 *  end, the browser stops the chat short and what's above glides down that far. From there the hold keeps it. */
function boxFoldMoved(c, b, hold, open) {
  hold.done = true;
  const still = cmoStill();
  if (open && !still) { const full = b.closest(".rf")?.querySelector(".rf-full"); if (full) cmoFade(full); }
  const by = hold.top - b.getBoundingClientRect().top;   // up into view (above 0), or down where the chat stopped short
  if (Math.abs(by) < 1) return;
  hold.top -= by;
  if (!still) boxGlide(c, by);
}
/** How far an opened fold's reply (button `b`, in chat `c`) that runs past the chat's bottom is to come up into view
 *  (#1793), once the chat is scrolled `by` px: by what's below the bottom, but no further than the reply's top reaching
 *  the chat's top, so its short lines stay in sight. 0 for a reply that already fits; the browser stops it at the
 *  chat's end. */
function boxFoldReveal(c, b, by = 0) {
  const reply = b.closest(".cv-agent") || b.closest(".rf") || b, r = reply.getBoundingClientRect(), box = c.getBoundingClientRect();
  const top = box.top + c.clientTop + by, below = r.bottom - (top + c.clientHeight), room = r.top - top;
  return below > 0 && room > 0 ? Math.min(below, room) : 0;
}

// ---------- a chat at its end follows what comes in after it's drawn (#795) ----------
// Each view places its chat as it draws it (app/render.js, desk/view.js deskSettle, mini.js). What lays
// out after that (a reply growing in place, a picture loading, a question card taking the box's place and shrinking the
// chat) moved nothing, so the newest lines slid under the edge. Here, for every chat in the window: whether it was at
// its end is noted as it scrolls and after each change of size, and when its size or its content's changes, measured
// once laid out, a chat that was at its end is put back there. Scrolled up to read, it's left where it is.
const BOX_CHATS = "[data-chat], .dk-chat, [data-thread-for]";
/** The chats followed now. */
const boxFollowed = new Set();
const boxFollowSizes = typeof ResizeObserver === "function" ? new ResizeObserver((entries) => {
  const chats = new Set(entries.map((e) => (e.target._follows ? e.target : e.target.parentElement)).filter((c) => c?._follows && c.isConnected));
  for (const c of chats) {
    // A fold just opened or closed in it (#1757): its button stays where it was, not the chat's end.
    if (boxHolding(c)) { boxHold.put(); continue; }
    // Gliding: what grew is measured with the glide stopped (boxPin), which goes on from where it is.
    if (c._wasEnd && (c._glide ? !boxSameEnd(c, c._glide) : !boxAtEnd(c, 2))) boxPin(c);
    c._wasEnd = boxAtEnd(c);
    if (c._wasEnd) c._endTop = c.scrollTop;
    c._seenH = c.clientHeight;
    c._lay = boxLayout(c);   // as it is seen now: what grows next glides from here
  }
}) : null;
/** Chat `c` followed: its own size and each of its rows'. */
function boxFollow(c) {
  c._follows = true;
  c._wasEnd = boxAtEnd(c);
  if (c._wasEnd) c._endTop = c.scrollTop;
  c._seenH = c.clientHeight;
  boxFollowed.add(c);
  boxFollowSizes.observe(c, { box: "border-box" });
  for (const row of c.children) boxFollowSizes.observe(row, { box: "border-box" });
}
function boxUnfollow(c) {
  c._follows = false;
  boxFollowed.delete(c);
  boxFollowSizes.unobserve(c);
  for (const row of c.children) boxFollowSizes.unobserve(row);
}
if (boxFollowSizes) {
  // Chats drawn (each view's draw has placed them by now: this runs after it), rows coming and going in them, chats gone.
  new MutationObserver((records) => {
    for (const r of records) {
      if (!r.target._follows) continue;
      for (const n of r.addedNodes) if (n.nodeType === 1) boxFollowSizes.observe(n, { box: "border-box" });
      for (const n of r.removedNodes) if (n.nodeType === 1) boxFollowSizes.unobserve(n);
    }
    for (const c of boxFollowed) if (!c.isConnected) boxUnfollow(c);
    for (const c of document.querySelectorAll(BOX_CHATS)) if (!c._follows) boxFollow(c);
  }).observe(document.documentElement, { childList: true, subtree: true });
  // Scrolled (by you, or by a view placing it): where it is now.
  document.addEventListener("scroll", (e) => { const c = e.target; if (!c?._follows) return; c._wasEnd = boxEndAfterScroll(c); if (c._wasEnd) c._endTop = c.scrollTop; }, true);
  // A wheel, touch, key or click of yours in a chat (its scroll bar too): what scrolls it next is you.
  for (const type of ["wheel", "touchmove", "pointerdown", "keydown"]) document.addEventListener(type, (e) => { const c = e.target?.closest?.(BOX_CHATS); if (c) c._youAt = Date.now(); }, { capture: true, passive: true });
}
/** Whether chat `c`, just scrolled, counts as at its end, so what comes in keeps it there (#855). Where it is now, except
 *  for the scroll of Cue putting it at its end: its event comes a frame later, and by then the box under the chat may
 *  have grown a line or a reply come in, so it was measured short of the end and the chat stopped following, its last
 *  lines left under the box. Still where Cue put it, with no wheel, touch, key or click of yours since: at its end. */
function boxEndAfterScroll(c) {
  // …or where it last was at its end, scrolled there by anyone (#1147): a scroll's event can come after what's below
  // grew (WebKit), and it hasn't moved since, so it's still the end it was, the growth to follow.
  if (c._wasEnd && (c.scrollTop === c._pinTop || c.scrollTop === c._endTop) && Date.now() - (c._youAt || 0) > 1000) return true;
  return boxAtEnd(c);
}

// ---------- what you're reading: Cue's notifications skip it, and take back what's about a chat you open (#799) ----------
let chatsOpenSent = null;
/** The chats on screen in Cue's window: [session, scrolled to its newest], one per session. The Active pane's
 *  ("m|<sid>"; a history or rewind view isn't the newest), and the Desk's: its lead chat (keyed by
 *  project: the Desk's lead) and an item's (keyed by the session holding it). */
function chatsOnScreen() {
  const at = new Map();
  for (const el of document.querySelectorAll("[data-chat-for], .dk-chat[data-desk-chat]")) {
    if (!el.isConnected || !el.getClientRects().length) continue;
    let sid = null;
    if (el.dataset.chatFor != null) sid = /^m\|(.+)$/.exec(el.dataset.chatFor)?.[1] || null;
    else {
      const key = el.dataset.deskChat, d = (state.desk?.projects || []).find((p) => p.project === key);
      sid = d ? d.lead?.sid || null : key;
    }
    if (sid) at.set(sid, at.get(sid) || boxAtEnd(el));
  }
  return [...at];
}
/** Tells Cue what's on screen when it changes: the open chats and whether Cue's window is in front of you. */
function chatsOpenTell() {
  const front = document.hasFocus() && document.visibilityState === "visible";
  const chats = chatsOnScreen(), key = JSON.stringify([chats, front]);
  if (key === chatsOpenSent) return;
  chatsOpenSent = key;
  invoke("chats_open", { chats, front }).catch(() => { chatsOpenSent = null; });
}
/** Cue's window only (the mini window says its own, mini_reading): on focus, scrolling and every second (a chat
 *  opened or redrawn). */
function chatsOpenStart() {
  let soon = 0;
  const tell = () => { clearTimeout(soon); soon = setTimeout(chatsOpenTell, 120); };
  addEventListener("focus", tell);
  addEventListener("blur", tell);
  document.addEventListener("visibilitychange", tell);
  document.addEventListener("scroll", tell, true);
  setInterval(chatsOpenTell, 1000);
  tell();
}
