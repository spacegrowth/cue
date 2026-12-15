// How a message lands in a chat (#1676, chat/motion.js): Send lifts the box off and shrinks it into your new bubble;
// while the agent works a short "Thinking" shimmers in place of the pulsing dot; the reply takes its place with a fade;
// the chat still ends at the bottom; with reduced motion nothing moves.
import { test, expect, openDesk } from "./cue.mjs";

const chatOf = (page, sid = "host") => page.locator(`.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="${sid}"]`);
const turns = (cue, list) => cue.override("session_steps", ({ sessionId }, list) => ({ version: list.length, turns: sessionId === "host" ? list : [] }), list);

/** The item d5's chat, its holder done with an earlier reply. */
async function openItem(page, cue) {
  await cue.open("desk");
  const first = "Found it: the header centres on the wrong box.";
  const t0 = await page.evaluate(() => Date.now() - 120000);
  await turns(cue, [{ at_ms: t0, prompt: "About #d5 (x): go on", more: 0, items: [{ t: "say", text: first, at_ms: t0 + 5000 }] }]);
  await cue.change((st, [t0, first]) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, stopped: true, said: [{ at: t0 + 6000, by: "host-lead", text: first, sid: "host" }], latest: first });
    const s = st.sessions.find((x) => x.session_id === "host");
    Object.assign(s, { state: "waiting", doing: "", thread: [{ role: "you", text: "About #d5 (x): go on", at_ms: t0 }, { role: "agent", text: first, at_ms: t0 + 5000 }] });
  }, [t0, first]);
  await openDesk(page);
  await page.locator(`.dkn-items [data-desk-item="d5"]`).first().click();
  const chat = chatOf(page);
  await expect(chat.locator(".cv-agent").filter({ hasText: first })).toHaveCount(1);
  return chat;
}
/** Notes each copy of your bubble flying above the page, with where it started and where it ended. */
const watchGhosts = (page) => page.evaluate(() => {
  window.__ghosts = [];
  new MutationObserver((recs) => {
    for (const r of recs) for (const n of r.addedNodes) {
      if (n.nodeType !== 1 || !n.classList.contains("cmo-ghost")) continue;
      // It's at its start as it's added (the box's edges), and its own edges are where it ends (the bubble's).
      const a = n.getAnimations()[0], k = a?.effect?.getKeyframes?.() || [], r = n.getBoundingClientRect();
      const moved = new Set(k.flatMap((f) => Object.keys(f)).filter((p) => !["offset", "computedOffset", "easing", "composite"].includes(p)));
      window.__ghosts.push({ text: n.textContent, ms: a?.effect?.getTiming?.().duration, moved: [...moved], from: { top: r.top, width: r.width }, to: { left: n.style.left, width: n.style.width } });
    }
  }).observe(document.body, { childList: true });
});
/** Holds the copy where the test needs it, however slow the machine is: in the air (its flight paused) until a row
 *  matching `sel` is added to the chat, so that row comes mid-flight; with `fade`, landed (its fade paused) until the
 *  test lets it go (`window.__letGo()`). `window.__midflight` counts the rows that came while it flew. */
const holdCopy = (page, sel, fade = false) => page.evaluate(([sel, fade]) => {
  window.__midflight = 0;
  window.__letGo = () => document.querySelector(".cmo-ghost")?.getAnimations().forEach((a) => a.play());
  new MutationObserver((recs) => {
    for (const rec of recs) {
      const g = document.querySelector(".cmo-ghost");
      if (rec.type === "attributes") { if (fade && rec.target === g && g.classList.contains("cmo-landed")) g.getAnimations().forEach((a) => a.pause()); continue; }
      for (const n of rec.addedNodes) {
        if (n.nodeType !== 1) continue;
        if (n.classList.contains("cmo-ghost")) { if (!fade) n.getAnimations().forEach((a) => a.pause()); continue; }
        if (fade || !g || !n.closest(".dk-chat") || !(n.matches(sel) || n.querySelector(sel))) continue;
        if (!g.classList.contains("cmo-landed")) window.__midflight++;
        g.getAnimations().forEach((a) => a.play());
      }
    }
  }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["class"] });
}, [sel, fade]);
const send = async (page, text) => {
  await page.locator(".dk-right .foot:not(.held) .composer textarea").fill(text);
  return page.locator(".dk-right .foot:not(.held) .composer .field").boundingBox();
};

test("Send: the box lifts off and shrinks into the new bubble, in 340 ms", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await watchGhosts(page);
  const box = await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  const mine = chat.locator(".cv-you").filter({ hasText: "Check the narrow window too" });
  await expect(mine).toHaveCount(1);
  await expect.poll(() => page.evaluate(() => window.__ghosts.length)).toBe(1);
  const g = await page.evaluate(() => window.__ghosts[0]);
  expect(g.text).toContain("Check the narrow window too");
  expect(g.ms).toBe(340);
  // Moved and sized by a transform alone: left, top, width or height would lay the page out again at every frame.
  expect(g.moved).toEqual(["transform"]);
  // It starts where the box is and ends on the bubble.
  expect(Math.abs(parseFloat(g.from.top) - box.y)).toBeLessThan(2);
  expect(Math.abs(parseFloat(g.from.width) - box.width)).toBeLessThan(2);
  const bubble = await mine.locator(".mg-text").boundingBox();
  expect(Math.abs(parseFloat(g.to.left) - bubble.x)).toBeLessThan(2);
  expect(Math.abs(parseFloat(g.to.width) - bubble.width)).toBeLessThan(2);
  // Once it's there the copy is gone and the bubble shows.
  await expect(page.locator(".cmo-ghost")).toHaveCount(0);
  await expect(mine.locator(".mg-text")).toBeVisible();
});

test("smooth on Send: while the copy flies the window isn't drawn again, the draws wait until it's there; one you press for doesn't", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  // In the page, frame by frame, so nothing depends on how fast the test's own steps reach it: at a frame mid-flight a
  // draw is asked for (as the state, or the send's own answer, would), and at the next the pointer goes down first.
  await page.evaluate(() => {
    window.__held = [];
    const flying = () => { const g = document.querySelector(".cmo-ghost:not(.cmo-landed)"); return !!g && g.getAnimations().some((a) => a.playState === "running"); };
    const ask = () => { const was = document.querySelector(".dk-right .dk-chat").lastElementChild; renderMain(); return { flying: flying(), waits: heldDraw, drawn: document.querySelector(".dk-right .dk-chat").lastElementChild !== was || !document.contains(was) }; };
    new MutationObserver((recs, mo) => {
      if (!recs.some((r) => [...r.addedNodes].some((n) => n.nodeType === 1 && n.classList.contains("cmo-ghost")))) return;
      mo.disconnect();
      requestAnimationFrame(() => requestAnimationFrame(() => {
        window.__held.push(ask());
        requestAnimationFrame(() => { document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })); window.__held.push({ ...ask(), holds: cmoHolds() }); });
      }));
    }).observe(document.body, { childList: true });
  });
  await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect.poll(() => page.evaluate(() => window.__held.length)).toBe(2);
  const [first, pressed] = await page.evaluate(() => window.__held);
  expect(first).toEqual({ flying: true, waits: true, drawn: false });
  expect(pressed.holds, "nothing waits once you press").toBe(false);
  // What waited is drawn once the copy is there: your message as gone, not Sending, and nothing left waiting.
  await expect(page.locator(".cmo-ghost")).toHaveCount(0);
  await expect(chat.locator('.cv-you[data-key^="y:"]').filter({ hasText: "Check the narrow window too" })).toHaveCount(1);
  expect(await page.evaluate(() => [heldDraw, cmoHolds()])).toEqual([false, false]);
});

test("no flicker on Send: nothing of your row shows while the copy flies, though a draw swaps the row mid-flight; the copy is solid and fades out exactly over the bubble", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await holdCopy(page, '.cv-you[data-key^="y:"]');
  await page.evaluate(() => {
    Object.assign(window, { __both: 0, __flying: 0, __fading: 0, __off: 0, __clear: 0, __rows: new Set() });
    const clear = (c) => !c || c === "transparent" || /,\s*0\)$/.test(c);
    const shows = (r) => [...r.children].some((c) => getComputedStyle(c).visibility !== "hidden");
    // Each row of yours is counted, and looked at, as the chat adds it: two can come within one frame.
    new MutationObserver((recs) => {
      for (const rec of recs) for (const n of rec.addedNodes) {
        if (n.nodeType !== 1 || !n.matches(".dk-chat .cv-you") || !n.textContent.includes("narrow window")) continue;
        window.__rows.add(n.querySelector(".mg-text"));
        if (document.querySelector(".cmo-ghost:not(.cmo-landed)") && shows(n)) window.__both++;
      }
    }).observe(document.querySelector(".dk-right"), { childList: true, subtree: true });
    const tick = () => {
      const rows = [...document.querySelectorAll(".dk-chat .cv-you")].filter((r) => r.textContent.includes("narrow window"));
      const mine = rows.map((r) => r.querySelector(".mg-text"));
      for (const b of mine) window.__rows.add(b);
      const g = document.querySelector(".cmo-ghost");
      if (g && !g.classList.contains("cmo-landed")) {
        window.__flying++;
        // Neither the bubble nor the line under it (Sending…, You · 0s ago).
        if (rows.some(shows)) window.__both++;
        if (clear(getComputedStyle(g).backgroundColor)) window.__clear++;
      } else if (g) {
        window.__fading++;
        const a = g.getBoundingClientRect(), b = mine.at(-1)?.getBoundingClientRect();
        window.__off = Math.max(window.__off, b ? Math.abs(a.left - b.left) + Math.abs(a.top - b.top) + Math.abs(a.width - b.width) + Math.abs(a.height - b.height) : 99);
      }
      window.__raf = requestAnimationFrame(tick);
    };
    tick();
  });
  await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(chat.locator(".cv-you").filter({ hasText: "Check the narrow window too" }).locator(".mg-text")).toBeVisible();
  await expect(page.locator(".cmo-ghost")).toHaveCount(0);
  const r = await page.evaluate(() => { cancelAnimationFrame(window.__raf); return { both: window.__both, flying: window.__flying, fading: window.__fading, off: window.__off, clear: window.__clear, rows: window.__rows.size, mid: window.__midflight }; });
  expect(r.flying).toBeGreaterThan(0);
  expect(r.rows, "the row was swapped (Sending, then delivered): what made it flicker").toBeGreaterThan(1);
  expect(r.mid, "rows of yours that came while the copy flew").toBeGreaterThan(0);
  expect(r.both, "frames with the copy flying and something of your row showing").toBe(0);
  expect(r.clear, "frames where the flying copy had no fill (the box and the chat showed through its words)").toBe(0);
  // Landed, it fades out over the bubble, at the bubble's own edges: no frame with neither, no second copy beside it.
  expect(r.fading).toBeGreaterThan(0);
  expect(r.off, "px between the fading copy's edges and the bubble's").toBeLessThan(1.5);
});

test("a line lands under your bubble mid-flight and moves it: the copy follows and lands on the bubble, not where it was", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await holdCopy(page, ".cv-agent");
  await page.evaluate(() => {
    Object.assign(window, { __off: 0, __fading: 0, __tops: new Set() });
    const tick = () => {
      const b = [...document.querySelectorAll(".dk-chat .cv-you")].filter((r) => r.textContent.includes("narrow window")).at(-1)?.querySelector(".mg-text")?.getBoundingClientRect();
      const g = document.querySelector(".cmo-ghost");
      if (b && g) window.__tops.add(Math.round(b.top));
      if (g?.classList.contains("cmo-landed")) { window.__fading++; const a = g.getBoundingClientRect(); window.__off = Math.max(window.__off, b ? Math.abs(a.left - b.left) + Math.abs(a.top - b.top) + Math.abs(a.width - b.width) + Math.abs(a.height - b.height) : 99); }
      window.__raf = requestAnimationFrame(tick);
    };
    tick();
    // Where the bubble is as the copy sets off is noted then, not at the next frame: the line can come within one.
    new MutationObserver(() => {
      const b = [...document.querySelectorAll(".dk-chat .cv-you")].filter((r) => r.textContent.includes("narrow window")).at(-1)?.querySelector(".mg-text");
      if (b && document.querySelector(".cmo-ghost")) window.__tops.add(Math.round(b.getBoundingClientRect().top));
    }).observe(document.body, { childList: true });
  });
  await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(page.locator(".cmo-ghost")).toHaveCount(1);
  // Its words come while the copy is still on its way: a row under your bubble, which the chat's end pushes up.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").thread.push({ role: "agent", text: `On it. ${"A line of words. ".repeat(30)}`, at_ms: Date.now() }); });
  await expect(chat.locator(".cv-agent").filter({ hasText: "On it." })).toHaveCount(1);
  await expect(page.locator(".cmo-ghost")).toHaveCount(0);
  const r = await page.evaluate(() => { cancelAnimationFrame(window.__raf); return { off: window.__off, fading: window.__fading, tops: window.__tops.size, mid: window.__midflight }; });
  expect(r.mid, "the line came while the copy flew").toBeGreaterThan(0);
  expect(r.tops, "the bubble moved while the copy was out").toBeGreaterThan(1);
  expect(r.fading).toBeGreaterThan(0);
  expect(r.off, "px between the landed copy's edges and the bubble's").toBeLessThan(1.5);
});

test("a line lands under your bubble while the landed copy fades: the copy stays on the bubble as it moves", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await holdCopy(page, "", true);
  await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(page.locator(".cmo-ghost.cmo-landed")).toHaveCount(1);
  const edges = () => page.evaluate(() => {
    const at = (el) => { const r = el.getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; };
    const mine = [...document.querySelectorAll(".dk-chat .cv-you")].filter((r) => r.textContent.includes("narrow window")).at(-1);
    return { copy: at(document.querySelector(".cmo-ghost")), bubble: at(mine.querySelector(".mg-text")) };
  });
  const was = await edges();
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").thread.push({ role: "agent", text: `On it. ${"A line of words. ".repeat(30)}`, at_ms: Date.now() }); });
  await expect(chat.locator(".cv-agent").filter({ hasText: "On it." })).toHaveCount(1);
  const now = await edges();
  expect(Math.abs(now.bubble[1] - was.bubble[1]), "the bubble moved under the fading copy").toBeGreaterThan(20);
  expect(now.copy.reduce((sum, v, i) => sum + Math.abs(v - now.bubble[i]), 0), "px between the fading copy's edges and the bubble's").toBeLessThan(1.5);
  await page.evaluate(() => window.__letGo());
  await expect(page.locator(".cmo-ghost")).toHaveCount(0);
});

test("the copy's words are laid out once, at the bubble's width: they don't wrap anew as it shrinks", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await page.evaluate(() => {
    window.__w = new Set();
    const tick = () => { const w = document.querySelector(".cmo-ghost:not(.cmo-landed) .mg-text"); if (w) window.__w.add(Math.round(w.getBoundingClientRect().width)); window.__raf = requestAnimationFrame(tick); };
    tick();
  });
  const text = "Check the narrow window too, and the wide one, since both moved last time";
  await send(page, text);
  await page.locator(".dk-right [data-desk-send]").click();
  const bubble = chat.locator(".cv-you").filter({ hasText: text }).locator(".mg-text");
  await expect(bubble).toBeVisible();
  await expect(page.locator(".cmo-ghost")).toHaveCount(0);
  const widths = await page.evaluate(() => { cancelAnimationFrame(window.__raf); return [...window.__w]; });
  expect(widths).toEqual([Math.round((await bubble.boundingBox()).width)]);
});

test("the light on Thinking keeps its place when a draw updates its line in a chat kept in place", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await cue.change((st) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { stopped: false, now_on: true });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "", since_ms: Date.now() - 4000 });
  });
  const think = chat.locator('[data-key="where"] .cv-think');
  await expect(think).toHaveText("Thinking");
  await think.evaluate((el) => { el.__same = true; });
  const was = await think.evaluate((el) => el.style.animationDelay);
  expect(was).toMatch(/^-\d+ms$/);
  // Its line changes (the count beside the word), so the draw updates the row in place: the word lives on.
  await page.waitForTimeout(30);
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").since_ms -= 60000; });
  await expect(chat.locator('[data-key="where"]')).toContainText("1m");
  expect(await think.evaluate((el) => [!!el.__same, el.style.animationDelay])).toEqual([true, was]);
});

test("no flicker on reply: words already showing in the live turn don't blank out and fade in again as the reply", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  const t1 = await page.evaluate(() => Date.now());
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "", since_ms: Date.now() - 4000 }); });
  await page.evaluate(() => {
    window.__fades = [];
    const orig = Element.prototype.animate;
    Element.prototype.animate = function (k, o) { const a = orig.call(this, k, o); queueMicrotask(() => { if (a.id === "cmo-in") window.__fades.push(this.textContent); }); return a; };
  });
  // Its words come in its live turn first, then the turn ends and they're its reply.
  await turns(cue, [{ at_ms: t1, prompt: "go", more: 0, items: [{ t: "step", id: "s1", verb: "Read", subject: "a.js", done: true, at_ms: t1 + 100 }, { t: "say", text: "Header fixed, it centres now.", at_ms: t1 + 2000 }] }]);
  await cue.change(() => {});
  await expect(chat.locator(".stx-say", { hasText: "Header fixed" })).toHaveCount(1);
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "host"); s.thread.push({ role: "agent", text: "Header fixed, it centres now.", at_ms: Date.now() }); s.state = "waiting"; });
  await expect(chat.locator(".cv-agent", { hasText: "Header fixed" })).toHaveCount(1);
  await page.waitForTimeout(400);
  expect(await page.evaluate(() => window.__fades.filter((t) => t.includes("Header fixed")).length)).toBe(0);
});

test("a Thinking drawn afresh keeps the sweep's place (the clock's), so a redraw doesn't send the light back to the start", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "lead"), { state: "working", doing: "", since_ms: Date.now() - 4000 }); });
  await openDesk(page);
  await expect(page.locator(".cv-think").first()).toBeVisible();
  // Every Thinking on screen either lives on in a kept chat or was set to the clock's phase.
  const unset = await page.evaluate(() => { renderMain(); return [...document.querySelectorAll(".cv-think")].filter((el) => !el._phased && !keptInPlace.some((c) => c.contains(el))).length; });
  expect(unset).toBe(0);
});

test("while it works: a shimmering Thinking, then the reply fades in in its place, and the chat ends at the bottom", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  const where = chat.locator('[data-key="where"]');
  await cue.change((st) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { stopped: false, now_on: true });
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "", since_ms: Date.now() - 4000 });
  });
  const think = where.locator(".cv-think");
  await expect(think).toHaveText("Thinking");
  await expect(where.locator(".dot-live")).toHaveCount(0);
  // The light sweeps: the word drawn through a gradient that moves across it. The test window stills CSS animations, so
  // the animation is read from its rule.
  const look = await think.evaluate((el) => { const c = getComputedStyle(el); return { image: c.backgroundImage, clip: c.webkitBackgroundClip || c.backgroundClip, color: c.color }; });
  expect(look.image).toMatch(/^linear-gradient/);
  expect(look.clip).toBe("text");
  expect(look.color).toBe("rgba(0, 0, 0, 0)");
  // A soft band up to full ink, not the pale highlight colour: a letter under it never thins out against the panel.
  const tones = await page.evaluate(() => { const c = getComputedStyle(document.documentElement); const rgb = (v) => { const p = document.body.appendChild(document.createElement("i")); p.style.color = v; const out = getComputedStyle(p).color; p.remove(); return out; }; return { ink: rgb(c.getPropertyValue("--ink")), sel: rgb(c.getPropertyValue("--sel")) }; });
  expect(look.image).toContain(tones.ink);
  expect(look.image).not.toContain(tones.sel);
  const rule = await page.evaluate(() => [...document.styleSheets].flatMap((s) => { try { return [...s.cssRules]; } catch { return []; } })
    .find((r) => r.selectorText === ".cv-think")?.style.animationName);
  expect(rule).toBe("cv-sweep");
  // The reply comes and the turn ends: the Thinking line goes, the reply fades in where it was, the last row.
  await page.evaluate(() => {
    window.__fades = [];
    const orig = Element.prototype.animate;
    Element.prototype.animate = function (k, o) { const a = orig.call(this, k, o); if (this.matches(".cv-agent")) queueMicrotask(() => window.__fades.push({ id: a.id, ms: o?.duration, text: this.textContent })); return a; };
  });
  const reply = "The narrow window is fine too. ".repeat(40).trim();
  await cue.change((st, reply) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "agent", text: reply, at_ms: Date.now() });
    s.state = "waiting";
  }, reply);
  await expect(chat.locator(".cv-agent").filter({ hasText: "The narrow window is fine too." })).toHaveCount(1);
  await expect(chat.locator(".cv-think")).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => window.__fades.filter((f) => f.id === "cmo-in" && f.text.includes("narrow window")).map((f) => f.ms))).toEqual([340]);
  // Still at its end, the newest in view.
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(4);
});

test("a reply and a send land: the chat stays at its end in every frame while they come in", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(2);
  await chat.evaluate((c) => {
    window.__ends = [];
    const tick = () => { window.__ends.push(Math.round(c.scrollHeight - c.scrollTop - c.clientHeight)); window.__endRaf = requestAnimationFrame(tick); };
    tick();
  });
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "host");
    s.thread.push({ role: "agent", text: `One more line. ${"A line of words. ".repeat(40)}`, at_ms: Date.now() });
  });
  await expect(chat.locator(".cv-agent").filter({ hasText: "One more line." })).toHaveCount(1);
  await send(page, "And the wide one");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(chat.locator(".cv-you").filter({ hasText: "And the wide one" })).toHaveCount(1);
  await page.waitForTimeout(500);   // past the 340 ms of both
  const far = await page.evaluate(() => { cancelAnimationFrame(window.__endRaf); return Math.max(0, ...window.__ends); });
  expect(far, "never short of its end, in any frame").toBeLessThan(2);
});

test("reduced motion: no flying box, no glide, no sweep: a still, muted Thinking", async ({ page, cue }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const chat = await openItem(page, cue);
  await watchGhosts(page);
  await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(chat.locator(".cv-you").filter({ hasText: "Check the narrow window too" })).toHaveCount(1);
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "", since_ms: Date.now() - 4000 }); });
  const think = chat.locator('[data-key="where"] .cv-think');
  await expect(think).toHaveText("Thinking");
  const look = await think.evaluate((el) => { const c = getComputedStyle(el); return { name: c.animationName, image: c.backgroundImage }; });
  expect(look).toEqual({ name: "none", image: "none" });
  expect(await page.evaluate(() => window.__ghosts.length)).toBe(0);
  const moving = await chat.evaluate((c) => [...c.querySelectorAll("*"), c].flatMap((el) => el.getAnimations()).filter((a) => /^cmo-/.test(a.id)).length);
  expect(moving).toBe(0);
});
