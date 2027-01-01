// A message of yours that didn't go keeps saying so until you deal with it (#2196): Send again, or Dismiss, which takes
// it out of the chat and sends nothing (no Cancel: it may still sit in the agent's box, stuck-send-cancel.spec.mjs).
import { test, expect } from "./cue.mjs";

test("a message that didn't go offers Send again and Dismiss; Dismiss takes it out and sends nothing", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n1"]').click();
  const chat = page.locator(".active-pane");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").thread.filter((x) => x.role === "you").pop().unsent = true; });
  const row = chat.locator(".cv-you.unsent").last();
  await expect(row.locator("button")).toHaveText(["Send again", "Dismiss"]);
  await row.getByRole("button", { name: "Dismiss" }).click();
  await cue.called("dismiss_unsent", { sessionId: "relay" });
  await expect(chat.locator(".cv-you.unsent")).toHaveCount(0);
  expect(await cue.calls("send_to_session")).toHaveLength(0);
});
