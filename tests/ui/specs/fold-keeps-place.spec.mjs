// Opening a reply's "Full reply" (#1757, #1793): a full reply that would run past the chat's bottom comes up into view,
// as far as its short lines reaching the chat's top and no further, so they stay in sight and you don't have to scroll
// down right after the click; one that already fits leaves everything where it was. At the chat's end (which used to
// follow the end of the full reply and push the short lines up out of sight) and mid-chat, in a session's chat and the
// Desk lead's. Closing it keeps the short lines where they are.
import { test, expect, openDesk } from "./cue.mjs";

const SHORT = "Fixed the header: it centres on its own box now.\nTests pass.";
const LONG = Array.from({ length: 40 }, (_, i) => `- line ${i + 1} of what changed`).join("\n");
const BRIEF = "- one more line of what changed";
const folded = (full) => `${SHORT}\n\n<!-- full reply -->\n\n${full}`;

/** Session `sid`'s thread: a long exchange, with the folded reply (full part `full`) last (`last`) or in the middle. */
const thread = (cue, sid, last, full) => cue.change((st, [sid, folded, last]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 6_000_000;
  const pair = (i, text) => [{ role: "you", text: `Question ${i}?`, at_ms: t0 + i * 120000, images: [] }, { role: "agent", text, at_ms: t0 + i * 120000 + 60000, images: [] }];
  const filler = (i) => pair(i, `Answer ${i}.\n\n${"A line of the answer. ".repeat(12)}`);
  const before = Array.from({ length: 6 }, (_, i) => filler(i)).flat();
  const after = last ? [] : Array.from({ length: 6 }, (_, i) => filler(i + 20)).flat();
  s.thread = [...before, ...pair(10, folded), ...after];
}, [sid, folded(full), last]);

/** Where the folded reply is in its chat now: its short lines' top, the reply's top and bottom, and the chat's visible
 *  top and bottom (px from the window's top). */
const where = (msg) => msg.evaluate((m) => {
  const c = m.closest("[data-chat], .dk-chat"), box = c.getBoundingClientRect(), r = m.getBoundingClientRect();
  const top = box.top + c.clientTop;
  return { short: m.querySelector(".cv-text").getBoundingClientRect().top, top: r.top, bottom: r.bottom, viewTop: top, viewBottom: top + c.clientHeight };
});
/** A moment for the draw and what lays out after it (the chat's end follower, a second frame) to settle. */
const settle = (page) => page.waitForTimeout(900);

/** In `chat` (the scrolling chat), the folded reply at its end (`last`) or brought to the lower part of the view: its
 *  Full reply opened comes into view (`long`) or leaves it all where it was (short), and closed keeps its place. */
async function opens(page, chat, last, long) {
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
  // #1789), and lower down put Full reply under the sticky Listen/Read row of the reply (chat.css .cv-acts). A long one
  // still runs past the bottom; a short one starts at the very top, so there's room for it below.
  else await msg.evaluate((m, long) => { const c = m.closest("[data-chat], .dk-chat"); c.dispatchEvent(new WheelEvent("wheel", { deltaY: -100, bubbles: true })); c.scrollTop += m.getBoundingClientRect().top - c.getBoundingClientRect().top - (long ? 12 : 1); }, long);
  await settle(page);
  await expect(msg.locator(".rf-btn"), "where it was put before the click").toBeInViewport();
  // Nothing over it (the reply's sticky Listen/Read row, chat.css .cv-acts, #1789): the click lands on the button
  // itself, with no scroll to reach it.
  expect(await msg.locator(".rf-btn").evaluate((b) => { const r = b.getBoundingClientRect(); return b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2)); }), "Full reply uncovered").toBe(true);
  const before = await where(msg);
  await msg.locator(".rf-btn").click();
  await expect(msg.locator(".rf-full")).toBeVisible();
  await settle(page);
  const opened = await where(msg);
  if (long) {
    const seen = JSON.stringify([before, opened]);
    // Never further up than its top at the chat's top (where it already was, when the chat is shorter than the reply
    // and what's under it: then nothing moves).
    expect(opened.short, `opened: its short lines no higher (${seen})`).toBeGreaterThanOrEqual(Math.min(before.short, opened.viewTop) - 2);
    if (before.top > before.viewTop + 2) expect(opened.short, `opened: it came up (${seen})`).toBeLessThan(before.short - 2);
    else expect(Math.abs(opened.short - before.short), `opened: already at the top, nothing moves (${seen})`).toBeLessThanOrEqual(2);
    // Up just as far as it needs: the whole reply in view, or its top at (or above, as it was) the chat's top.
    const fits = opened.bottom <= opened.viewBottom + 2, atTop = opened.top <= opened.viewTop + 2;
    expect(fits || atTop, `opened: in view (${JSON.stringify(opened)})`).toBe(true);
  } else {
    expect(Math.abs(opened.short - before.short), `opened, it fits: nothing moves (${JSON.stringify([before, opened])})`).toBeLessThanOrEqual(2);
    expect(opened.bottom, "opened: the whole reply in view").toBeLessThanOrEqual(opened.viewBottom + 2);
  }
  // A redraw while it's open (a reply elsewhere, a tick) doesn't take it back to the end.
  await page.evaluate(() => renderMain());
  await settle(page);
  expect(Math.abs((await where(msg)).short - opened.short), "after a redraw").toBeLessThanOrEqual(2);
  await msg.locator(".rf-btn").click();
  await expect(msg.locator(".rf-full")).toBeHidden();
  await settle(page);
  // Its short lines stay where they are, unless what's left below them is less than the view: then the chat stops at
  // its end, and they come down just that far, still in sight.
  const closed = await where(msg), atEnd = await chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight <= 2);
  if (!atEnd) expect(Math.abs(closed.short - opened.short), "closed: still where they were").toBeLessThanOrEqual(2);
  else expect(closed.short, "closed at the chat's end: in sight").toBeLessThan(closed.viewBottom);
  expect(closed.short, "closed: not pushed up").toBeGreaterThanOrEqual(opened.short - 2);
}

const cases = [[true, true], [false, true], [false, false]];
for (const [last, long] of cases) {
  const at = last ? "at the chat's end" : "mid-chat", kind = long ? "a long full reply comes into view" : "a short full reply moves nothing";

  test(`a session's chat, ${at}: ${kind}`, async ({ page, cue }) => {
    await cue.open("desk");
    await cue.override("session_log_page", () => []);
    await cue.override("transcript_page", () => []);
    await thread(cue, "site", last, long ? LONG : BRIEF);
    await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
    await opens(page, page.locator(".active-pane [data-chat]"), last, long);
  });

  test(`the Desk lead's chat, ${at}: ${kind}`, async ({ page, cue }) => {
    await cue.open("desk");
    await thread(cue, "lead", last, long ? LONG : BRIEF);
    await openDesk(page);
    await opens(page, page.locator(".dk-chat").first(), last, long);
  });
}
