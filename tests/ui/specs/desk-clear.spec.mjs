// #1785: Clear at the right of the READY TO CHECK heading closes as Looks right every item to check that needs nothing
// more from you (the hub names them: the Desk's `clear.ids`) and keeps the ones that need you; then "Cleared N · kept M
// that need you · Undo" under the heading, and Undo puts them back to check. No button when nothing can be cleared.
import { test, expect, openDesk } from "./cue.mjs";

const band = (page) => page.locator('.dkn-items [data-dkn-band="you"]');

test("Clear N at Ready to check's right closes only what the hub names, says what it kept, and Undo brings them back", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1095 });
  await cue.open("desk");
  await cue.change((s) => {
    const d = s.desk.projects.find((p) => p.project === "cue");
    // d2 is to check and plain; d1 too; d6 to check but holds options to pick, so the hub keeps it.
    d.items.find((i) => i.id === "d1").state = "to_check";
    Object.assign(d.items.find((i) => i.id === "d6"), { state: "to_check", next: [{ option: "B", kind: "feature", title: "Build B", by: "new" }] });
    d.clear = { ids: ["d1", "d2"], keep: 1 };
  });
  await openDesk(page);

  const clear = band(page).locator(".dkn-gh .dkn-clear");
  await expect(clear).toHaveText("Clear 2");
  await expect(clear).not.toHaveAttribute("title", /.*/);
  // At the heading's right edge.
  const [gh, btn] = await Promise.all([band(page).locator(".dkn-gh").boundingBox(), clear.boundingBox()]);
  expect(gh.x + gh.width - (btn.x + btn.width)).toBeLessThan(24);

  await clear.click();
  await expect.poll(async () => (await cue.calls("desk_clear_checks")).length).toBe(1);
  await cue.called("desk_clear_checks", { project: "cue" });
  const line = band(page).locator(".dkn-cleared");
  await expect(line).toContainText("Cleared 2 · kept 1 that needs you");
  await expect(band(page).locator(".dkn-gh .dkn-clear")).toHaveCount(0);
  await expect(band(page).locator('[data-desk-item="d6"]')).toHaveCount(1);
  await expect(band(page).locator('[data-desk-item="d1"], [data-desk-item="d2"]')).toHaveCount(0);

  await line.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => (await cue.calls("desk_clear_undo")).length).toBe(1);
  await expect(band(page).locator('[data-desk-item="d1"]')).toHaveCount(1);
  await expect(band(page).locator('[data-desk-item="d2"]')).toHaveCount(1);
  await expect(band(page).locator(".dkn-cleared")).toHaveCount(0);
  await expect(band(page).locator(".dkn-gh .dkn-clear")).toHaveText("Clear 2");
});

test("no Clear when every item to check needs you", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((s) => { s.desk.projects.find((p) => p.project === "cue").clear = { ids: [], keep: 1 }; });
  await openDesk(page);
  await expect(band(page).locator(".dkn-gh")).toBeVisible();
  await expect(band(page).locator(".dkn-clear")).toHaveCount(0);
});
