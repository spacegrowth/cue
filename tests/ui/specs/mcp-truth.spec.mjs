// #2070: the MCP servers list says what the session has, never what was asked for: a session at rest is started to be
// asked, a server still connecting is asked about until it settles, and one turned on that doesn't work says why.
import { test, expect } from "./cue.mjs";

const box = (page, sid) => page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
const row = (page, name) => page.locator(".mcp-pick .mcpl-row", { has: page.locator(".mcpl-nm", { hasText: new RegExp(`^${name}$`) }) });
const state = (page, name) => row(page, name).locator(".mcpl-meta");
const sw = (page, name) => row(page, name).getByRole("switch");
const fail = (page, name) => row(page, name).locator("+ .mcpl-fail");

async function session(cue, page) {
  await cue.open("board-waiting");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").hosted = true; });
  await page.locator('.nrow[data-big="n1"]').click();
}
async function list(page) {
  await box(page, "relay").pressSequentially("/mcp");
  await box(page, "relay").press("Enter");
}

test("The menu's count leaves a session at rest alone; its list starts it, says so, then shows what it has", async ({ cue, page }) => {
  await session(cue, page);
  await cue.override("mcp_live", async (args, _, area) => {
    if (!args.start) throw "it's paused: send it a message to start it again";
    await new Promise((r) => setTimeout(r, 3000));
    return area(args);
  });
  await page.locator('.active-pane [data-more="relay"]').click();
  await expect(page.locator(".active-pane [data-mcp-ask]")).toContainText("MCP servers…");
  await page.locator(".active-pane [data-mcp-ask]").click();
  await expect(page.locator(".mcp-pick .mcp-none")).toHaveText("It's paused: starting it to ask…");
  await page.clock.runFor(3500);
  await expect(state(page, "Linear")).toHaveText("2 tools");
});

test("A server still connecting as the list opens is asked about again until it's connected", async ({ cue, page }) => {
  await session(cue, page);
  await cue.override("mcp_live", (args, _, area) => {
    const v = area(args);
    v.servers.find((m) => m.name === "linear").status = (window.__asked = (window.__asked || 0) + 1) < 3 ? "pending" : "connected";
    return v;
  });
  await list(page);
  await expect(state(page, "Linear")).toHaveText("connecting…");
  await page.clock.runFor(6000);
  await expect(state(page, "Linear")).toHaveText("2 tools");
});

test("A server turned on says it's turning on, never done before it is, then why it doesn't work", async ({ cue, page }) => {
  await session(cue, page);
  let status = "pending";
  await page.exposeFunction("sentryNow", () => status);
  await cue.override("mcp_act", () => ({ status: "pending" }));
  await cue.override("mcp_live", async (args, _, area) => {
    const v = area(args), s = v.servers.find((m) => m.name === "sentry");
    if ((window.__calls = (window.__calls || 0) + 1) > 1) { s.status = await window.sentryNow(); s.error = s.status === "failed" ? "spawn sentry-mcp ENOENT\n  at start" : null; }
    return v;
  });
  await list(page);
  await expect(state(page, "sentry")).toHaveText("off");
  await sw(page, "sentry").click();
  await expect(state(page, "sentry")).toHaveText(/^turning on… \ds$/);
  status = "failed";
  await page.clock.runFor(3000);
  await expect(state(page, "sentry")).toHaveText("didn't connect");
  await expect(fail(page, "sentry")).toHaveText("It's on, but didn't connect: spawn sentry-mcp ENOENT");
});

test("One turned on that wants a sign-in says so with Sign in on its line, a claude.ai one kept out of the fold", async ({ cue, page }) => {
  await session(cue, page);
  await cue.override("mcp_act", () => { window.__on = true; return { status: "needs-auth" }; });
  await cue.override("mcp_live", (args, _, area) => {
    const v = area(args);
    v.servers.find((m) => m.name === "claude.ai Gmail").status = window.__in ? "connected" : window.__on ? "needs-auth" : "disabled";
    return v;
  });
  await list(page);
  await sw(page, "Gmail").click();
  await expect(fail(page, "Gmail")).toHaveText("It's on, but needs sign-in: Sign in");
  await expect(row(page, "Gmail").locator('[data-mcpl="sign-in"]')).toHaveText("Sign in");
  // Signed in somewhere else: the note goes with the next look.
  await page.evaluate(() => { window.__in = true; });
  await page.locator('.mcp-pick [data-mcpl="open"][data-name="claude.ai Gmail"]').waitFor();
  await page.evaluate(() => mcplLoad("relay"));
  await expect(fail(page, "Gmail")).toHaveCount(0);
});
