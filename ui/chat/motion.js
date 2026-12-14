// Cue UI chat — how a message lands (#1676): the box you sent from lifts off and shrinks into your new bubble, the
// agent's reply fades in where its "Thinking" line was, and a chat at its end stays at its end in every frame (box/end.js).
// 340 ms, no bounce (a spring that never overshoots). Nothing moves with reduced motion.
// Called around patchKids by the chats kept in place (chat/patch.js keptBoardChat, keptChat).

const CMO_MS = 340;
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
/** The box lifts off and shrinks into the bubble: a copy of the bubble flies above the page (the chat clips what's
 *  outside it) from the box's edges to the bubble's, and the bubble shows when it arrives. Until then the chat's last
 *  bubble of yours is hidden by a rule of its own for that chat, not by the bubble's style or the chat's class (a draw
 *  sets both back): a draw mid-flight swaps your row for its next state (Sending, then delivered), and the new bubble
 *  showed under the copy, both at once for the whole flight. */
function cmoFromBox(list, row, from) {
  const bubble = row.querySelector(".mg-text");
  if (!bubble) return;
  const b = bubble.getBoundingClientRect();
  const ghost = document.createElement("div");
  ghost.className = `${row.className} cmo-ghost`;
  ghost.setAttribute("aria-hidden", "true");
  ghost.append(bubble.cloneNode(true));
  Object.assign(ghost.style, { left: `${b.left}px`, top: `${b.top}px`, width: `${b.width}px`, height: `${b.height}px` });
  document.body.append(ghost);
  const hide = document.head.appendChild(document.createElement("style"));
  hide.textContent = `${cmoChatSel(list)} > .cv-you:not(:has(~ .cv-you)) .mg-text { visibility: hidden; }`;
  const px = (n) => `${n}px`;
  const a = ghost.animate({
    left: [px(from.left), px(b.left)], top: [px(from.top), px(b.top)],
    width: [px(from.width), px(b.width)], height: [px(from.height), px(b.height)],
  }, { duration: CMO_MS, easing: cmoEase });
  // The bubble shows in the same frame the copy goes: no frame with both, none with neither.
  const done = () => { hide.remove(); ghost.remove(); };
  a.finished.then(done, done);
}
