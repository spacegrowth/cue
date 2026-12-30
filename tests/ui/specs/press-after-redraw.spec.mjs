// A press right after a Send: the window's draws used to wait for your message's flight from the box to its bubble,
// and what waited was drawn as the pointer went down, swapping the button being pressed for a copy, so the browser
// dropped the click: Queue in the Desk lead's box sent nothing right after a Send (#1856). The flight is gone (#2081:
// no draw waits for a chat's motion), and a press still sends once.
import { test, expect, openDesk } from "./cue.mjs";

const working = (st, sid) => Object.assign(st.sessions.find((x) => x.session_id === sid), { state: "working", doing: "Reading footer.js…", doing_ms: Date.now(), since_ms: Date.now() });

test("Queue pressed right after a draw sends, once, and no draw waits (#1856, #2081)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change(working, "lead");
  await openDesk(page);
  const card = page.locator(".dk2b-chat");
  await card.locator(".foot .composer textarea").fill("Look at the header next");
  const queue = card.locator(".foot .btn.send");
  await expect(queue).toHaveText("Queue");
  await page.evaluate(() => renderMain());
  expect(await page.evaluate(() => heldDraw), "nothing waits").toBe(false);
  await queue.click();
  await cue.called("desk_send", { project: "cue", text: "Look at the header next" });
  expect(await page.evaluate(() => CueBridge.called("desk_send").length), "sent once").toBe(1);
  await expect.poll(() => page.evaluate(() => heldDraw), { message: "no draw left waiting once the click was through" }).toBe(false);
});

test("Queue pressed while the lead's chat glides to a new reply sends, once (#2081)", async ({ page, cue }) => {
  // The glide made long (the design system's --motion-slow, box/end.js boxGlide), so the press surely lands in it.
  await page.addInitScript(() => addEventListener("DOMContentLoaded", () => document.documentElement.style.setProperty("--motion-slow", "4000ms")));
  await cue.open("desk");
  await cue.change((st) => {
    const s = Object.assign(st.sessions.find((x) => x.session_id === "lead"), { state: "working", doing: "Reading footer.js…", doing_ms: Date.now(), since_ms: Date.now() });
    s.thread = s.thread || [];
    for (let n = 1; n <= 20; n++) s.thread.push({ role: n % 2 ? "you" : "assistant", text: `Earlier message ${n}\n\n${"A line of words. ".repeat(20)}`, at_ms: Date.now() - (40 - n) * 60000 });
  });
  await openDesk(page);
  const card = page.locator(".dk2b-chat"), chat = card.locator(".dk-chat").first();
  await expect(chat).toContainText("Earlier message 20");
  await page.waitForTimeout(300);   // shown: its next pin glides
  await card.locator(".foot .composer textarea").fill("Look at the header next");
  const queue = card.locator(".foot .btn.send");
  await expect(queue).toHaveText("Queue");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").thread.push({ role: "assistant", text: `A new reply. ${"More words here. ".repeat(30)}`, at_ms: Date.now() }); });
  const gliding = () => chat.evaluate((c) => c.getAnimations({ subtree: true }).some((a) => a.playState === "running" && (a.effect.getKeyframes?.() || []).some((k) => k.transform)));
  await expect.poll(gliding, { message: "the chat glides to the new reply" }).toBe(true);
  await queue.click();
  expect(await gliding(), "still gliding as it was pressed").toBe(true);
  await cue.called("desk_send", { project: "cue", text: "Look at the header next" });
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => CueBridge.called("desk_send").length), "sent once").toBe(1);
});
