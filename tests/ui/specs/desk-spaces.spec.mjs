import { test, expect, deskAllSessions } from "./cue.mjs";

// The Desk's name: since 692dc421 the lead's chat has no Desk name over it, so the open Desk is named in the top bar's
// Desks chip (the one lit as open, pinned or not); its sessions list (All N sessions) heads with it too.
const deskTitle = (page) => page.locator(".top .hv-chip.hot .hv-cn");
// Since b19698047d the new-Desk sheet is four steps and a Ready page: Next on each, then Start Desk on Ready.
async function startDesk(page) {
  const sheet = page.locator(".nd"), go = sheet.locator('[type="submit"]');
  for (const step of ["Step 2 of 4 · Tests and checks", "Step 3 of 4 · When it's done", "Step 4 of 4 · Crew", "Ready"]) {
    await go.click();
    await expect(sheet.locator(".nd-prog-t")).toHaveText(step);
  }
  await expect(go).toHaveText("Start Desk");
  await go.click();
}

test("two named Desks share a folder, keep separate items, and rename independently", async ({ cue, page }) => {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  const workspaceFilter = await page.evaluate(() => projFilter);
  async function create(name) {
    await page.locator(".dh-add").click();
    await page.locator("#nd-folder").fill("/work/cue");
    await page.locator("#nd-name").fill(name);
    await startDesk(page);
    await expect(page.locator(".nd")).toHaveCount(0);
    await expect(deskTitle(page)).toHaveText(name);
    await expect(page.locator(".dk2b-chat .dk-here")).toHaveCount(0);
    return page.evaluate(() => deskSelection());
  }
  const a = await create("Feature A");
  const qa = page.locator('.dk-qa-in[data-qa="line"]');
  await qa.fill("Only A");
  await qa.press("Enter");
  await expect(page.locator(".dk-items")).toContainText("Only A");
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  const b = await create("Feature B");
  expect(a).not.toBe(b);
  await expect(page.locator(".dk-items")).not.toContainText("Only A");
  await qa.fill("Only B");
  await qa.press("Enter");
  await expect(page.locator(".dk-items")).toContainText("Only B");
  // Rename it from the head of its sessions list.
  await deskAllSessions(page);
  await page.locator('[aria-label="Rename this Desk"]').click();
  await expect(page.locator(".pj-name-in")).toHaveValue("Feature B");
  await page.locator(".pj-name-in").fill("Bob's feature");
  await page.locator(".pj-name-in").press("Enter");
  await cue.called("desk_rename", { id: b, name: "Bob's feature" });
  await expect(page.locator(".dk-sh b")).toHaveText("Bob's feature");
  // Back to the lead's chat, which the sessions list stood in for: the top bar names it by its new name too.
  await page.locator(".dk-sessions .dk-back").first().click();
  await expect(deskTitle(page)).toHaveText("Bob's feature");
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(`[data-desk-project="${a}"]`).click();
  await expect(deskTitle(page)).toHaveText("Feature A");
  await expect(page.locator(".dk-items")).toContainText("Only A");
  await expect(page.locator(".dk-items")).not.toContainText("Only B");
  expect(await page.evaluate(() => projFilter)).toBe(workspaceFilter);
  expect(await cue.calls("set_setting")).toHaveLength(0);
});

test("a Desk can start in a folder with no recent project", async ({ cue, page }) => {
  await cue.open("world-empty");
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  await page.locator("#nd-folder").fill("/work/brand-new");
  await page.locator("#nd-name").fill("codex-cue-desk-feature");
  await startDesk(page);
  await cue.called("desk_start", { folder: "/work/brand-new", name: "codex-cue-desk-feature" });
  await expect(deskTitle(page)).toHaveText("codex-cue-desk-feature");
  await deskAllSessions(page);
  const tray = page.locator(".dk-shr .dkh-t > svg.dk-kic");   // the Desk header's icon (#932)
  await expect(tray).toBeVisible();
  await expect(tray.locator("path").first()).toHaveAttribute("d", /^M4 13l3-7/);
  await expect(page.locator(".dk-lcard .dk-ric svg path").first()).toHaveAttribute("d", "M12 3v18M9 21h6");
});

test("deleting a Desk confirms what is removed and keeps its sessions", async ({ cue, page }) => {
  await cue.open("world-empty");
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-desk-new-desk]").click();
  await page.locator("#nd-folder").fill("/work/project");
  await page.locator("#nd-name").fill("My Desk");
  await startDesk(page);
  await expect(deskTitle(page)).toHaveText("My Desk");
  // A Desk is deleted from Desks, not from its own header (#215).
  await deskAllSessions(page);
  await expect(page.locator(".dk-strip [data-desk-delete]")).toHaveCount(0);
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await expect(page.locator(".dh-nm")).toHaveText("My Desk");
  await page.locator('[data-desk-delete="desk-1"]').click();
  await expect(page.locator(".dh-confirm")).toContainText("Close these sessions");
  await expect(page.locator('[data-desk-close-session="lead-desk-1"]')).toBeChecked();
  await page.locator("[data-desk-delete-cancel]").click();
  await expect(page.locator(".dh-confirm")).toHaveCount(0);
  await expect.poll(() => cue.calls("desk_delete")).toEqual([]);
  await page.locator('[data-desk-delete="desk-1"]').click();
  await page.locator('[data-desk-close-session="lead-desk-1"]').uncheck();
  await page.locator("[data-desk-delete-confirm]").click();
  await cue.called("desk_delete", { id: "desk-1", closeSessions: [] });
  await expect(page.locator(".dh-empty")).toHaveText("No Desks yet.");
  expect(await page.evaluate(() => state.sessions.some((s) => s.session_id === "lead-desk-1"))).toBe(true);
});


test("deleting a Desk closes selected sessions and protects shared or working sessions", async ({ cue, page }) => {
  await cue.open("world-empty");
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-desk-new-desk]").click();
  await page.locator("#nd-folder").fill("/work/project");
  await page.locator("#nd-name").fill("My Desk");
  await startDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "desk-1");
    const base = st.sessions.find((x) => x.session_id === "lead-desk-1");
    for (const [id, state] of [["keep", "idle"], ["shared", "idle"], ["busy", "working"]]) st.sessions.push({ ...base, session_id: id, name: id, state });
    d.members.push("keep", "shared", "busy");
    st.desk.projects.push({ project: "desk-other", independent: true, name: "Other", workspace_project: "project", items: [], decisions: [], members: ["shared"] });
  });
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator('[data-desk-delete="desk-1"]').click();
  await expect(page.locator('[data-desk-close-session="lead-desk-1"]')).toBeChecked();
  await expect(page.locator('[data-desk-close-session="keep"]')).toBeChecked();
  await expect(page.locator('[data-desk-close-session="shared"]')).toBeDisabled();
  await expect(page.locator('[data-desk-close-session="busy"]')).toBeDisabled();
  await page.locator('[data-desk-close-session="keep"]').uncheck();
  await page.locator("[data-desk-delete-confirm]").click();
  await cue.called("desk_delete", { id: "desk-1", closeSessions: ["lead-desk-1"] });
  await expect(page.locator(".dh-nm")).toHaveText("Other");
  const ids = await page.evaluate(() => state.sessions.map((s) => s.session_id));
  expect(ids).toEqual(expect.arrayContaining(["keep", "shared", "busy"]));
  expect(ids).not.toContain("lead-desk-1");
});

test("a deleted Desk and the sessions it closed are gone as the delete comes back, before Cue's next update", async ({ cue, page }) => {
  await cue.open("world-empty");
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-desk-new-desk]").click();
  await page.locator("#nd-folder").fill("/work/project");
  await page.locator("#nd-name").fill("My Desk");
  await startDesk(page);
  await expect(deskTitle(page)).toHaveText("My Desk");
  await cue.change((st) => st.desk.projects.push({ project: "desk-other", independent: true, name: "Other", workspace_project: "project", items: [], decisions: [], members: [] }));
  // The hub has deleted it when the command returns; its update to the window comes later (here: never).
  await cue.override("desk_delete", ({ id, closeSessions }) => {
    const w = CueBridge.world;
    w.state.desk.projects = w.state.desk.projects.filter((d) => d.project !== id);
    w.state.sessions = w.state.sessions.filter((s) => !closeSessions.includes(s.session_id));
    return { kept: [] };
  });
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  const before = await page.evaluate(() => state);
  await page.locator('[data-desk-delete="desk-1"]').click();
  await page.locator("[data-desk-delete-confirm]").click();
  await expect(page.locator(".dh-nm")).toHaveText("Other");
  await expect(page.locator(".dk-hh")).toContainText("· 1");
  expect(await page.evaluate(() => state.sessions.some((s) => s.session_id === "lead-desk-1"))).toBe(false);
  // An update sent before the delete, arriving late, doesn't bring them back.
  await cue.emit("state", before);
  await expect(page.locator(".dh-nm")).toHaveText("Other");
  expect(await page.evaluate(() => state.sessions.some((s) => s.session_id === "lead-desk-1"))).toBe(false);
});

// #1145, #1183: clicking into New Desk's Folder suggests your projects' own folders, never Cue's copies of them (a Desk
// item's under .claude/worktrees, a landing's inside .git); a project worked on only in copies shows once, as its own.
test("New Desk's Folder suggests each project's own folder once, never Cue's copies", async ({ cue, page }) => {
  await cue.open("world-one-ask");
  await cue.change((st) => {
    const base = st.sessions[0];
    const at = (cwd, i) => ({ ...base, session_id: `s${i}`, cwd, since_ms: base.since_ms - i * 1000 });
    st.sessions = [
      "/work/app/.claude/worktrees/desk-12",
      "/work/app/.claude/worktrees/desk-9/src",
      "/work/app",
      "/work/site/.claude/worktrees/agent-ab12",
      "/work/app/.git/cue-land-7",
      "/work/api-server",
    ].map(at);
  });
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  await expect(page.locator("#nd-folder")).toHaveValue("/work/app");
  // One Folder box, no separate Recent folders.
  await expect(page.locator(".nd .nd-l", { hasText: "Recent folders" })).toHaveCount(0);
  await expect(page.locator("[data-nd-pick]")).toHaveCount(0);
  await page.locator("#nd-folder").click();
  const rows = page.locator(".nd-drop .nd-pp");
  await expect(rows).toHaveText(["/work/app", "/work/site", "/work/api-server"]);
  await expect(page.locator(".nd-drop")).not.toContainText("worktrees");
  // The one Folder holds is marked as it.
  await expect(page.locator('.nd-drop [aria-selected="true"] .nd-pp')).toHaveText("/work/app");
});

// #1183: Folder suggests as you type: your recent folders holding what's typed, then the folders under the path typed.
// Clicking one, or Tab, fills the box; what the box holds is the folder used, and Name follows it until you type one.
test("New Desk's Folder filters as you type, completes paths with Tab, and the box is the folder used", async ({ cue, page }) => {
  await cue.open("world-one-ask");
  await cue.change((st) => {
    const base = st.sessions[0];
    st.sessions = ["/work/app", "/Users/me/code/site", "/work/api-server"].map((cwd, i) => ({ ...base, session_id: `s${i}`, cwd, since_ms: base.since_ms - i * 1000 }));
  });
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  const folder = page.locator("#nd-folder"), name = page.locator("#nd-name"), opts = page.locator(".nd-drop [role=option]");
  await expect(folder).toHaveValue("/work/app");
  await expect(name).toHaveValue("app");
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  // Clicking in: all your recent folders; typing narrows them.
  await folder.click();
  await expect(opts.locator(".nd-pp")).toHaveText(["/work/app", "~/code/site", "/work/api-server"]);
  await folder.fill("api");
  await expect(opts.locator(".nd-pp")).toHaveText(["/work/api-server"]);
  // Clicking one fills the box, closes the list, and Name follows.
  await opts.first().click();
  await expect(folder).toHaveValue("/work/api-server");
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  await expect(name).toHaveValue("api-server");
  await expect(folder).toBeFocused();
  // A path typed: the folders under it (on this Mac). Tab fills the first, with a slash, and suggests its own.
  await folder.fill("~/code/api");
  await expect(opts.locator(".nd-pp")).toHaveText(["~/code/api-server", "~/code/api-tools"]);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Tab");
  await expect(folder).toHaveValue("~/code/api-tools/");
  await expect(folder).toBeFocused();
  await expect(opts.locator(".nd-pp")).toHaveText(["~/code/api-tools/cli", "~/code/api-tools/lib"]);
  await expect(name).toHaveValue("api-tools");
  // Enter on a highlighted one takes it; Esc closes just the list.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(folder).toHaveValue("~/code/api-tools/cli");
  await expect(page.locator(".nd .nd-prog-t")).toContainText("Step 1 of 4");
  await expect(name).toHaveValue("cli");
  await folder.press("ArrowDown");
  await expect(page.locator(".nd-drop")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  await expect(page.locator(".nd")).toHaveCount(1);
  // A Name of your own stays when the folder changes.
  await name.fill("My tools");
  await folder.fill("/work/app");
  await expect(name).toHaveValue("My tools");
  // The folder typed in full suggests nothing more; a click in the box shows your recent folders again, and a click
  // elsewhere closes them.
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  await folder.click();
  await expect(page.locator(".nd-drop")).toHaveCount(1);
  await page.locator(".nd-head b").click();
  await expect(page.locator(".nd-drop")).toHaveCount(0);
});

// #1183: the name typed in New Desk's step 1 is the Desk's, through all four steps: what Start Desk sends, the top bar,
// the Desks menu and its lead. Changing the folder afterwards keeps it.
test("the name typed in New Desk is the created Desk's name, after every step", async ({ cue, page }) => {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const name = page.locator("#nd-name"), folder = page.locator("#nd-folder");
  await name.fill("my-desk");
  // A folder picked or typed after the name doesn't change it.
  await folder.click();
  await page.locator(".nd-drop [data-nd-at]").first().click();
  await folder.fill("/work/cue");
  await expect(name).toHaveValue("my-desk");
  // Every step, then Ready says it, and Start Desk sends it.
  const go = page.locator(".nd-acts [type=submit]");
  for (const n of [1, 2, 3, 4]) { await expect(page.locator(".nd-prog-t")).toContainText(n === 1 ? "Step 1 of 4" : `Step ${n} of 4`); await go.click(); }
  await expect(page.locator(".nd-who")).toContainText("my-desk ·");
  await expect(page.locator("#nd-title")).toHaveText("New Desk: my-desk");
  await expect(go).toHaveText("Start Desk");
  await go.click();
  await cue.called("desk_start", { folder: "/work/cue", name: "my-desk" });
  await expect(page.locator(".nd")).toHaveCount(0);
  await expect(deskTitle(page)).toHaveText("my-desk");
  const id = await page.evaluate(() => deskSelection());
  await page.locator('.top [data-hv-menu="desks"]').click();
  await expect(page.locator(`.top .hv-menu [data-hv-desk="${id}"] .hv-rn`)).toHaveText("my-desk");
  expect(await page.evaluate((p) => state.desk.projects.find((d) => d.project === p)?.lead?.name, id)).toBe("my-desk-lead");
});

// #1183: with no name typed, Name is the folder's: two folders, two names; one an open Desk has already gets -2.
test("New Desk names itself from the folder, never as an open Desk already is", async ({ cue, page }) => {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.evaluate(() => { const d = state.desk.projects[0]; d.name = "notes"; d.closed = false; });
  await page.locator(".dh-add").click();
  const name = page.locator("#nd-name"), folder = page.locator("#nd-folder");
  await folder.fill("/work/blog");
  await expect(name).toHaveValue("blog");
  await folder.fill("/work/shop-app");
  await expect(name).toHaveValue("shop-app");
  await folder.fill("/work/notes");
  await expect(name).toHaveValue("notes-2");
});
