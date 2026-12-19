// Settings → General → Mini window (#1755): Off or Notch, the right edge taken out. Picking Notch saves it.
import { test, expect } from "./cue.mjs";

test("Settings: the Mini window is Off or Notch, nothing else, and Notch saves", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.keyboard.press(",");
  await page.locator('[data-act="set-tab"][data-tab="general"]').click();
  const row = page.locator(".set-row", { has: page.locator(".set-title", { hasText: /^Mini window$/ }) });
  await expect(row.locator('.seg button[data-set="mini.mode"]')).toHaveText(["Off", "Notch"]);
  await expect(row.locator(".set-sub")).not.toContainText("edge");
  await row.locator('.seg button[data-set="mini.mode"]', { hasText: "Notch" }).click();
  await cue.called("set_setting", { key: "mini.mode", value: "notch" });
  await expect(row.locator(".seg button.on")).toHaveText("Notch");
});
