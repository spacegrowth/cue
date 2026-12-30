// A reply coming in grows in place (#1003, after #996's still rows on the Desk's list). While it's written, every
// update redraws the window; the chat used to flash: on the Board it was taken out of the page and put back on each
// draw (WebKit, the app's engine, has no moveBefore), and in every chat a message whose paragraphs grew in number had
// all of its insides made anew. Here a reply streams in a paragraph at a time, on the Board and in the Desk's lead
// chat: the chat never leaves the page, earlier messages are the very elements they were with the same words, the
// growing message's first paragraph is the same element (its words patched in), and a chat you follow at its end
// stays at its end.
import { test, expect, openDesk } from "./cue.mjs";

const PARAS = [
  "Found where the chat redraws on each update.",
  "Every paragraph of the message was made anew whenever their number changed, so the message flashed.",
  "- the first paragraph is kept\n- the next one goes in after it\n- pictures aren't loaded again",
  "Now the words are patched in where they are. " + "Each update touches only what changed. ".repeat(8),
  "And the chat stays at its end while you follow it.",
];
const upTo = (n) => PARAS.slice(0, n).join("\n\n");
const frames = (page) => page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));

/** Watches chat `sel` from now on: whether it leaves the page, its messages as they are now, and the first paragraph
 *  of the last part matching `growing` (the message being written). */
const watch = (page, sel, growing) => page.evaluate(([sel, growing]) => {
  const chat = document.querySelector(sel);
  const rows = [...chat.querySelectorAll(":scope > [data-key]")];
  const grow = [...chat.querySelectorAll(growing)].at(-1);
  // Its messages (yours and the agent's), not the line saying what it's doing now: that one changes.
  window.__w = { chat, left: [], first: grow?.querySelector("p"), rows: rows.filter((el) => /^[ay]:/.test(el.dataset.key) && !el.contains(grow)).map((el) => {
    const words = el.querySelector(".mg-text") || el;
    return { el, key: el.dataset.key, words, text: words.textContent };
  }) };
  new MutationObserver((ms) => { for (const m of ms) for (const n of m.removedNodes) if (n === chat || n.contains?.(chat)) window.__w.left.push(n.className || n.nodeName); })
    .observe(document, { childList: true, subtree: true });
  return { rows: window.__w.rows.length, first: !!window.__w.first };
}, [sel, growing]);
const changed = (page, sel) => page.evaluate((sel) => {
  const w = window.__w;
  return {
    left: w.left,
    same: document.querySelector(sel) === w.chat && w.chat.isConnected,
    gone: w.rows.filter((r) => !r.el.isConnected || r.el.parentElement !== w.chat).map((r) => r.key),
    reworded: w.rows.filter((r) => !r.words.isConnected || !r.el.contains(r.words) || r.words.textContent !== r.text).map((r) => r.key),
    firstKept: !!w.first?.isConnected,
  };
}, sel);
// Its scroll height without a glide's transform (box/end.js boxScrollHeight, #2081): a chat gliding to its end is there.
const atEnd = (loc) => loc.evaluate((el) => boxAtEnd(el));

test("a reply streaming into the Board's chat grows in place, earlier messages untouched, the chat at its end (#1003, without moveBefore)", async ({ page, cue }) => {
  await page.addInitScript(() => { delete Element.prototype.moveBefore; });
  await page.setViewportSize({ width: 1200, height: 700 });
  await cue.open("board-waiting");
  // relay's chat open (the Board opens on the newest ask, api's).
  await page.locator('.nrow[data-big="n1"]').click();
  // relay at work: its live turn says the reply so far, a paragraph at a time.
  const say = (n) => cue.override("session_steps", ({ sessionId }, [text, n]) => {
    const T = (globalThis.__t0 ??= Date.now() - 20000);
    return sessionId !== "relay" ? { version: 1, turns: [] } : { version: n, turns: [{ at_ms: T, prompt: "why does it flicker", more: 0, items: [
      { t: "step", id: "s0", kind: "read", verb: "Read", subject: "patch.js", mono: true, result: "300 lines", bad: false, done: true, at_ms: T + 1000 },
      { t: "say", text, at_ms: T + 2000 },
    ] }] };
  }, [upTo(n), n]);
  await say(1);
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "relay"), t0 = Date.now() - 600000;
    for (let k = 0; k < 8; k++) s.thread.push({ role: k % 2 ? "you" : "agent", text: `Earlier ${k}: ` + "some words about it. ".repeat(10), at_ms: t0 + k * 1000 });
    s.thread.push({ role: "you", text: "why does it flicker", at_ms: Date.now() - 20000 });
    s.state = "working";
  });
  const chat = page.locator(".active-pane [data-chat]");
  await expect(chat).toContainText(PARAS[0]);
  await chat.evaluate((el) => { el.scrollTop = el.scrollHeight; });
  await frames(page);
  const w = await watch(page, ".active-pane [data-chat]", ".stx-say");
  expect(w.rows).toBeGreaterThan(4);
  expect(w.first, "the growing message has a paragraph").toBe(true);

  for (let n = 2; n <= PARAS.length; n++) {
    await say(n);
    await cue.change((st, n) => { st.sessions.find((x) => x.session_id === "relay").doing = `Writing ${n}`; }, n);
    await expect(chat).toContainText(PARAS[n - 1].split("\n")[0].replace(/^- /, ""));
    await frames(page);
    expect(await atEnd(chat), `at its end after paragraph ${n}`).toBe(true);
  }
  const c = await changed(page, ".active-pane [data-chat]");
  expect(c.left, "the chat never left the page").toEqual([]);
  expect(c.same).toBe(true);
  expect(c.gone, "earlier messages are the same elements").toEqual([]);
  expect(c.reworded, "earlier messages keep their words").toEqual([]);
  expect(c.firstKept, "the growing message's first paragraph is the same element").toBe(true);
});

test("a lead reply growing on the Desk is patched in place: its first paragraph kept, the chat at its end (#1003)", async ({ page, cue }) => {
  await page.addInitScript(() => { delete Element.prototype.moveBefore; });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "lead"), t0 = Date.now() - 60000;
    for (let k = 0; k < 6; k++) s.thread.push({ role: k % 2 ? "you" : "agent", text: `Lead line ${k}: ` + "words. ".repeat(20), at_ms: t0 + k * 1000 });
    s.thread.push({ role: "agent", text, at_ms: Date.now() - 1000 });
    s.state = "working";
  }, upTo(1));
  const lead = page.locator(".dk-right .dk-chat");
  await expect(lead).toContainText(PARAS[0]);
  await lead.evaluate((el) => { el.scrollTop = el.scrollHeight; el.dispatchEvent(new Event("scroll")); });
  await frames(page);
  const w = await watch(page, ".dk-right .dk-chat", ".cv-agent .mg-text");
  expect(w.first).toBe(true);
  for (let n = 2; n <= PARAS.length; n++) {
    await cue.change((st, text) => { const s = st.sessions.find((x) => x.session_id === "lead"); s.thread.at(-1).text = text; }, upTo(n));
    await expect(lead).toContainText(PARAS[n - 1].split("\n")[0].replace(/^- /, ""));
    await frames(page);
    expect(await atEnd(lead), `at its end after paragraph ${n}`).toBe(true);
  }
  const c = await changed(page, ".dk-right .dk-chat");
  expect(c.left).toEqual([]);
  expect(c.same).toBe(true);
  expect(c.gone).toEqual([]);
  expect(c.reworded).toEqual([]);
  expect(c.firstKept, "the growing reply's first paragraph is the same element").toBe(true);
});
