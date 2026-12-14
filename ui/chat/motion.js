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
/** A spring with no overshoot (critically damped) as a CSS linear() easing, or a close curve where linear() is unknown. */
const cmoEase = (() => {
  const pts = [];
  for (let i = 0; i <= 24; i++) { const w = 9.2 * i / 24; pts.push(+(1 - (1 + w) * Math.exp(-w)).toFixed(4)); }
  pts[24] = 1;
  const lin = `linear(${pts.join(", ")})`;
  return typeof CSS !== "undefined" && CSS.supports?.("animation-timing-function", lin) ? lin : "cubic-bezier(.2, .8, .2, 1)";
})();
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
  const box = ta.closest(".field, .dk-box, .m-dk-box") || ta;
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
const cmoPx = (n) => `${n}px`;
const cmoClear = (c) => !c || c === "transparent" || /,\s*0\)$/.test(c);
/** The colour behind `el`: its nearest fill, its own or an ancestor's. */
function cmoBehind(el) {
  for (; el; el = el.parentElement) { const c = getComputedStyle(el).backgroundColor; if (!cmoClear(c)) return c; }
  return "Canvas";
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
  if (!bubble) return;
  const b = bubble.getBoundingClientRect(), edges = cmoEdges;
  const ghost = cmoCopyOf(list, row, bubble, b);
  const hide = document.head.appendChild(document.createElement("style"));
  hide.textContent = `${cmoChatSel(list)} > .mg-you:not(:has(~ .mg-you)) > * { visibility: hidden; }`;
  const glide = (a, z, ms, easing) => ghost.animate({ left: [cmoPx(a.left), cmoPx(z.left)], top: [cmoPx(a.top), cmoPx(z.top)],
    width: [cmoPx(a.width), cmoPx(z.width)], height: [cmoPx(a.height), cmoPx(z.height)] }, { duration: ms, easing });
  const at = performance.now();
  let to = b, flight = null;
  const gone = () => { if (list._cmoAim === aim) delete list._cmoAim; hide.remove(); ghost.remove(); };
  const same = (r) => ["left", "top", "width", "height"].every((k) => Math.abs(r[k] - to[k]) < 1);
  const target = () => (list.isConnected ? list.querySelector(mine)?.getBoundingClientRect() : null);
  /** The copy on its way from `a` to `z`; once there (and not sent elsewhere meanwhile) it settles. */
  const fly = (a, z, ms, easing) => {
    const f = (flight = glide(a, z, ms, easing));
    f.finished.then(() => { if (flight === f) settle(); }, () => {});
  };
  // A draw mid-flight moved the bubble (a line landing under it, its status line changing, the chat put at its end
  // again): the copy turns to where the bubble is now, in the time it has left. It used to fly on to where the bubble
  // had been, and sat there over the line under your bubble (what the screenshot of it showed).
  const aim = () => {
    const r = target();
    if (!r?.width || same(r) || ghost.classList.contains("cmo-landed")) return;
    const from = ghost.getBoundingClientRect(), was = flight;
    to = r;
    Object.assign(ghost.style, edges(r));
    fly(from, r, Math.max(100, CMO_MS - (performance.now() - at)), "cubic-bezier(.2, .8, .2, 1)");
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
    const done = () => { if (list._cmoAim === stay) delete list._cmoAim; ghost.remove(); };
    out.finished.then(done, done);
  };
  // Arrived: it lands if the bubble is still there, else goes the last bit to where it is now.
  const settle = () => {
    const r = target();
    if (!r?.width) return gone();
    if (same(r)) return land();
    const from = to;
    to = r;
    Object.assign(ghost.style, edges(r));
    fly(from, r, 120, "cubic-bezier(.3, 0, .2, 1)");
  };
  fly(from, b, CMO_MS, cmoEase);
}
