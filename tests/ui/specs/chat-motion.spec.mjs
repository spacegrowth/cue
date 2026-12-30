// How a message lands in a chat (#1676, chat/motion.js): while the agent works a short "Thinking" shimmers in place of
// the pulsing dot; the reply takes its place with a fade; the chat still ends at the bottom; with reduced motion nothing
// moves. Your message no longer flies from the box into its bubble, nor do draws wait for it (#2081: it's simply
// there; chat-smooth.spec has the rest of how a chat moves now).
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
const send = async (page, text) => {
  await page.locator(".dk-right .foot:not(.held) .composer textarea").fill(text);
  return page.locator(".dk-right .foot:not(.held) .composer .field").boundingBox();
};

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
    Element.prototype.animate = function (k, o) { const a = orig.call(this, k, o); queueMicrotask(() => { if (a.id === "cmo-in" && this.matches(".cv-agent")) window.__fades.push(this.textContent); }); return a; };
  });
  // Its words come in its live turn first (that turn's row fades in as it comes: new then, #2081), then the turn ends and they're its reply.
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
  await expect.poll(() => page.evaluate(() => window.__fades.filter((f) => f.id === "cmo-in" && f.text.includes("narrow window")).map((f) => f.ms))).toEqual([160]);   // the design system's fade (base.css --motion, #2081)
  // Still at its end, the newest in view.
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(4);
});

test("a reply and a send land: the chat stays at its end in every frame while they come in", async ({ page, cue }) => {
  const chat = await openItem(page, cue);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(2);
  // Its scroll at its end in every frame: while it glides there (#2081, box/end.js boxGlide) its rows' transform adds to
  // its scroll height, so the height is the glide's own, measured without it.
  await chat.evaluate((c) => {
    window.__ends = [];
    const tick = () => { window.__ends.push(Math.round(boxScrollHeight(c) - c.scrollTop - c.clientHeight)); window.__endRaf = requestAnimationFrame(tick); };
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
  await page.waitForTimeout(500);   // past the fades and the glide
  const far = await page.evaluate(() => { cancelAnimationFrame(window.__endRaf); return Math.max(0, ...window.__ends); });
  expect(far, "never short of its end, in any frame").toBeLessThan(2);
});

test("reduced motion: no fade, no glide, no sweep: a still, muted Thinking", async ({ page, cue }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const chat = await openItem(page, cue);
  await send(page, "Check the narrow window too");
  await page.locator(".dk-right [data-desk-send]").click();
  await expect(chat.locator(".cv-you").filter({ hasText: "Check the narrow window too" })).toHaveCount(1);
  await cue.change((st) => { Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "", since_ms: Date.now() - 4000 }); });
  const think = chat.locator('[data-key="where"] .cv-think');
  await expect(think).toHaveText("Thinking");
  const look = await think.evaluate((el) => { const c = getComputedStyle(el); return { name: c.animationName, image: c.backgroundImage }; });
  expect(look).toEqual({ name: "none", image: "none" });
  const moving = await chat.evaluate((c) => c.getAnimations({ subtree: true }).filter((a) => /^cmo-/.test(a.id) || a.effect.getKeyframes().some((k) => k.transform)).length);
  expect(moving).toBe(0);
});
