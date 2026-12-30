// A very large paste stays inside the chat box (#1822): pasting text taller than the window keeps every message box
// capped inside its chat (its own scroll), and sending it draws nothing above the chat or outside the window. The
// copy of your message that flew from the box into the chat was the whole message's height, drawn above the page:
// thousands of pixels over the chat's header and the window. No message flies now (#2081): it just shows.
import { test, expect, openDesk } from "./cue.mjs";

const LONG = Array.from({ length: 120 }, (_, i) => `Line ${i + 1} of a very long paste: a paragraph of a log or a plan that runs on and on, past the window`).join("\n");
const SHORT = "Check the narrow window too";

/** Pastes `text` into box `ta` the way a paste does (the box's value, then its input event). */
async function paste(page, ta, text) {
  await ta.focus();
  await page.evaluate((t) => {
    const el = document.activeElement;
    el.value = t;
    el.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertFromPaste" }));
  }, text);
}
/** The box stays inside its pane and scrolls: no taller than 180 px, its bottom inside the chat's card, and its
 *  text runs on past what it shows. */
async function cappedIn(page, ta, pane) {
  const b = await ta.boundingBox(), p = await pane.boundingBox(), vh = page.viewportSize().height;
  expect(b.height, "the box stops growing").toBeLessThanOrEqual(181);
  expect(b.y, "the box's top inside its pane").toBeGreaterThanOrEqual(p.y - 1);
  expect(b.y + b.height, "the box's bottom inside its pane").toBeLessThanOrEqual(p.y + p.height + 1);
  expect(b.y + b.height, "inside the window").toBeLessThanOrEqual(vh);
  expect(await ta.evaluate((el) => el.scrollHeight > el.clientHeight + 100), "it scrolls inside itself").toBe(true);
}
/** Sending: no copy of your message flies above the page; your bubble shows in the chat. */
async function sendsInside(page, mine) {
  await expect(mine).toHaveCount(1);
  await expect(page.locator(".cmo-ghost"), "no copy flying above the page").toHaveCount(0);
  await expect(mine.locator(".mg-text")).toBeVisible();
}

test("a session's chat on the Board: a long paste is capped in the box, and sending it draws nothing above the chat", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n1"]').click();
  const ta = page.locator('.active-pane textarea[data-text="s:relay"]');
  await paste(page, ta, LONG);
  await cappedIn(page, ta, page.locator(".active-pane"));
  await ta.press("Enter");
  const chat = page.locator(".active-pane [data-chat]");
  await sendsInside(page, chat.locator(".cv-you").filter({ hasText: "Line 120 of a very long paste" }));
});

test("the Desk lead's box: a long paste is capped in the box, and sending it draws nothing above the chat", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const ta = page.locator(".dk-right .foot:not(.held) .composer textarea");
  await paste(page, ta, LONG);
  await cappedIn(page, ta, page.locator(".dk-right"));
  await page.locator(".dk-right [data-desk-send]").click();
  const chat = page.locator(".dk-right .dk-chat").first();
  await sendsInside(page, chat.locator(".cv-you").filter({ hasText: "Line 120 of a very long paste" }));
});

test("an item's chat: a long paste is capped in the box and just shows when sent; so does a short one", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d6"]').click();
  const ta = page.locator(".dk-right .foot:not(.held) .composer textarea");
  await paste(page, ta, LONG);
  await cappedIn(page, ta, page.locator(".dk-right"));
  await page.locator(".dk-right [data-desk-send]").click();
  const chat = page.locator(".dk-right .dk-chat").first();
  await sendsInside(page, chat.locator(".cv-you").filter({ hasText: "Line 120 of a very long paste" }));
  // A short message just shows too (#2081: nothing flies from the box any more).
  await ta.fill(SHORT);
  await page.locator(".dk-right [data-desk-send]").click();
  await sendsInside(page, chat.locator(".cv-you").filter({ hasText: SHORT }));
});
