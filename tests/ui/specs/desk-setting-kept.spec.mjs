// A saved setting that can't run where the Desk is (#1336, step 7 of docs/reviews/desk-settings-review.md): Settings
// shows one line for it, what was saved, what runs instead and why, as the Desk words it (desk/lands_kept.rs), in the
// pane of every question (#1354). A Desk whose setting runs as saved shows none.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const LINE = "You saved how it gets onto main: a merge. One commit runs instead: \"A merge\" needs each item in its own copy or on a branch.";

test("Settings says in one line what was saved, what runs instead and why", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg).toBeVisible();
  await expect(dlg.locator("[data-ld-kept]")).toHaveCount(0);
  await page.keyboard.press("Escape");

  await cue.change((st, line) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.lands.kept = [line]; }, LINE);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await expect(dlg.locator("[data-ld-kept]")).toHaveText(LINE);
  // Under every question too.
  for (const q of ["run", "check", "land", "after", "stop", "crew", "old"]) {
    await dlg.locator(`[data-ld-q="${q}"]`).click();
    await expect(dlg.locator("[data-ld-kept]")).toHaveText(LINE);
  }
});
