import { test, expect, openDesk } from "./cue.mjs";

// Close Desk (#1144): in the Desks menu, asked in a dialog; the Desk leaves the top bar and the Desks menu, stays in All
// Desks marked Closed, and opens there to look through: its items and its lead's chat, with no box and no item menus.
test("Close Desk closes it, keeps it in All Desks, and opens it read-only", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  const menu = page.locator('.top [data-hv-menu="desks"]');
  await menu.click();
  const close = page.locator('.top .hv-menu [data-hv-desk-close="cue"]');
  // One line, as Rename this Desk… is; what it does is said in its dialog.
  await expect(close).toHaveText("Close Desk");
  const one = await close.evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().height < 40);
  expect(one).toBe(true);
  await close.click();
  await expect(page.locator(".top .hv-menu")).toHaveCount(0);
  const dialog = page.locator('[role="alertdialog"]');
  await expect(dialog).toContainText("Close");
  await expect(dialog).toContainText("Nothing is deleted");
  // Esc keeps it; Close Desk in the dialog closes it.
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(await cue.calls("desk_close")).toHaveLength(0);
  await menu.click();
  await close.click();
  await page.locator('[data-act="desk-close-yes"]').click();
  await cue.called("desk_close", { id: "cue" });
  await expect(dialog).toHaveCount(0);

  // Off the top bar and the Desks menu.
  await expect(page.locator('.top .hv-chip[data-hv-desk="cue"]')).toHaveCount(0);
  await menu.click();
  await expect(page.locator('.top .hv-menu [data-hv-desk="cue"]')).toHaveCount(0);
  await expect(page.locator(".top .hv-menu [data-hv-desk-close]")).toHaveCount(0);

  // Still open on screen, to look through: Closed over its items, no add line, no box; each item's ⋯ holds only Drop
  // this item (#2104, desk-closed-drop.spec.mjs); its lead's chat kept.
  await page.keyboard.press("Escape");
  await expect(page.locator(".dk-items .dk-closed-tag")).toHaveText("Closed");
  await expect(page.locator('.dk-qa-in[data-qa="line"]')).toHaveCount(0);
  await expect(page.locator(".dk-items [data-desk-pause]")).toHaveCount(0);
  await expect(page.locator(".dk-closedline")).toContainText("is closed");
  await expect(page.locator(".dk2b-chat .foot")).toHaveCount(0);
  const dots = page.locator(".dkn-items [data-desk-more]").first();
  await dots.click();
  await expect(page.locator(".dk-moremenu [role='menuitem']")).toHaveText(["Drop this item"]);
  await page.keyboard.press("Escape");
  await expect(page.locator(".dk2b-chat")).toContainText("host-lead is on it");

  // All Desks lists it after the open ones, folded under "Closed · 1"; a tap opens the fold, its row opens the Desk.
  await menu.click();
  await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  const row = page.locator('.dh-tr[data-desk-project="cue"]');
  await expect(row).toHaveCount(0);
  const fold = page.locator("[data-desk-closed-fold]");
  await expect(fold).toHaveText(/Closed · 1/);
  await fold.click();
  await expect(fold).toHaveAttribute("aria-expanded", "true");
  await expect(row.locator(".dk-closed-tag")).toHaveText("Closed");
  await row.click();
  await expect(page.locator(".dk-items .dk-closed-tag")).toHaveText("Closed");
});

test("the Desks menu lists open Desks, the one used last first", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  const menu = page.locator('.top [data-hv-menu="desks"]'), rows = page.locator(".top .hv-menu [data-hv-desk] .hv-rn");
  await menu.click();
  await page.locator('.top .hv-menu [data-hv-desk="website"]').click();
  await menu.click();
  await expect(rows.first()).toHaveText(await page.evaluate(() => deskName(deskOf("website"))));
  await page.locator('.top .hv-menu [data-hv-desk="cue"]').click();
  await menu.click();
  await expect(rows.first()).toHaveText(await page.evaluate(() => deskName(deskOf("cue"))));
});
