// What an item's session is doing now, in its own words (#1350): read by Cue from the session's log (its latest step's
// description or the last thing it wrote), shown under the item's row on the Desk and on its page, never asked of it.
import { test, expect, openDesk } from "./cue.mjs";

/** Item d5 at work with host, its session working, the item's `now_words` as the hub worked them out. */
const atWork = (cue, words, more = {}) => cue.change((st, [words, more]) => {
  Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, waiting: "", now_words: words, ...more });
  Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "Running: cargo test send", doing_ms: Date.now() - 5000, since_ms: Date.now() - 60000 });
}, [words, more]);
const rowNow = (page) => page.locator('.dkn-items [data-desk-item="d5"] .dkn-now');
const pageNow = (page) => page.locator(".dk-right .dkn-ibnow");

test("an item at work shows what its session is doing now under its row and on its page, and follows it (#1350)", async ({ page, cue }) => {
  await cue.open("desk");
  await atWork(cue, "Run the sending tests");
  await openDesk(page);
  await expect(rowNow(page)).toHaveText("Run the sending tests");
  // Its row's sentence stays as it was above it.
  await expect(page.locator('.dkn-items [data-desk-item="d5"] .dkn-full')).not.toHaveText("");
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  // On its page at the top of its Activity (#1788), not under its header.
  await expect(page.locator(".dk-right .dkh")).toBeVisible();
  await expect(pageNow(page)).toHaveCount(0);
  await page.locator(".dk-right .dkn-stab", { hasText: "Activity" }).click();
  await expect(pageNow(page)).toHaveText("Doing nowRun the sending tests");
  // The session moves on: both lines follow, with nothing sent to it.
  await atWork(cue, "Now wiring the receipts into the chat bubble");
  await expect(rowNow(page)).toHaveText("Now wiring the receipts into the chat bubble");
  await expect(pageNow(page)).toContainText("Now wiring the receipts into the chat bubble");
});

test("no doing-now line when the item isn't at work or its session hasn't said anything yet (#1350)", async ({ page, cue }) => {
  await cue.open("desk");
  await atWork(cue, "");
  await openDesk(page);
  await expect(page.locator('.dkn-items [data-desk-item="d5"]').first()).toBeVisible();
  await expect(rowNow(page)).toHaveCount(0);
  // Waiting on something: the words aren't what it's doing.
  await atWork(cue, "Run the sending tests", { waiting: "its machine" });
  await expect(rowNow(page)).toHaveCount(0);
  // Ready to check: work's over.
  await atWork(cue, "Run the sending tests", { state: "to_check" });
  await expect(rowNow(page)).toHaveCount(0);
});
