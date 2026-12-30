// Cue UI chat — how what's new comes into a chat (#2081; before it #1676). One small set of motions for every chat in
// the window (the Desk lead's, an item's, a session's, a crew member's, the Board's), on the design system's timings
// (styles/base.css --motion-quick, --motion, --motion-slow, --motion-ease, read here once so the CSS and these agree):
// - what's new fades in (opacity only: a transform on a row at the chat's end grows its scroll), rows here, and a
//   step, words or a paragraph by their `reveal` class (chat/patch.js patchKids, styles/chat.css);
// - a chat at its end glides to its new end (box/end.js boxStickToEnd);
// - with reduced motion nothing moves.
// Your own message has no effect of its own: it's simply there, the chat gliding to it. It used to fly from the box
// into its bubble (340 ms, its row hidden meanwhile and the window's draws held till it landed, so Sending, Thinking
// and the first steps came in one lump after it): gone with #2081. Only what's new moves: a chat opened, switched to
// or drawn again with nothing new plays nothing.
// Called around patchKids by the chats kept in place (chat/patch.js keptBoardChat, keptChat).

/** One sweep of the light across "Thinking" (chat.css .cv-think's 1.6s), so a redraw keeps its place (app/render.js). */
const THINK_SWEEP_MS = 1600;
/** The chats whose new rows come in this way (not a Desk list or reader, which patchKids also keeps). */
const CMO_CHATS = "[data-chat], .dk-chat, [data-thread-for]";
const cmoStill = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const cmoNorm = (t) => String(t || "").replace(/\s+/g, " ").trim();
/** The design system's motion timings (styles/base.css :root), in ms, and its easing: read once the stylesheet is
 *  there, then kept. */
let cmoTimes = null;
function cmoTime() {
  if (cmoTimes) return cmoTimes;
  const cs = getComputedStyle(document.documentElement);
  const ms = (name, or) => { const v = cs.getPropertyValue(name).trim(), n = parseFloat(v); return Number.isFinite(n) ? (/ms$/.test(v) ? n : n * 1000) : or; };
  const t = { quick: ms("--motion-quick", 120), base: ms("--motion", 160), slow: ms("--motion-slow", 200), ease: cs.getPropertyValue("--motion-ease").trim() || "cubic-bezier(.2, .8, .2, 1)" };
  if (cs.getPropertyValue("--motion").trim()) cmoTimes = t;   // not before the stylesheet: its defaults until then
  return t;
}
/** `el` fades in: the design system's fade, opacity only. Several in one draw start together (they're started in
 *  the same task, so the same frame starts them all). */
function cmoFade(el) {
  const t = cmoTime();
  el.animate({ opacity: [0, 1] }, { duration: t.base, easing: t.ease }).id = "cmo-in";
}

/** The rows of chat `list` before the change, and the words its last rows show (a reply's words are on screen in its
 *  live turn before its row comes); null when it isn't a chat. */
function cmoBefore(list) {
  if (!list.matches(CMO_CHATS)) return null;
  const rows = [...list.children];
  // Where the words of its last rows are seen: a reply taking its live turn's place keeps its words there (cmoWordsStay).
  const words = rows.slice(-4).flatMap((r) => [...r.querySelectorAll(".stx-say, .mg-text")]).map((w) => ({ t: cmoNorm(w.textContent), top: boxSeenTop(list, w) }));
  return { rows: new Set(rows), keys: new Set(rows.map((r) => r.dataset.key)), said: rows.slice(-12).map((r) => cmoNorm(r.textContent)).join(" "), words };
}
/** A session's first steps feed (chat/thread.js loadSteps `fresh`), read as its chat opened, with its steps in `el` (a
 *  chat as a draw has it, or the window just drawn): no longer first. Whether there was one: a kept chat it lands in
 *  plays nothing for it (chat/patch.js keptChat), as the Board's chat (keptBoardChat). */
function cmoFirstSteps(el) {
  let first = false;
  for (const [sid, f] of stepFeeds) if (f.fresh && el.querySelector(`[data-step^="${CSS.escape(sid)}|"]`)) { f.fresh = false; first = true; }
  return first;
}
/** After the change and its scroll (a microtask: the draw that patched the chat has placed it by then): each row new
 *  in it fades in, all of them together. Not earlier messages put in above the rows it had (loading them isn't news),
 *  nor a row above the view. Rows kept don't move of their own: only the chat's glide to its end moves them. */
function cmoAfter(list, before) {
  // Its rows all replaced (another chat's, or drawn anew): nothing in it is news (cmoKept, which leaves a row kept otherwise).
  if (!before || before.replaced || !list.isConnected || cmoStill()) return;
  const top = list.getBoundingClientRect().top;
  // Earlier messages (chat/thread.js loadOlder: scrolled up for, or the page a Desk chat loads by itself as it opens,
  // fillOlder) go in under its Earlier messages row, above the messages it had, and there may be rows kept above that
  // row (what you asked, an item's earlier holders' stints): what's news is from the first message it had under that
  // row on. With no message there yet, from its first row kept: a first reply under that row is news.
  const rows = [...list.children], kept = rows.findIndex((el) => before.rows.has(el));
  const older = rows.findIndex((el) => before.rows.has(el) && el.matches(".cv-older"));
  const msg = older < 0 ? -1 : rows.findIndex((el, i) => i > older && before.rows.has(el) && el.matches(CMO_MSGS));
  const first = msg >= 0 ? msg : kept;
  for (const el of rows.slice(first)) {
    // A row drawn anew under a key it had (its status line, say): it was showing, not news.
    if (before.rows.has(el) || (el.dataset.key && before.keys.has(el.dataset.key)) || el.getBoundingClientRect().bottom < top - 40) continue;
    if (cmoArrive(el, before.said)) cmoWordsStay(el, before.words);
  }
}
/** Reply row `el`, its words on screen in its live turn until now (`words`: where each was seen): they stay where they
 *  were and glide from there to their place (#2081), not jump by what the turn's steps took up as they go. Its
 *  contents moved, over the chat's own glide on the row (box/end.js boxGlide, the same length, from the same frame). */
function cmoWordsStay(el, words) {
  const w = el.querySelector(".mg-text"), t = cmoNorm(w?.textContent).slice(0, 80), was = t && words.find((x) => x.t.includes(t));
  if (!was) return;
  const from = was.top - w.getBoundingClientRect().top, tm = cmoTime(), g = el.parentElement?._glide;
  if (Math.abs(from) < 1) return;
  const ms = g?.rows.includes(el) ? g.ms : tm.slow;
  for (const k of el.children) k.animate({ transform: [`translateY(${from}px)`, "translateY(0)"] }, { duration: ms, easing: tm.ease });
}
/** Right after chat `list` was patched (before the draw pins it): when none of the messages it had is kept in it (its
 *  rows all replaced, but for its status line or the like; with no messages before, no row at all), it plays nothing
 *  (#2081): no fade (cmoAfter) and no glide, its pins at once as for a chat just drawn (box/end.js boxPin, until a
 *  frame has painted it). */
const CMO_MSGS = ".cv-agent, .cv-you";
function cmoKept(list, before) {
  if (!before) return;
  const had = [...before.rows].filter((el) => el.matches(CMO_MSGS)), now = [...list.children];
  if (had.length ? now.some((el) => before.rows.has(el) && el.matches(CMO_MSGS)) : now.some((el) => before.rows.has(el))) return;
  before.replaced = true;
  boxGlideStop(list);
  list._shown = null;
}
// A card or strip around a chat (#2081): an ask's card under it, the box's held strip, Needs you over the lead's box, the
// line of a reply read aloud. Each is drawn with `data-arrive="<which>"`; one new in a draw that kept its chat in place
// fades in as a row does (cmoFade), one going just goes, and the chat glides for the room it took or gave (box/end.js
// boxPin). Opening or switching a chat, or a reload, plays nothing. Called by chat/patch.js drawAround.
const CMO_STRIPS = "[data-arrive]";
/** The cards and strips in `root` before a draw, by which. */
const cmoStripsBefore = (root) => new Set([...root.querySelectorAll(CMO_STRIPS)].map((el) => el.dataset.arrive));
/** After the draw (`kept`: the chats it kept in place): each card or strip new beside a kept chat fades in, once (not
 *  also its rows, new with it). */
function cmoStripsAfter(root, had, kept) {
  const chats = kept.filter((c) => c.matches(CMO_CHATS));
  if (!chats.length || cmoStill()) return;
  const faded = [];
  for (const el of root.querySelectorAll(CMO_STRIPS)) {
    if (had.has(el.dataset.arrive) || faded.some((f) => f.contains(el))) continue;
    // Its chat: the nearest one around it (its pane, card or page), kept through this draw.
    let p = el.parentElement;
    while (p && p !== root && !p.querySelector(CMO_CHATS)) p = p.parentElement;
    if (!p || ![...p.querySelectorAll(CMO_CHATS)].some((c) => chats.includes(c))) continue;
    cmoFade(el);
    faded.push(el);
  }
}
/** A row new in the chat fades in, except your own message (simply there: the chat glides to it), and a reply whose
 *  words were already showing (its live turn's, until the turn ended): they'd go blank and come back. */
function cmoArrive(el, said) {
  if (el.matches(".mg-you, .cv-you")) return false;
  if (el.matches(".cv-agent")) {
    const words = cmoNorm(el.querySelector(".mg-text")?.textContent).slice(0, 80);
    if (words && said.includes(words)) return true;   // its words were showing
  }
  // A turn's head drawn anew as its first row changed (the live turn's steps giving way to its reply, #2081; one kept
  // where it was is chat/patch.js patchHeadKept's): its line was showing.
  if (el.matches(".mg-th") && said.includes(cmoNorm(el.textContent))) return false;
  cmoFade(el);
  return false;
}
