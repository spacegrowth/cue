// A loop's chat in Loops is the shared chat (#979): Earlier messages there loads the page before the oldest message
// shown, as it does in the same session's chat on the Board. It used to do nothing: the shared chat only knew the
// Board's and the Desk's chats, so it never loaded a page for the one Loops draws.
import { test, expect } from "./cue.mjs";

/** How many of the fake log's earlier messages `chat` shows (tests/ui/fakes/chat.js: 75 of them, 30 a page). */
const earlier = (chat) => chat.getByText(/^Earlier message \d+$/);
/** Earlier messages pressed at the top of `chat`, once your last press is old news (a scroll right after it would load
 *  a page itself); it shows `want` of them after. */
async function press(page, chat, want) {
  await page.clock.runFor(1500);
  await chat.evaluate((c) => { c.scrollTop = 0; });
  await chat.locator('[data-act="load-older"]').click();
  await expect(earlier(chat)).toHaveCount(want);
}

test("Earlier messages in a loop's chat loads the page before, as in the Board's chat", async ({ cue, page }) => {
  // The Board: the lead's chat, a press loads the newest page of its log above what it shows.
  await cue.open("world-team", { flags: "runs=crew" });
  await page.evaluate(() => openSession("lead"));
  const board = page.locator("[data-chat]");
  await expect(earlier(board)).toHaveCount(0);
  await press(page, board, 30);
  await expect(board.getByText(/^Earlier message 75$/)).toBeVisible();
  await expect(board.locator('[data-act="load-older"]'), "more to load").toHaveCount(1);

  // Loops: the same session's chat, its loop picked. Drawn as the Desk draws a chat, its newest page comes in as it
  // first shows; a press loads the page before that one, above it, as on the Board.
  await cue.open("world-team", { flags: "runs=crew" });
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  const loop = page.locator(".lpv-mid .lpv-chat");
  await expect(earlier(loop)).toHaveCount(30);
  await expect(loop.getByText(/^Earlier message 75$/)).toHaveCount(1);
  await press(page, loop, 60);
  await expect(loop.getByText(/^Earlier message 16$/)).toHaveCount(1);
  await expect(loop.locator('[data-act="load-older"]'), "more to load").toHaveCount(1);
  await press(page, loop, 75);
  await expect(loop.locator(".cv-older")).toContainText("Start of the conversation in Cue");
  // The loop's own cards stay: its header and its tabs over the chat.
  await expect(page.locator(".lpv-mid .lpv-dkh")).toBeVisible();
  await expect(page.locator('.lpv-mid [data-lpv-stab="chat"]')).toHaveAttribute("aria-selected", "true");
});
