// Your words to the Desk's lead that went in one message with a session's words for it (#812): you wrote while the
// lead was busy, a session's TO LEAD came in the same wait, and Cue sent both when its turn ended (sessions/
// kept_message.rs hold). The lead's chat shows your bubble with only your words and the lead's answer under it; the
// session's words are Activity's card (#1199: the lead's chat shows only messages between Desks).
import { test, expect, openDesk } from "./cue.mjs";

const SUMMARY = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>';
const relay = (who, id, title, words) => `From ${who} on #${id} (${title}):\n${words}\nAnswer it with NOTE: #${id} | <your words>.`;
const RELAY = relay("cue-790", "d2", "Away is just on or off", "is stuck in a loop: Cue keeps sending it back. Please close it by hand.");
const REPLY = "Yes, we're moving. Two items landed in the last 15 minutes, and six more are in progress.";

/** The lead's thread gets `you` (as Cue sent it, the Desk's summary first) and then the lead's reply to it. */
const feed = (page, you) => page.evaluate(([you, reply]) => {
  const lead = sessionOf("lead"), at = Date.now() - 60000;
  lead.thread.push({ at_ms: at, role: "you", text: you }, { at_ms: at + 12000, role: "agent", text: reply });
  renderMain();
}, [you, REPLY]);

for (const [name, words] of [["your words first", `are we moving ?\n\n${RELAY}`], ["the session's words first", `${RELAY}\n\nare we moving ?`]]) {
  test(`your words and a session's in one message (${name}): your bubble with only yours, the lead's answer under it`, async ({ page, cue }) => {
    await cue.open("desk");
    await openDesk(page);
    await feed(page, `${SUMMARY}\n\n${words}`);
    const chat = page.locator(".dk-chat");
    const mine = chat.locator(".cv-you-text", { hasText: "are we moving ?" });
    await expect(mine).toHaveCount(1);
    // Only your words: the Desk's summary the lead got with them shows nowhere (#882).
    await expect(mine).toHaveText("are we moving ?");
    // The session's words aren't in the chat (#1199), nor your bubble; Cue's line for the lead nowhere.
    await expect(chat).not.toContainText("stuck in a loop");
    await expect(chat).not.toContainText("Answer it with NOTE");
    // The lead's answer is the next message after yours.
    const next = await page.evaluate(() => {
      const you = [...document.querySelectorAll(".dk-chat .cv-you-text")].find((el) => el.textContent.includes("are we moving ?"));
      const row = you.closest(".dk-chat > *");
      let n = row.nextElementSibling;
      while (n && (!n.textContent.trim() || n.matches(".mg-th"))) n = n.nextElementSibling;   // the turn's head line (#1156) is not a message
      return n?.textContent || "";
    });
    expect(next).toContain("Yes, we're moving.");
    await expect(page.locator(".dk-chat [title]")).toHaveCount(0);
    // Activity's card (#1199).
    await page.evaluate(() => deskOpenActivity());
    await expect(page.locator('.dk-moves [data-mg="from"]', { hasText: "stuck in a loop" })).toHaveCount(1);
  });
}

test("two sessions' words in one message: neither in the lead's chat, a card each in Activity with the lead's answer (#1199)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const two = `${RELAY}\n\n${relay("cue-796", "d3", "Build steps", "is paused on tests.")}`;
  await feed(page, `${SUMMARY}\n\n${two}`);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator('.dk-band[data-to-lead="got"]')).toHaveCount(0);
  for (const w of ["is paused on tests.", "stuck in a loop", "Yes, we're moving."]) await expect(chat).not.toContainText(w);
  // Activity has both, the lead's answer under them.
  await page.evaluate(() => deskOpenActivity());
  const moves = page.locator(".dk-moves");
  await expect(moves.locator('[data-mg="from"]')).toHaveCount(2);
  await expect(moves).toContainText("Yes, we're moving.");
});
