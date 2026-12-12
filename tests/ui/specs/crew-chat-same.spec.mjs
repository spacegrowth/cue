// #1027, a crew member's chat is built from the same parts as a Desk session's: the one header, its quiet line starting
// with the model (chatMetaLine, #1007) then whose crew and what it's on; the one tab row in the Desk's order (Chat,
// Decisions, Scripts, Files since #1149: no Activity, its Desk lines are its lead's); and the box under it.
import { test, expect, openDesk } from "./cue.mjs";

test("a crew member's header, tabs and box match a Desk session's", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const now = await page.evaluate(() => Date.now());
  const meta = { model: "claude-opus-5-5", context: 620000, window: 1000000, cost: 4.2, last_call_ms: now - 5 * 60000, cache_ttl_s: 3600 };
  await cue.override("session_steps", ({ sessionId }, [now, meta]) => {
    if (sessionId !== "lead") return { version: 1, meta, turns: [] };
    return { version: 7, meta, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 42000, running: false, more: 0,
      items: [{ t: "say", text: "Done: the search field stays centred.", at_ms: now - 60000 }] }] };
  }, [now, meta]);

  // A Desk session's chat: its header and tab row. Not the lead's: opening the lead's sid goes back to the lead's own
  // page (desk/act.js deskShow), whose tab row is the lead's look (.dk-tab, chat/tabs.js CHAT_TAB_LOOKS.lead), not a
  // session's; host is a session on this Desk.
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sessHead = page.locator(".dk-right .dkh").first();
  await expect(sessHead.locator(".dkh-m .ap-meta")).toContainText("Opus 5.5");
  const sessTabs = await page.locator(".dk-right .dkn-stabs .dkn-stab").allInnerTexts();

  // Its crew member's page.
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const crew = page.locator('.dk-right .dkn-crew[data-desk-page="crew"]');
  const head = crew.locator(".dkh");
  await expect(head).toHaveCount(1);
  // The same header parts: kind · name, then the quiet line, model first, then whose crew it is.
  for (const part of [".dkh-r .dkh-t .dkh-k", ".dkh-r .dkh-t .dkh-n", ".dkh-r .dkh-acts", ".dkh-m"]) {
    await expect(head.locator(part)).toHaveCount(1);
    await expect(sessHead.locator(part)).toHaveCount(1);
  }
  const line = head.locator(".dkh-m");
  await expect(line.locator(".ap-meta")).toContainText("Opus 5.5");
  const text = await line.innerText();
  expect(text.startsWith("Opus 5.5")).toBe(true);
  expect(text).toContain("42k tokens");
  expect(text).toContain("crew");
  expect(text).not.toContain("$");
  const [a, b] = await Promise.all([line, sessHead.locator(".dkh-m")].map((l) => l.evaluate((el) => { const s = getComputedStyle(el); return [s.fontSize, s.color, s.whiteSpace, s.textOverflow]; })));
  expect(a).toEqual(b);

  // The same tab row, in the same order, less the tabs a crew member has none of.
  const tabs = await crew.locator(".dkn-stabs .dkn-stab").allInnerTexts();
  const words = (xs) => xs.map((x) => x.trim().split(/\s/)[0]);
  expect(words(tabs)).toEqual(["Chat", "Decisions", "Scripts", "Files"]);
  expect(words(sessTabs).filter((w) => words(tabs).includes(w))).toEqual(words(tabs));
  // Its box under it, as a session's page has.
  await expect(crew.locator(".composer")).toBeVisible();
  // Decisions opens its own calls' page.
  await crew.locator('.dkn-stab[data-desk-c-stab="decisions"]').click();
  await expect(page.locator(".dk-right .dkn-crew [data-chat-decs]")).toBeVisible();
});

// With Settings → Chat → "Bullets with a clock" on, a crew member's steps are bullets as in every other chat: one for
// each thing it said, its steps folded under "N steps ›", not a row per step.
test("a crew member's chat shows its steps as bullets when Bullets with a clock is on", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.settings = { ...(st.settings || {}), steps: { ...(st.settings?.steps || {}), mode: "line", bullets: true } }; });
  await openDesk(page);
  await cue.override("session_steps", ({ sessionId }, now) => {
    if (sessionId !== "lead") return { version: 0, turns: [] };
    const step = (id, subject, m) => ({ t: "step", id, kind: "read", verb: "Read", subject, mono: true, result: "", bad: false, done: true, at_ms: now - m * 60000 });
    return { version: 7, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0,
      items: [{ t: "say", text: "Looking at the header.", at_ms: now - 6 * 60000 }, step("s1", "ui/header.js", 5), step("s2", "ui/search.js", 4), { t: "say", text: "Done: the search field stays centred.", at_ms: now - 60000 }] }] };
  }, Date.now());
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const chat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
  await expect(chat.locator(".stx.bul .bul-row")).toHaveCount(1);
  await expect(chat.locator(".bul-row .bul-x")).toContainText("Looking at the header.");
  await expect(chat.locator(".bul-row .bul-n")).toContainText("2 steps");
  await expect(chat.locator(".bul-row .stx-line")).toHaveCount(0);
  await chat.locator(".bul-row .bul-n").click();
  await expect(chat.locator(".bul-row .stx-line")).toHaveCount(2);
  // Its answer (the brief its lead asked it is a .bg-view-reply too, at the chat's head, since #689).
  await expect(chat.locator('.bg-view-reply[data-key="reply"]')).toContainText("Done: the search field stays centred.");
});

// A crew member that says nothing between its steps (most teammates: tool after tool, then its answer) folds them too:
// one bullet, "6 steps ›", not six rows. Its whole work is one always-open turn, so the short-turn rows (#1306) never
// folded behind the turn's line as a session's older turns do.
test("a crew member that never talks between steps still folds them under one bullet", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.settings = { ...(st.settings || {}), steps: { ...(st.settings?.steps || {}), mode: "line", bullets: true } }; });
  await openDesk(page);
  await cue.override("session_steps", ({ sessionId }, now) => {
    if (sessionId !== "lead") return { version: 0, turns: [] };
    const step = (id, kind, verb, subject, m) => ({ t: "step", id, kind, verb, subject, mono: true, result: "", bad: false, done: true, at_ms: now - m * 60000 });
    return { version: 7, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 9 * 60000, finished_ms: now - 60000, last_ms: now - 60000, tokens: 0, running: false, more: 0,
      items: [step("s1", "search", "Searched", "crew", 8), step("s2", "read", "Read", "ui/header.js", 7), step("s3", "bash", "Ran", "grep -rn fold ui", 6), step("s4", "read", "Read", "ui/search.js", 5), step("s5", "search", "Searched", "bullets", 4), step("s6", "bash", "Ran", "git diff", 3),
        { t: "say", text: "Done: the search field stays centred.", at_ms: now - 60000 }] }] };
  }, Date.now());
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const chat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
  await expect(chat.locator(".stx.bul .bul-row")).toHaveCount(1);
  await expect(chat.locator(".bul-row .bul-n")).toContainText("6 steps");
  await expect(chat.locator(".stx-line")).toHaveCount(0);
  await chat.locator(".bul-row .bul-n").click();
  await expect(chat.locator(".bul-row .stx-line")).toHaveCount(6);
  await expect(chat.locator('.bg-view-reply[data-key="reply"]')).toContainText("Done: the search field stays centred.");
});

// #1645: the same while it works: one bullet, "6 steps ›", the step it's running under it with the live dot; no row a step.
test("a crew member at work that never talks between steps folds them too, its running step under the bullet", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.settings = { ...(st.settings || {}), steps: { ...(st.settings?.steps || {}), mode: "line", bullets: true } }; });
  await openDesk(page);
  await cue.override("session_steps", ({ sessionId }, now) => {
    if (sessionId !== "lead") return { version: 0, turns: [] };
    const step = (id, kind, verb, subject, m, done = true) => ({ t: "step", id, kind, verb, subject, mono: true, result: "", bad: false, done, at_ms: now - m * 60000 });
    return { version: 7, turns: [], helpers: [{ id: "id-search", desc: "search-centre", kind: "general-purpose", model: "", teammate: true, name: "search-centre", step: "", started_ms: now - 9 * 60000, finished_ms: 0, last_ms: now - 60000, tokens: 0, running: true, more: 0,
      items: [step("s1", "search", "Searched", "crew", 8), step("s2", "read", "Read", "ui/header.js", 7), step("s3", "bash", "Ran", "grep -rn fold ui", 6), step("s4", "read", "Read", "ui/search.js", 5), step("s5", "search", "Searched", "bullets", 4), step("s6", "bash", "Running", "npm test", 3, false)] }] };
  }, Date.now());
  await page.evaluate(() => deskShow({ kind: "holder", sid: "lead" }));
  await page.locator('.dk-right .dk-pg [data-desk-crew="id-search"]').click();
  const chat = page.locator('.dk-right .dkn-crew[data-desk-page="crew"] .dk-crewpg .ag-chat');
  await expect(chat.locator(".stx.bul .bul-row")).toHaveCount(1);
  await expect(chat.locator(".bul-row .bul-n")).toContainText("6 steps");
  await expect(chat.locator(".stx-line")).toHaveCount(0);
  await expect(chat.locator(".bul-row .bul-run .dot-live")).toHaveCount(1);
  await expect(chat.locator(".bul-row .bul-run")).toContainText("npm test");
});
