// Disk space (desk/hub/landing/disk.rs, #1426): Desk settings' Disk space, at the foot of the questions down the side,
// shows each machine the Desk uses with its free space, and whether its build files are cleared there (after your
// yes, asked in the lead's chat: a question card, tested in Rust).
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const GB = 1024 * 1024;
const disk = [
  { name: "", label: "this Mac", free_kb: 10.4 * GB, ok: true, caches_kb: 12 * GB, cleared_kb: 3 * GB, cleared_at: 0 },
  { name: "box", label: "box", free_kb: 42 * GB, ok: false, caches_kb: 0 },
  { name: "far", label: "far", free_kb: null, ok: false },
];
const withDisk = (st, d) => { st.desk.projects.find((x) => x.project === "cue").disk = d; };

test("Disk space shows each machine's free space and whether its build files are cleared there", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change(withDisk, disk);
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip [data-lands-change]").click();
  await page.locator('.ld-dialog .ld-side-disk[data-ld-q="disk"]').click();
  await expect(page.locator('.ld-dialog [data-ld-q="disk"]')).toHaveClass(/\bon\b/);
  await expect(page.locator(".ld-dialog #ld-pane-h")).toHaveText("Disk space");
  const row = (n) => page.locator(`.ld-dialog [data-ld-disk="${n}"]`);
  await expect(row("").locator(".ld-label")).toHaveText("This Mac");
  await expect(row("").locator(".ld-disk-free")).toHaveText("10.4 GB free");
  await expect(row("")).toContainText("cleared as items land, and the shared caches (12.0 GB) trimmed when nothing is building. Last cleared 3.0 GB.");
  await expect(row("box").locator(".ld-disk-free")).toHaveText("42.0 GB free");
  await expect(row("box")).toContainText("aren't cleared here until you say yes");
  await expect(row("far").locator(".ld-disk-free")).toHaveText("Not looked at yet");
});

test("Disk space's build folders are suggested from the project, changed and saved, and put back", async ({ page, cue }) => {
  await cue.open("desk");
  const suggested = { clear: ["node_modules", ".next"], trim: [".next"] };
  await cue.change((st, b) => { st.desk.projects.find((x) => x.project === "cue").build_files = b; }, { ...suggested, set: false, suggested });
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip [data-lands-change]").click();
  await page.locator('.ld-dialog .ld-side-disk[data-ld-q="disk"]').click();
  const clear = page.locator('.ld-dialog [data-ld-build="clear"]'), trim = page.locator('.ld-dialog [data-ld-build="trim"]');
  await expect(clear).toHaveValue("node_modules\n.next");
  await expect(trim).toHaveValue(".next");
  await expect(page.locator(".ld-dialog .ld-build-lists")).toContainText("Suggested from the project's files");
  await clear.fill("node_modules\ndist\n\n");
  await page.locator('.ld-dialog [data-ld="build-save"]').click();
  await cue.called("desk_build_files_set", { desk: "cue", clear: ["node_modules", "dist"], trim: [".next"] });
  await expect(page.locator(".ld-dialog .ld-build-lists")).toContainText("Set by you.");
  await page.locator('.ld-dialog [data-ld="build-reset"]').click();
  await expect(clear).toHaveValue("node_modules\n.next");
  await expect(page.locator(".ld-dialog [data-ld=\"build-reset\"]")).toHaveCount(0);
});
