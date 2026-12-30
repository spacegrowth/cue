// Cue UI chat — the chat's DOM kept between draws, focus, and the text box's height.
// ---------- the chat's DOM lives on between draws ----------
// renderMain rebuilds the whole window from a string; the chat (the Active pane's `.ap-chat`) is the one
// part that would show it: steps land every half second while a session works, and a rebuilt chat
// flickers, starts every fade-in over, drops your text selection and loses its scroll. So the chat's
// element is kept: while the same chat stays open the window is drawn around it (drawAround, below: it is never
// taken out of the page, #1003), and patchKids brings it up to date by key: a row or step whose key is new goes in
// (in order), one whose HTML changed is updated in place, the rest are left alone. The whole chat is drawn afresh
// only when another chat opens (or the steps feed shrank: the transcript was replaced).
// It used to be lifted out before the window's HTML was set and put back after; WebKit (the app's engine) has no
// moveBefore, so it left the page on every draw: the row under the pointer lost its hover and the buttons shown on
// hover blinked, several times a second while a session worked. The Desk's chats stopped doing that in #624.
const KEEPS_STATE = typeof Element.prototype.moveBefore === "function";
const moveTo = (parent, node, before = null) => (KEEPS_STATE ? parent.moveBefore(node, before) : parent.insertBefore(node, before));
/** A kept element put back into the window just drawn. The fresh parent is styled first: moved into one the engine hasn't
 *  styled yet, the element's running transitions and animations are dropped (a group sliding shut snapped shut, a fade
 *  started over), though moveBefore keeps them otherwise. */
const moveBack = (parent, node, before = null) => {
  if (KEEPS_STATE) getComputedStyle(parent).display;
  moveTo(parent, node, before);
};
/** Each chat drawn afresh gets a new mark (data-chat-keep): a draw that keeps it carries the same one, so drawAround
 *  keeps it; a new mark is a new chat. */
let chatGen = 0;
/** Steps landed in the kept chat at this draw (its pane, for the flick), set by its patch in drawAround. */
let chatLanded = null;
/** Before the window is drawn: where the chat was scrolled (a chat drawn afresh for the same session goes back there). */
function liftChat() {
  chatLanded = null;
  return { top: document.querySelector("[data-chat]")?.scrollTop };
}
/** The `.ap-chat` for a pane. The same chat still open (and its steps feed not gone back: the transcript replaced): its
 *  mark carried over, so the draw keeps the live element and patches it (keptBoardChat); else a new one. Gone back by
 *  its newest turn, not its number of turns (#2081): the feed holds only the log's end, so a new turn can push older
 *  ones out of it, and the whole chat was drawn afresh as a turn's first steps landed. */
function chatBox(forKey, html) {
  const old = document.querySelector("[data-chat]");
  const turns = stepFeeds.get(forKey.slice(2))?.turns.at(-1)?.at_ms ?? 0;
  const keep = old && old.dataset.chatFor === forKey && turns >= +(old.dataset.turns || 0) && old.dataset.chatKeep;
  if (!keep) { const f = stepFeeds.get(forKey.slice(2)); if (f) f.fresh = false; }   // whatever is in this draw was there when the chat was opened
  return `<div class="ap-chat" data-chat data-chat-for="${esc(forKey)}" data-chat-keep="${esc(keep || `${forKey}#${++chatGen}`)}" data-turns="${turns}">${html}</div>`;
}
/** The kept chat brought up to date in place (drawAround): its rows by key, a new step fading in (not those that were
 *  there when it opened: `fresh`). */
function keptBoardChat(live, fresh) {
  const f = stepFeeds.get((live.dataset.chatFor || "").slice(2));
  const first = !!f?.fresh;
  if (f) f.fresh = false;
  const glide = first ? null : cmoBefore(live);   // how it lands (chat/motion.js, #1676)
  const landed = patchKids(live, fresh, !first);
  cmoKept(live, glide);
  if (glide) queueMicrotask(() => cmoAfter(live, glide));
  if (landed) chatLanded = live.closest(".active-pane");
}
/** After the window was drawn: whether the open chat is the one from before (kept in place), and a step that landed
 *  in it flicks along the top edge. */
function settleChat() {
  const chat = document.querySelector("[data-chat]");
  const kept = !!chat && keptInPlace.includes(chat);
  if (kept && chatLanded?.querySelector("[data-sweep]")) flick(chatLanded);
  // Drawn afresh after all (its place changed shape): what's in it was there when it opened.
  else if (chat && !kept) { const f = stepFeeds.get((chat.dataset.chatFor || "").slice(2)); if (f) f.fresh = false; }
  chatLanded = null;
  return kept;
}
/** A step just landed: one quick flick along the top edge, over the sweep. It outlives the draws that
 *  come while it plays (drawAround steps over it). */
function flick(pane) {
  pane.querySelector("[data-flick]")?.remove();
  const el = document.createElement("i");
  el.className = "sweep flick";
  el.dataset.flick = "1";
  el.addEventListener("animationend", () => el.remove());
  (pane.querySelector("[data-sweep]") || pane).after(el);
}
/** The chat's rows (or a turn's items) brought up to date, by key. A key not in the DOM goes in where it
 *  comes in order; one whose HTML differs from the last draw's is updated in place (morph); one that's
 *  gone is removed; the rest are left exactly as they are. A `.stx` block and a run of steps inside it
 *  are patched the same way, one level down, so a landing step only adds its own line. `reveal`: a new
 *  step or paragraph fades in. Returns how many step lines went in. */
const PATCH_INSIDE = ".stx, .stx-steps";
function patchKids(live, fresh, reveal) {
  const want = new Set(), old = new Map(), heads = new Map();
  for (const c of fresh.children) want.add(c.dataset.key);
  for (const c of [...live.children]) {
    const k = c.dataset.key;
    if (k != null && !old.has(k) && want.has(k)) { old.set(k, c); continue; }
    if (k != null && c.matches(".mg-th")) heads.set(c.previousElementSibling?.dataset.key, c);
    c.remove();
  }
  let landed = 0, cursor = live.firstElementChild, prev;
  const seen = new Set();
  for (const f of [...fresh.children]) {
    const k = f.dataset.key, h = f.outerHTML;
    const node = (k != null && !seen.has(k) ? old.get(k) : null) || patchHeadKept(heads, f, prev);
    prev = k;
    if (!node) {
      live.insertBefore(f, cursor);
      f._html = h;
      const lines = [...f.querySelectorAll(".stx-line"), ...(f.matches(".stx-line") ? [f] : [])];
      landed += lines.length;
      // A whole new row fades in as one (chat/motion.js cmoAfter); what's new inside a row there already, here.
      if (reveal && live.matches(PATCH_INSIDE)) for (const el of [...lines, ...f.querySelectorAll(".stx-say, .cv-result, .bul-row"), ...(f.matches(".stx-say, .cv-result, .bul-row") ? [f] : [])]) el.classList.add("reveal");
      continue;
    }
    seen.add(k);
    if (node === cursor) cursor = cursor.nextElementSibling;
    else live.insertBefore(node, cursor);   // out of order (rare: rows sort by time)
    if (node._html === h) continue;
    node._html = h;
    if (node.matches(PATCH_INSIDE) && f.matches(PATCH_INSIDE)) {
      // A turn that just finished (#1306): its height glides to the finished one.
      const was = node.dataset.live && !f.dataset.live ? node.offsetHeight : null;
      morphAttrs(node, f); landed += patchKids(node, f, reveal);
      if (was != null) settleHeight(node, was);
    } else { morphReveal = reveal; morph(node, f); morphReveal = false; }
  }
  return landed;
}
/** A turn's head (`.mg-th`, keyed by its first row: chat/render.js turnHeads) whose key changed as its first row did (the
 *  live turn's steps giving way to its reply as it ends, a reply's turn getting its steps as they land): the head that
 *  was there after the same row (`heads`, by the key before it), kept, not drawn anew and faded in (#2081). */
function patchHeadKept(heads, f, prev) {
  const h = f.matches(".mg-th") ? heads.get(prev) : null;
  if (!h) return null;
  heads.delete(prev);
  h._html = null;
  return h;
}
/** While a chat's row is patched with `reveal` (patchKids): a paragraph (a block of words, MORPH_FADES) that morphKids puts in fades in. */
let morphReveal = false;
const MORPH_FADES = "p, ul, ol, li, pre, blockquote, table, tr, h1, h2, h3, h4, h5, h6, hr, figure, img";
/** `el` drawn at a new height: it glides there from `from` px over 220 ms, what doesn't fit yet hidden. Instant with
 *  reduced motion. */
function settleHeight(el, from) {
  const to = el.offsetHeight;
  if (Math.abs(to - from) < 2 || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  el.style.overflow = "hidden";
  const a = el.animate([{ height: `${from}px` }, { height: `${to}px` }], { duration: 220, easing: "cubic-bezier(.3,0,.2,1)" });
  a.finished.then(() => el.style.removeProperty("overflow"), () => el.style.removeProperty("overflow"));
}
/** `a` made to match `b` in place where their shapes agree (same tags, same number of children: the text
 *  and attributes are set), replaced where they don't. A line mid-fade-in keeps its `reveal`. */
function morph(a, b) {
  if (a.nodeType !== b.nodeType || a.nodeName !== b.nodeName) { a.replaceWith(b); return; }
  if (a.nodeType !== 1) { if (a.nodeValue !== b.nodeValue) a.nodeValue = b.nodeValue; return; }
  morphAttrs(a, b);
  morphKids(a, b);
}
/** `a`'s children made to match `b`'s in place (#1003). A reply being written grows a paragraph at a time: its
 *  paragraphs so far are morphed where they are (the last one's words patched in), the new one goes in after, and an
 *  identical run at the end (a paragraph put in above it) is left alone. It used to replace them all whenever their
 *  number changed: every paragraph, list and picture in the message new elements, so the message flashed and its
 *  pictures loaded again (the chat jumped as they came in). */
function morphKids(a, b) {
  const ac = [...a.childNodes], bc = [...b.childNodes];
  let tail = 0;
  while (tail < ac.length && tail < bc.length && ac[ac.length - 1 - tail].isEqualNode(bc[bc.length - 1 - tail])) tail++;
  const an = ac.length - tail, bn = bc.length - tail, n = Math.min(an, bn);
  // A part kept this way no longer stands for the HTML it was drawn from (a row's `_html`, patchKids and desk/list.js).
  for (let i = 0; i < n; i++) { delete ac[i]._html; morph(ac[i], bc[i]); }
  for (let i = n; i < an; i++) ac[i].remove();
  const before = ac[an] ?? null;
  for (let i = n; i < bn; i++) {
    // A reply's new paragraph fades in (#2081), not one that only took another's place (that one's words were there).
    // Words' blocks only: a dot or a Thinking put in keeps its own animation.
    if (morphReveal && an <= bn && bc[i].nodeType === 1 && bc[i].matches(MORPH_FADES) && !cmoStill()) bc[i].classList.add("reveal");
    a.insertBefore(bc[i], before);
  }
}
function morphAttrs(a, b) {
  if (a.classList.contains("reveal")) b.classList.add("reveal");
  // A fold you opened (a <details>) stays open: the draw never says it is.
  if (a.nodeName === "DETAILS" && a.open) b.setAttribute("open", "");
  for (const { name, value } of [...b.attributes]) if (a.getAttribute(name) !== value) a.setAttribute(name, value);
  // The kept chat's style is set after the draw (hidden under an extension's tab, extensions.js placeExt): it stays.
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name) && !(name === "style" && a.hasAttribute("data-chat"))) a.removeAttribute(name);
}
let escArmed = 0;           // when Esc was last pressed on a working session (twice within 1.5s stops it)
let focusedTarget = null;   // the Active target whose text box last got the cursor
let overWas = false;        // something covered the chat at the last draw (a sheet, the live list, an image…)
/** Where a view's open chat keeps its box: the Board's Active pane, the Desk's right side. */
const BOX_HOMES = { board: ".active-pane", desk: ".dk-right :is(.dk-box, .foot:not(.held) .composer)" };
/** Every box takes the cursor through here (opening something, Esc Esc, Send back opening):
 *  `key`'s box (a box's draft key; a session's "s:…" is the Active pane's), else the box of view `home`'s open chat
 *  (BOX_HOMES). The cursor goes to the end of what's in it, unless `end` is false (left where the browser puts it);
 *  `scroll` false keeps the page from scrolling to it. False when there's no such box. */
function focusComposer(key, { home = "board", end = true, scroll = true } = {}) {
  const el = document.querySelector(key && !key.startsWith("s:") ? `textarea[data-text="${CSS.escape(key)}"]` : `${BOX_HOMES[home]} textarea[data-text]`);
  if (!el) return false;
  el.focus(scroll ? undefined : { preventScroll: true });
  if (end) el.setSelectionRange(el.value.length, el.value.length);
  return true;
}

/** Focus that has fallen to nothing goes home, to the open session's message box: what had it went away
 *  (a terminal tab you closed, a terminal put away) or let it go. Never over a choice of yours: not
 *  while something sits over the chat (a sheet, a menu, a dialog), not when Cue isn't the app you're in,
 *  and not after a click, where you picked where to be (and may be selecting text, which focusing the
 *  box would clear). A frame later, so whatever takes focus next has done so first. */
let pointedAt = 0;
document.addEventListener("pointerdown", () => { pointedAt = Date.now(); }, true);
// The tray's fold and an agent's "Put reply in the box": theirs alone, so they're handled here.
document.addEventListener("click", (e) => {
  const hr = e.target.closest("[data-helper-reply]");
  if (hr) { const [sid, id] = hr.dataset.helperReply.split("|"); helperReplyToBox(sid, id); }
});
function homeFocus() {
  requestAnimationFrame(() => {
    const a = document.activeElement;
    if ((a && a !== document.body) || !document.hasFocus() || Date.now() - pointedAt < 500) return;
    if (sheet || lightbox || liveOpen || menuFor || redirectFor || renaming || btwFor || deleteAsk || moving) return;
    focusComposer();
  });
}
// Focus let go to nothing (Tab past the last control, an element that blurs as it closes): home. Not by Esc, which
// takes the cursor out of its box on purpose: home again, it undid that Esc
// whenever your last click was more than half a second before it.
let escLetGo = false;
document.addEventListener("keydown", (e) => { if (e.key === "Escape") { escLetGo = true; setTimeout(() => { escLetGo = false; }, 0); } }, true);
document.addEventListener("focusout", (e) => { if (!e.relatedTarget && !escLetGo) homeFocus(); });

/** The chat jumps to its end when you open something else; a new row follows only if you were at the end.
 *  New target: jump to the end. Same chat, you were at the end (within 24 px, measured before the patch): stay
 *  there (an image added to the box, or a step landing, mustn't push the last lines out of view). Scrolled up to
 *  read: a row arriving leaves your place alone. Both windows place their chat with it (app/render.js, mini.js). */
function scrollChat(chat, was, lifted, kept) {
  const key = chat ? `${active?.id}|${active?.sid}` : null;
  // Back from a background agent's or script's view (chat/helpers.js closeHelperView): the end, whatever the view's scroll was.
  if (chat && chatToEnd) { boxStickToEnd(chat, false); holdChat = null; }
  // A reply just opened in the reader (chat/reader.js readerPane): its start, wherever the chat was.
  else if (chat && !kept && chat.dataset.chatFor?.startsWith("r|")) { chat.scrollTop = 0; holdChat = null; }
  else if (chat && holdChat != null) { boxGlideStop(chat); chat.scrollTop = chat.scrollHeight - holdChat; holdChat = null; }
  else if (chat && (key !== activeKey || was.chatPinned)) boxStickToEnd(chat, false);
  // Drawn afresh for the same chat (its steps feed was replaced): where you were.
  else if (chat && !kept && was.oldChat?.dataset.chatFor === chat.dataset.chatFor && lifted.top != null) chat.scrollTop = lifted.top;
  activeKey = key;
}
/** Text boxes grow with their content, up to ~8 lines, then scroll. */
const BOX_MAX = 180;   // the text box's tallest (px); past it, it scrolls (styles/board.css says the same)
function grow(el) {
  // A one-line field (the Desk's Add an item…, a name) keeps the height its style gives it: measured, it shrank to its
  // text's line, and changed as you typed.
  if (el.tagName !== "TEXTAREA") return;
  // Already as tall as it gets and still overflowing: nothing to measure. (Measuring collapses it for a
  // moment, which moved what you were reading and jolted the chat above on every key in a long message.)
  if (el.clientHeight >= BOX_MAX - 1 && el.scrollHeight > el.clientHeight) {
    if (el.selectionEnd >= el.value.length) el.scrollTop = el.scrollHeight;   // typing at the end: the end in view
    return;
  }
  // Growing the box shrinks the chat above it. If you were reading the end of the chat, keep the
  // end in view (the conversation moves up with the box) instead of letting the box cover it.
  // The Desk lead's chat too: its box sits under it in the same card (#704).
  // An item's or a session's page on the Desk too: its box under its chat (#855).
  const chat = el.closest(".active-pane")?.querySelector("[data-chat]") || el.closest(".dk2b-chat, .dkn-spm, .dk-right")?.querySelector(".dk-chat");
  const pinned = boxAtEnd(chat), chatTop = chat?.scrollTop;
  const top = el.scrollTop, atEnd = el.selectionEnd >= el.value.length;
  el.style.height = "auto";
  // Words heard and not yet judged yours are laid over the box, after its own (chat/handsfree_voice.js): room for them.
  const live = el.parentElement?.querySelector(":scope > .live-words");
  boxWiden(el);
  el.style.height = `${Math.min(Math.max(el.scrollHeight, live?.offsetHeight || 0), BOX_MAX)}px`;
  // The moment collapsed resets where it was scrolled (WebKit doesn't always put it back): with the cursor
  // at the end, the end stays in view; else where you were.
  el.scrollTop = atEnd ? el.scrollHeight : top;
  // The moment collapsed grew the chat and pulled it down by as much (#2081): where it was, so the pin glides by what
  // the box grew, and a box drawn again as tall moves nothing (it glided back every redraw while the box held words).
  if (pinned) { chat.scrollTop = chatTop; boxStickToEnd(chat, false); }
}
/** A box with a "To …" band (#2066, box/markup.js boxWide): once its text needs a second line, its buttons move to a row
 *  under it and the text takes the full width; back once the box is empty (not on the way down, so a line that fits
 *  only without the buttons can't flip the row on each key). `el` is measured at its natural height. */
function boxWiden(el) {
  const row = el.closest(".field.to-pre > .field-row"), key = el.dataset.text;
  if (!row || !key) return;
  let wide = boxWide.has(key) && !!el.value;
  if (!wide && el.value) {
    const cs = getComputedStyle(el), line = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.45, rows = el.rows;
    el.rows = 1;
    wide = el.value.includes("\n") || el.scrollHeight - parseFloat(cs.paddingTop) - parseFloat(cs.paddingBottom) > line * 1.5;
    el.rows = rows;
  }
  if (wide) boxWide.add(key); else boxWide.delete(key);
  row.classList.toggle("wide", wide);
}
/** The files other than pictures a box takes (#2014), by extension, with the type each goes as (a .md or .yaml often
 *  comes with none). Rust holds the same list (uploads.rs FILES) and refuses any other. */
const ATTACH_FILES = { csv: "text/csv", tsv: "text/tab-separated-values", txt: "text/plain", md: "text/markdown", json: "application/json",
  yaml: "application/yaml", yml: "application/yaml", log: "text/plain", pdf: "application/pdf",
  xlsx: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" };
/** What a box takes, in words (uploads.rs TAKES). */
const ATTACH_TAKES = "pictures, CSV, TSV, text, Markdown, JSON, YAML, log, PDF and Excel files";
/** The type `f` (a File, or { name, type }) goes as: a picture's own, a file's by its extension; "" when a box doesn't take it. */
function attachMime(f) {
  if (f.type?.startsWith("image/")) return f.type;
  const ext = /\.([^./]+)$/.exec(f.name || "")?.[1]?.toLowerCase();
  return (ext && ATTACH_FILES[ext]) || "";
}
const picker = Object.assign(document.createElement("input"), { type: "file", accept: ["image/*", ...Object.keys(ATTACH_FILES).map((e) => `.${e}`)].join(","), multiple: true, hidden: true });
/** Finder's picker is open (the window lost focus to it, not to another app: the mini window stays open, mini.js). */
let picking = false;
/** 📎 on box `key`: Finder's picker, for that box. */
function pickFiles(key) {
  picker.dataset.key = key;
  picker.value = "";
  picking = true;
  picker.click();
}
picker.addEventListener("change", () => { picking = false; attach(picker.dataset.key, [...picker.files]); });
// Closed Finder's picker without one: back to the box you were adding to.
picker.addEventListener("cancel", () => { picking = false; document.querySelector(`[data-text="${CSS.escape(picker.dataset.key)}"]`)?.focus(); });
// The window has its focus back: the panel closed, whether or not it said so (a dismissed panel may send no cancel).
addEventListener("focus", () => { picking = false; });
/** Whether `f` may go in a box; when it may not, a toast says why, naming it (a kind a box doesn't take, over 15 MB). */
function attachable(f) {
  if (!attachMime(f)) { toast(`${f.name || "That file"} can't be attached: Cue takes ${ATTACH_TAKES}`, 5000); return false; }
  if (f.size > 15 * 1024 * 1024) { toast(`${f.name} is over 15 MB`); return false; }
  return true;
}
/** Pictures and files (picked, pasted or dropped) into box `key`'s draft, six at most at a time; one it doesn't take is
 *  refused by name. */
async function attach(key, files) {
  for (const f of files.slice(0, 6)) {
    if (!attachable(f)) continue;
    const data = await new Promise((ok) => { const r = new FileReader(); r.onload = () => ok(r.result); r.readAsDataURL(f); });
    draft(key).images.push({ name: f.name || "pasted image", mime: attachMime(f), data });
  }
  renderMain();
  document.querySelector(`[data-text="${CSS.escape(key)}"]`)?.focus();
}

// ---------- a chat kept where it is through a draw (#624) ----------
// The Desk's chats (an item page's, the lead's, a session's) were lifted out of the window before its HTML was set and
// put back after. WebKit has no moveBefore, so that took each one out of the page and back on every draw (several a
// second while a session works): the row under the pointer lost its hover till the mouse moved, the buttons shown on
// hover went and came back, and its scroll box was a new one each time. So the chat blinked as it updated. Now it is
// never taken out: the window is drawn around it. Each element from the window down to the chat stays where it is (its
// attributes as the draw has them), what beside them the draw has as it was stays too and the rest is replaced, and the chat's messages are brought up to date
// by key (patchKids): only what's new or changed is touched.
/** The chats kept in place: where one sits, what names it (its dataset key), and how it's brought up to date (its
 *  messages by key, or the Desk's Items list and Progress by their rows: desk/list.js deskListPatch, #996). */
// The Desk's reader (desk/page.js deskReader) is kept as a chat is: drawn afresh, its bar and buttons went and came back
// on every redraw while it was open. So is the lead's Decisions, Activity or Away tab (desk/view.js): drawn
// afresh, a redraw for something elsewhere (its steps landing late) replaced the card's tab row too.
const keptChat = (live, fresh) => {
  // Its session's first steps landing (read as it opened, chat/thread.js loadSteps `fresh`): its first fill, not news.
  // Nothing fades or glides: it's simply there, at its end if it was (box/end.js boxPin, as for a chat just drawn).
  if (live.matches(CMO_CHATS) && cmoFirstSteps(fresh)) {
    const landed = patchKids(live, fresh, false);
    boxGlideStop(live);
    live._shown = null;
    return landed;
  }
  const glide = cmoBefore(live);   // how it lands (chat/motion.js, #2081)
  // A chat's new steps, words and paragraphs fade in, as the Board's do (#2081); the reader's and the lead's tabs as they are.
  const landed = patchKids(live, fresh, !!glide);
  cmoKept(live, glide);
  if (glide) queueMicrotask(() => cmoAfter(live, glide));
  return landed;
};
const keptList = (live, fresh) => deskListPatch(live, fresh);
/** The Board's (and the mini window's) open chat, by its mark (chatBox), and the sweep along its top, by its session:
 *  kept as it runs, its class and speed as the draw has them (#1003). */
const keptSweep = () => {};
const KEPT_IN_PLACE = [[".dk-ipane [data-thread-for]", "threadFor", keptChat], [".dk-chat[data-desk-chat]", "deskChat", keptChat],
  [".dk-rd[data-scroll-key]", "scrollKey", keptChat], [".dk-ptabs + .dk-pane[data-scroll-key]", "scrollKey", keptChat],
  // A loop's chat in Loops (loops/list.js): drawn afresh on every draw, nothing in it could fade or glide (#2081).
  [".dk-chat.lpv-chat[data-scroll-key]", "scrollKey", keptChat],
  [".dk-items > .dk-scroll[data-scroll-key]", "scrollKey", keptList], [".dkn-card > .dk-scroll[data-scroll-key]", "scrollKey", keptList],
  [".dk-prog > .dk-scroll[data-scroll-key]", "scrollKey", keptList],
  // Up next, Parked and Done today under the Items card (desk/c.js deskCDrawer, #996): drawn afresh, their rows were
  // taken out and put back on every background update.
  [".dkn-dr > .dkn-dl[data-dkn-list]", "dknList", keptList],
  ["[data-chat][data-chat-keep]", "chatKeep", keptBoardChat], ["[data-sweep]", "sweep", keptSweep],
  // Read's page you type into (read_edit.js): left exactly as it is while it's the same file, read the same time.
  [".rdv-scroll .rde[data-rde-keep]", "rdeKeep", keptSweep]];
/** The chats kept by the last draw: their pulsing dots carry on as they are (app/render.js replayMotion). */
let keptInPlace = [];
/** `root`'s HTML set to `html`, with each Desk chat on screen kept in place where the draw has it too. Returns the
 *  chats kept. A chat whose place changed shape (another page, another tab) is drawn afresh. */
function drawAround(root, html) {
  const live = KEPT_IN_PLACE.flatMap(([q, k, patch]) => [...root.querySelectorAll(q)].map((el) => ({ el, q, k, patch })));
  if (!live.length) { root.innerHTML = html; cmoFirstSteps(root); return (keptInPlace = []); }
  const tpl = document.createElement("template");
  tpl.innerHTML = html;
  // Each fresh element on the way down to a kept chat, paired with the live one it stands for.
  const pairs = new Map(), chain = new Set(), ends = new Map();
  for (const { el, q, k, patch } of live) {
    const f = [...tpl.content.querySelectorAll(q)].find((x) => x.dataset[k] === el.dataset[k]);
    if (!f) continue;
    const way = [];
    let l = el, x = f;
    while (l !== root && x && x !== tpl.content && l.nodeName === x.nodeName && (!pairs.has(x) || pairs.get(x) === l)) { way.push([x, l]); l = l.parentNode; x = x.parentNode; }
    if (l !== root || x !== tpl.content) continue;
    for (const [a, b] of way) { pairs.set(a, b); chain.add(b); }
    ends.set(el, patch);
  }
  if (!ends.size) { root.replaceChildren(tpl.content); cmoFirstSteps(root); return (keptInPlace = []); }
  // Beside the way down, a part the draw has exactly as it is on screen (a page's heading, its back button) stays too:
  // replaced, it would drop a text selection in it, and the element a test or a click just found would be gone.
  const htmls = new Map(), htmlOf = (n) => (n.nodeType === 1 ? htmls.get(n) ?? htmls.set(n, n.outerHTML).get(n) : n.nodeValue);
  // Its HTML doesn't show a box's or a tick's live state: one that went its own way since it was drawn (typed in, ticked)
  // isn't the same, and is drawn afresh with what the draw says, as text boxes are (app/render.js settleDraftEditors).
  const asDrawn = (n) => n.nodeType !== 1 || [...(n.matches("input, textarea, select") ? [n] : []), ...n.querySelectorAll("input, textarea, select")].every((c) =>
    c.matches("select") ? (c.multiple ? [...c.options].every((o) => o.selected === o.defaultSelected) : c.selectedIndex === Math.max(0, [...c.options].findLastIndex((o) => o.defaultSelected)))
      : /^(checkbox|radio)$/.test(c.type) ? c.checked === c.defaultChecked : c.value === c.defaultValue);
  const same = (a, b) => a.nodeType === b.nodeType && htmlOf(a) === htmlOf(b) && asDrawn(a);
  // A flick playing over a kept sweep isn't in any draw: it stays till it ends (settleChat), and is stepped over.
  const flicking = (c) => c.nodeType === 1 && c.matches("[data-flick]") && (c.parentNode === root || chain.has(c.parentNode));
  const skip = (n) => { while (n && flicking(n)) n = n.nextSibling; return n; };
  const fill = (l, f) => {
    let at = skip(l.firstChild);
    const drop = (until) => { while (at && at !== until && !chain.has(at)) { const n = at.nextSibling; if (!flicking(at)) at.remove(); at = n; } };
    for (const c of [...f.childNodes]) {
      const m = pairs.get(c);
      if (!m) {
        let k = at;
        while (k && !chain.has(k) && !same(k, c)) k = k.nextSibling;
        if (k && !chain.has(k)) { drop(k); at = skip(k.nextSibling); }
        else l.insertBefore(c, at);
        continue;
      }
      drop(m);
      if (m === at) at = skip(at.nextSibling);
      else l.insertBefore(m, at);   // out of order: moved (rare: the page's parts don't swap places)
      morphAttrs(m, c);
      if (ends.has(m)) ends.get(m)(m, c);
      else fill(m, c);
    }
    drop(null);
  };
  const had = cmoStripsBefore(root);   // a card or strip new beside a kept chat fades in (chat/motion.js, #2081)
  fill(root, tpl.content);
  keptInPlace = [...ends.keys()];
  cmoStripsAfter(root, had, keptInPlace);
  cmoFirstSteps(root);   // a chat drawn afresh with its first steps in it: they were there as it opened
  return keptInPlace;
}
