// More of #2081 (chat-smooth.spec.mjs has the rest): only what's new moves, so a chat is kept in place through a
// draw, never drawn afresh for something new in it: the Board's as a turn's first steps land, a loop's in Loops.
import { test, expect, openDesk } from "./cue.mjs";

/** The same element (and its first message) before and after `act`. */
async function keptThrough(page, sel, act) {
  await page.evaluate((sel) => { const c = document.querySelector(sel); window.__kept = { c, row: c.querySelector(".cv-agent, .cv-you") }; }, sel);
  await act();
  return page.evaluate((sel) => { const c = document.querySelector(sel); return { chat: c === window.__kept.c, row: !!window.__kept.row?.isConnected }; }, sel);
}

test("the Board's chat is kept in place when a new turn's first steps land", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n1"]').click();
  const sel = "#app .active-pane [data-chat]";
  await expect(page.locator(sel).locator(".stx").first()).toBeVisible();
  const r = await keptThrough(page, sel, async () => {
    // Its feed holds the log's end: the new turn alone, the older ones out of it.
    await page.evaluate(() => {
      const T = Date.now() - 5000;
      const turns = [{ at_ms: T, prompt: "go on", more: 0, items: [{ t: "step", id: "n0", kind: "read", verb: "Read", subject: "fresh.js", mono: true, result: "", bad: false, done: true, at_ms: T + 1000 }] }];
      CueBridge.override("session_steps", ({ sessionId }) => ({ version: 99, turns: sessionId === "relay" ? turns : [] }));
    });
    await cue.change((st) => Object.assign(st.sessions.find((s) => s.session_id === "relay"), { state: "working", doing: "Read fresh.js", doing_ms: Date.now() }));
    await expect(page.locator(sel)).toContainText("fresh.js");
  });
  expect(r, "the same chat, its messages kept").toEqual({ chat: true, row: true });
});

test("a loop's chat in Loops is kept in place through a draw and a new reply", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const sel = ".lpv-mid .lpv-chat";
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "agent", text: "There first.", at_ms: Date.now() - 1000, images: [] }); });
  await expect(page.locator(sel).locator(".cv-agent, .cv-you").first()).toBeVisible();
  const r = await keptThrough(page, sel, async () => {
    await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "agent", text: "Kept in place.", at_ms: Date.now(), images: [] }); });
    await expect(page.locator(sel)).toContainText("Kept in place.");
  });
  expect(r, "the same chat, its messages kept").toEqual({ chat: true, row: true });
});

/** From now, every frame of chat `sel`: its rows' screen tops by key, its scroll, the screen top of the words `text`
 *  (wherever they are) and the key of the row holding them, whether a Full reply is open, and each fade (opacity)
 *  on those words or in a Full reply. */
const record = (page, sel, text) => page.evaluate(([sel, text]) => {
  const F = (window.__F = { frames: [], fades: [] }), seen = new Set();
  const loop = () => {
    const c = document.querySelector(sel), rows = {};
    for (const r of c.children) if (r.dataset.key) rows[r.dataset.key] = r.getBoundingClientRect().top;
    const n = document.evaluate(`.//text()[contains(., "${text}")]`, c, null, 9, null).singleNodeValue;
    let words = null, row = n?.parentElement;
    if (n) { const rg = document.createRange(); rg.selectNodeContents(n); words = rg.getBoundingClientRect().top; }
    while (row && row.parentElement !== c) row = row.parentElement;
    for (const a of document.getAnimations()) {
      const t = a.effect?.target, op = (a.effect?.getKeyframes?.() || []).some((k) => "opacity" in k);
      if (!op || seen.has(a) || !t || !c.contains(t)) continue;
      seen.add(a);
      if ((n && t.contains(n)) || t.closest(".rf")) F.fades.push({ cls: String(t.className), words: !!n && t.contains(n) });
    }
    F.frames.push({ rows, words, key: row?.dataset.key || null, top: c.scrollTop, open: !!c.querySelector(".rf.open") });
    F.raf = requestAnimationFrame(loop);
  };
  loop();
}, [sel, text]);
const recorded = (page) => page.evaluate(() => { cancelAnimationFrame(window.__F.raf); return window.__F; });
/** Every scrollTop set by code on chat `sel` that moved it (to where), from now. */
const countSets = (page, sel) => page.evaluate((sel) => {
  const c = document.querySelector(sel), d = Object.getOwnPropertyDescriptor(Element.prototype, "scrollTop");
  window.__sets = [];
  Object.defineProperty(c, "scrollTop", { configurable: true, get() { return d.get.call(this); }, set(v) { const was = d.get.call(this); d.set.call(this, v); if (d.get.call(this) !== was) window.__sets.push(d.get.call(this)); } });
}, sel);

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

test("a turn ending: its reply's words stay as they are, and the rows above don't jump as its steps go", async ({ page, cue }) => {
  const chat = await openItemLive(page, cue);
  const T = await page.evaluate(() => Date.now() - 20000);
  // The turn's feed (a new version of it each time, as Cue's is when the turn ends).
  const feed = () => page.evaluate((T) => {
    const items = Array.from({ length: 6 }, (_, i) => ({ t: "step", id: `s${i}`, kind: "read", verb: "Read", subject: `file${i}.js`, mono: true, result: "", bad: false, done: true, at_ms: T + 1000 + i * 500 }));
    items.push({ t: "say", id: "say-1", text: "All done: the glide covers it.", at_ms: T + 5000 });
    const v = (window.__feedV = (window.__feedV || 6) + 1);
    CueBridge.override("session_steps", ({ sessionId }) => ({ version: v, turns: sessionId === "host" ? [{ at_ms: T, prompt: "go on", more: 0, items }] : [] }));
  }, T);
  await feed();
  await cue.change((st, T) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "you", text: "go on", at_ms: T });
    Object.assign(s, { state: "working", doing: "Writing", doing_ms: Date.now(), since_ms: T });
  }, T);
  await expect(chat.locator('[data-key^="t:"]')).toContainText("All done");
  await page.waitForTimeout(500);
  await record(page, ITEM, "All done");
  await feed();
  await cue.change((st, T) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "agent", text: "All done: the glide covers it.", at_ms: T + 5000 });
    Object.assign(s, { state: "waiting", doing: "" });
  }, T);
  await expect(chat.locator('[data-key^="a:"]').filter({ hasText: "All done" })).toHaveCount(1);
  await page.waitForTimeout(600);
  const F = await recorded(page), i = F.frames.findIndex((f) => /^a:/.test(f.key || ""));
  const before = F.frames[i - 1], after = F.frames[i];
  expect(before?.key, "the words were in the live turn's row, then in the reply's").toMatch(/^t:/);
  expect(Math.abs(after.words - before.words), "the reply's words where they were").toBeLessThan(2);
  const moves = F.frames.slice(1).map((f, j) => Math.abs(f.words - F.frames[j].words));
  expect(Math.max(...moves), "the reply's words never jump").toBeLessThan(30);
  expect(F.fades.filter((f) => f.words), "the reply's words never fade again").toEqual([]);
  // The last row above the turn: where it was as the steps went, then gliding down into their place.
  const ref = Object.keys(before.rows).filter((k) => k in after.rows && before.rows[k] < before.words - 40).sort((a, b) => before.rows[b] - before.rows[a])[0];
  expect(Math.abs(after.rows[ref] - before.rows[ref]), `row ${ref} where it was`).toBeLessThan(2);
  expect(await chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight), "at its end").toBeLessThan(2);
});

const FOLDED = `Fixed the header: it centres on its own box now.\nTests pass.\n\n<!-- full reply -->\n\n${Array.from({ length: 40 }, (_, i) => `- line ${i + 1} of what changed`).join("\n")}`;
test("Full reply opening and folding: one scroll each, its button where it was, the text fading in, then gliding into view", async ({ page, cue }) => {
  await page.goto("app.html?scenario=desk&latency=0");
  await page.locator('#app [data-view="board"]').waitFor();
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, folded) => {
    const s = st.sessions.find((x) => x.session_id === "site"), t0 = Date.now() - 6_000_000;
    s.thread = Array.from({ length: 12 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: i % 2 ? `Answer ${i}.\n\n${"A line of the answer. ".repeat(12)}` : `Question ${i}?`, at_ms: t0 + i * 60000, images: [] }));
    s.thread.push({ role: "you", text: "And the header?", at_ms: t0 + 900000, images: [] }, { role: "agent", text: folded, at_ms: t0 + 960000, images: [] });
  }, FOLDED);
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const sel = ".active-pane [data-chat]", chat = page.locator(sel), btn = chat.locator(".rf-btn");
  await expect(btn).toBeVisible();
  await expect.poll(() => page.evaluate(() => stepFeeds.size > 0)).toBe(true);
  await page.waitForTimeout(900);
  await chat.evaluate((c) => { c.scrollTop = c.scrollHeight; });
  await page.waitForTimeout(300);
  for (const open of [true, false]) {
    await countSets(page, sel);
    await record(page, sel, "Full reply");
    await btn.click();
    await expect(chat.locator(".rf.open")).toHaveCount(open ? 1 : 0);
    await page.waitForTimeout(900);
    const F = await recorded(page), sets = await page.evaluate(() => window.__sets), i = F.frames.findIndex((f) => f.open === open);
    const what = open ? "opening" : "folding";
    expect(sets.length, `${what}: one scroll (${sets})`).toBeLessThanOrEqual(1);
    expect(Math.abs(F.frames[i].words - F.frames[i - 1].words), `${what}: Full reply where it was as it changed`).toBeLessThan(2);
    // Where it moves from there (up into view; down where the chat stops short at its end), it glides: over frames.
    const moves = F.frames.slice(i + 1).map((f, j) => Math.abs(f.words - F.frames[i + j].words)), total = Math.abs(F.frames.at(-1).words - F.frames[i].words);
    if (total > 20) {
      expect(moves.filter((m) => m > 0.5).length, `${what}: a glide, not a jump`).toBeGreaterThanOrEqual(4);
      expect(Math.max(...moves), `${what}: a glide, not a jump`).toBeLessThan(total * 0.6);
    }
    if (open) {
      expect(F.fades.filter((f) => !f.words).length, "opened: its text fades in").toBeGreaterThan(0);
      expect(F.frames.at(-1).words, "opened: it came up into view").toBeLessThan(F.frames[i].words - 20);
    }
  }
});

