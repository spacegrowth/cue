// The one machine dropdown where a machine is picked (#1480, option E): New session's Machine row, New Desk's On, and
// Desk settings → Machines (its machines, Add a machine, Lands on). Machines are added and edited only in the Machines
// window; these only pick, with Edit and Add a machine… opening that window.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

/** Cue's machines with a folder of their own (the Machines window's Folder), read again. */
async function withFolders(cue, page) {
  await cue.override("machines_list", () => [{ name: "build-box", host: "me@build-box", folder: "~/srv" }, { name: "gpu-1", host: "gpu-1", folder: "~/code" }]);
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machinesList?.some((m) => m.folder === "~/code"));
}

test("New session: the Machine dropdown fills Folder from the machine's folder, Add a machine… opens the Machines window, and no setup is left in the box", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await withFolders(cue, page);
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  const pick = page.locator('[data-mp="new-machine"]');
  await expect(pick.locator(".mp-name")).toHaveText("This Mac");
  // No buttons per machine, no + Add, no panel of the machine's state: only the dropdown.
  await expect(page.locator('.nf [data-lv="machine"], .nf [data-lv="machine-add"], .nf .nf-mpanel, .nf [data-text="mc-host"]')).toHaveCount(0);
  await pick.locator("[data-mp-toggle]").click();
  await expect(pick.locator(".mp-row .mw-li-n")).toHaveText(["This Mac", "build-box", "gpu-1"]);
  await pick.locator('[data-mp-pick="build-box"] .mw-li-n').click();
  await expect(pick.locator(".mp-pop")).toHaveCount(0);
  await expect(pick.locator(".mp-name")).toHaveText("build-box");
  await expect(page.locator('[data-text="new-cwd"]')).toHaveValue("~/srv");
  // The short form's line says where it runs.
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { machine: "build-box", cwd: "~/srv" });
  await page.keyboard.press("Meta+n");
  await expect(page.locator(".nf-sum")).toContainText("Runs in Cue on build-box");
  await page.locator('[data-lv="nf-more"]').click();
  // Esc shuts just the dropdown; the form stays.
  await pick.locator("[data-mp-toggle]").click();
  await page.keyboard.press("Escape");
  await expect(pick.locator(".mp-pop")).toHaveCount(0);
  await expect(page.locator(".nf")).toHaveCount(1);
  // Add a machine… opens the Machines window to add one; the one added there is picked here.
  await pick.locator("[data-mp-toggle]").click();
  await pick.locator("[data-mp-add]").click();
  const win = page.locator(".mw-d");
  await expect(win.locator(".mw-h")).toHaveText("New machine");
  await page.locator("#mw-host").fill("dev@lab-01");
  await page.locator("#mw-folder").fill("~/work");
  await cue.called("machine_add", { host: "dev@lab-01" });
  await win.locator('[data-mw="add"]').click();
  await page.keyboard.press("Escape");
  await expect(win).toHaveCount(0);
  await expect(pick.locator(".mp-name")).toHaveText("lab-01");
  await expect(page.locator(".nf [title]")).toHaveCount(0);
});

test("New Desk: On is the machine dropdown, its picks not lost to the sheet's own clicks", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machinesList?.length === 2);
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-desk-new-desk]").click();
  const pick = page.locator('.nd [data-mp="nd-machine"]');
  await expect(pick.locator(".mp-name")).toHaveText("This Mac");
  await pick.locator("[data-mp-toggle]").click();
  await pick.locator('[data-mp-pick="build-box"] .mw-li-n').click();
  await expect(pick.locator(".mp-name")).toHaveText("build-box");
  expect(await page.evaluate(() => ndMachine)).toBe("build-box");
  // Esc with the list open shuts only the list; New Desk stays.
  await pick.locator("[data-mp-toggle]").click();
  await expect(pick.locator(".mp-pop")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(pick.locator(".mp-pop")).toHaveCount(0);
  await expect(page.locator(".nd")).toHaveCount(1);
  // Edit opens the Machines window over the sheet.
  await pick.locator("[data-mp-toggle]").click();
  await pick.locator('[data-mp-edit="build-box"]').click();
  await expect(page.locator(".mw-d .mw-h")).toContainText("build-box");
  await page.keyboard.press("Escape");
  await expect(page.locator(".mw-d")).toHaveCount(0);
  await expect(page.locator(".nd")).toHaveCount(1);
});

test("Desk settings → Machines: Add a machine fills its folder there, × takes it off, and Lands on picks from the Desk's machines", async ({ cue, page }) => {
  await cue.open("desk");
  await withFolders(cue, page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.folder = "~/development/cue";
    d.machines = { machine: "", picked: [""], machines: [{ name: "build-box", label: "build-box", folder: "~/srv/cue" }, { name: "gpu-1", label: "gpu-1", folder: "" }], lands_on: "", lands_on_default: "" };
  });
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const sec = dlg.locator('[data-ld-sec="machine"]');
  await expect(sec.locator(".ld-mach-name")).toHaveText(["This Mac"]);
  // Add a machine: the machines not in use, each with its state and its own folder.
  const add = sec.locator('[data-mp="ld-mach-add"]');
  await expect(add.locator(".mp-ph")).toHaveText("Add a machine");
  await add.locator("[data-mp-toggle]").click();
  await expect(add.locator(".mp-row .mw-li-n")).toHaveText(["build-box", "gpu-1"]);
  await expect(add.locator('[data-mp-pick="gpu-1"] .mw-li-s')).toContainText("~/code");
  await add.locator('[data-mp-pick="gpu-1"] .mw-li-n').click();
  // Its project folder starts as the machine's folder and the project's folder name, and is saved.
  await expect(sec.locator(".ld-mach-name")).toHaveText(["This Mac", "gpu-1"]);
  await expect(sec.locator('[data-ld-folder="gpu-1"]')).toHaveValue("~/code/cue");
  await expect.poll(async () => (await cue.calls("desk_lands_set")).filter((c) => "machines" in c.args.lands).at(-1)?.args.lands)
    .toMatchObject({ machines: ["", "gpu-1"], machine_folders: { "gpu-1": "~/code/cue" } });
  // In use, it's no longer offered.
  await add.locator("[data-mp-toggle]").click();
  await expect(add.locator(".mp-row .mw-li-n")).toHaveText(["build-box"]);
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(1);
  // Lands on: This Mac and the Desk's machines with its folder there.
  const on = dlg.locator('[data-mp="ld-lands-on"]');
  await expect(on.locator(".mp-name")).toHaveText("This Mac");
  await on.locator("[data-mp-toggle]").click();
  await expect(on.locator(".mp-row .mw-li-n")).toHaveText(["This Mac", "build-box", "gpu-1"]);
  await on.locator('[data-mp-pick="gpu-1"] .mw-li-n').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toEqual({ lands_on: "gpu-1" });
  await expect(on.locator(".mp-name")).toHaveText("gpu-1");
  await on.locator("[data-mp-toggle]").click();
  await on.locator('[data-mp-pick=""] .mw-li-n').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toEqual({ lands_on: "" });
  // × takes a machine off this Desk; Edit opens the Machines window on it.
  await sec.locator('[data-ld-mach-edit="gpu-1"]').click();
  await expect(page.locator(".mw-d .mw-h")).toContainText("gpu-1");
  await page.keyboard.press("Escape");
  await expect(page.locator(".mw-d")).toHaveCount(0);
  await expect(dlg).toHaveCount(1);
  await sec.locator('[data-ld-mach-off="gpu-1"]').click();
  await expect(sec.locator(".ld-mach-name")).toHaveText(["This Mac"]);
  await expect.poll(async () => (await cue.calls("desk_lands_set")).filter((c) => "machines" in c.args.lands).at(-1)?.args.lands).toMatchObject({ machines: [""] });
  await expect(dlg.locator("[title]")).toHaveCount(0);
});
