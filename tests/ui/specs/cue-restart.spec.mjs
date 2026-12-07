// Cue starting a session again by itself (#1465, hub/cue_restart.rs): its pane is covered by the same card as
// ⋯ → Restart session, titled "Starting <name> again" with why, and once it's back its chat says "Started again"
// with how long it took and why. Both of Cue's reasons: it stopped reading, and Claude Code closed before reading.
import { test, expect } from "./cue.mjs";

const REASONS = [
  ["stopped reading", "It stopped reading your messages, so Cue is starting it again on the same conversation."],
  ["closed before reading", "Claude Code closed before it read your message, so Cue is starting it again on the same conversation."],
];

for (const [kind, why] of REASONS) {
  test(`${kind}: the card says it's starting again and why, then the chat says Started again`, async ({ cue, page }) => {
    await cue.open("world-restarting");
    await cue.change((st, why) => { st.restarting.mcp = { step: "load", since_ms: st.now_ms, servers: null, mcp: false, why }; }, why);
    const card = page.locator(".active-pane .rs-card");
    await expect(card.locator(".rs-title")).toHaveText("Starting api-server again");
    await expect(card.locator(".rs-why")).toHaveText(why);
    await expect(card.locator(".rs-steps .done")).toHaveText(["✓ Stop", "✓ Start"]);
    await expect(card.locator(".rs-steps .now")).toHaveText("Load skills and settings");
    await expect(card.locator(".rs-note")).toHaveText("Usually a few seconds. Your message goes in once it's back.");
    // Back: the cover goes, and the chat says so.
    await cue.change((st, why) => { st.restarting = {}; st.restarted = { mcp: [{ at_ms: st.now_ms, secs: 4, servers: null, error: null, why }] }; }, why);
    await expect(page.locator(".active-pane .rs-cover")).toHaveCount(0);
    const line = page.locator(".active-pane .rs-line");
    await expect(line).toContainText("Started again · 4s");
    // Only the reason: it isn't "starting it again" any more.
    await expect(line.locator(".rs-sv")).toHaveText(`${why.split(", so Cue")[0]}.`);
  });
}

test("one that doesn't come back says so", async ({ cue, page }) => {
  await cue.open("world-restarting");
  await cue.change((st) => { st.restarting = {}; st.restarted = { mcp: [{ at_ms: st.now_ms, secs: 2, servers: null, error: "Claude Code closed again before it was back", why: "It stopped reading your messages, so Cue is starting it again on the same conversation." }] }; });
  await expect(page.locator(".active-pane .cv-result.no")).toContainText("Couldn't start it again: Claude Code closed again before it was back");
});

test("⋯ → Restart session keeps its own card, with no reason", async ({ cue, page }) => {
  await cue.open("world-restarting");
  const card = page.locator(".active-pane .rs-card");
  await expect(card.locator(".rs-title")).toHaveText("Restarting api-server");
  await expect(card.locator(".rs-why")).toHaveCount(0);
  await expect(card.locator(".rs-note")).toHaveText("Usually a few seconds. The conversation carries on where it was.");
});
