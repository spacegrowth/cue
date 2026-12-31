// An item filed from your message starts with it (#1634): its page and its holder's session chat open with your
// words and your picture, before anything else, the picture opening full size. Its holder's brief shows its pictures
// as pictures too. One a session filed with no message of yours starts as it did.
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

// A 2x2 PNG, as a picture you'd attach.
const SHOT = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFklEQVR4nGP4z8DwnwGIGRgY/jMwAAA6/wP9mE6OsgAAAABJRU5ErkJggg==";
const WORDS = "Hosted sessions can't open the canvas: the button does nothing.\nSee the shot.";

/** d5 (held by host) filed from your message, its words and one picture. */
const filed = (cue) => cue.change((st, [text, shot]) => {
  const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5");
  it.filed_from = { text, images: [shot], at: it.created * 1000 };
}, [WORDS, SHOT]);
const firstRow = (chat) => chat.locator(":scope > *").first();

test("an item's page opens with what you asked, your words and your picture, first", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await filed(cue);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator('.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="host"]');
  // The summary of what it is heads the chat (#2088); what you asked is in that first row, under it.
  await expect(firstRow(chat)).toHaveClass(/dkn-itop/);
  const first = firstRow(chat).locator(".dkn-iasked");
  await expect(first).toContainText("Hosted sessions can't open the canvas: the button does nothing.");
  await expect(first).toContainText("You asked");
  await expect(first.locator(".thumb img")).toHaveCount(1);
  await first.locator("[data-lightbox]").click();
  await expect(page.locator(".lightbox")).toBeVisible();
  await page.keyboard.press("Escape");
  await page.mouse.move(0, 0);
  // Scrolled back to the top: what you asked is there, above everything.
  await firstRow(chat).evaluate((el) => { document.activeElement?.blur(); el.scrollIntoView({ block: "start" }); });
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  const png = await page.locator(".dk-right").screenshot({ animations: "disabled", caret: "hide" });
  const r = compareShot("desk-item-asked", png);
  expect(r.baseline).not.toBe("missing");
  expect(r.differ, "pixels that differ from tests/ui/baseline/desk-item-asked.png").toBe(0);
});

test("its session's chat, opened from the left, starts with it too", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await filed(cue);
  await openDesk(page);
  await page.locator('.dkn-side [data-desk-chat-of="host"]').first().click();
  await expect(firstRow(page.locator('[data-desk-chat="host"]').first())).toHaveClass(/dkn-itop/);
  const first = firstRow(page.locator('[data-desk-chat="host"]').first()).locator(".dkn-iasked");
  await expect(first.locator(".thumb img")).toHaveCount(1);
});

test("an item a session filed, with no message of yours, has no You asked row", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect(page.locator('.dk-right [data-desk-chat="host"] .dkn-iasked')).toHaveCount(0);
});
