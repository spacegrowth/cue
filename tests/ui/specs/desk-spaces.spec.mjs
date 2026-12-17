import { test, expect, deskAllSessions } from "./cue.mjs";

// The Desk's name: since 692dc421 the lead's chat has no Desk name over it, so the open Desk is named in the top bar's
// Desks chip (the one lit as open, pinned or not); its sessions list (All N sessions) heads with it too.
const deskTitle = (page) => page.locator(".top .hv-chip.hot .hv-cn");
// Since #1258 the new-Desk sheet is one page: Start Desk starts it.
async function startDesk(page) {
  const go = page.locator(".nd").locator('[type="submit"]');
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
// Clicking one, or Tab, fills the box; what the box holds is the folder used. Name is never filled in: only its hint
// follows the folder.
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
  await expect(name).toHaveValue("");
  await expect(name).toHaveAttribute("placeholder", "app-feature");
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  // Clicking in: all your recent folders; typing narrows them.
  await folder.click();
  await expect(opts.locator(".nd-pp")).toHaveText(["/work/app", "~/code/site", "/work/api-server"]);
  await folder.fill("api");
  await expect(opts.locator(".nd-pp")).toHaveText(["/work/api-server"]);
  // Clicking one fills the box, closes the list, and Name's hint follows.
  await opts.first().click();
  await expect(folder).toHaveValue("/work/api-server");
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  await expect(name).toHaveAttribute("placeholder", "api-server-feature");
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
  await expect(name).toHaveAttribute("placeholder", "api-tools-feature");
  // Enter on a highlighted one takes it; Esc closes just the list.
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(folder).toHaveValue("~/code/api-tools/cli");
  await expect(name).toHaveAttribute("placeholder", "cli-feature");
  await expect(name).toHaveValue("");
  await folder.press("ArrowDown");
  await expect(page.locator(".nd-drop")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".nd-drop")).toHaveCount(0);
  await expect(page.locator(".nd")).toHaveCount(1);
  // The name you type stays when the folder changes.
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

// #1183: the name typed in New Desk is the Desk's: what Start Desk sends, the top bar, the Desks menu and its lead.
// Changing the folder afterwards keeps it.
test("the name typed in New Desk is the created Desk's name", async ({ cue, page }) => {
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
  // Start Desk sends it.
  const go = page.locator(".nd-acts [type=submit]");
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

// #1183: Name starts empty, never filled in from the folder; its hint is "<folder's last part>-feature", and Start Desk waits
// for a name. Folder's suggestions are paths, never a Desk or its name.
test("New Desk's Name starts empty with a hint from the folder, and Start Desk waits for a name", async ({ cue, page }) => {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await cue.change((st) => { st.desk.projects[0].name = "Zed board"; });
  await page.locator(".dh-add").click();
  const name = page.locator("#nd-name"), folder = page.locator("#nd-folder"), next = page.locator(".nd-acts [type=submit]");
  await expect(name).toHaveValue("");
  await folder.fill("/work/blog");
  await expect(name).toHaveAttribute("placeholder", "blog-feature");
  await folder.fill("/work/shop-app");
  await expect(name).toHaveAttribute("placeholder", "shop-app-feature");
  await expect(name).toHaveValue("");
  await expect(next).toBeDisabled();
  await name.fill("   ");
  await expect(next).toBeDisabled();
  await name.fill("my-desk");
  await expect(next).toBeEnabled();
  await name.fill("");
  await expect(next).toBeDisabled();
  // The suggestions: paths only.
  await folder.fill("");
  await folder.click();
  const rows = page.locator(".nd-drop [role=option]");
  await expect(rows.first()).toBeVisible();
  for (const t of await rows.allTextContents()) expect(t).toMatch(/^(~|\/)/);
  await expect(page.locator(".nd-drop")).not.toContainText("Zed board");
});

// #1183: two open Desks on one folder, each its own with the name typed.
test("two New Desks on one folder are two Desks", async ({ cue, page }) => {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  const made = [];
  for (const n of ["my-desk", "my-other-desk"]) {
    await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
    await page.locator(".dh-add").click();
    await page.locator("#nd-folder").fill("/work/cue");
    await page.locator("#nd-name").fill(n);
    await startDesk(page);
    await expect(deskTitle(page)).toHaveText(n);
    made.push(await page.evaluate(() => deskSelection()));
  }
  expect(made[0]).not.toBe(made[1]);
  const open = await page.evaluate((ids) => ids.map((id) => { const d = state.desk.projects.find((x) => x.project === id); return [d.name, d.folder, !!d.closed]; }), made);
  expect(open).toEqual([["my-desk", "/work/cue", false], ["my-other-desk", "/work/cue", false]]);
});

// #1183: a closed Desk on the folder isn't reused: Start Desk makes a new Desk, and only its Reopen opens it again, as it was.
test("a closed Desk on the folder: Start Desk makes a new Desk, Reopen opens the closed one", async ({ cue, page }) => {
  await cue.open("desk");
  await page.locator('.switch-view [data-view="desk"]').click();
  await cue.change((st) => { const d = st.desk.projects[0]; d.name = "Old desk"; d.folder = "/work/cue"; d.closed = true; });
  const old = await page.evaluate(() => state.desk.projects[0].project);
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const folder = page.locator("#nd-folder"), reopen = page.locator(".nd-reopen [data-nd-reopen]");
  await folder.fill("/work/elsewhere");
  await expect(reopen).toHaveCount(0);
  await folder.fill("/work/cue");
  await expect(reopen).toHaveText("Reopen Old desk");
  await expect(page.locator(".nd-reopen")).toContainText("Start Desk starts a new one");
  await page.locator("#nd-name").fill("my-desk");
  await startDesk(page);
  await cue.called("desk_start", { folder: "/work/cue", name: "my-desk" });
  expect(await cue.calls("desk_reopen")).toEqual([]);
  const fresh = await page.evaluate(() => deskSelection());
  expect(fresh).not.toBe(old);
  await expect(deskTitle(page)).toHaveText("my-desk");
  expect(await page.evaluate((id) => state.desk.projects.find((d) => d.project === id).closed, old)).toBe(true);
  // Reopen: the closed one, as it was, under its own name.
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  await folder.fill("/work/cue/");
  await reopen.click();
  await cue.called("desk_reopen", { id: old });
  await expect(page.locator(".nd")).toHaveCount(0);
  await expect(deskTitle(page)).toHaveText("Old desk");
  expect(await page.evaluate((id) => state.desk.projects.find((d) => d.project === id).closed, old)).toBe(false);
});

// #1192: New Desk's Model, under Agent: Claude Code's list cut to the newest of each family (the one Desk settings' "New sessions start on" picks
// from), Default first and picked. The Desk starts on the one picked, and its settings then name it. Codex and Pi
// take a typed model; empty is their own pick.
test("New Desk's Model: the Desk starts on the model picked, and its settings' New sessions start on names it", async ({ cue, page }) => {
  await cue.open("desk");
  await page.evaluate(() => { agentsAvail = ["claude", "codex"]; });
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const sheet = page.locator(".nd"), models = sheet.locator(".nd-models button");
  await expect(models).toHaveText(["Default", "opus", "sonnet", "haiku"]);
  await expect(sheet.locator('[data-nd-model="default"]')).toHaveAttribute("aria-pressed", "true");
  // Codex: typed, its own pick when empty; back to Claude Code, Default again.
  await sheet.locator('[data-nd-agent="codex"]').click();
  await expect(models).toHaveCount(0);
  await expect(sheet.locator("#nd-model-typed")).toHaveAttribute("placeholder", "Codex's own pick");
  await sheet.locator('[data-nd-agent="claude"]').click();
  await sheet.locator('[data-nd-model="sonnet"]').click();
  await expect(sheet.locator('[data-nd-model="sonnet"]')).toHaveAttribute("aria-pressed", "true");
  await expect(sheet.locator('[data-nd-model="default"]')).toHaveAttribute("aria-pressed", "false");
  await page.locator("#nd-folder").fill("/work/cue");
  await page.locator("#nd-name").fill("on-sonnet");
  const go = sheet.locator('[type="submit"]');
  await go.click();
  await cue.called("desk_start", { folder: "/work/cue", name: "on-sonnet", agent: "claude", model: "sonnet" });
  await expect(sheet).toHaveCount(0);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  // The model is under Where does work run? (#1354).
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator('[data-ld-sec="model"] .ld-label')).toHaveText("New sessions start on");
  await expect(dlg.locator("[data-ld-model]")).toHaveValue("sonnet");
  await expect(page.locator(".nd [title], .ld-dialog [title]")).toHaveCount(0);
});

// #1705: with Pi picked, New Desk's Model lists Pi's models (+ New's list, #1680): Pi's model first and picked, which
// starts the Desk with no model (Cue starts Pi on Pi's own default, #1709). The Desk starts on the one picked, and its settings'
// New sessions start on lists Pi's models too, naming it.
test("New Desk with Pi lists Pi's models, and the Pi Desk's settings list them too", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.override("models_list", (a) => a.agent !== "pi" ? { models: [{ value: "default", label: "Default" }], reading: false }
    : { reading: false, start: "openai-codex/gpt-5.5", error: null, models: [
      { value: "openai-codex/gpt-5.5", label: "gpt-5.5", desc: "ChatGPT · 272K context", default: true }, { value: "deepseek/deepseek-flash", label: "deepseek-flash", desc: "deepseek · 1M context", default: false }] });
  await page.evaluate(() => { agentsAvail = ["claude", "pi"]; });
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const sheet = page.locator(".nd"), model = sheet.locator(".nd-model");
  await sheet.locator('[data-nd-agent="pi"]').click();
  await expect(model.locator(".csel-v")).toHaveText("Pi's model (gpt-5.5)");
  await expect(model.locator(".nf-hint")).toHaveText("Pi's default · ChatGPT · 272K context");
  await expect(sheet.locator("#nd-model-typed")).toHaveCount(0);
  await model.locator(".csel-b").click();
  await expect(model.locator(".csel-o")).toHaveText(["Pi's model (gpt-5.5)", "openai-codex/gpt-5.5", "deepseek/deepseek-flash"]);
  // Esc shuts the list only; the sheet stays.
  await page.keyboard.press("Escape");
  await expect(model.locator(".csel-o")).toHaveCount(0);
  await expect(sheet).toHaveCount(1);
  await model.locator(".csel-b").click();
  await model.locator('.csel-o[data-csel-val="deepseek/deepseek-flash"]').click();
  await expect(model.locator(".csel-v")).toHaveText("deepseek/deepseek-flash");
  await expect(model.locator(".nf-hint")).toHaveText("deepseek · 1M context");
  await page.locator("#nd-folder").fill("/work/cue");
  await page.locator("#nd-name").fill("on-pi");
  await sheet.locator('[type="submit"]').click();
  await cue.called("desk_start", { folder: "/work/cue", name: "on-pi", agent: "pi", model: "deepseek/deepseek-flash" });
  await expect(sheet).toHaveCount(0);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog"), row = dlg.locator('[data-ld-sec="model"]');
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(row.locator(".ld-hint")).toHaveText("The model, from Pi's list on this Mac: deepseek · 1M context");
  await expect(row.locator("[data-ld-model]")).toHaveValue("deepseek/deepseek-flash");
  await row.locator(".csel-b").click();
  await expect(row.locator(".csel-o")).toHaveText(["Pi's model (gpt-5.5)", "openai-codex/gpt-5.5", "deepseek/deepseek-flash"]);
  await row.locator('.csel-o[data-csel-val="default"]').click();
  await expect.poll(async () => (await cue.calls("desk_model_set")).at(-1)?.args).toMatchObject({ model: "default" });
  await expect(page.locator(".nd [title], .ld-dialog [title]")).toHaveCount(0);
});

// #1713: a Desk whose lead is Codex: its settings' New sessions start on lists Codex's own models (read with
// models_list for agent codex, as + New's Model row reads them), Codex's own default first, never Claude Code's list.
test("a Codex Desk's settings list Codex's own models for its new sessions", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.override("models_list", (a) => a.agent === "codex"
    ? { reading: false, error: null, models: [{ value: "gpt-5.5", label: "GPT-5.5" }, { value: "gpt-5.5-mini", label: "GPT-5.5 mini" }] }
    : { models: [{ value: "default", label: "Default" }, { value: "opus", label: "Opus" }], reading: false });
  await cue.change((st) => { const d = st.desk.projects.find((x) => x.lead); d.lead.harness = "codex"; });
  await page.locator('.switch-view [data-view="desk"]').click();
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog"), row = dlg.locator('[data-ld-sec="model"]');
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(row.locator(".ld-hint")).toHaveText("The model, from Codex's list on this Mac: from Codex's config there; never a Claude model");
  await expect.poll(async () => (await cue.calls("models_list")).some((c) => c.args?.agent === "codex")).toBe(true);
  await row.locator(".csel-b").click();
  await expect(row.locator(".csel-o")).toHaveText(["Codex's own default", "GPT-5.5", "GPT-5.5 mini"]);
  await row.locator('.csel-o[data-csel-val="gpt-5.5-mini"]').click();
  await expect.poll(async () => (await cue.calls("desk_model_set")).at(-1)?.args).toMatchObject({ model: "gpt-5.5-mini" });
  await expect(row.locator('[data-ld="codex-reload"]')).toHaveCount(1);
});

// #1192: New Desk's recent folders leave out temp and scratch folders (an agent's scratchpad, /tmp, macOS's temp
// folders) and folders no longer on this Mac: the folder filled in is the first one left, and the list never shows them.
test("New Desk's recent folders leave out temp and scratch folders and folders that are gone", async ({ cue, page }) => {
  await cue.open("desk");
  await page.evaluate(() => { CueBridge.world.goneFolders = ["/work/blog"]; });
  await cue.change((st, now) => {
    const s0 = st.sessions[0];
    const at = (cwd, i) => ({ ...s0, session_id: `tmp-${i}`, name: `tmp-${i}`, cwd, since_ms: now + 1000 - i });
    st.sessions.push(at("/private/tmp/claude-501/x/scratchpad/exp/proj", 0), at("/tmp/try", 1), at("/var/folders/ab/T/run", 2), at("/work/blog", 3));
  }, Date.now() + 10 * 60_000);
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const folder = page.locator("#nd-folder"), opts = page.locator(".nd-drop [role=option]");
  // The newest folder left: not a scratch one, nor /work/blog, gone from this Mac.
  await expect(folder).not.toHaveValue("");
  await expect.poll(async () => (await cue.calls("folders_existing")).length).toBeGreaterThan(0);
  const filled = await folder.inputValue();
  expect(filled).not.toMatch(/tmp|scratchpad|var\/folders|\/work\/blog/);
  await folder.click();
  await expect(opts.first()).toBeVisible();
  const shown = await opts.allTextContents();
  expect(shown.join("\n")).not.toMatch(/tmp|scratchpad|var\/folders|\/work\/blog/);
  expect(shown.length).toBeGreaterThan(0);
});

// #1192: Model offers the newest of each family only: an older Opus, a 1M one and a dated Sonnet are left out.
test("New Desk's Model lists Default and the newest model of each family", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.override("models_list", () => ({ reading: false, models: [
    { value: "default", label: "Default (recommended)" }, { value: "opus", label: "Opus 5.5" }, { value: "claude-opus-4-1", label: "Opus 4.1" },
    { value: "opus[1m]", label: "Opus 5.5 (1M context)" }, { value: "claude-sonnet-4-5-20250929", label: "Sonnet 4.5" }, { value: "sonnet", label: "Sonnet 5.5" },
    { value: "haiku", label: "Haiku 5.5" }, { value: "claude-haiku-4-5", label: "Haiku 4.5" }, { value: "fable", label: "Fable 5.1" } ] }));
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  await expect(page.locator(".nd-models button")).toHaveText(["Default", "Opus 5.5", "Sonnet 5.5", "Haiku 5.5", "Fable 5.1"]);
  await page.locator('[data-nd-model="opus"]').click();
  await expect(page.locator('[data-nd-model="opus"]')).toHaveAttribute("aria-pressed", "true");
});
