// A saved setting that can't run where the Desk is (#1336, step 7 of docs/reviews/desk-settings-review.md): Settings
// shows one line for it, what was saved, what runs instead and why, as the Desk words it (desk/lands_kept.rs), in the
// calm view and on every tab of All settings. A Desk whose setting runs as saved shows none.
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
  // On every tab of All settings too.
  if (!(await dlg.locator("[data-ld-tab]").count())) await dlg.locator('[data-ld="all"]').click();
  for (const tab of ["tests", "done", "where", "more"]) {
    await dlg.locator(`[data-ld-tab="${tab}"]`).click();
    await expect(dlg.locator("[data-ld-kept]")).toHaveText(LINE);
  }
});
