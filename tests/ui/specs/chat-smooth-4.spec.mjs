// More of #2081 (chat-smooth{,-2,-3}.spec.mjs have the rest): as a chat at its end grows, each row already on screen
// glides from where it was seen, so the rows below where it grew (your message, the status line) don't jump down and
// glide back; content already shown keeps its row (the Board's older turns as a new turn's steps land, a turn's head
// as its reply lands); a status line already showing doesn't fade again as its words change; nothing fades on a draw
// with nothing new.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

/** From now, every frame of chat `sel`: its rows' screen tops by key, the rows with a transform animation running,
 *  and each fade in (opacity from 0) started on something in it: the key of its row, its classes. */
const record = (page, sel) => page.evaluate((sel) => {
  const F = (window.__F = { frames: [], fades: [] }), seen = new Set();
  const rowOf = (c, t) => { while (t && t.parentElement !== c) t = t.parentElement; return t; };
  const loop = () => {
    const c = document.querySelector(sel), rows = {}, moving = [];
    for (const r of c?.children || []) if (r.dataset.key) rows[r.dataset.key] = r.getBoundingClientRect().top;
    for (const a of document.getAnimations()) {
      const t = a.effect?.target, kf = a.effect?.getKeyframes?.() || [];
      if (!t || !c?.contains(t)) continue;
      if (kf.some((k) => "transform" in k) && t.parentElement === c && a.playState === "running") moving.push(t.dataset.key);
      if (seen.has(a) || String(kf[0]?.opacity) !== "0") continue;
      seen.add(a);
      F.fades.push({ key: rowOf(c, t)?.dataset.key || null, cls: String(t.className) });
    }
    const b = c?.getBoundingClientRect();
    F.frames.push({ rows, moving, top: c?.scrollTop, vt: b?.top, vb: b?.bottom });
    F.raf = requestAnimationFrame(loop);
  };
  loop();
}, sel);
const recorded = (page) => page.evaluate(() => { cancelAnimationFrame(window.__F.raf); return window.__F; });
/** Each move of a row on screen by more than 4 px from one frame to the next that no glide of its own carried (it wasn't
 *  gliding the frame before): a jump. */
function jumps(F) {
  const out = [];
  F.frames.forEach((f, i) => {
    const p = F.frames[i - 1];
    if (!p) return;
    for (const [k, y] of Object.entries(f.rows)) if (k in p.rows && p.rows[k] > p.vt - 60 && p.rows[k] < p.vb && Math.abs(y - p.rows[k]) > 4 && !p.moving.includes(k)) out.push(`${k} ${Math.round(p.rows[k])}->${Math.round(y)}`);
  });
  return out;
}

const ITEM = '.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="host"]';
/** The Desk as the app runs it (motion on, a real clock), item d5's chat open at its end, 16 messages in it. */
async function openItemLive(page, cue) {
  await page.goto("app.html?scenario=desk&latency=0");
  await page.locator('#app [data-view="board"]').waitFor();
  const t0 = await page.evaluate(() => Date.now() - 120000);
  await cue.change((st, t0) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, stopped: true, said: [], latest: "" });
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread = Array.from({ length: 16 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: `Earlier message ${i + 1}\n\n${"A line of words. ".repeat(14)}`, at_ms: t0 - (19 - i) * 60000 }));
    Object.assign(s, { state: "waiting", doing: "" });
  }, t0);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator(ITEM);
  await expect(chat).toContainText("Earlier message 16");
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(2);
  await page.waitForTimeout(400);
  return chat;
}
const para = (i) => `Paragraph ${i}: ${"what was found and what changes, in a line or two of words. ".repeat(3)}`;
/** Session `sid`'s feed: one turn from `T`, its steps and `n` paragraphs said so far. */
const feed = (page, sid, T, n) => page.evaluate(([sid, T, text]) => {
  const items = Array.from({ length: 3 }, (_, i) => ({ t: "step", id: `s${i}`, kind: "read", verb: "Read", subject: `file${i}.js`, mono: true, result: "", bad: false, done: true, at_ms: T + 1000 + i * 500 }));
  if (text) items.push({ t: "say", id: "say-1", text, at_ms: T + 4000 });
  const v = (window.__feedV = (window.__feedV || 6) + 1);
  CueBridge.override("session_steps", ({ sessionId }) => ({ version: v, turns: sessionId === sid ? [{ at_ms: T, prompt: "go on", more: 0, items }] : [] }));
}, [sid, T, Array.from({ length: n }, (_, i) => para(i + 1)).join("\n\n")]);

test("a reply growing at the end: rows glide from where they were seen, none below it jumps; the status line doesn't fade again", async ({ page, cue }) => {
  const chat = await openItemLive(page, cue);
  const T = await page.evaluate(() => Date.now() - 20000);
  await record(page, ITEM);
  // You send: your message comes in above the status line, which doesn't jump down and back.
  await cue.change((st, T) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "you", text: "go on", at_ms: T });
    Object.assign(s, { state: "working", doing: "Reading", doing_ms: Date.now(), since_ms: T });
  }, T);
  await page.waitForTimeout(500);
  await feed(page, "host", T, 1);
  await cue.change((st) => Object.assign(st.sessions.find((x) => x.session_id === "host"), { doing: "Writing", doing_ms: Date.now() }));
  await expect(chat).toContainText("Paragraph 1");
  await page.waitForTimeout(500);
  for (let n = 2; n <= 4; n++) {
    await feed(page, "host", T, n);
    await cue.change((st, n) => Object.assign(st.sessions.find((x) => x.session_id === "host"), { doing: `Writing ${n}`, doing_ms: Date.now() }), n);
    await expect(chat).toContainText(`Paragraph ${n}`);
    await page.waitForTimeout(350);
  }
  await page.waitForTimeout(300);
  const F = await recorded(page);
  expect(jumps(F), "no row jumps").toEqual([]);
  expect(F.frames.some((f) => f.moving.length), "rows above glide").toBe(true);
  expect(F.fades.filter((f) => f.key === "where"), "the status line doesn't fade again as its words change").toEqual([]);
});

test("a turn ending: its head (already showing) doesn't fade in again", async ({ page, cue }) => {
  const chat = await openItemLive(page, cue);
  const T = await page.evaluate(() => Date.now() - 20000);
  await feed(page, "host", T, 2);
  await cue.change((st, T) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "you", text: "go on", at_ms: T });
    Object.assign(s, { state: "working", doing: "Writing", doing_ms: Date.now(), since_ms: T });
  }, T);
  await expect(chat).toContainText("Paragraph 2");
  await page.waitForTimeout(500);
  await record(page, ITEM);
  await cue.change((st, [T, text]) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "agent", text, at_ms: T + 4000 });
    Object.assign(s, { state: "waiting", doing: "" });
  }, [T, `${para(1)}\n\n${para(2)}`]);
  await expect(chat.locator('[data-key^="a:"]').filter({ hasText: "Paragraph 2" })).toHaveCount(1);
  await page.waitForTimeout(600);
  const F = await recorded(page);
  expect(F.fades.filter((f) => /^th:/.test(f.key || "")), "the turn's head doesn't fade in again").toEqual([]);
  expect(F.fades.filter((f) => f.key === "where"), "the status line doesn't fade again").toEqual([]);
});

test("the Board's chat as a new turn's first steps land: the older turns' steps stay, nothing jumps", async ({ page, cue }) => {
  await cue.open("board-waiting");
  const T = await page.evaluate(() => Date.now() - 600000);
  // Two older turns in its feed, each with its steps and reply, and enough before them to scroll.
  await page.evaluate((T) => {
    const turn = (at, n) => ({ at_ms: at, prompt: `ask ${n}`, more: 0, items: Array.from({ length: 4 }, (_, i) => ({ t: "step", id: `o${n}-${i}`, kind: "read", verb: "Read", subject: `old${n}-${i}.js`, mono: true, result: "", bad: false, done: true, at_ms: at + 1000 + i * 500 })) });
    CueBridge.override("session_steps", ({ sessionId }) => ({ version: 5, turns: sessionId === "relay" ? [turn(T + 60000, 1), turn(T + 180000, 2)] : [] }));
  }, T);
  await cue.change((st, T) => {
    const s = st.sessions.find((x) => x.session_id === "relay");
    s.thread = Array.from({ length: 12 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: `Earlier ${i + 1}\n\n${"Some words here. ".repeat(14)}`, at_ms: T - (12 - i) * 60000, images: [] }));
    s.thread.push({ role: "you", text: "ask 1", at_ms: T + 60000 - 1, images: [] }, { role: "agent", text: "Answer one.", at_ms: T + 120000, images: [] },
      { role: "you", text: "ask 2", at_ms: T + 180000 - 1, images: [] }, { role: "agent", text: "Answer two.", at_ms: T + 240000, images: [] });
  }, T);
  await page.locator('.nrow[data-big="n1"]').click();
  const sel = "#app .active-pane [data-chat]", chat = page.locator(sel);
  await expect(chat).toContainText("old2-3.js");
  await chat.evaluate((c) => { c.scrollTop = c.scrollHeight; });
  await page.waitForTimeout(600);
  const had = await chat.evaluate((c) => [...c.children].map((r) => r.dataset.key).filter((k) => /^t:/.test(k || "")));
  await record(page, sel);
  await page.evaluate((T) => {
    const at = Date.now() - 3000;
    CueBridge.override("session_steps", ({ sessionId }) => ({ version: 99, turns: sessionId === "relay" ? [{ at_ms: at, prompt: "go on", more: 0, items: [{ t: "step", id: "n0", kind: "read", verb: "Read", subject: "fresh.js", mono: true, result: "", bad: false, done: true, at_ms: at + 1000 }] }] : [] }));
  }, T);
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "relay");
    s.thread.push({ role: "you", text: "go on", at_ms: Date.now() - 3500, images: [] });
    Object.assign(s, { state: "working", doing: "Read fresh.js", doing_ms: Date.now() });
  });
  await expect(chat).toContainText("fresh.js");
  await page.waitForTimeout(600);
  const F = await recorded(page);
  const now = await chat.evaluate((c) => [...c.children].map((r) => r.dataset.key));
  expect(had.filter((k) => !now.includes(k)), "the older turns' steps stay").toEqual([]);
  expect(jumps(F), "no row jumps").toEqual([]);
});

test("a loop's chat: its status line keeps its row, and a draw with nothing new fades nothing", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const sel = ".lpv-mid .lpv-chat";
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "lead"), { state: "working", doing: "Reading", doing_ms: Date.now() }).thread.push({ role: "agent", text: "There first.", at_ms: Date.now() - 1000, images: [] }); });
  await expect(page.locator(sel).locator(".cv-agent, .cv-you").first()).toBeVisible();
  await page.waitForTimeout(500);
  expect(await page.locator(sel).evaluate((c) => [...c.querySelectorAll(":scope > .mg-status")].map((r) => r.dataset.key)), "its status line keyed").toEqual(["where"]);
  await record(page, sel);
  await cue.change(() => {});
  await page.evaluate(() => { renderMain(); renderMain(); });
  await page.waitForTimeout(500);
  const F = await recorded(page);
  expect(F.fades, "nothing fades").toEqual([]);
});

test("an item's page opening: what its chat loads as it opens (its thread, its steps, earlier pages) plays nothing", async ({ page, cue }) => {
  // As desk-item-asked.spec.mjs opens it (the scenario's clock, its holder's thread and Cue's log as it has them: an
  // earlier page goes in under what you asked as it opens; your words first), but with motion on (no still=1).
  await page.clock.setFixedTime(NOW);
  await page.goto("app.html?scenario=desk&latency=0");
  await page.locator('#app [data-view="board"]').waitFor();
  await cue.change((st) => {
    const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5");
    it.filed_from = { text: "Hosted sessions can't open the canvas: the button does nothing.", images: [], at: it.created * 1000 };
  });
  await openDesk(page);
  // Every animation started in the Desk's open chat from the click on: from script (a fade, a glide) or from CSS (a
  // step's or a paragraph's `reveal`).
  await page.evaluate(() => {
    const M = (window.__M = []), inChat = (el) => !!el?.closest?.(".dk-right .dk-chat");
    // Its holder's steps in its last turn, read as the chat opens (chat/thread.js loadSteps).
    const T = sessionOf("host").thread.filter((e) => e.role === "you").at(-1).at_ms;
    const items = ["a.js", "b.js"].map((f, i) => ({ t: "step", id: `open-${i}`, kind: "read", verb: "Read", subject: f, mono: true, result: "", bad: false, done: true, at_ms: T + 1000 + i * 500 }));
    CueBridge.override("session_steps", ({ sessionId }) => ({ version: 99, turns: sessionId === "host" ? [{ at_ms: T, prompt: "go on", more: 0, items }] : [] }));
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (kf, o) {
      if (inChat(this)) M.push(`${this.className} ${this.closest("[data-key]")?.dataset.key} ${JSON.stringify(kf)}`);
      return animate.call(this, kf, o);
    };
    document.addEventListener("animationstart", (e) => { if (inChat(e.target) && e.target.getAnimations().some((a) => a.effect.getTiming().iterations !== Infinity)) M.push(`${e.target.className} ${e.animationName}`); }, true);
  });
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect(page.locator(ITEM).locator(".dkn-iasked")).toHaveCount(1);
  await page.waitForTimeout(600);
  await expect(page.locator(ITEM).locator(".stx-line")).toHaveCount(2);
  expect(await page.evaluate(() => window.__M), "nothing animates in the chat as it opens").toEqual([]);
});
