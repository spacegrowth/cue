// A session's chat: Earlier messages loads the page before the oldest message shown and puts it in above what you
// were reading, which stays in view; the newest of that page shows just above it, and you scroll up for the rest.
// Pressed again it goes further back, until the start of what Cue has (#530: the page used to go in above, out of
// view, so a press looked like it did nothing; then it jumped to the page's top, losing your place).
import { test, expect } from "./cue.mjs";

test("Earlier messages puts an older page above what you were reading, then another, until the start", async ({ cue, page }) => {
  await cue.open("hosted-relay");
  await page.locator('.nrow[data-big="n1"]').click();
  const chat = page.locator("[data-chat]");
  const older = chat.locator('[data-act="load-older"]');
  const msg = (n) => chat.getByText(new RegExp(`^Earlier message ${n}$`));
  // Back up to the button by code, once your last press is old news (a scroll right after it would load a page itself).
  const press = async () => { await page.clock.runFor(1500); await chat.evaluate((c) => { c.scrollTop = 0; }); await older.click(); };
  // What you were reading: the first message of the thread, at the chat's top.
  const at = await chat.locator(".cv-you[data-at], .cv-agent[data-at]").first().getAttribute("data-at");
  const reading = chat.locator(`.cv-you[data-at="${at}"], .cv-agent[data-at="${at}"]`).first();
  // The fake log holds 75 earlier messages (1 oldest … 75 newest), 30 a page.
  await press();
  await expect(chat.getByText(/^Earlier message \d+$/)).toHaveCount(30);
  await expect(msg(75)).toBeInViewport();
  await expect(reading).toBeInViewport();
  await expect(msg(46)).not.toBeInViewport();
  await press();
  await expect(chat.getByText(/^Earlier message \d+$/)).toHaveCount(60);
  await expect(msg(45)).toBeInViewport();
  await expect(msg(46)).toBeInViewport();
  await press();
  await expect(chat.getByText(/^Earlier message \d+$/)).toHaveCount(75);
  await expect(msg(15)).toBeInViewport();
  await expect(chat.locator(".cv-older")).toContainText("Start of the conversation in Cue");
});


// #530, sent back for flickering: a press on the button counted as you scrolling the chat (as a press on its scrollbar
// does), so a scroll while it was held, at the chat's top, loaded a page as scrolling up does, keeping your place (the
// view jumped down); then the press's own page put it back at the top and loaded another. One press: one page.
test("One press of Earlier messages loads one page", async ({ cue, page }) => {
  await cue.open("hosted-relay");
  await page.locator('.nrow[data-big="n1"]').click();
  const chat = page.locator("[data-chat]");
  const older = chat.locator('[data-act="load-older"]');
  await chat.evaluate((c) => { c.scrollTop = 0; });
  await expect(older).toBeInViewport();
  await page.clock.runFor(1500);   // nothing of yours has moved the chat: what comes next is the press alone
  // Every page it asks for from here on.
  const asked = (await cue.calls("session_log_page")).length;
  for (const shown of [30, 60]) {
    const b = await older.boundingBox();
    await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
    await page.mouse.down();
    // The browser telling of a scroll while the press is held (the chat kept in range as its top row changes).
    await chat.dispatchEvent("scroll");
    await page.mouse.up();
    await expect(chat.getByText(/^Earlier message \d+$/)).toHaveCount(shown);
    await page.clock.runFor(1500);
    await chat.evaluate((c) => { c.scrollTop = 0; });
  }
  await page.clock.runFor(500);
  expect((await cue.calls("session_log_page")).length - asked, "pages asked for, two presses").toBe(2);
  // The row at the top is one height with the button or loading, so the swap doesn't nudge the chat below it.
  const row = chat.locator(".cv-older"), rowH = await row.evaluate((r) => r.offsetHeight);
  await cue.override("session_log_page", () => new Promise(() => {}));
  await older.click();
  await expect(row).toHaveText("Loading earlier messages…");
  expect(await row.evaluate((r) => r.offsetHeight), "the row's height, loading").toBe(rowH);
});
