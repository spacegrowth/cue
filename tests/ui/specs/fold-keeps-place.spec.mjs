// Opening a reply's "Full reply" keeps your place (#1757): the full reply opens under its short lines, and the short
// lines stay where they were on screen, at the chat's end (which used to follow the end of the full reply and push them
// up out of sight) and mid-chat, in a session's chat and the Desk lead's. Closing it again keeps them too.
import { test, expect, openDesk } from "./cue.mjs";

const SHORT = "Fixed the header: it centres on its own box now.\nTests pass.";
const FULL = Array.from({ length: 40 }, (_, i) => `- line ${i + 1} of what changed`).join("\n");
const FOLDED = `${SHORT}\n\n<!-- full reply -->\n\n${FULL}`;

/** Session `sid`'s thread: a long exchange, with the folded reply last (`last`) or in the middle. */
const thread = (cue, sid, last) => cue.change((st, [sid, folded, last]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 6_000_000;
  const pair = (i, text) => [{ role: "you", text: `Question ${i}?`, at_ms: t0 + i * 120000, images: [] }, { role: "agent", text, at_ms: t0 + i * 120000 + 60000, images: [] }];
  const filler = (i) => pair(i, `Answer ${i}.\n\n${"A line of the answer. ".repeat(12)}`);
  const before = Array.from({ length: 6 }, (_, i) => filler(i)).flat();
  const after = last ? [] : Array.from({ length: 6 }, (_, i) => filler(i + 20)).flat();
  s.thread = [...before, ...pair(10, folded), ...after];
}, [sid, FOLDED, last]);

/** Where the folded reply's short lines are on screen now (px from the window's top). */
const shortTop = (msg) => msg.locator(".cv-text").first().evaluate((el) => el.getBoundingClientRect().top);
/** A moment for the draw and what lays out after it (the chat's end follower, a second frame) to settle. */
const settle = (page) => page.waitForTimeout(900);

/** In `chat` (the scrolling chat), the folded reply at its end (`last`) or brought to the middle: opening and closing
 *  its Full reply leaves its short lines where they were. */
async function keepsPlace(page, chat, last) {
  const msg = chat.locator(".cv-agent", { hasText: "Fixed the header" });
  await expect(msg.locator(".rf-btn")).toBeVisible();
  // Its steps loaded first (chat/thread.js loadSteps redraws once they come): a redraw landing in the same moment as
  // the scroll below, which is no person's (no wheel or key, desk/view.js #782), put the chat back at its end.
  await expect.poll(() => page.evaluate(() => [...stepFeeds.keys()].length > 0)).toBe(true);
  await settle(page);
  if (last) await chat.evaluate((c) => { c.scrollTop = c.scrollHeight; });
  // Scrolled up as a person does (#1771): a wheel in the chat first, so it knows you're reading there. Scrolled by code
  // alone, the Desk's lead chat still counted as at its newest, and a draw meanwhile put it back at its end.
  // Its short lines near the chat's top: the Desk lead's chat is short at this window size (its box says who it goes to,
  // #1789), and a third of the way down put Full reply under the sticky Listen/Read row of the reply (chat.css .cv-acts),
  // so the click scrolled the chat to reach it before anything opened.
  else await msg.evaluate((m) => { const c = m.closest("[data-chat], .dk-chat"); c.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, bubbles: true })); c.scrollTop += m.getBoundingClientRect().top - c.getBoundingClientRect().top - 12; });
  await settle(page);
  await expect(msg.locator(".rf-btn"), "where it was put before the click").toBeInViewport();
  // Nothing over it: the click lands on the button itself, with no scroll to reach it.
  expect(await msg.locator(".rf-btn").evaluate((b) => { const r = b.getBoundingClientRect(); return b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); }), "Full reply uncovered").toBe(true);
  const before = await shortTop(msg);
  await msg.locator(".rf-btn").click();
  await expect(msg.locator(".rf-full")).toBeVisible();
  await settle(page);
  expect(Math.abs((await shortTop(msg)) - before), "opened: the short lines stay put").toBeLessThanOrEqual(2);
  await expect(msg.locator(".rf-btn")).toBeInViewport();
  // A redraw while it's open (a reply elsewhere, a tick) doesn't take it back to the end.
  await page.evaluate(() => renderMain());
  await settle(page);
  expect(Math.abs((await shortTop(msg)) - before), "after a redraw").toBeLessThanOrEqual(2);
  await msg.locator(".rf-btn").click();
  await expect(msg.locator(".rf-full")).toBeHidden();
  await settle(page);
  expect(Math.abs((await shortTop(msg)) - before), "closed: still where they were").toBeLessThanOrEqual(2);
}

for (const last of [true, false]) {
  const where = last ? "at the chat's end" : "mid-chat";

  test(`a session's chat: Full reply opens ${where} without moving its short lines`, async ({ page, cue }) => {
    await cue.open("desk");
    await cue.override("session_log_page", () => []);
    await cue.override("transcript_page", () => []);
    await thread(cue, "site", last);
    await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
    await keepsPlace(page, page.locator(".active-pane [data-chat]"), last);
  });

  test(`the Desk lead's chat: Full reply opens ${where} without moving its short lines`, async ({ page, cue }) => {
    await cue.open("desk");
    await thread(cue, "lead", last);
    await openDesk(page);
    await keepsPlace(page, page.locator(".dk-chat").first(), last);
  });
}
