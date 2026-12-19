// When is it installed? (#1731, desk/lands_words.rs "install"): right away as each item lands, or only once the full
// test run passes on main. A row of Once it's on main, right before Install after, only on the Desk of Cue's own
// source: no other project has a full test run to wait for.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args;
const row = (dlg) => dlg.locator('.ld-q[data-ld-key="install"]');
const openSettings = (page) => page.locator(".dk-strip .dk-ab [data-lands-change]").click();

test("Cue's own Desk asks when it's installed, right away unless changed, and saves After the full test run passes", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await openSettings(page);
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(row(dlg).locator(".ld-label")).toHaveText("When is it installed?");
  await expect(row(dlg).locator(".ld-seg button")).toHaveText(["Right away", "After the full test run passes"]);
  await expect(row(dlg).locator('button[aria-checked="true"]')).toHaveText("Right away");
  await expect(row(dlg).locator(":scope > .ld-hint")).toHaveText("As soon as it lands. A change that breaks the full test run is taken back off main and the app goes back to the last version that passed.");
  // Right before Install after.
  await expect(dlg.locator('.ld-q[data-ld-key="install"] + .ld-q[data-ld-key="install_wait"]')).toHaveCount(1);
  await expect(dlg.locator("[title]")).toHaveCount(0);
  await row(dlg).locator('[data-ld-pick="passed"]').click();
  await expect(row(dlg).locator('button[aria-checked="true"]')).toHaveText("After the full test run passes");
  await expect(row(dlg).locator(":scope > .ld-hint")).toHaveText("Items wait until the full test run passes on main, about 20 minutes.");
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ install: "passed" });
  // Opened again, it shows what was saved.
  await page.keyboard.press("Escape");
  await openSettings(page);
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(row(dlg).locator('button[aria-checked="true"]')).toHaveText("After the full test run passes");
});

test("a Desk on another project has no full test run, so it isn't asked when it's installed", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    st.desk.projects.push({ ...d, id: "desk-web", project: "desk-web", independent: true, name: "Web app", workspace_project: "cue", folder: "/work/web-app", items: [], decisions: [], lands: undefined });
  });
  await page.evaluate(() => { deskSelect("desk-web"); renderMain(); });
  await deskAllSessions(page);
  await openSettings(page);
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator(".move-title")).toHaveText("Settings for Web app");
  await dlg.locator('[data-ld-q="after"]').click();
  // With steps of its own after landing, run in a batch, the rows around it show; it doesn't.
  await dlg.locator('[data-ld-part="after"][data-ld-pick="command"]').click();
  await dlg.locator('[data-ld-part="after_when"][data-ld-pick="queue"]').click();
  await expect(dlg.locator('.ld-q[data-ld-key="install_wait"]')).toHaveCount(1);
  await expect(row(dlg)).toHaveCount(0);
});
