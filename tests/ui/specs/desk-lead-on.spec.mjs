// A Desk's lead on another machine (#1719): New Desk's "Lead runs on" (with the project's copy there) and Desk settings'
// "Lead runs on" row, whose Move the lead starts a new lead there. Shown only when Cue has a machine and the folder is
// on this Mac.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

test("New Desk: Lead runs on picks a machine and its copy there, sent with Start", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machinesList?.length === 2);
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-desk-new-desk]").click();
  const lead = page.locator('.nd [data-mp="nd-lead"]');
  await expect(lead.locator(".mp-name")).toHaveText("This Mac");
  await expect(page.locator("#nd-lead-folder")).toHaveCount(0);
  await lead.locator("[data-mp-toggle]").click();
  await lead.locator('[data-mp-pick="build-box"] .mw-li-n').click();
  await expect(lead.locator(".mp-name")).toHaveText("build-box");
  await expect(page.locator(".nd-lead .nd-hint")).toContainText("stay on this Mac");
  await page.locator("#nd-lead-folder").fill("~/srv/app");
  await page.locator("#nd-name").fill("Away");
  await page.locator(".nd-acts button.primary, .nd-acts [type=submit]").first().click();
  await expect.poll(async () => (await cue.calls("desk_start")).at(-1)?.args).toMatchObject({ leadMachine: "build-box", leadFolder: "~/srv/app" });
});

test("New Desk: a folder on another machine has no Lead runs on of its own", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machinesList?.length === 2);
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-desk-new-desk]").click();
  const on = page.locator('.nd [data-mp="nd-machine"]');
  await on.locator("[data-mp-toggle]").click();
  await on.locator('[data-mp-pick="build-box"] .mw-li-n').click();
  await expect(page.locator('.nd [data-mp="nd-lead"]')).toHaveCount(0);
});

test("Desk settings: Lead runs on moves the lead to a machine, with its copy there", async ({ cue, page }) => {
  await cue.open("desk");
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machinesList?.length === 2);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.folder = "~/development/cue";
    d.machines = { machine: "", picked: [""], machines: [{ name: "build-box", label: "build-box", folder: "~/srv/cue" }], lands_on: "", lands_on_default: "" };
  });
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const sec = page.locator('.ld-dialog [data-ld-sec="lead-on"]');
  const pick = sec.locator('[data-mp="ld-lead-on"]');
  await expect(pick.locator(".mp-name")).toHaveText("This Mac");
  await expect(sec.locator("[data-ld-lead-go]")).toHaveCount(0);
  await pick.locator("[data-mp-toggle]").click();
  await pick.locator('[data-mp-pick="build-box"] .mw-li-n').click();
  // The copy the Desk knows there is filled in.
  await expect(sec.locator("[data-ld-lead-folder]")).toHaveValue("~/srv/cue");
  await sec.locator("[data-ld-lead-go]").click();
  await expect.poll(async () => (await cue.calls("desk_set_lead_machine")).at(-1)?.args).toMatchObject({ machine: "build-box", folder: "~/srv/cue" });
  await expect(sec.locator("[data-ld-lead-go]")).toHaveCount(0);
  await expect(pick.locator(".mp-name")).toHaveText("build-box");
});
