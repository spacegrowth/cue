// Limits (#1551, desk/lands_limits.rs): a Desk's own numbers Cue waits or stops on, under Limits in its settings, each
// at today's value until changed, saved at once as the other rows are.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args;
const row = (dlg, key) => dlg.locator(`.ld-q[data-ld-key="${key}"]`);

/** The Desk's settings opened at Limits. */
async function openLimits(page) {
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="limits"]').click();
  return dlg;
}

test("Limits shows each of the Desk's limits at today's value, and a change is saved for that Desk", async ({ page, cue }) => {
  await cue.open("desk");
  const dlg = await openLimits(page);
  await expect(dlg.locator('.ld-side-q[data-ld-q="limits"] .ld-side-a')).toHaveText("As usual");
  await expect(dlg.locator('[data-ld-pane="limits"] .ld-label')).toHaveText(["Free disk for a new session", "A queued item waits", "A fresh session is cheaper from", "A holder is compacted at", "Idle sessions kept open", "Stuck after", "Finishing stuck after", "One step may run", "All its steps may run", "All tests wait for quiet", "All tests on another machine", "Shared build files up to", "Clear them when free is under"]);
  await expect(dlg.locator('[data-ld-pane="limits"] .ld-n')).toHaveText(["10", "20", "200", "400", "12", "20", "15", "15", "30", "30", "90", "30", "20"]);
  await expect(row(dlg, "cold_max_k")).toContainText("k tokens");
  await expect(row(dlg, "stuck_after_min")).toContainText("counts as stuck");
  // At most so many idle sessions (#1715): a count, not a size.
  await expect(row(dlg, "idle_max")).toContainText("sessions");
  await expect(row(dlg, "idle_max")).toContainText("the longest idle close");
  // Cold size up one step: saved, said against its usual value, counted on the side.
  await row(dlg, "cold_max_k").locator('[aria-label="More"]').click();
  await expect(row(dlg, "cold_max_k").locator(".ld-n")).toHaveText("225");
  await expect(row(dlg, "cold_max_k")).toContainText("(usually 200k)");
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ cold_max_k: 225 });
  await expect(dlg.locator('.ld-side-q[data-ld-q="limits"] .ld-side-a')).toHaveText("1 changed");
  // Stuck after down to its least: − can't go further.
  await row(dlg, "stuck_after_min").locator('[aria-label="Fewer"]').click();
  await row(dlg, "stuck_after_min").locator('[aria-label="Fewer"]').click();
  await row(dlg, "stuck_after_min").locator('[aria-label="Fewer"]').click();
  await expect(row(dlg, "stuck_after_min").locator(".ld-n")).toHaveText("5");
  await expect(row(dlg, "stuck_after_min").locator('[aria-label="Fewer"]')).toBeDisabled();
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ cold_max_k: 225, stuck_after_min: 5 });
  // Opened again, it shows what was saved.
  await page.keyboard.press("Escape");
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await dlg.locator('[data-ld-q="limits"]').click();
  await expect(row(dlg, "cold_max_k").locator(".ld-n")).toHaveText("225");
  await expect(row(dlg, "stuck_after_min").locator(".ld-n")).toHaveText("5");
});
