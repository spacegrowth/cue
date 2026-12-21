// A press while your message flies from the box to its bubble (ui/chat/motion.js): the window's draws wait for the
// flight, and pressing the pointer ends the wait. What waited was drawn as the pointer went down, swapping the button
// being pressed for a copy, and the browser dropped the click: Queue in the Desk lead's box sent nothing right after a
// Send at (#1856, the 0.2.4 release's window tests, where a busy Mac made the flight long). Now it's drawn after.
import { test, expect, openDesk } from "./cue.mjs";

const working = (st, sid) => Object.assign(st.sessions.find((x) => x.session_id === sid), { state: "working", doing: "Reading footer.js…", doing_ms: Date.now(), since_ms: Date.now() });

test("Queue pressed while a message is still flying to its bubble sends, and the waiting draw comes after (#1856)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change(working, "lead");
  await openDesk(page);
  const card = page.locator(".dk2b-chat");
  await card.locator(".foot .composer textarea").fill("Look at the header next");
  const queue = card.locator(".foot .btn.send");
  await expect(queue).toHaveText("Queue");
  // A copy in the air, and a draw waiting for it.
  await page.evaluate(() => { cmoTakeOff(); renderMain(); });
  expect(await page.evaluate(() => heldDraw), "the draw waits for the flight").toBe(true);
  await queue.click();
  await cue.called("desk_send", { project: "cue", text: "Look at the header next" });
  expect(await page.evaluate(() => CueBridge.called("desk_send").length), "sent once").toBe(1);
  await expect.poll(() => page.evaluate(() => heldDraw), { message: "the waiting draw happened once the click was through" }).toBe(false);
});

test("a press outside any button while a message flies still draws what waited (#1856)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => { cmoTakeOff(); renderMain(); });
  expect(await page.evaluate(() => heldDraw)).toBe(true);
  await page.locator(".dk2b-chat .foot .composer textarea").click();
  await expect.poll(() => page.evaluate(() => heldDraw)).toBe(false);
});
