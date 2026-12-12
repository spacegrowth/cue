// The restart card (#1529): pressing ⋯ → Restart session covers the session's chat with "Restarting <name>" and its
// steps until it's back, then its chat says Restarted; wherever the session's chat is open: the Board's pane, the Desk
// lead's chat, a session's page on the Desk and an item's page. Cue's own restarts (hub/cue_restart.rs, #1465) show the
// same card there, saying "Starting <name> again" and why. Each test presses the real menu item: the fake bridge's
// restart_session goes through the hub's steps (restart_begin, start, load, then over), so a window that stops drawing
// the card on any of these fails here. (Since the Desk layout, a3a68180 #738, a session's chat opens on the Desk with
// its own ⋯ → Restart session but the card was drawn only on the Board's pane; #1465 added Cue's own restarts there
// too. Its specs set the state on the Board's scenario and nothing pressed Restart session on the Desk and looked.)
import { test, expect, openDesk } from "./cue.mjs";

/** Press ⋯ → Restart session on session `sid`'s chat inside `scope`, then: the card over it, titled `title`, on its
 *  steps; once it's back the card goes and a Restarted line is in its chat. */
async function restartShowsCard(cue, page, scope, sid, title) {
  // The fake restart held on Load until the card's been read (tests/ui/fakes/chat.js restart_session): at the tests'
  // latency its steps take no time, and a poll that came a moment late found the card gone (#1650).
  await page.evaluate(() => { CueBridge.world.restartHeld = []; });
  await scope.locator(`[data-more="${sid}"]`).first().click();
  await page.locator(`.more-menu [data-restart="${sid}"]`).click();
  const card = scope.locator(".rs-cover .rs-card");
  await expect(card.locator(".rs-title")).toHaveText(title);
  await expect(card.locator(".rs-steps .now")).toHaveText("Load skills and settings");
  await expect(card.locator(".rs-steps .done")).toHaveText(["✓ Stop", "✓ Start"]);
  await expect(card.locator(".rs-note")).toHaveText("Usually a few seconds. The conversation carries on where it was.");
  await expect(card).toBeVisible();
  expect((await cue.called("restart_session")).args).toEqual({ sessionId: sid });
  await page.evaluate(() => { const held = CueBridge.world.restartHeld; CueBridge.world.restartHeld = null; held.forEach((back) => back()); });
  await expect(scope.locator(".rs-cover")).toHaveCount(0, { timeout: 8000 });
  await expect(scope.locator(".rs-line")).toContainText("Restarted");
}

/** The Desk scenario with its sessions idle, so their ⋯ → Restart session can be pressed. */
async function deskIdle(cue, page) {
  await cue.open("desk");
  await cue.change((st) => { for (const s of st.sessions) { s.state = "idle"; } });
  await openDesk(page);
}

test("on the Board: ⋯ → Restart session covers its pane with the restart card", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.change((st) => { st.sessions.find((s) => s.session_id === "relay").state = "idle"; });
  await page.locator('.nrow[data-big="n1"]').click();
  await restartShowsCard(cue, page, page.locator(".active-pane"), "relay", /^Restarting /);
});

test("on the Desk: ⋯ → Restart session on the lead's chat covers it with the restart card", async ({ cue, page }) => {
  await deskIdle(cue, page);
  await restartShowsCard(cue, page, page.locator(".dk2b-chat"), "lead", "Restarting web-lead");
});

test("on the Desk: an item's page covers its session's chat with the card while Cue starts it again", async ({ cue, page }) => {
  await deskIdle(cue, page);
  await page.locator('.dk-it:has-text("Hosted sessions can\'t open the canvas")').first().click();
  const pg = page.locator('.dkn-sp[data-desk-page="session"]');
  await expect(pg).toContainText("#d5");
  const why = "Claude Code closed before it read your message, so Cue is starting it again on the same conversation.";
  await cue.change((st, why) => { st.restarting = { host: { step: "load", since_ms: st.now_ms, servers: null, mcp: false, why } }; }, why);
  await expect(pg.locator(".rs-card .rs-title")).toHaveText("Starting host-lead again");
  await expect(pg.locator(".rs-card .rs-why")).toHaveText(why);
  await cue.change((st) => { st.restarting = {}; });
  await expect(pg.locator(".rs-cover")).toHaveCount(0);
});

test("on the Desk: ⋯ → Restart session on a session's page covers its chat with the restart card", async ({ cue, page }) => {
  await deskIdle(cue, page);
  await page.locator('.dkn-side [data-desk-chat-of="host"]').click();
  const pg = page.locator('.dkn-sp[data-desk-page="session"]');
  await expect(pg).toBeVisible();
  await restartShowsCard(cue, page, pg, "host", "Restarting host-lead");
});

test("on the Desk: Cue starting the lead again by itself shows the card with why", async ({ cue, page }) => {
  await deskIdle(cue, page);
  const why = "It stopped reading your messages, so Cue is starting it again on the same conversation.";
  await cue.change((st, why) => { st.restarting = { lead: { step: "start", since_ms: st.now_ms, servers: null, mcp: false, why } }; }, why);
  const card = page.locator(".dk2b-chat .rs-card");
  await expect(card.locator(".rs-title")).toHaveText("Starting web-lead again");
  await expect(card.locator(".rs-why")).toHaveText(why);
  await expect(card.locator(".rs-note")).toHaveText("Usually a few seconds. Your message goes in once it's back.");
  // Its header stays above the card, its ⋯ still there.
  await expect(page.locator('.dk2b-chat [data-more="lead"]')).toBeVisible();
  await cue.change((st) => { st.restarting = {}; });
  await expect(page.locator(".dk2b-chat .rs-cover")).toHaveCount(0);
});
