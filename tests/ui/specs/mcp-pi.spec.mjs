// #1712: a Pi session has the same MCP servers list a hosted Claude Code session has (Cue's Pi extension runs the
// servers): ⋯ → MCP servers and /mcp open it, each server with its state and a switch; there's no Sign in (Pi can't),
// a server that wants one says why under its line.
import { test, expect } from "./cue.mjs";

const box = (page, sid) => page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
const row = (page, name) => page.locator(".mcp-pick .mcpl-row", { has: page.locator(".mcpl-nm", { hasText: new RegExp(`^${name}$`) }) });

test("A Pi session's MCP servers list shows each server's state and switches one off without Sign in", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "relay"); s.harness = "pi"; s.hosted = true; s.machine = ""; });
  const servers = [
    { name: "echo", status: "connected", scope: "user", tools: ["echo", "add"], error: null, title: null, can_sign_out: false },
    { name: "web", status: "needs-auth", scope: "local", tools: [], error: "It needs a sign-in, which Pi can't do: Claude Code's sign-ins are its own", title: null, can_sign_out: false },
  ];
  await cue.override("mcp_live", (_args, list) => ({ servers: JSON.parse(JSON.stringify((window.__piServers ??= list))), pinned: false, agent: "pi" }), servers);
  await cue.override("mcp_act", ({ server, action }) => {
    const s = window.__piServers.find((m) => m.name === server);
    s.status = action === "off" ? "disabled" : "connected";
    return { status: s.status };
  });
  await page.locator('.nrow[data-big="n1"]').click();
  await box(page, "relay").pressSequentially("/mcp");
  await box(page, "relay").press("Enter");
  await expect(row(page, "echo").locator(".mcpl-meta")).toHaveText("2 tools");
  await expect(page.locator(".mcp-pick .mcpl-sum")).toHaveText("1 connected · 1 not signed in");
  await expect(row(page, "web").locator('[data-mcpl="sign-in"]')).toHaveCount(0);
  await row(page, "web").click();
  await expect(page.locator(".mcp-pick .mcpl-why")).toHaveText(/Pi can't do/);
  await row(page, "echo").getByRole("switch").click();
  await expect(row(page, "echo").getByRole("switch")).toHaveAttribute("aria-checked", "false");
  expect((await cue.calls("mcp_act")).map((c) => c.args)).toEqual([{ sessionId: "relay", server: "echo", action: "off" }]);
  expect(await cue.calls("restart_session")).toEqual([]);
});
