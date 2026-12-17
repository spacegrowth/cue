// #1713: past the start of Cue's log, a chat asks the session's own conversation file whether anything came before:
// Claude Code's transcript, Pi's log, Codex's rollout. Nothing, or only its own copy of the first message shown (the
// same side and words, whatever its stamp: a hook's and a transcript's can be far apart), means nothing earlier, and
// the row says "Start of the conversation"; two messages, or one with other words, offer Load earlier.
import { test, expect } from "./cue.mjs";

/** The "relay" session's chat as `harness`, its transcript answering with `earlier(top)` (top: its first message). */
async function chatOf(cue, page, harness, earlier) {
  await cue.open("hosted-relay");
  await cue.change((st, h) => { for (const x of [...st.items, ...st.sessions]) if (x.session_id === "relay") x.harness = h; }, harness);
  await cue.override("session_log_page", () => []);
  await page.locator('.nrow[data-big="n1"]').click();
  const chat = page.locator("[data-chat]");
  const top = await page.evaluate(() => conversation(null, sessionOf("relay"))[0]);
  await cue.override("transcript_page", (_, page) => page, earlier(top));
  await chat.evaluate((c) => { c.scrollTop = 0; });
  await chat.locator('[data-act="load-older"]').click();
  return chat.locator(".cv-older");
}

/** The top message's words from its side, stamped `ms` before it. */
const copy = (top, ms) => [{ role: top.role, text: top.text, at_ms: top.at_ms - ms, images: [] }];
/** Another message, an hour before the top one. */
const other = (top) => [{ role: "you", text: "Something said before Cue saw it", at_ms: top.at_ms - 3600 * 1000, images: [] }];

for (const harness of ["pi", "codex", "claude"]) {
  test(`a ${harness} chat asks its log whether anything came before`, async ({ cue, page }) => {
    const row = await chatOf(cue, page, harness, () => []);
    await expect(row).toHaveText("Start of the conversation");
    expect((await cue.calls("transcript_page")).length, "its log was asked").toBeGreaterThan(0);
  });

  test(`a ${harness} log's own copy of the first message is nothing earlier`, async ({ cue, page }) => {
    // Claude Code's hook and its transcript can stamp one message seconds apart (a queued message, a slow hook).
    const row = await chatOf(cue, page, harness, (top) => copy(top, harness === "claude" ? 8000 : 1000));
    await expect(row).toHaveText("Start of the conversation");
  });

  test(`a ${harness} log with another message before the first one offers to load it`, async ({ cue, page }) => {
    const row = await chatOf(cue, page, harness, (top) => other(top));
    await expect(row.locator('[data-act="load-transcript"]')).toHaveText("Load earlier from its transcript");
  });

  // Decided by position, not words: the same words said an hour before, then the copy, are two messages.
  test(`a ${harness} log with the same words said before the first one offers to load them`, async ({ cue, page }) => {
    const row = await chatOf(cue, page, harness, (top) => [...copy(top, 3600 * 1000), ...copy(top, 1000)]);
    await expect(row.locator('[data-act="load-transcript"]')).toHaveText("Load earlier from its transcript");
  });
}

// Cue's log and the thread's copy of one message are merged as one only when stamped within a few seconds: the same
// words said twice, more than that apart, both stay.
test("the same words said twice, seconds apart, both stay in the merged chat", async ({ cue, page }) => {
  await cue.open("hosted-relay");
  const merged = await page.evaluate(() => {
    const at = 1_000_000;
    return olderMerge([{ role: "you", text: "go on", at_ms: at }], [{ role: "you", text: "go on", at_ms: at + 2000 }, { role: "you", text: "go on", at_ms: at + 8000 }]).map((m) => m.at_ms - at);
  });
  expect(merged, "its own copy 2 s apart is left out; the same words 8 s later stay").toEqual([0, 8000]);
});
