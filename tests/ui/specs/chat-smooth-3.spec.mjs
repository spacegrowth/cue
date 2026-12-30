// More of #2081 (chat-smooth.spec.mjs, chat-smooth-2.spec.mjs have the rest): a card, a question or a strip coming in
// around a chat fades in with the shared fade, and goes at once; the chat glides, never jumps, as the room above its
// box changes; a reply you'd read never fades in again once a question is answered.
import { test, expect, openDesk } from "./cue.mjs";

/** From now, every frame in `pane`: the screen tops of chat `sel`'s rows by key, and each fade (an opacity animation,
 *  CSS or script) started on something in the pane: its classes, the key of the chat row it's in, its words. */
const record = (page, pane, sel) => page.evaluate(([pane, sel]) => {
  const F = (window.__F = { frames: [], fades: [] }), seen = new Set();
  const loop = () => {
    const p = document.querySelector(pane), c = document.querySelector(sel), rows = {};
    for (const r of c?.children || []) if (r.dataset.key) rows[r.dataset.key] = r.getBoundingClientRect().top;
    for (const a of document.getAnimations()) {
      const t = a.effect?.target, kf = a.effect?.getKeyframes?.() || [];
      if (seen.has(a) || !t || !p?.contains(t) || String(kf[0]?.opacity) !== "0") continue;   // a fade in (not a dot's pulse)
      seen.add(a);
      let row = t;
      while (row && row.parentElement !== c) row = row.parentElement;
      F.fades.push({ cls: String(t.className), key: row?.dataset.key || null, text: t.textContent.slice(0, 120) });
    }
    F.frames.push({ rows, top: c?.scrollTop, h: c?.clientHeight });
    F.raf = requestAnimationFrame(loop);
  };
  loop();
}, [pane, sel]);
const recorded = (page) => page.evaluate(() => { cancelAnimationFrame(window.__F.raf); return window.__F; });
/** How row `key` moved on screen frame to frame: each move, and the whole way. */
function moves(F, key) {
  const tops = F.frames.map((f) => f.rows[key]).filter((t) => t != null);
  return { each: tops.slice(1).map((t, i) => Math.abs(t - tops[i])), total: Math.abs((tops.at(-1) ?? 0) - (tops[0] ?? 0)) };
}
/** Row `key` glided (over frames), not jumped, if it moved at all. */
function glided(F, key, what) {
  const m = moves(F, key);
  if (m.total < 20) return;
  expect(m.each.filter((x) => x > 0.5).length, `${what}: a glide, not a jump (${m.each.filter((x) => x > 0.5).map(Math.round)}; ${JSON.stringify(F.frames.filter((f, i) => i && (f.top !== F.frames[i - 1].top || f.h !== F.frames[i - 1].h || f.rows[key] !== F.frames[i - 1].rows[key])).map((f) => [f.top, f.h, Math.round(f.rows[key])]))})`).toBeGreaterThanOrEqual(4);
  expect(Math.max(...m.each), `${what}: a glide, not a jump`).toBeLessThan(m.total * 0.6);
}

const FOLDED = `Fixed the header: it centres on its own box now.\nTests pass.\n\n<!-- full reply -->\n\n${Array.from({ length: 40 }, (_, i) => `- line ${i + 1} of what changed`).join("\n")}`;
const Q = "Which cache should the quotes endpoint use?";
const PANE = "#app .active-pane", CHAT = "#app .active-pane [data-chat]";
/** The Board as the app runs it (motion on, a real clock), relay's chat open at its end, its last reply folded. */
async function openRelayLive(page, cue) {
  await page.goto("app.html?scenario=board-waiting&latency=0");
  await page.locator('#app [data-view="board"]').waitFor();
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, folded) => {
    const s = st.sessions.find((x) => x.session_id === "relay"), t0 = Date.now() - 6_000_000;
    s.thread = Array.from({ length: 12 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: i % 2 ? `Answer ${i}.\n\n${"A line of the answer. ".repeat(12)}` : `Question ${i}?`, at_ms: t0 + i * 60000, images: [] }));
    s.thread.push({ role: "you", text: "And the header?", at_ms: t0 + 900000, images: [] }, { role: "agent", text: folded, at_ms: t0 + 960000, images: [] });
    Object.assign(s, { state: "waiting", doing: "" });
    st.items = st.items.filter((i) => i.session_id !== "relay");
  }, FOLDED);
  await page.evaluate(() => { view = "board"; setActive(null, "relay"); renderMain(); });
  const chat = page.locator(CHAT);
  await expect(chat.locator(".rf-btn")).toBeVisible();
  await page.waitForTimeout(900);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(2);
  return chat;
}
/** relay asks question Q (its card under the chat), or it's answered (the card gone, the answer in the chat). */
const ask = (cue) => cue.change((st, q) => {
  const s = st.sessions.find((x) => x.session_id === "relay"), at = s.thread.at(-1).at_ms + 60000;
  s.state = "deciding";
  s.thread.push({ role: "agent", text: `asked: ${q}`, at_ms: at, images: [] });
  st.items.push({ id: "q2081", kind: "question", harness: "claude", session_id: "relay", cwd: s.cwd, project: s.project, tool_name: "AskUserQuestion",
    tool_input: { questions: [{ question: q, header: "Cache", multiSelect: false, options: [{ label: "Redis" }, { label: "No cache" }] }] }, suggestions: [], context: [], created_ms: at, status: "pending", outcome: "" });
}, Q);
const answer = (cue) => cue.change((st) => {
  st.items = st.items.filter((i) => i.id !== "q2081");
  const s = st.sessions.find((x) => x.session_id === "relay");
  s.state = "waiting";
  s.thread.push({ role: "you", text: "answered: Redis", decision: true, at_ms: s.thread.at(-1).at_ms + 30000, images: [] });
});
/** The key of the chat's last reply. */
const lastSeen = (chat) => chat.evaluate((c) => [...c.children].filter((r) => r.dataset.key && r.offsetHeight > 20).at(-1).dataset.key);
const lastReply = (chat) => chat.evaluate((c) => [...c.querySelectorAll(":scope > .cv-agent")].at(-1)?.dataset.key);

test("a question's card fades in and the chat glides up for it; answered, it goes at once and the chat glides back", async ({ page, cue }) => {
  const chat = await openRelayLive(page, cue);
  const key = await lastReply(chat), seen = await lastSeen(chat), above = await chat.evaluate((c) => [...c.children].filter((r) => r.dataset.key && r.dataset.key !== "status" && r.offsetHeight > 20).at(-1).dataset.key);
  await record(page, PANE, CHAT);
  await ask(cue);
  await expect(page.locator(".act-card")).toContainText(Q);
  await page.waitForTimeout(600);
  let F = await recorded(page);
  expect(F.fades.filter((f) => /act-card/.test(f.cls)).length, `the card fades in (${JSON.stringify(F.fades)})`).toBe(1);
  glided(F, seen, "the card came");
  expect(await chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight), "at its end").toBeLessThan(2);
  // A draw with nothing new: the card doesn't fade again.
  await record(page, PANE, CHAT);
  await page.evaluate(() => renderMain());
  await page.waitForTimeout(300);
  F = await recorded(page);
  expect(F.fades, "a redraw fades nothing").toEqual([]);
  await record(page, PANE, CHAT);
  await answer(cue);
  await expect(page.locator(".act-card")).toHaveCount(0);
  await page.waitForTimeout(600);
  F = await recorded(page);
  expect(F.fades.filter((f) => f.key === key), "the reply you'd read doesn't fade again").toEqual([]);
  glided(F, above, "the card went");
});

test("opening a chat with a question waiting: its card is just there, no fade", async ({ page, cue }) => {
  await openRelayLive(page, cue);
  await page.evaluate(() => { setActive(null, "eng"); renderMain(); });
  await ask(cue);
  await page.waitForTimeout(300);
  await record(page, PANE, CHAT);
  await page.evaluate(() => { setActive(null, "relay"); renderMain(); });
  await expect(page.locator(".act-card")).toContainText(Q);
  await page.waitForTimeout(400);
  const F = await recorded(page);
  expect(F.fades.filter((f) => /act-card/.test(f.cls)), "no fade on opening").toEqual([]);
});

test("Full reply opened and folded, then a question answered: the reply you'd read doesn't fade in again", async ({ page, cue }) => {
  // As it was seen: the question's card comes before the hub's note of it is in the thread. The last message was the
  // reply, which was taken for that note and went while the card was up, then came back as new.
  const chat = await openRelayLive(page, cue);
  const btn = chat.locator(".rf-btn"), key = await lastReply(chat);
  for (const open of [1, 0]) {
    await btn.click();
    await expect(chat.locator(".rf.open")).toHaveCount(open);
    await page.waitForTimeout(700);
  }
  await cue.change((st, q) => {
    const s = st.sessions.find((x) => x.session_id === "relay");
    s.state = "deciding";
    st.items.push({ id: "q2081", kind: "question", harness: "claude", session_id: "relay", cwd: s.cwd, project: s.project, tool_name: "AskUserQuestion",
      tool_input: { questions: [{ question: q, header: "Cache", multiSelect: false, options: [{ label: "Redis" }, { label: "No cache" }] }] }, suggestions: [], context: [], created_ms: Date.now(), status: "pending", outcome: "" });
  }, Q);
  await expect(page.locator(".act-card")).toContainText(Q);
  await expect(chat.locator(`[data-key="${key}"]`), "the reply stays while the card is up").toContainText("Fixed the header");
  await page.waitForTimeout(600);
  await record(page, PANE, CHAT);
  await cue.change((st) => { st.items = st.items.filter((i) => i.id !== "q2081"); st.sessions.find((s) => s.session_id === "relay").state = "waiting"; });
  await page.waitForTimeout(600);
  const F = await recorded(page);
  expect(F.fades.filter((f) => /^a:|^th:/.test(f.key || "") || /Fixed the header|Packet 3/.test(f.text)), "a reply you'd read doesn't fade again").toEqual([]);
});

// A status line already showing (Waiting on you) doesn't fade again as its words change (chat-smooth-4.spec.mjs): this
// one is new under the chat as the turn starts.
test("the working line fades in under the chat as a turn starts", async ({ page, cue }) => {
  await openRelayLive(page, cue);
  await page.evaluate((sel) => document.querySelector(sel).querySelector(".cv-status")?.remove(), CHAT);
  await record(page, PANE, CHAT);
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "relay");
    s.thread.push({ role: "you", text: "go on", at_ms: Date.now() - 1000, images: [] });
    Object.assign(s, { state: "working", doing: "Thinking", doing_ms: Date.now(), since_ms: Date.now() - 1000 });
  });
  await expect(page.locator(CHAT).locator(".cv-status")).toBeVisible();
  await page.waitForTimeout(400);
  const F = await recorded(page);
  expect(F.fades.filter((f) => f.key === "status" || /cv-status/.test(f.cls)).length, `the working line fades in (${JSON.stringify(F.fades)})`).toBeGreaterThan(0);
});

const LEAD = ".dk-right .dk-chat", RIGHT = ".dk-right";
test("Needs you over the lead's box fades in as it comes and the chat glides up; gone, the chat glides back", async ({ page, cue }) => {
  await page.goto("app.html?scenario=needs-you&latency=0");
  await page.locator('#app [data-view="board"]').waitFor();
  // Nothing waiting on you yet: no strip. The lead's chat long enough to scroll, at its end.
  await cue.change((st) => {
    st.items = st.items.filter((i) => i.id !== "n-focus-ask");
    st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d1").state = "queued";
    const s = st.sessions.find((x) => x.session_id === "lead"), t0 = Date.now() - 3_000_000;
    s.thread = Array.from({ length: 14 }, (_, i) => ({ role: i % 2 ? "agent" : "you", text: `Lead message ${i + 1}\n\n${"A line of words. ".repeat(14)}`, at_ms: t0 + i * 60000 }));
  });
  await openDesk(page);
  const chat = page.locator(LEAD);
  await expect(chat).toContainText("Lead message 14");
  await expect(page.locator("[data-needs-you]")).toHaveCount(0);
  await page.waitForTimeout(600);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeLessThan(2);
  const key = await chat.evaluate((c) => [...c.children].filter((r) => r.dataset.key && r.offsetHeight > 20).at(-1).dataset.key);
  await record(page, RIGHT, LEAD);
  await cue.change((st) => { st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d1").state = "needs_you"; });
  await expect(page.locator("[data-needs-you]")).toHaveCount(1);
  await page.waitForTimeout(600);
  let F = await recorded(page);
  expect(F.fades.filter((f) => /\bny\b/.test(f.cls)).length, `the strip fades in (${JSON.stringify(F.fades)})`).toBe(1);
  glided(F, key, "the strip came");
  expect(await chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight), "at its end").toBeLessThan(2);
  await record(page, RIGHT, LEAD);
  await cue.change((st) => { st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d1").state = "queued"; });
  await expect(page.locator("[data-needs-you]")).toHaveCount(0);
  await page.waitForTimeout(600);
  F = await recorded(page);
  expect(F.fades, "nothing fades as it goes").toEqual([]);
  glided(F, key, "the strip went");
});
