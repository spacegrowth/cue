// #1027, a crew member's chat is built from the same parts as a Desk session's: the one header, its quiet line starting
// with the model (chatMetaLine, #1007) then whose crew and what it's on; the one tab row in the Desk's order (Chat,
// Activity, Decisions, Files; it has no agents or scripts of its own); and the box under it.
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

  // A Desk session's chat: its header and tab row.
  await page.evaluate(() => deskShow({ kind: "chat", sid: "lead" }));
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
  expect(words(tabs)).toEqual(["Chat", "Activity", "Decisions", "Files"]);
  expect(words(sessTabs).filter((w) => words(tabs).includes(w))).toEqual(words(tabs));
  // Its box under it, as a session's page has.
  await expect(crew.locator(".composer")).toBeVisible();
  // Decisions opens its own calls' page.
  await crew.locator('.dkn-stab[data-desk-c-stab="decisions"]').click();
  await expect(page.locator(".dk-right .dkn-crew [data-chat-decs]")).toBeVisible();
});
