// Cancel on a message still on its way (#1790): once it has said Sending… (or where it is) for a few seconds, Cancel
// shows beside it. Cancel stops Cue trying (cancel_send), takes the message out of the chat and puts its words back in
// the chat's box. In the main window and the notch alike (both draw a chat with chat/render.js).
import { test, expect } from "./cue.mjs";

const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
/** A message of yours to `sid`, on its way since `agoMs` ago, at `step` (none: plain Sending…). */
const onItsWay = (cue, sid, text, agoMs, step) => cue.change((st, [sid, text, agoMs, step]) => {
  const s = st.sessions.find((x) => x.session_id === sid);
  s.state = "waiting";
  s.thread.push({ role: "you", text, at_ms: Date.now() - agoMs, images: [], pending: true, ...(step ? { step } : {}) });
}, [sid, text, agoMs, step]);

test("a message stuck on its way shows Cancel; Cancel stops it, drops it from the chat and puts its words back in the box", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  const chat = page.locator(".active-pane");
  await onItsWay(cue, "relay", "deploy the footer fix", 12_000, "connection");
  const row = chat.locator(".cv-you.pending", { hasText: "deploy the footer fix" });
  await expect(row.locator(".msg-line")).toContainText("Waiting for the connection");
  await row.getByRole("button", { name: "Cancel" }).click();
  await cue.called("cancel_send", { sessionId: "relay", text: "deploy the footer fix" });
  await expect(chat.locator(".cv-you", { hasText: "deploy the footer fix" })).toHaveCount(0);
  await expect(page.locator('textarea[data-text="s:relay"]')).toHaveValue("deploy the footer fix");
  expect(await cue.calls("send_to_session")).toHaveLength(0);
});

test("plain Sending… gets Cancel too, but only after a few seconds", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  const chat = page.locator(".active-pane");
  await onItsWay(cue, "relay", "just sent", 0, "");
  const row = chat.locator(".cv-you.pending", { hasText: "just sent" });
  await expect(row.locator(".msg-line")).toContainText("Sending…");
  await expect(row.getByRole("button", { name: "Cancel" })).toHaveCount(0);
  // Its Cancel shows by itself once it has said Sending… for five seconds.
  await expect(row.getByRole("button", { name: "Cancel" })).toHaveCount(1, { timeout: 8000 });
});

test("a send that never answers, before Cue's thread shows it: Cancel there too puts its words back in the box", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  // A send that never answers.
  await cue.override("send_to_session", () => new Promise(() => {}));
  await cue.override("reply", () => new Promise(() => {}));
  const box = page.locator('textarea[data-text="s:relay"]');
  await box.fill("are you there");
  await box.press("Enter");
  await expect(box).toHaveValue("");
  const row = page.locator(".active-pane .cv-you", { hasText: "are you there" });
  await expect(row.getByRole("button", { name: "Cancel" })).toHaveCount(1, { timeout: 8000 });
  await row.getByRole("button", { name: "Cancel" }).click();
  await cue.called("cancel_send", { sessionId: "relay", text: "are you there" });
  await expect(row).toHaveCount(0);
  await expect(box).toHaveValue("are you there");
});

test("Cancel on a Delivered message the session has says so, and the message stays", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  await onItsWay(cue, "relay", "delivered words", 12_000, "delivered");
  await cue.override("cancel_send", () => Promise.reject("too late: it already has it"));
  const row = page.locator(".active-pane .cv-you", { hasText: "delivered words" });
  await row.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".toast")).toContainText("Too late to cancel: it already has this message");
  await expect(row).toHaveCount(1);
  await expect(page.locator('textarea[data-text="s:relay"]')).toHaveValue("");
});
