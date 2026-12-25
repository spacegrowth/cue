// A Desk's project folder (#1987): its settings show it, Where does work run? → Project folder, and change it with Undo;
// Disk space then suggests that project's build folders. And New Desk's Folder follows the Name typed, so a Desk named
// for one project isn't started on the last one's folder.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const swift = { clear: [".build"], trim: [".build"] }, rust = { clear: ["target"], trim: ["target"] };
/** The desk scenario's Desk as one started on another project's folder, its settings open. */
async function onWrongFolder(cue, page, more = {}) {
  await cue.open("desk");
  await cue.change((st, [s, r, m]) => {
    Object.assign(st.desk.projects.find((x) => x.project === "cue"), { id: "cue", independent: true, folder: "/Users/me/code/web-app", folder_seems: "/Users/me/code/mail-app",
      build_files: { ...r, set: false, suggested: r }, build_by_folder: { "/Users/me/code/mail-app": s, "/Users/me/code/web-app": r } }, m);
  }, [swift, rust, more]);
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip [data-lands-change]").click();
  await page.locator('.ld-dialog .ld-side-q[data-ld-q="run"]').click();
}
const box = (page) => page.locator(".ld-dialog [data-ld-project-folder]");
const calls = async (cue) => (await cue.calls("desk_set_folder")).map((c) => c.args);

test("the folder most items work in is offered, saved with Undo, and Disk space suggests its build folders", async ({ page, cue }) => {
  await onWrongFolder(cue, page);
  await expect(box(page)).toHaveValue("~/code/web-app");
  await expect(page.locator(".ld-dialog [data-ld-folder-seems]")).toContainText("Most of its items work in ~/code/mail-app.");
  await page.locator('.ld-dialog .ld-side-disk').click();
  await expect(page.locator('.ld-dialog [data-ld-build="clear"]')).toHaveValue("target");
  await page.locator('.ld-dialog .ld-side-q[data-ld-q="run"]').click();
  await page.locator('.ld-dialog [data-ld="folder-seems"]').click();
  await expect(box(page)).toHaveValue("~/code/mail-app");
  expect(await calls(cue)).toEqual([{ id: "cue", folder: "/Users/me/code/mail-app" }]);
  await expect(page.locator(".ld-dialog [data-ld-folder-seems]")).toHaveCount(0);
  await expect(page.locator(".ld-dialog .ld-undo-t")).toHaveText("Project folder: ~/code/mail-app");
  await page.locator('.ld-dialog .ld-side-disk').click();
  await expect(page.locator('.ld-dialog [data-ld-build="clear"]')).toHaveValue(".build");
  await expect(page.locator(".ld-dialog .ld-build-lists")).toContainText("Suggested from the project's files in ~/code/mail-app");
});

test("Undo puts the folder before back, and its build folders with it", async ({ page, cue }) => {
  await onWrongFolder(cue, page);
  await page.locator('.ld-dialog [data-ld="folder-seems"]').click();
  await expect(box(page)).toHaveValue("~/code/mail-app");
  await page.locator('.ld-dialog [data-ld="undo"]').click();
  await expect(box(page)).toHaveValue("~/code/web-app");
  await expect(page.locator(".ld-dialog .ld-undo")).toHaveCount(0);
  await page.locator('.ld-dialog .ld-side-disk').click();
  await expect(page.locator('.ld-dialog [data-ld-build="clear"]')).toHaveValue("target");
});

test("a folder typed is saved on Enter, and one that isn't there changes nothing", async ({ page, cue }) => {
  await onWrongFolder(cue, page);
  await page.evaluate(() => { CueBridge.world.goneFolders = ["/Users/me/code/nowhere"]; });
  await box(page).fill("~/code/nowhere");
  await box(page).press("Enter");
  await expect(page.locator(".toast")).toContainText("Couldn't change the project folder: no such folder");
  await box(page).fill("~/code/docs-site/");
  await box(page).press("Enter");
  await expect(page.locator(".ld-dialog .ld-undo-t")).toHaveText("Project folder: ~/code/docs-site");
  await expect(box(page)).toHaveValue("~/code/docs-site");
});

test("a Desk whose folder is on another machine shows it, with no box to change it", async ({ page, cue }) => {
  await onWrongFolder(cue, page, { machine: "box", folder: "/home/me/web-app", folder_seems: "" });
  await expect(page.locator('.ld-dialog [data-ld-sec="folder"]')).toContainText("/home/me/web-app");
  await expect(box(page)).toHaveCount(0);
});

test("New Desk's Folder follows a Name that is a project's folder, until you choose one", async ({ page, cue }) => {
  await cue.open("world-empty");
  await cue.change((st) => {
    st.sessions.push(...["~/code/web-app", "/work/blog"].map((cwd, i) => ({ session_id: `s${i}`, name: `s${i}`, project: cwd.split("/").pop(), cwd, harness: "claude", state: "idle", since_ms: Date.now() - i * 1000, thread: [], team: [], segments: [], prompt: "" })));
  });
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  const name = page.locator("#nd-name"), folder = page.locator("#nd-folder");
  await expect(folder).toHaveValue("~/code/web-app");
  // A recent folder's name; one beside the folder filled in; no project's: the folder it opened with.
  await name.fill("blog");
  await expect(folder).toHaveValue("/work/blog");
  await name.fill("docs-site");
  await expect(folder).toHaveValue("~/code/docs-site");
  await name.fill("something new");
  await expect(folder).toHaveValue("~/code/web-app");
  // Started right after typing: on the folder named.
  await name.fill("api-server");
  await name.press("Enter");
  await cue.called("desk_start", { folder: "~/code/api-server", name: "api-server" });
});

test("a folder you chose stays whatever the Name", async ({ page, cue }) => {
  await cue.open("world-empty");
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  await page.locator("#nd-folder").fill("~/code/web-app");
  await page.locator("#nd-name").fill("docs-site");
  await page.locator("#nd-name").press("Enter");
  await cue.called("desk_start", { folder: "~/code/web-app", name: "docs-site" });
});
