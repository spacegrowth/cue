// Hands-free and Read only in every chat (#2091), not just the Desk lead's: the speaker and the headset at the right end
// of the slim line over every chat's box (a Board session's, a Desk session's, an item's page, a crew member's, a loop's,
// the lead's); a chat you can only read has the speaker alone, one with nobody to answer has neither. One chat at a time;
// it stays with its chat on other pages, the top bar's sign naming it; words heard go only to its box; it follows an item
// to another session and ends with a plain line, never silently.
import { test, expect, openDesk } from "./cue.mjs";

const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
const NOTE = "(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard. Read it for what I mean, and ask if it's unclear. Your reply is read aloud to me: keep what's to be heard short and plain.)";
const noted = (t) => `${t}\n\n${NOTE}`;
/** Settings → Voice → Hands-free and Read only, on. */
const allow = (cue) => cue.change((s) => { s.settings.voice = { ...(s.settings.voice || {}), hands_free: true }; });
/** The band over the box on screen in `scope`: the lead's or the grey one. */
const band = (scope) => scope.locator(".composer .field-lead, .composer .field-to").first();
/** Session `sid` answers `text` (to you) and stops. */
const answer = (cue, sid, text, more = {}) => cue.change((st, [sid, text, more]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t = Date.now();
  s.thread.push({ role: "agent", text, answers: "you", at_ms: t, ...more });
  Object.assign(s, { state: "idle", doing: "" });
}, [sid, text, more]);
const spoken = (page) => page.evaluate(() => CueBridge.spoken.join(" | "));
/** The pair's place in `bandLoc`: its right edge against the band's padding, and both inside the band. */
const pairAtEnd = (bandLoc) => bandLoc.evaluate((el) => {
  const l = el.getBoundingClientRect(), btns = [...el.querySelectorAll(".hf-btn")].map((b) => b.getBoundingClientRect());
  const right = l.right - parseFloat(getComputedStyle(el).paddingRight);
  return { n: btns.length, end: Math.round(right - btns.at(-1).right), inside: btns.every((b) => b.left >= l.left && b.right <= l.right + 0.5), titles: [...el.querySelectorAll(".hf-btn")].filter((b) => b.title).length };
});

/** Each chat with a box in the main window, opened from the Desk scenario: [name, open, scope, kind]. */
const CHATS = [
  ["the lead's chat", async (page) => openDesk(page), ".dk-right", "lead"],
  ["a Desk session's chat", async (page) => { await openDesk(page); await page.evaluate(() => deskShow({ kind: "chat", sid: "site" })); }, ".dk-right", "session"],
  ["an item's page", async (page) => { await openDesk(page); await page.locator('.dkn-items [data-desk-item="d5"]').first().click(); }, ".dk-right", "item"],
  ["a session's own chat on the Desk (the lead as a holder)", async (page) => { await openDesk(page); await page.evaluate(() => deskShow({ kind: "holder", sid: "host" })); }, ".dk-right", "session"],
  ["a crew member's chat", async (page) => { await openDesk(page); await page.evaluate(() => deskShow({ kind: "crew", lead: "lead", agent: "id-search" })); }, ".dk-right", "crew"],
  ["a Board session's chat", async (page) => { await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); }); }, ".active-pane", "session"],
];

for (const [name, open, scope, kind] of CHATS) {
  test(`${name}: the speaker and the headset at the right end of the line over its box, no hover text (#2091)`, async ({ page, cue }) => {
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await open(page);
    const b = band(page.locator(scope));
    // Off in Settings: none.
    await expect(page.locator(`${scope} .composer .hf-btn`)).toHaveCount(0);
    await allow(cue);
    await expect(b.locator("[data-hfr]")).toHaveCount(1);
    await expect(b.locator("[data-hf]")).toHaveCount(1);
    const at = await pairAtEnd(b);
    expect(at.n).toBe(2);
    expect(at.end).toBeLessThanOrEqual(1);
    expect(at.inside).toBe(true);
    // The lead's speaker keeps the hover text it had; the new ones have none.
    expect(at.titles).toBe(kind === "lead" ? 1 : 0);
    expect(await page.evaluate((k) => hfChatOf(document.querySelector(`${k} .composer textarea`).dataset.text)?.kind, scope)).toBe(kind);
  });
}

test("a loop's chat has them too, on a grey line naming its session (#2091)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("world-team", { flags: "runs=crew" });
  // Its ask answered, so the box is there.
  await cue.change((st) => { st.items = st.items.filter((i) => !(i.session_id === "lead" && i.kind === "permission")); });
  await allow(cue);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const b = band(page.locator(".lpv-mid"));
  await expect(b).toContainText("To ");
  const at = await pairAtEnd(b);
  expect(at).toMatchObject({ n: 2, inside: true, titles: 0 });
});

test("an item nobody holds has neither (nobody answers); a quiet session you can only read has the speaker alone (#2091)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  await allow(cue);
  await page.locator('.dkn-items [data-desk-item="d6"]').first().click().catch(() => page.evaluate(() => deskShow({ kind: "item", id: "d6" })));
  await expect(page.locator(".dk-right .composer textarea")).toHaveCount(1);
  await expect(page.locator(".dk-right .composer .hf-btn")).toHaveCount(0);
  // A quiet session (started before Cue was connected): Cue can only show it.
  await cue.override("session_steps", () => ({ version: 1, turns: [{ prompt: "hi", at_ms: Date.now() - 60000, items: [{ t: "say", text: "Hello there.", at_ms: Date.now() - 50000 }] }] }));
  await cue.change((st) => { st.live = [...(st.live || []), { session_id: "quiet1", harness: "claude", status: "idle", cwd: "/work/old", name: "old-one" }]; });
  await page.evaluate(() => { view = "board"; setActive(null, null); quietOpen = "quiet1"; loadSteps("quiet1"); renderMain(); });
  const line = page.locator(".active-pane .quiet-to");
  await expect(line.locator("[data-hfr]")).toHaveCount(1);
  await expect(line.locator("[data-hf]")).toHaveCount(0);
  await expect(page.locator(".active-pane textarea")).toHaveCount(0);
});

test("on in a Board session's chat: what you say goes to that session, with the note; only its new replies are read (#2091)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await allow(cue);
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const hf = page.locator(".active-pane .composer [data-hf]");
  await hf.click();
  await cue.called("dictate_start");
  await expect(hf).toContainText("Listening");
  // The top bar's sign names the chat.
  await expect(page.locator(".top .hf-sign")).toContainText("site-lead");
  await hear(page, { listening: true });
  await hear(page, { text: "shorten the launch page Send it." });
  const call = await cue.called("send_to_session", { sessionId: "site" });
  expect(call.args.text).toBe(noted("shorten the launch page"));
  // A reply to a message only Cue sent is Activity's: not read. Its answer to you is.
  await answer(cue, "site", "Cue asked about the gap: none.", { answers: "cue" });
  await page.waitForTimeout(400);
  expect(await spoken(page)).not.toContain("Cue asked about the gap");
  await answer(cue, "site", "The page is shorter now.");
  await expect.poll(() => spoken(page)).toContain("The page is shorter now.");
  // Read once: listening again after it, it isn't read a second time.
  await page.evaluate(() => listenStop());
  await expect(hf).toContainText("Listening");
  await page.waitForTimeout(1200);
  expect((await spoken(page)).split("The page is shorter now.").length - 1).toBe(1);
});

test("on a Desk session's chat, Codex and Pi replies are read too (#2091)", async ({ page, cue }) => {
  for (const harness of ["codex", "pi"]) {
    await cue.open("desk");
    await allow(cue);
    await cue.change((st, h) => { st.sessions.find((x) => x.session_id === "site").harness = h; }, harness);
    await openDesk(page);
    await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
    await page.locator(".dk-right .composer [data-hfr]").click();
    await answer(cue, "site", `A reply from ${harness}.`);
    await expect.poll(() => spoken(page)).toContain(`A reply from ${harness}.`);
    await page.evaluate(() => { listenStop(); handsFreeEnd("", true); });
  }
});

test("one chat at a time: turned on in another, it moves there with the ended line in the first (#2091)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await page.locator(".dk-right .composer [data-hfr]").click();
  await expect(page.locator(".top .hf-sign")).toContainText("site-lead");
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await page.locator(".dk-right .composer [data-hfr]").click();
  await expect(page.locator(".dk-right .composer [data-hfr]")).toContainText("Read only");
  await expect(page.locator(".top .hf-sign")).toContainText("#d5");
  expect(await page.evaluate(() => handsFree.key)).toContain("d5");
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await expect(page.locator(".dk-right .hf-end")).toContainText("Read only ended · moved to #d5");
  await expect(page.locator(".dk-right .composer [data-hfr]")).toHaveAttribute("aria-pressed", "false");
});

test("it stays with its chat on other pages: words go only to its box, never the one on screen or a half-typed draft; the sign opens and ends it (#2091)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  const key = await page.locator(".dk-right .composer textarea").getAttribute("data-text");
  await page.locator(".dk-right .composer [data-hf]").click();
  await cue.called("dictate_start");
  // Another chat on screen, with a draft half typed in it.
  await page.evaluate(() => { view = "board"; setActive(null, "host"); renderMain(); });
  const other = page.locator(".active-pane .composer textarea");
  await other.fill("half typed for host");
  await hear(page, { listening: true });
  await hear(page, { text: "check the footer" });
  await expect(other).toHaveValue("half typed for host");
  expect(await page.evaluate((k) => draft(k).text, key)).toBe("check the footer");
  // Sent from there, to its own session: never to the one on screen.
  await hear(page, { text: "check the footer send it" });
  await cue.called("send_to_session", { sessionId: "site" });
  expect((await cue.calls("send_to_session")).filter((c) => c.args.sessionId === "host")).toHaveLength(0);
  await expect(other).toHaveValue("half typed for host");
  // The sign opens its chat…
  await page.locator(".top .hf-sign [data-hf-open]").click();
  await expect.poll(() => page.evaluate((k) => !!document.querySelector(`.dk-right textarea[data-text="${CSS.escape(k)}"]`), key)).toBe(true);
  // …and its × ends it, with the line there.
  await page.locator(".top .hf-sign [data-hf-off]").click();
  await expect(page.locator(".top .hf-sign")).toHaveCount(0);
  await expect(page.locator(".dk-right .hf-end")).toContainText("Hands-free ended · you ended it from the top bar");
});

test("the note goes only where it makes sense: not through a crew member's lead (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "crew", lead: "lead", agent: "id-search" }));
  await page.locator(".dk-right .composer [data-hf]").click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
  await hear(page, { text: "centre it send it" });
  const call = await cue.called("send_to_session", { sessionId: "lead" });
  expect(call.args.text).toContain("centre it");
  expect(call.args.text).not.toContain("Hands-free:");
  expect(await page.evaluate(() => hfNoteFits('desk-to:["site",""]', "/compact"))).toBe(false);
});

test("its session ending ends it with a plain line and a word where you are, never silently (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await page.locator(".dk-right .composer [data-hfr]").click();
  await page.evaluate(() => { view = "board"; setActive(null, "host"); renderMain(); });
  await cue.change((st) => { st.sessions = st.sessions.filter((x) => x.session_id !== "site"); });
  await expect(page.locator(".toast")).toContainText("Read only ended · its session ended");
  await expect(page.locator(".top .hf-sign")).toHaveCount(0);
  expect(await page.evaluate(() => hfEnds.get("site")?.at(-1)?.why)).toBe("its session ended");
});

test("an item taken by another session: it follows the item, saying so in both chats (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await page.locator(".dk-right .composer [data-hfr]").click();
  expect(await page.evaluate(() => handsFree.sid)).toBe("host");
  await cue.change((st) => {
    const d = st.desk.projects.find((p) => p.project === "cue"), it = d.items.find((i) => i.id === "d5");
    it.holder = { ...it.holder, sid: "site", name: "site-lead" };
  });
  await expect.poll(() => page.evaluate(() => handsFree?.sid)).toBe("site");
  expect(await page.evaluate(() => hfEnds.get("host")?.at(-1)?.why)).toBe("went with #d5 to site-lead");
  expect(await page.evaluate(() => hfEnds.get("site")?.at(-1)?.why)).toBe("followed #d5 here");
  // Its replies now come from the new session.
  await answer(cue, "site", "Picked up the canvas fix.");
  await expect.poll(() => spoken(page)).toContain("Picked up the canvas fix.");
});

test("an item whose page is closed still follows its item to the new session, and back again never (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await page.locator(".dk-right .composer [data-hfr]").click();
  // Another page on the Desk: d5's box isn't drawn.
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await cue.change((st) => {
    const it = st.desk.projects.find((p) => p.project === "cue").items.find((i) => i.id === "d5");
    it.holder = { ...it.holder, sid: "site", name: "site-lead" };
  });
  await expect.poll(() => page.evaluate(() => handsFree?.sid)).toBe("site");
  // Redraws after it don't send it back to the old holder.
  await page.evaluate(() => { deskShow({ kind: "holder", sid: "host" }); renderMain(); });
  await page.waitForTimeout(1200);
  expect(await page.evaluate(() => handsFree?.sid)).toBe("site");
  expect(await page.evaluate(() => (hfEnds.get("site") || []).filter((e) => e.word === "moved").length)).toBe(0);
});

test("a crew member's chat keeps its lines out of the lead's chat: its end is a toast (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "crew", lead: "lead", agent: "id-search" }));
  await page.locator(".dk-right .composer [data-hfr]").click();
  await page.locator(".dk-right .composer [data-hfr]").click();
  await expect(page.locator(".toast")).toContainText("Read only ended · you tapped it");
  expect(await page.evaluate(() => (hfEnds.get("lead") || []).length)).toBe(0);
});

test("a quiet session that reports in keeps Read only on, read as Cue's own session (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  await cue.override("session_steps", () => ({ version: 1, turns: [{ prompt: "hi", at_ms: Date.now() - 60000, items: [{ t: "say", text: "Hello there.", at_ms: Date.now() - 50000 }] }] }));
  await cue.change((st) => { st.live = [...(st.live || []), { session_id: "quiet1", harness: "claude", status: "idle", cwd: "/work/old", name: "old-one" }]; });
  await page.evaluate(() => { view = "board"; setActive(null, null); quietOpen = "quiet1"; loadSteps("quiet1"); renderMain(); });
  await page.locator(".active-pane .quiet-to [data-hfr]").click();
  await cue.change((st) => {
    const s = JSON.parse(JSON.stringify(st.sessions.find((x) => x.session_id === "site")));
    st.sessions.push({ ...s, session_id: "quiet1", thread: [{ role: "agent", text: "Hello there.", at_ms: Date.now() - 50000 }] });
  });
  await page.waitForTimeout(600);
  expect(await page.evaluate(() => handsFree?.chat?.kind)).toBe("session");
  await answer(cue, "quiet1", "Now I report to Cue.");
  await expect.poll(() => spoken(page)).toContain("Now I report to Cue.");
  expect(await spoken(page)).not.toContain("Hello there.");
});

test("Read's Ask about a doc is no chat: no headset there (#2091)", async ({ page, cue }) => {
  await cue.open("desk");
  await allow(cue);
  expect(await page.evaluate(() => hfChatOf("read-ask:/work/cue/README.md"))).toBe(null);
});

test("narrow, the line never crowds: the pills drop their words, the pair stays inside the line (#2091)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 560, height: 800 });
  await cue.open("desk");
  await allow(cue);
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const b = band(page.locator(".active-pane"));
  await b.locator("[data-hfr]").click();
  await expect(b.locator("[data-hfr]")).toHaveAttribute("aria-pressed", "true");
  const at = await pairAtEnd(b);
  expect(at.inside).toBe(true);
  expect(await b.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
});
