// Edit and Cancel on a message queued in a Claude Code session Cue runs (#2023): it went under an id (msg_id), so
// Claude Code can drop it. Edit puts your own words back in the box, Cancel drops them; one already read says it's too
// late and stays. Several queued at once each have their own. A queued message with no id (a terminal's, Codex's, Pi's)
// keeps Send now alone (queued-while-busy.spec.mjs).
import { test, expect } from "./cue.mjs";

const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
/** Session `sid` mid-turn, with your messages `texts` queued in it, each under id "q-<n>". */
const queued = (cue, sid, texts) => cue.change((st, [sid, texts]) => {
  const s = st.sessions.find((x) => x.session_id === sid);
  s.state = "working";
  s.hosted = true;
  texts.forEach((text, n) => s.thread.push({ role: "you", text, at_ms: Date.now() - 1000 + n, images: [], pending: true, step: "queued", msg_id: `q-${n}` }));
}, [sid, texts]);

test("a queued message offers Edit, Send now and Cancel; Edit puts its words back in the box", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  await queued(cue, "relay", ["and fix the footer"]);
  const row = page.locator(".active-pane .cv-you.pending", { hasText: "and fix the footer" });
  await expect(row.locator(".msg-line")).toContainText("Queued");
  await expect(row.locator(".msg-line button")).toHaveText(["Edit", "Send now", "Cancel"]);
  await expect(row.locator(".msg-line button[title]")).toHaveCount(0);
  await row.getByRole("button", { name: "Edit" }).click();
  await cue.called("take_back_queued", { sessionId: "relay", id: "q-0" });
  await expect(row).toHaveCount(0);
  await expect(page.locator('textarea[data-text="s:relay"]')).toHaveValue("and fix the footer");
});

test("Cancel drops it: out of the chat, and nothing back in the box", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  await queued(cue, "relay", ["never mind this"]);
  const row = page.locator(".active-pane .cv-you.pending", { hasText: "never mind this" });
  await row.getByRole("button", { name: "Cancel" }).click();
  await cue.called("take_back_queued", { sessionId: "relay", id: "q-0" });
  await expect(row).toHaveCount(0);
  await expect(page.locator('textarea[data-text="s:relay"]')).toHaveValue("");
});

test("one it already read says it's too late and stays", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  await queued(cue, "relay", ["too slow"]);
  await cue.override("take_back_queued", () => Promise.reject("too late: it has already read it"));
  const row = page.locator(".active-pane .cv-you", { hasText: "too slow" });
  await row.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".toast")).toContainText("Too late: it had already read it");
  await expect(row).toHaveCount(1);
  await expect(page.locator('textarea[data-text="s:relay"]')).toHaveValue("");
});

test("of several queued at once, each has its own Edit and Cancel", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  await queued(cue, "relay", ["first one", "second one", "third one"]);
  const rows = page.locator(".active-pane .cv-you.pending");
  await expect(rows.getByRole("button", { name: "Cancel" })).toHaveCount(3);
  await page.locator(".active-pane .cv-you.pending", { hasText: "second one" }).getByRole("button", { name: "Edit" }).click();
  await cue.called("take_back_queued", { sessionId: "relay", id: "q-1" });
  await expect(page.locator('textarea[data-text="s:relay"]')).toHaveValue("second one");
  await expect(page.locator(".active-pane .cv-you", { hasText: "first one" })).toHaveCount(1);
  await expect(page.locator(".active-pane .cv-you", { hasText: "third one" })).toHaveCount(1);
});
