// Under load: hook events pouring in while you type, the window keeps answering and nothing is lost.
import assert from "node:assert/strict";
import { agentInTmux } from "../lib/agents.js";
import { journey } from "../lib/journey.js";
import { waitFor } from "../lib/poll.js";
import { startStorm } from "../lib/storm.js";
import { assertResponsive, typeWatched } from "../lib/window.js";

// Typed into the session's reply box: Cue's own terminal for a session, which this typed into, left the window (#892).
journey("1,000 hook events at 100 a second while typing 1,000 keys: the window keeps answering, every key and event lands", async (world) => {
  const sid = "e2e-typist";
  await agentInTmux(world, sid, "exec sleep 600");
  await world.ui.run((id) => openSession(id), sid);
  const keys = await world.ui.find(`textarea[data-text="s:${sid}"]`);
  await keys.click();
  const storm = startStorm(world, { perSecond: 100, sessions: 20 });
  let samples, delivered;
  try {
    // The keys go in within a couple of seconds; the window is watched until the storm's 1,000th event too.
    samples = await typeWatched(world, keys, 1000, () => waitFor(() => storm.sent() >= 1000, "1,000 events sent", { timeout: 30_000 }));
  } finally {
    delivered = await storm.stop();
  }
  assertResponsive(samples);
  assert.equal(delivered.failed, 0, `every event reached Cue (${delivered.sent} sent)`);
  await waitFor(async () => (await keys.getValue()) === "y".repeat(1000), "all 1,000 keys in the reply box");
  const storming = async () => (await world.list()).sessions.filter((s) => s.session_id.startsWith("e2e-storm-")).length;
  await waitFor(async () => (await storming()) === 20, "every stormed session on the board");
}, { timeout: 180_000 });
