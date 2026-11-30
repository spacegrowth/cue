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

// #1145: New Desk's Recent folders are your projects' own folders, never Cue's copies of them (a Desk item's under
// .claude/worktrees, a landing's inside .git); a project worked on only in copies shows once, as its own folder.
test("New Desk's Recent folders list each project's own folder once, never Cue's copies", async ({ cue, page }) => {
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
  await page.locator("[data-nd-pick]").click();
  const rows = page.locator(".nd-drop .nd-pp");
  await expect(rows).toHaveText(["/work/app", "/work/site", "/work/api-server"]);
  await expect(page.locator(".nd-drop")).not.toContainText("worktrees");
});

// #1145: Recent folders always says which folder is used. Typed in Folder: the recent one it is (in full, from ~, with
// a slash at its end), else "Pick a recent folder", never another; picking one fills Folder.
test("New Desk's Recent folders follow what Folder holds; picking one fills Folder", async ({ cue, page }) => {
  await cue.open("world-one-ask");
  await cue.change((st) => {
    const base = st.sessions[0];
    st.sessions = ["/work/app", "/Users/me/code/site", "/work/api-server"].map((cwd, i) => ({ ...base, session_id: `s${i}`, cwd, since_ms: base.since_ms - i * 1000 }));
  });
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-desk-new-desk]").click();
  const folder = page.locator("#nd-folder"), pick = page.locator("[data-nd-pick]");
  await expect(folder).toHaveValue("/work/app");
  await expect(pick.locator(".nd-pp")).toHaveText("/work/app");
  // Another folder typed: no recent one is it, so none shows as picked.
  await folder.fill("");
  await folder.pressSequentially("/work/elsewhere");
  await expect(pick.locator(".nd-ph")).toHaveText("Pick a recent folder");
  await expect(pick.locator(".nd-pp")).toHaveCount(0);
  // A recent one typed: that one shows, from ~ and with a slash at its end too.
  await folder.fill("/work/api-server");
  await expect(pick.locator(".nd-pp")).toHaveText("/work/api-server");
  await folder.fill("~/code/site/");
  await expect(pick.locator(".nd-pp")).toHaveText("~/code/site");
  // Part of one isn't it.
  await folder.fill("/work/ap");
  await expect(pick.locator(".nd-ph")).toHaveText("Pick a recent folder");
  // Picking one fills Folder, and the picker says it.
  await pick.click();
  await expect(page.locator('.nd-drop [aria-selected="true"]')).toHaveCount(0);
  await page.locator('.nd-drop [data-nd-at="2"]').click();
  await expect(folder).toHaveValue("/work/api-server");
  await expect(page.locator("[data-nd-pick] .nd-pp")).toHaveText("/work/api-server");
  await expect(page.locator("#nd-name")).toHaveValue("api-server");
});
