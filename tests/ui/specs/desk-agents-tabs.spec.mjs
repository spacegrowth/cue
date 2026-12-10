// Every chat has the same tabs (step 4 of docs/chat-surfaces-inventory.md): a Desk session's and item's chat show the
// Board's row, Chat · Activity · Decisions · Agents · Scripts · Files, and the Desk lead's adds Agents and Scripts for its own
// session (Chat · Decisions · Activity · Agents · Scripts · Away). Agents and Scripts are the Board's pages and counts
// (background.js bgPage, chat/tabs.js CHAT_TABS); a row's › opens the agent in full, and its ‹ Agents comes back to
// the Desk tab it was opened from. Their list on the box is the Board's (step 5: agents.js boardAgents), out of the chat's
// scroll, hidden while Agents or Scripts is open.
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`'s background work: `n` agents at work and a script running. */
const work = (cue, sid, n = 2) => cue.override("session_steps", ({ sessionId }, { now, sid, n }) => {
  if (sessionId !== sid) return { version: 0, turns: [] };
  const agent = (i) => ({ id: `a${i}`, desc: `look at part ${i}`, kind: "general-purpose", model: "", step: "", started_ms: now - (9 - i) * 60000, last_ms: now - 1000, tokens: 0, running: true, more: 0,
    items: [{ t: "say", text: `Reading part ${i}.`, at_ms: now - 60000 }] });
  const script = { id: "b1", desc: "npx playwright test", command: "npx playwright test -c tests/ui/playwright.config.mjs", kind: "", model: "", script: true,
    step: "", started_ms: now - 180000, last_ms: now - 1000, tokens: 0, running: true, more: 0, items: [], output: ["Running 1127 tests"], lines: 1 };
  return { version: 3, turns: [], helpers: [...Array.from({ length: n }, (_, i) => agent(i + 1)), script] };
}, { now: Date.now(), sid, n });

test("a Desk session's chat has the Board's tabs; Agents lists its agents, › opens one and ‹ Agents comes back to the Desk tab", async ({ page, cue }) => {
  await cue.open("desk");
  await work(cue, "host");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  const tabs = sp.locator(".dkn-stab");
  await expect(tabs).toHaveText(["Chat", "Activity", /^Decisions/, "Agents2", "Scripts1", /^Files/]);
  // Its counts are the Board's: a live dot and how many aren't done; how many scripts run.
  await expect(sp.locator('[data-desk-c-stab="agents"] .stab-n .dot-live')).toHaveCount(1);
  await expect(sp.locator('[data-desk-c-stab="scripts"] .stab-n .dot-live')).toHaveCount(1);
  await sp.locator('[data-desk-c-stab="agents"]').click();
  await expect(sp.locator('[data-desk-c-stab="agents"]')).toHaveAttribute("aria-selected", "true");
  const list = sp.locator(".dkn-spm .bg-page");
  await expect(list).toContainText("look at part 1");
  await expect(list).toContainText("look at part 2");
  await expect(list).not.toContainText("npx playwright test");
  // › opens it in full in the chat's place; its way back names the tab it came from.
  await list.locator('[data-helper="host|a1"]').first().click();
  const back = page.locator(".dk-right .bg-view-head [data-helper-back]");
  await expect(page.locator(".dk-right .ag-view-head")).toContainText("look at part 1");
  await expect(back).toHaveText("‹Agents");
  await back.click();
  await expect(page.locator(".dk-right .ag-view-head")).toHaveCount(0);
  await expect(sp.locator('[data-desk-c-stab="agents"]')).toHaveAttribute("aria-selected", "true");
  await expect(sp.locator(".dkn-spm .bg-page")).toContainText("look at part 1");
  // The Board's own tab for it didn't move.
  expect(await page.evaluate(() => chatTabOnBoard("host"))).toBe("");
  // Scripts: the script, not the agents.
  await sp.locator('[data-desk-c-stab="scripts"]').click();
  await expect(sp.locator(".dkn-spm .bg-page")).toContainText("npx playwright test");
  await expect(sp.locator(".dkn-spm .bg-page")).not.toContainText("look at part 1");
  await expect(sp.locator("[title]")).toHaveCount(0);
});

test("a Desk session with no background work shows both tabs, each saying it has none", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await expect(sp.locator(".dkn-stab")).toHaveText(["Chat", "Activity", /^Decisions/, "Agents", "Scripts", /^Files/]);
  await sp.locator('[data-desk-c-stab="agents"]').click();
  await expect(sp.locator(".dkn-spm .bg-empty")).toHaveText("No agents in this session yet.");
  await sp.locator('[data-desk-c-stab="scripts"]').click();
  await expect(sp.locator(".dkn-spm .bg-empty")).toHaveText("No scripts in this session yet.");
});

test("a Desk session's and item's agents are on the box, outside the scrolling chat, as on the Board; gone while Agents or Scripts is open", async ({ page, cue }) => {
  await cue.open("desk");
  await work(cue, "host", 6);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  // The Board's list (agents.js boardAgents): every one at work, one line each, then the running script; no head line,
  // no "N more".
  const strip = sp.locator(".dkn-spm > .ag-board");
  await expect(strip.locator(".ag-row")).toHaveCount(6);
  await expect(strip).toContainText("look at part 6");
  await expect(strip).toContainText("npx playwright test");
  await expect(strip.locator(".ag-head, .ag-more")).toHaveCount(0);
  await expect(strip.locator(".bg-tail"), "one line each: no latest step").toHaveCount(0);
  await expect(sp.locator(".dk-chat .bg-rows"), "nothing of it in the chat's scroll").toHaveCount(0);
  // Right above the box.
  expect(await strip.evaluate((el) => el.nextElementSibling?.matches(".foot, :has(.foot)"))).toBe(true);
  // Scrolling the chat leaves it where it is.
  const y = await strip.evaluate((el) => el.getBoundingClientRect().top);
  await sp.locator(".dk-chat").evaluate((el) => { el.scrollTop = 0; });
  expect(await strip.evaluate((el) => el.getBoundingClientRect().top)).toBe(y);
  // Agents open: it lists them, so the list on the box goes; Scripts too; back on Chat it's there again.
  await sp.locator('[data-desk-c-stab="agents"]').click();
  await expect(sp.locator(".ag-board")).toHaveCount(0);
  await sp.locator('[data-desk-c-stab="scripts"]').click();
  await expect(sp.locator(".ag-board")).toHaveCount(0);
  await sp.locator('[data-desk-c-stab="chat"]').click();
  await expect(strip.locator(".ag-row")).toHaveCount(6);
  // › on a row opens the agent in full; its ‹ Chat comes back to the Desk chat, the list on the box again.
  await strip.locator('[data-helper="host|a2"]').click();
  await expect(page.locator(".dk-right .ag-view-head")).toContainText("look at part 2");
  const back = page.locator(".dk-right .bg-view-head [data-helper-back]");
  await expect(back).toHaveText("‹Chat");
  await back.click();
  await expect(page.locator(".dk-right .ag-view-head")).toHaveCount(0);
  await expect(strip.locator(".ag-row")).toHaveCount(6);
  expect(await page.evaluate(() => chatTabOnBoard("host")), "not the Board's tab").toBe("");
  // An item's chat (its holder's): the same list on its box.
  await page.evaluate(() => { const i = deskOf("cue").items.find((x) => x.holder === "host" || x.sid === "host" || deskHolderSid(x) === "host"); deskShow({ kind: "item", id: i.id }); });
  await expect(sp.locator(".dkn-spm > .ag-board .ag-row")).toHaveCount(6);
  await expect(sp.locator(".dk-chat .bg-rows")).toHaveCount(0);
  await expect(sp.locator("[title]")).toHaveCount(0);
});

test("the Desk lead's chat has Agents and Scripts for its own session; ‹ Agents comes back to its Agents tab", async ({ page, cue }) => {
  await cue.open("desk");
  await work(cue, "lead");
  await openDesk(page);
  const tabs = page.locator(".dk-right .dk-ptabs .dk-tab");
  await expect(tabs).toHaveText(["Chat", "Decisions", "Activity", "Agents", "Scripts", "Away"].map((t) => new RegExp(`^${t}`)));
  // Its two agents and its two crew members at work (desk.json's lead team: search-centre, focus-fix): 4. Before its
  // steps arrive it says 2 (the crew alone), so "2" passed or failed on how fast they came (#1592).
  await expect(page.locator('.dk-tab[data-desk-tab="agents"] .stab-n')).toHaveText("4");
  await expect(page.locator('.dk-tab[data-desk-tab="scripts"] .stab-n')).toHaveText("1");
  await page.locator('.dk-tab[data-desk-tab="agents"]').click();
  await expect(page.locator('.dk-tab[data-desk-tab="agents"]')).toHaveAttribute("aria-pressed", "true");
  await page.locator('.dk-right [data-helper="lead|a2"]').first().click();
  const back = page.locator(".dk-right .bg-view-head [data-helper-back]");
  await expect(page.locator(".dk-right .ag-view-head")).toContainText("look at part 2");
  await expect(back).toHaveText("‹Agents");
  await back.click();
  await expect(page.locator(".dk-right .ag-view-head")).toHaveCount(0);
  await expect(page.locator('.dk-tab[data-desk-tab="agents"]')).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator(".dk-right .bg-page")).toContainText("look at part 2");
});
