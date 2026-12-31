// Settings → General → Sound when a session needs you (#2010): off at first, its switch saves, Hear it plays it.
import { test, expect } from "./cue.mjs";

test("Settings: the needs-you sound is off, can be heard, and its switch saves", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.keyboard.press(",");
  await page.locator('[data-act="set-tab"][data-tab="general"]').click();
  const row = page.locator(".set-row", { has: page.locator(".set-title", { hasText: /^Sound when a session needs you$/ }) });
  const sw = row.locator('[data-set="notify.needs_sound"]');
  await expect(sw).toHaveAttribute("aria-checked", "false");
  await row.getByRole("button", { name: "Hear it" }).click();
  await cue.called("hear_needs_sound");
  await expect(sw).toHaveAttribute("aria-checked", "false");
  await sw.click();
  await cue.called("set_setting", { key: "notify.needs_sound", value: true });
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await expect(row.locator("[title]")).toHaveCount(0);
  if (process.env.NEEDS_SHOT) await row.screenshot({ path: process.env.NEEDS_SHOT });
});
