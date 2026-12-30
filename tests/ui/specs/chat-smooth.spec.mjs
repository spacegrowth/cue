// New messages and changes in a chat move in smoothly (#2081, chat/motion.js, box/end.js): your own message is simply
// there; what's new fades in, short, on the design system's timings; a chat at its end glides to its new end (no
// single-frame jump); a chat you scrolled up in is never pulled; only what's new moves; several rows in one draw move
// as one; with reduced motion nothing moves; a selection and the read-aloud highlight survive it.
// These specs open the window WITHOUT ?still=1 and without the fake clock (as tests/ui/load.js would otherwise still
// every animation), so the motion runs as it would.
import { test, expect, openDesk } from "./cue.mjs";

const CHAT = '.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="host"]';
const BOX = ".dk-right .foot:not(.held) .composer textarea";
const words = (n) => "A line of words. ".repeat(n);

/** The window opened as the app runs it: CSS animations on, a real clock. */
async function openLive(page, scenario) {
  await page.goto(`app.html?scenario=${scenario}&latency=0`);
  await page.locator('#app [data-view="board"]').waitFor();
}
/** The Desk with item d5's chat open, 16 messages in it (it scrolls), its holder done. */
async function openItem(page, cue, { open = true } = {}) {
  await openLive(page, "desk");
  const t0 = await page.evaluate(() => Date.now() - 120000);
  await cue.change((st, [t0, text]) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, stopped: true, said: [], latest: "" });
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread = [];
    for (let n = 1; n <= 16; n++) s.thread.push({ role: n % 2 ? "you" : "agent", text: `Earlier message ${n}\n\n${text}`, at_ms: t0 - (20 - n) * 60000 });
    Object.assign(s, { state: "waiting", doing: "" });
  }, [t0, words(14)]);
  await openDesk(page);
  if (!open) return page.locator(CHAT);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator(CHAT);
  await expect(chat).toContainText("Earlier message 16");
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(2);
  await page.waitForTimeout(400);   // what the opening draws settle
  return chat;
}
const reply = (cue, text) => cue.change((st, text) => { st.sessions.find((x) => x.session_id === "host").thread.push({ role: "agent", text, at_ms: Date.now() }); }, text);

/** Records every frame from now: the chat's scroll, each row's screen top (by key), and every finite animation in the
 *  chat (CSS or not) with its start time, length and what it moves. Also notes each row of yours as it first shows. */
const watch = (page, sel = CHAT) => page.evaluate((sel) => {
  const W = (window.__W = { frames: [], anims: new Map(), mine: [], ghosts: 0, hidden: 0 });
  new MutationObserver((recs) => { for (const r of recs) for (const n of r.addedNodes) if (n.nodeType === 1 && (n.classList.contains("cmo-ghost") || n.localName === "style")) W.ghosts++; })
    .observe(document.documentElement, { childList: true, subtree: true });
  const seen = new Set();
  const loop = () => {
    const c = document.querySelector(sel);
    if (c) {
      const rows = {};
      for (const r of c.children) if (r.dataset.key) rows[r.dataset.key] = r.getBoundingClientRect().top;
      W.frames.push({ t: performance.now(), top: c.scrollTop, gap: c.scrollHeight - c.scrollTop - c.clientHeight, rows, el: c });
      for (const a of document.getAnimations()) {
        const el = a.effect?.target;
        if (!el || !c.contains(el) || a.effect.getTiming().iterations === Infinity) continue;
        const was = W.anims.get(a);
        if (was) { if (was.start == null) was.start = a.startTime; continue; }
        const props = [...new Set((a.effect.getKeyframes?.() || []).flatMap((k) => Object.keys(k)).filter((p) => !["offset", "computedOffset", "easing", "composite"].includes(p)))];
        const from = (a.effect.getKeyframes?.() || [])[0]?.transform || "";
        W.anims.set(a, { key: el.closest("[data-key]")?.dataset.key || "", cls: String(el.className), row: el.parentElement === c, start: a.startTime, ms: a.effect.getTiming().duration, props, name: a.animationName || a.id || "", from });
      }
      for (const r of c.querySelectorAll(".cv-you")) {
        if (seen.has(r)) continue;
        seen.add(r);
        const b = r.querySelector(".mg-text");
        let op = 1;
        for (let e = b; e && e !== c; e = e.parentElement) op *= +getComputedStyle(e).opacity;
        // Sending's own look is a lighter bubble (messages.css .msg-sending, .65): a state, not an effect.
        W.mine.push({ text: r.textContent, op, shows: !!b && getComputedStyle(b).visibility === "visible" && op > 0.6 });
      }
    }
    W.raf = requestAnimationFrame(loop);
  };
  loop();
}, sel);
const stop = (page) => page.evaluate(() => {
  const W = window.__W;
  cancelAnimationFrame(W.raf);
  for (const [a, x] of W.anims) if (x.start == null) x.start = a.startTime;
  return { frames: W.frames.map(({ el, ...f }) => f), anims: [...W.anims.values()], mine: W.mine, ghosts: W.ghosts, same: W.frames.every((f) => f.el === W.frames[0].el) };
});
/** Row `key`'s screen top frame by frame: how far it went in all, in how many frames, and its biggest step. */
function path(frames, key) {
  const tops = frames.map((f) => f.rows[key]).filter((v) => v != null);
  const steps = tops.slice(1).map((v, i) => v - tops[i]).filter((d) => Math.abs(d) > 0.5);
  return { total: tops.length ? tops.at(-1) - tops[0] : 0, frames: steps.length, max: Math.max(0, ...steps.map(Math.abs)) };
}
const lastKey = (chat, sel = ".cv-agent") => chat.evaluate((c, sel) => [...c.children].filter((r) => r.matches(sel)).at(-1).dataset.key, sel);

test("your own message shows at once after Send, no copy flying and no row hidden, and no draw waits for an effect", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await watch(page);
  // At every frame while something moves in the chat, a draw asked for is drawn then and there.
  await page.evaluate((sel) => {
    window.__held = [];
    const tick = () => {
      const c = document.querySelector(sel);
      if (c && c.getAnimations({ subtree: true }).some((a) => a.playState === "running" && a.effect.getTiming().iterations !== Infinity)) { renderMain(); window.__held.push(heldDraw); }
      window.__heldRaf = requestAnimationFrame(tick);
    };
    tick();
  }, CHAT);
  await page.locator(BOX).fill("Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(chat.locator(".cv-you").filter({ hasText: "Check the narrow window too" })).toHaveCount(1);
  await reply(cue, `On it. ${words(20)}`);
  await expect(chat.locator(".cv-agent").filter({ hasText: "On it." })).toHaveCount(1);
  await page.waitForTimeout(500);
  const held = await page.evaluate(() => { cancelAnimationFrame(window.__heldRaf); return window.__held; });
  const r = await stop(page);
  const mine = r.mine.filter((m) => m.text.includes("narrow window"));
  expect(mine.length).toBeGreaterThan(0);
  expect(mine.every((m) => m.shows), "your bubble shows in the first frame its row is there").toBe(true);
  expect(r.ghosts, "no copy of your message flying over the page, no rule hiding your row").toBe(0);
  // The chat's glide moves it with the rest (a transform on every row on screen); nothing else.
  expect(r.anims.filter((a) => (/cv-you|mg-you/.test(a.cls) || /^[yp]:/.test(a.key)) && a.props.join() !== "transform"), "no effect of its own on your bubble").toEqual([]);
  expect(held.length, "a draw was asked for while something moved").toBeGreaterThan(0);
  expect(held.filter(Boolean), "draws held for an effect").toEqual([]);
});

test("a chat at its end glides to its new end, from where its rows were, and ends exactly at the end", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  const ref = await lastKey(chat);
  await watch(page);
  await reply(cue, `One more. ${words(40)}`);
  await expect(chat.locator(".cv-agent").filter({ hasText: "One more." })).toHaveCount(1);
  await page.waitForTimeout(600);
  const r = await stop(page);
  const p = path(r.frames, ref);
  expect(p.total, "the rows above went up to make room").toBeLessThan(-60);
  expect(r.frames.at(-1).gap, "exactly at its end").toBeLessThan(1);
  // The glide itself (box/end.js boxGlide): a transform on the rows, the design system's length, starting from where
  // they were, as far down as they then went up. Not counted in painted frames: a slow machine paints fewer.
  const glides = r.anims.filter((a) => a.row && a.props.join() === "transform");
  expect(glides.length, "a glide on the chat's rows").toBeGreaterThan(0);
  for (const g of glides) {
    expect(g.ms, "its length").toBeGreaterThanOrEqual(120);
    expect(g.ms, "its length").toBeLessThanOrEqual(200);
  }
  const from = (g) => +(/translateY\((-?[\d.]+)px\)/.exec(g.from)?.[1] ?? NaN);
  expect(Math.abs(from(glides[0]) + p.total), `it starts ${from(glides[0])}px down, the rows went ${p.total}px`).toBeLessThan(3);
});

test("a chat you scrolled up in is never pulled: new content comes, it stays where it is", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  const box = await chat.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.wheel(0, -500);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeGreaterThan(300);
  await page.waitForTimeout(300);
  const top = await chat.evaluate((c) => c.scrollTop);
  await watch(page);
  await reply(cue, `Meanwhile. ${words(40)}`);
  await expect(chat.locator(".cv-agent").filter({ hasText: "Meanwhile." })).toHaveCount(1);
  await page.waitForTimeout(500);
  const r = await stop(page);
  expect(r.frames.every((f) => f.top === top), "scrollTop never changed").toBe(true);
  const view = await chat.evaluate((c) => [...c.children].filter((x) => { const b = x.getBoundingClientRect(), v = c.getBoundingClientRect(); return x.dataset.key && b.bottom > v.top && b.top < v.bottom; }).map((x) => x.dataset.key));
  for (const k of view) expect(Math.abs(path(r.frames, k).total), `row ${k} moved`).toBeLessThan(1);
});

test("new rows, steps and paragraphs fade in, opacity only, 120 to 200 ms, in the item chat too", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await watch(page);
  // A new reply row.
  await reply(cue, `Fades in. ${words(10)}`);
  await expect(chat.locator(".cv-agent").filter({ hasText: "Fades in." })).toHaveCount(1);
  // Then the session works: a step, then its words, a paragraph at a time.
  await cue.change((st) => Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "Reading files", doing_ms: Date.now(), since_ms: Date.now() - 3000 }));
  const turn = (items) => page.evaluate((items) => {
    const T = (window.__turnT ??= Date.now() - 20000);
    window.__turnV = (window.__turnV || 0) + 1;
    const turns = [{ at_ms: T, prompt: "go on", more: 0, items: items.map((x, i) => ({ ...x, at_ms: T + 1000 + i * 500 })) }];
    CueBridge.override("session_steps", ({ sessionId }) => ({ version: window.__turnV, turns: sessionId === "host" ? turns : [] }));
    CueBridge.emit("state", CueBridge.world.snapshot());
  }, items);
  const step = { t: "step", id: "s0", kind: "read", verb: "Read", subject: "patch.js", mono: true, result: "", bad: false, done: true };
  await turn([step]);
  await expect(chat.locator(".stx-line")).toHaveCount(1);
  await page.waitForTimeout(300);
  const s1 = { ...step, id: "s1", subject: "motion.js" };
  await turn([step, s1]);
  await expect(chat.locator(".stx-line")).toHaveCount(2);
  await page.waitForTimeout(300);
  // Its words between steps, then more steps and words: a bullet per stretch of work (chat/render.js bulletsBlock).
  const say = (text, at) => ({ t: "say", text, id: `say-${at}` });
  await turn([step, s1, say("Found it: the glide starts too late.", 1)]);
  await expect(chat.locator(".stx-say").filter({ hasText: "Found it" })).toHaveCount(1);
  await page.waitForTimeout(300);
  // Bullets on (Settings → Chat → "Bullets with a clock", steps-bullets.spec.mjs).
  await cue.change((st) => { st.settings = { ...(st.settings || {}), steps: { ...(st.settings?.steps || {}), mode: "line", bullets: true } }; });
  await page.waitForTimeout(300);
  const s3 = { ...step, id: "s3", verb: "Edited", kind: "edit", subject: "end.js" }, s4 = { ...step, id: "s4", subject: "base.css" };
  await turn([step, s1, say("Found it: the glide starts too late.", 1), s3, s4]);
  await page.waitForTimeout(300);
  await turn([step, s1, say("Found it: the glide starts too late.", 1), s3, s4, say("Now the fade.", 2), { ...step, id: "s5", subject: "chat.css" }]);
  await expect(chat.locator(".bul-row").filter({ hasText: "Now the fade." })).toHaveCount(1);
  await page.waitForTimeout(300);
  // A restart's line (a .cv-result row).
  await cue.change((st) => { st.restarted = { ...(st.restarted || {}), host: [{ at_ms: Date.now(), secs: 3 }] }; });
  await expect(chat.locator(".cv-result")).toHaveCount(1);
  await page.waitForTimeout(300);
  // A reply growing by a paragraph (chat/patch.js morphKids): the new paragraph fades in.
  await cue.change((st) => { const m = st.sessions.find((x) => x.session_id === "host").thread.find((e) => String(e.text).startsWith("Fades in.")); m.text += "\n\nA paragraph more, as it writes."; });
  await expect(chat.locator(".cv-agent p").filter({ hasText: "A paragraph more" })).toHaveCount(1);
  await page.waitForTimeout(300);
  const r = await stop(page);
  const fades = r.anims.filter((a) => a.props.includes("opacity"));
  const of = (pred, what) => { const x = fades.filter(pred); expect(x.length, `a fade on ${what}`).toBeGreaterThan(0); return x; };
  of((a) => a.cls.includes("cv-agent") || (a.row && /^a:/.test(a.key)), "the new reply");
  of((a) => /stx-line|stx/.test(a.cls) || /^t:/.test(a.key), "a new step");
  of((a) => a.cls.includes("stx-say"), "new words in a turn");
  of((a) => a.cls.includes("bul-row"), "a new bullet");
  of((a) => a.cls.includes("cv-result"), "a restart's line");
  of((a) => /^p\b/.test(a.cls) || a.cls.includes("reveal") && !/stx|bul|cv-/.test(a.cls), "a reply's new paragraph");
  for (const a of fades) {
    expect(a.props, `${a.cls}: opacity only`).toEqual(["opacity"]);
    expect(a.ms, `${a.cls}: its length`).toBeGreaterThanOrEqual(120);
    expect(a.ms, `${a.cls}: its length`).toBeLessThanOrEqual(200);
  }
});

test("only what's new moves: opening, switching, a refresh with nothing new and a reload play nothing", async ({ page, cue }) => {
  const chat = await openItem(page, cue, { open: false });
  // No earlier pages (Cue's log, the transcript) under the session's thread: its messages are only the thread's, so
  // replacing the thread replaces every message row (below).
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const none = async (what, act) => {
    await page.evaluate(() => {
      window.__moves = [];
      const tick = () => {
        for (const a of document.getAnimations()) {
          const el = a.effect?.target;
          if (el?.closest?.(".dk-chat, [data-chat]") && a.effect.getTiming().iterations !== Infinity && !window.__moves.includes(a)) window.__moves.push(a);
        }
        window.__movesRaf = requestAnimationFrame(tick);
      };
      tick();
    });
    await act();
    await page.waitForTimeout(700);
    const moved = await page.evaluate(() => { cancelAnimationFrame(window.__movesRaf); return window.__moves.map((a) => `${a.effect.target.className} ${a.animationName || a.id || "transform"}`); });
    expect(moved, `${what}: nothing animates in the chat`).toEqual([]);
  };
  await none("open", async () => { await page.locator('.dkn-items [data-desk-item="d5"]').first().click(); await expect(chat).toContainText("Earlier message 16"); });
  await none("refresh with nothing new", async () => { await cue.change(() => {}); await page.evaluate(() => { renderMain(); renderMain(); }); });
  const other = page.locator('.dkn-items [data-desk-item]:not([data-desk-item="d5"])').first();
  await none("switch away", () => other.click());
  await none("switch back", async () => { await page.locator('.dkn-items [data-desk-item="d5"]').first().click(); await expect(chat).toContainText("Earlier message 16"); });
  // The chat kept in place, every row of it replaced (chat/motion.js cmoKept): none of it is news.
  await none("its rows all replaced", async () => {
    const el = await chat.elementHandle();
    const msgs = await chat.evaluate((c) => (window.__msgs = [...c.querySelectorAll(":scope > .cv-agent, :scope > .cv-you")]).length);
    expect(msgs, "messages in it").toBeGreaterThan(8);
    await cue.change((st, text) => {
      const s = st.sessions.find((x) => x.session_id === "host");
      s.thread = Array.from({ length: 16 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: `Other message ${i + 1}\n\n${text}`, at_ms: Date.now() - (30 - i) * 61000 }));
    }, words(14));
    await expect(chat).toContainText("Other message 16");
    expect(await chat.evaluate((c, el) => c === el, el), "the same chat, kept").toBe(true);
    expect(await chat.evaluate((c) => window.__msgs.filter((r) => r.parentElement === c).length), "none of its messages kept").toBe(0);
  });
  await none("reload", async () => {
    await page.reload();
    await page.locator('#app [data-view="board"]').waitFor();
    await page.evaluate(() => {
      window.__moves = [];
      const tick = () => { for (const a of document.getAnimations()) { const el = a.effect?.target; if (el?.closest?.(".dk-chat, [data-chat]") && a.effect.getTiming().iterations !== Infinity && !window.__moves.includes(a)) window.__moves.push(a); } window.__movesRaf = requestAnimationFrame(tick); };
      tick();
    });
    await openDesk(page);
    await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
    await expect(page.locator(CHAT)).toBeVisible();
  });
});

test("several rows arriving in one draw start together, as one", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await watch(page);
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "agent", text: `First of two. ${text}`, at_ms: Date.now() - 1000 }, { role: "agent", text: `Second of two. ${text}`, at_ms: Date.now() });
  }, words(12));
  await expect(chat.locator(".cv-agent").filter({ hasText: "Second of two." })).toHaveCount(1);
  await page.waitForTimeout(500);
  const r = await stop(page);
  const moves = r.anims.filter((a) => a.row);
  const fades = moves.filter((a) => a.props.includes("opacity")), glides = moves.filter((a) => a.props.includes("transform"));
  expect(fades.length, "both new rows fade in").toBeGreaterThanOrEqual(2);
  expect(glides.length, "the chat glides to its end").toBeGreaterThan(0);
  expect(new Set(fades.map((a) => a.start)).size, "the fades start together").toBe(1);
  expect(glides.filter((g) => g.start > fades[0].start), "no glide starting after them").toEqual([]);
});

test("the Board's chat: a new reply fades in, opacity only, 120 to 200 ms", async ({ page, cue }) => {
  await openLive(page, "board-waiting");
  await cue.change((st) => { st.items = st.items.filter((i) => i.kind === "waiting"); });
  const chat = page.locator("#app .active-pane [data-chat]");
  await expect(chat).toHaveCount(1);
  const sid = (await chat.getAttribute("data-chat-for")).slice(2);
  await page.waitForTimeout(400);
  await watch(page, "#app .active-pane [data-chat]");
  await cue.change((st, sid) => { const s = st.sessions.find((x) => x.session_id === sid); (s.thread ||= []).push({ role: "assistant", text: `On the Board. ${"Some words. ".repeat(12)}`, at_ms: Date.now() }); }, sid);
  await expect(chat.locator(".cv-agent").filter({ hasText: "On the Board." })).toHaveCount(1);
  await page.waitForTimeout(400);
  const r = await stop(page);
  const fades = r.anims.filter((a) => a.props.includes("opacity"));
  expect(fades.filter((a) => a.cls.includes("cv-agent")).length, "a fade on the new reply").toBeGreaterThan(0);
  for (const a of fades) {
    expect(a.props, `${a.cls}: opacity only`).toEqual(["opacity"]);
    expect(a.ms).toBeGreaterThanOrEqual(120);
    expect(a.ms).toBeLessThanOrEqual(200);
  }
});

test("reduced motion: nothing animates, and the chat still ends at its end", async ({ page, cue }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const chat = await openItem(page, cue);
  await watch(page);
  // Every animation started from script, and every glide, from here on (none should be).
  await page.evaluate(() => {
    window.__moved = [];
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (kf, o) {
      const props = (Array.isArray(kf) ? kf.flatMap((k) => Object.keys(k)) : Object.keys(kf || {})).filter((p) => p === "opacity" || p === "transform");
      if (props.length) window.__moved.push(`${this.className} ${props.join()}`);
      return animate.call(this, kf, o);
    };
    const glide = boxGlide;
    window.__glides = 0;
    boxGlide = function (...a) { window.__glides++; return glide.apply(this, a); };
  });
  await page.locator(BOX).fill("Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(chat.locator(".cv-you").filter({ hasText: "Check the narrow window too" })).toHaveCount(1);
  await reply(cue, `Still. ${words(30)}`);
  await expect(chat.locator(".cv-agent").filter({ hasText: "Still." })).toHaveCount(1);
  await page.waitForTimeout(400);
  const r = await stop(page);
  expect(await page.evaluate(() => window.__moved), "no opacity or transform animated from script").toEqual([]);
  expect(await page.evaluate(() => window.__glides), "no glide").toBe(0);
  expect(r.anims.map((a) => `${a.cls} ${a.name}`)).toEqual([]);
  expect(r.ghosts).toBe(0);
  expect(r.frames.at(-1).gap).toBeLessThan(1);
});

test("a text selection in the chat and the read-aloud highlight stay put while new content fades in", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  // A click in the chat first, as you would (the box lets the cursor go).
  await chat.locator(".cv-agent .mg-text p").last().click();
  // The last reply grows a paragraph; while that paragraph fades in, its words are selected and one of them lit as
  // read aloud (chat/listen.js: CSS highlights); then it grows another, and every frame while a fade runs both are
  // still there, on the same words.
  const r = await page.evaluate(async (sel) => {
    const c = document.querySelector(sel), frame = () => new Promise(requestAnimationFrame);
    const grow = (more) => {
      const s = CueBridge.world.state.sessions.find((x) => x.session_id === "host"), m = s.thread.filter((e) => e.role === "agent").at(-1);
      m.text += `\n\n${more}`;
      CueBridge.emit("state", CueBridge.world.snapshot());
    };
    const fading = (el) => el.getAnimations().some((a) => a.playState === "running" && a.effect.getKeyframes().some((k) => k.opacity != null));
    grow("Fresh paragraph one, its words to pick.");
    let p = null;
    for (let i = 0; i < 60 && !p; i++) { await frame(); p = [...c.querySelectorAll(".cv-agent p")].find((x) => x.textContent.startsWith("Fresh paragraph one")); }
    if (!p) return { err: "no new paragraph" };
    const fadingAtPick = fading(p);
    const t = p.firstChild, range = document.createRange();
    range.setStart(t, 0); range.setEnd(t, 15);
    getSelection().removeAllRanges(); getSelection().addRange(range);
    const w = document.createRange(); w.setStart(t, 6); w.setEnd(t, 15);
    CSS.highlights.set("cue-word", new Highlight(w));
    const picked = { sel: getSelection().toString(), word: w.toString(), on: true };
    grow("Fresh paragraph two.");
    const samples = [];
    for (let i = 0; i < 60; i++) {
      await frame();
      const two = [...c.querySelectorAll(".cv-agent p")].find((x) => x.textContent.startsWith("Fresh paragraph two"));
      const any = fading(p) || (two && fading(two));
      if (!any && two && samples.length) break;
      const hw = [...CSS.highlights.get("cue-word")][0];
      samples.push({ fading: fading(p), sel: getSelection().toString(), word: hw.toString(), on: hw.startContainer.isConnected && p.isConnected });
    }
    return { picked, fadingAtPick, samples };
  }, CHAT);
  expect(r.err).toBeUndefined();
  expect(r.fadingAtPick, "the paragraph picked in was fading in").toBe(true);
  expect(r.picked.sel).toBe("Fresh paragraph");
  expect(r.samples.filter((s) => s.fading).length, "frames sampled while it fades").toBeGreaterThan(0);
  for (const s of r.samples) expect({ sel: s.sel, word: s.word, on: s.on }).toEqual(r.picked);
});
