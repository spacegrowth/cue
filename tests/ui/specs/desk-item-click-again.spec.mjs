// Clicking an item's row in the Desk's Items list opens its page; clicking that row again keeps it open (#1636).
// The row used to toggle: a second click on the open item went back to the lead's chat.
import { test, expect, openDesk } from "./cue.mjs";

test("a second click on the open item's row keeps its page open, not the lead's chat", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const row = page.locator('.dkn-items [data-desk-item="d5"] .dkn-tt');
  await row.click();
  await expect(page.locator(".dk-card.dk2b-open")).toHaveCount(1);
  await row.click();
  await expect(page.locator('.dkn-items .dkn-row.on[data-desk-item="d5"]')).toHaveCount(1);
  await expect(page.locator(".dk-card.dk2b-open")).toHaveCount(1);
});
