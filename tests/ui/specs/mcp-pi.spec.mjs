// #1712: a Pi session has the same MCP servers list a hosted Claude Code session has (Cue's Pi extension runs the
// servers): ⋯ → MCP servers and /mcp open it, each server with its state and a switch; a server that wants a sign-in
// says why under its line and has Sign in (#1714: the extension signs in itself), which opens the link Pi gives.
import { test, expect } from "./cue.mjs";

const box = (page, sid) => page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
const row = (page, name) => page.locator(".mcp-pick .mcpl-row", { has: page.locator(".mcpl-nm", { hasText: new RegExp(`^${name}$`) }) });

test("A Pi session's MCP servers list shows each server's state, switches one off, and signs in to one", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "relay"); s.harness = "pi"; s.hosted = true; s.machine = ""; });
  const servers = [
    { name: "echo", status: "connected", scope: "user", tools: ["echo", "add"], error: null, title: null, can_sign_out: false },
    { name: "web", status: "needs-auth", scope: "local", tools: [], error: "It needs a sign-in: Sign in, and Pi keeps its own", title: null, can_sign_out: false },
  ];
  await cue.override("mcp_live", (_args, list) => ({ servers: JSON.parse(JSON.stringify((window.__piServers ??= list))), pinned: false, agent: "pi" }), servers);
  await cue.override("mcp_act", ({ server, action }) => {
    if (action === "sign-in") return { url: "http://127.0.0.1:9/authorize?client_id=c1", paste_back: false };
    const s = window.__piServers.find((m) => m.name === server);
    s.status = action === "off" ? "disabled" : "connected";
    return { status: s.status };
  });
  await page.locator('.nrow[data-big="n1"]').click();
  await box(page, "relay").pressSequentially("/mcp");
  await box(page, "relay").press("Enter");
  await expect(row(page, "echo").locator(".mcpl-meta")).toHaveText("2 tools");
  await expect(page.locator(".mcp-pick .mcpl-sum")).toHaveText("1 connected · 1 not signed in");
  await row(page, "web").click();
  await expect(page.locator(".mcp-pick .mcpl-why")).toHaveText(/needs a sign-in/);
  await row(page, "echo").getByRole("switch").click();
  await expect(row(page, "echo").getByRole("switch")).toHaveAttribute("aria-checked", "false");
  await row(page, "web").locator('[data-mcpl="sign-in"]').click();
  await expect.poll(async () => (await cue.calls("open_link")).map((c) => c.args.url)).toEqual(["http://127.0.0.1:9/authorize?client_id=c1"]);
  expect((await cue.calls("mcp_act")).map((c) => c.args)).toEqual([
    { sessionId: "relay", server: "echo", action: "off" },
    { sessionId: "relay", server: "web", action: "sign-in" },
  ]);
  expect(await cue.calls("restart_session")).toEqual([]);
});
