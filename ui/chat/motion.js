// Cue UI chat — how a message lands (#1676): the box you sent from lifts off and shrinks into your new bubble, the
// agent's reply fades in where its "Thinking" line was, and a chat at its end stays at its end in every frame (box/end.js).
// 340 ms, no bounce (a spring that never overshoots). Nothing moves with reduced motion.
// Called around patchKids by the chats kept in place (chat/patch.js keptBoardChat, keptChat).

const CMO_MS = 340;
/** How long the copy that flew from the box takes to fade into your bubble once it's there (cmoFromBox). */
const CMO_FADE_MS = 140;
/** One sweep of the light across "Thinking" (chat.css .cv-think's 1.6s), so a redraw keeps its place (app/render.js). */
const THINK_SWEEP_MS = 1600;
/** The chats whose new rows come in this way (not a Desk list or reader, which patchKids also keeps). */
const CMO_CHATS = "[data-chat], .dk-chat, [data-thread-for]";
/** How far along a flight is at `p` of its time (0 to 1): a spring with no overshoot (critically damped), and a plain
 *  ease-out for the short ways. */
const cmoSpring = (p) => { const w = 9.2 * p; return 1 - (1 + w) * Math.exp(-w); };
const cmoOut = (p) => 1 - (1 - p) ** 3;
/** How long the copy sits on the box before it lifts off: the draw that emptied the box is painted in the frames right
 *  after it, which run long, and a flight begun in them lost its fastest part to them. */
const CMO_WAIT_MS = 50;
/** The places a flight is worked out at; between two of them it goes straight. */
const CMO_STEPS = 48;
/** A selector for chat `list` that a draw keeps (the attribute its kept place goes by, chat/patch.js KEPT_IN_PLACE). */
function cmoChatSel(list) {
  for (const a of ["data-chat-keep", "data-desk-chat", "data-thread-for"]) {
    const v = list.getAttribute(a);
    if (v != null) return "[" + a + "=\"" + CSS.escape(v) + "\"]";   // a selector, not HTML: CSS.escape is its escape
  }
  return `:is(${CMO_CHATS})`;
}
const cmoStill = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
/** The text you just sent, and the box it was in: the box's text as you last typed it (an input event), kept until
 *  your bubble lands or a minute goes by. */
let cmoSent = [];
const cmoNorm = (t) => String(t || "").replace(/\s+/g, " ").trim();
document.addEventListener("input", (e) => {
  const ta = e.target;
  if (!ta?.matches?.("textarea[data-text]")) return;
  const text = cmoNorm(ta.value);
  cmoSent = cmoSent.filter((x) => x.ta !== ta && Date.now() - x.at < 60000);
  if (text) cmoSent.push({ ta, text, at: Date.now() });
}, true);
/** The box a new bubble of yours (`row`) was sent from, still on screen: its edges. Used once. */
function cmoBoxFor(row) {
  if (!cmoSent.length) return null;
  const said = cmoNorm(row.querySelector(".mg-text")?.textContent);
  if (!said) return null;
  const i = cmoSent.findIndex((x) => Date.now() - x.at < 60000 && said.includes(x.text.slice(0, 60)) && !cmoNorm(x.ta.value));
  if (i < 0) return null;
  let { ta } = cmoSent.splice(i, 1)[0];
  // Drawn again since (another place for the same box): the one on screen now.
  if (!ta.isConnected) ta = document.querySelector(`textarea[data-text="${CSS.escape(ta.dataset.text || "")}"]`);
  if (!ta) return null;
  const box = ta.closest(".field, .dk-box") || ta;
  const r = box.getBoundingClientRect();
  return r.width && r.height ? r : null;
}

/** The rows of chat `list` before the change, and the words its last rows show (a reply's words are on screen in its
 *  live turn before its row comes); null when it isn't a chat. */
function cmoBefore(list) {
  if (!list.matches(CMO_CHATS)) return null;
  const rows = [...list.children];
  return { rows: new Set(rows), said: rows.slice(-12).map((r) => cmoNorm(r.textContent)).join(" ") };
}
/** After the change and its scroll (a microtask: the draw that patched the chat has placed it by then): your new
 *  bubble comes out of the box you sent it from; a new reply fades in. Rows kept don't move: a row moved by a transform
 *  grows the chat's scroll by as much, so a chat at its end would sit short of it, or jump (chat-stays-at-end.spec). */
function cmoAfter(list, before) {
  if (!before || !list.isConnected || cmoStill()) return;
  list._cmoAim?.();   // a copy on its way to this chat follows its bubble
  const view = list.getBoundingClientRect();
  for (const el of list.children) {
    if (before.rows.has(el)) continue;
    const r = el.getBoundingClientRect();
    if (r.bottom < view.top - 40 || r.top > view.bottom + 40) continue;   // off screen: nothing to see
    cmoArrive(list, el, before.said);
  }
}
/** A row new in the chat: your bubble from its box, the agent's reply faded in (no rise: see cmoAfter); anything else
 *  as it is. A reply whose words were already showing (its live turn's, until the turn ended) doesn't fade: they'd go
 *  blank and come back. */
function cmoArrive(list, el, said) {
  if (el.matches(".mg-you")) { const from = cmoBoxFor(el); if (from) cmoFromBox(list, el, from); return; }
  if (!el.matches(".cv-agent")) return;
  const words = cmoNorm(el.querySelector(".mg-text")?.textContent).slice(0, 80);
  if (words && said.includes(words)) return;
  el.animate({ opacity: [0, 1] }, { duration: CMO_MS, easing: "cubic-bezier(.3, 0, .2, 1)" }).id = "cmo-in";
}
/** Copies in the air. While one flies the window isn't drawn again (app/render.js renderMain holds the draw): each
 *  draw holds the page for three or more frames in a long chat, and two or three come right after a Send (it went,
 *  the state after it, its steps), so the copy was seen at the box and next almost at the bubble, the flight between
 *  skipped (#1676, measured frame by frame). The row it flies to is hidden until then anyway. Once you press
 *  something (the pointer, Enter, Esc, Tab, a shortcut) nothing waits any more: what you asked for is drawn at once. */
let cmoAir = 0;
const cmoHolds = () => cmoAir > 0;
/** One copy is there (or gone), or with `all` you pressed something: the draws that waited happen now, once. */
function cmoArrived(all) {
  cmoAir = all ? 0 : Math.max(0, cmoAir - 1);
  if (!cmoAir && typeof heldDraw !== "undefined" && heldDraw) { heldDraw = false; render(); }
}
// A press ends the wait too, but what waited is drawn once the press is over, not under it: drawn as the pointer goes
// down, it swapped the button being pressed for a copy and the browser dropped the click (Queue in the lead's box sent
// nothing right after a Send at, #1856). On a button, ui/window.js draws it after the click; else it's drawn here.
addEventListener("pointerdown", () => {
  if (!cmoAir) return;
  cmoAir = 0;
  addEventListener("pointerup", () => setTimeout(() => { if (typeof heldDraw !== "undefined" && heldDraw && !(typeof onPress !== "undefined" && onPress)) { heldDraw = false; render(); } }), { capture: true, once: true });
}, true);
addEventListener("keydown", (e) => { if (cmoAir && (e.metaKey || e.ctrlKey || ["Enter", "Escape", "Tab"].includes(e.key))) cmoArrived(true); }, true);
/** A copy takes to the air: what to call once it's there, or gone (called for it if it never says so). */
function cmoTakeOff() {
  cmoAir++;
  let up = true;
  const down = () => { if (up) { up = false; cmoArrived(); } };
  setTimeout(down, CMO_MS + 400);
  return down;
}
const cmoPx = (n) => `${n}px`;
const cmoClear = (c) => !c || c === "transparent" || /,\s*0\)$/.test(c);
/** The colour behind `el`: its nearest fill, its own or an ancestor's. */
function cmoBehind(el) {
  for (; el; el = el.parentElement) { const c = getComputedStyle(el).backgroundColor; if (!cmoClear(c)) return c; }
  return "Canvas";
}
/** Edges `r` lie whole inside chat `list`'s view, top to bottom (a copy flying to them stays over the chat). */
function cmoFits(list, r) {
  const v = list.getBoundingClientRect();
  return r.top >= v.top - 1 && r.height <= v.height + 2;
}
/** A box's edges `r` as a style's. */
const cmoEdges = (r) => ({ left: cmoPx(r.left), top: cmoPx(r.top), width: cmoPx(r.width), height: cmoPx(r.height) });
/** The copy of `row`'s `bubble` (at `b`) that flies, put above the page at the bubble's place: a solid box (the
 *  bubble's fill, or the chat's with the bubble's outline when it has none), its words at the bubble's width. */
function cmoCopyOf(list, row, bubble, b) {
  const cs = getComputedStyle(bubble);
  const ghost = document.createElement("div"), copy = document.createElement("div"), words = bubble.cloneNode(true);
  ghost.className = "cmo-ghost";
  ghost.setAttribute("aria-hidden", "true");
  copy.className = row.className;
  // Its words as the chat draws them (the chat's own sizes don't reach a copy outside it).
  Object.assign(words.style, { width: cmoPx(b.width), fontSize: cs.fontSize, lineHeight: cs.lineHeight, fontFamily: cs.fontFamily });
  copy.append(words);
  ghost.append(copy);
  const filled = !cmoClear(cs.backgroundColor);
  Object.assign(ghost.style, cmoEdges(b), { borderRadius: cs.borderRadius, background: filled ? cs.backgroundColor : cmoBehind(list), boxShadow: filled ? "" : cs.boxShadow });
  document.body.append(ghost);
  return ghost;
}
/** The copy `ghost` on its way from edges `a` to `z`, where it stays: moved and sized by a transform alone, its words
 *  sized back inside it so they stay as they are. Its left, top, width and height were animated before, so the page
 *  was laid out again at every frame and the flight stalled on some (#1676, the same recording); a transform isn't. */
function cmoGlide(ghost, a, z, ms, ease, wait = 0) {
  const out = [], inn = [];
  for (let i = 0; i <= CMO_STEPS; i++) {
    const e = i === CMO_STEPS ? 1 : ease(i / CMO_STEPS), at = (k) => a[k] + (z[k] - a[k]) * e;
    const sx = at("width") / z.width, sy = at("height") / z.height;
    out.push({ transform: `translate(${at("left") - z.left}px, ${at("top") - z.top}px) scale(${sx}, ${sy})` });
    inn.push({ transform: `scale(${1 / sx}, ${1 / sy})` });
  }
  Object.assign(ghost.style, cmoEdges(z));
  const how = { duration: ms, easing: "linear", delay: wait, fill: "backwards" };
  const f = ghost.animate(out, how);
  f.inner = ghost.firstChild.animate(inn, how);
  return f;
}
/** The box lifts off and shrinks into the bubble: a copy flies above the page (the chat clips what's outside it) from
 *  the box's edges to the bubble's, and fades into the bubble once it's there.
 *  What flickered (recorded frame by frame in the app's engine, #1676), and what the copy is now:
 *  - it was the bubble's own element with nothing behind it, so over the box and over the chat's rows its words lay
 *    on theirs: now a solid box, the bubble's fill or, for one still going (an outline, no fill), the chat's;
 *  - its words were laid out at its width, so they wrapped anew as it shrank: now laid out once, at the bubble's;
 *  - it left in one frame, and the bubble there had another look when your message had gone meanwhile (Sending's
 *    outline, then the fill): now the bubble shows under it and the copy fades away over it;
 *  - the line under your bubble (Sending…, then You · 0s ago) showed alone and changed under the flight: now your
 *    whole row waits for the copy.
 *  Until it lands the chat's last row of yours is hidden by a rule of its own for that chat, not by the row's style
 *  or class (a draw sets both back, and swaps the row for its next state mid-flight). */
function cmoFromBox(list, row, from) {
  const mine = ":scope > .mg-you:not(:has(~ .mg-you)) .mg-text";
  const bubble = row.querySelector(".mg-text");
  const b = bubble?.getBoundingClientRect(), edges = cmoEdges;
  // A message taller than the chat (a long paste, #1822): its bubble starts above the chat's top, and a copy of it,
  // drawn above the page, covered the chat's header and the window above it as it grew. It just shows, no flight.
  if (!b || !cmoFits(list, b)) return;
  const ghost = cmoCopyOf(list, row, bubble, b);
  const hide = document.head.appendChild(document.createElement("style"));
  hide.textContent = `${cmoChatSel(list)} > .mg-you:not(:has(~ .mg-you)) > * { visibility: hidden; }`;
  const at = performance.now(), arrived = cmoTakeOff();
  let to = b, flight = null;
  const gone = () => { if (list._cmoAim === aim) delete list._cmoAim; hide.remove(); ghost.remove(); arrived(); };
  const same = (r) => ["left", "top", "width", "height"].every((k) => Math.abs(r[k] - to[k]) < 1);
  const target = () => (list.isConnected ? list.querySelector(mine)?.getBoundingClientRect() : null);
  /** The copy on its way from `a` to `z`; once there (and not sent elsewhere meanwhile) it settles. */
  const fly = (a, z, ms, ease, wait) => {
    const f = (flight = cmoGlide(ghost, a, z, ms, ease, wait));
    f.finished.then(() => { if (flight === f) settle(); }, () => {});
  };
  // A draw mid-flight moved the bubble (a line landing under it, its status line changing, the chat put at its end
  // again): the copy turns to where the bubble is now, in the time it has left. It used to fly on to where the bubble
  // had been, and sat there over the line under your bubble (what the screenshot of it showed).
  const aim = () => {
    const r = target();
    if (!r?.width || same(r) || ghost.classList.contains("cmo-landed")) return;
    if (!cmoFits(list, r)) { flight?.inner.cancel(); flight?.cancel(); flight = null; return gone(); }   // moved past the chat's top
    const from = ghost.getBoundingClientRect(), was = flight;
    to = r;
    fly(from, r, Math.max(100, CMO_MS - (performance.now() - at)), cmoOut);
    was?.inner.cancel();
    was?.cancel();
  };
  list._cmoAim = aim;
  // There: your row shows under the copy, which fades away over it, and stays on it: a draw that moves the bubble
  // while it fades (a reply landing under it) moves the copy too, or it would fade where the bubble had been.
  const land = () => {
    const stay = () => { const r = target(); if (r?.width) Object.assign(ghost.style, edges(r)); };
    if (list._cmoAim === aim) list._cmoAim = stay;
    hide.remove();
    ghost.classList.add("cmo-landed");
    const out = ghost.animate({ opacity: [1, 0] }, { duration: CMO_FADE_MS, easing: "linear" });
    out.id = "cmo-out";
    const faded = cmoTakeOff(), done = () => { if (list._cmoAim === stay) delete list._cmoAim; ghost.remove(); faded(); };
    out.finished.then(done, done);
  };
  // Arrived: the draws that waited for it happen under it (your row still hidden), then it lands if the bubble is
  // still there, else goes the last bit to where it is now.
  const settle = () => {
    arrived();
    const r = target();
    if (!r?.width) return gone();
    if (same(r)) return land();
    const from = to;
    to = r;
    fly(from, r, 120, cmoOut);
  };
  fly(from, b, CMO_MS, cmoSpring, CMO_WAIT_MS);
}
