// #2070: a session on another machine: its list goes on filling as its connectors arrive, says which of this Mac's
// servers aren't there and what's missing, sets one up on a click, and a sign-in Cue catches has nothing to paste.
import { test, expect } from "./cue.mjs";

const box = (page, sid) => page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
const row = (page, name) => page.locator(".mcp-pick .mcpl-row", { has: page.locator(".mcpl-nm", { hasText: new RegExp(`^${name}$`) }) });
const under = (page, name) => row(page, name).locator("+ .mcpl-fail");

test.beforeEach(async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "relay"); s.hosted = true; s.machine = "build-box"; });
  await page.locator('.nrow[data-big="n1"]').click();
});
async function list(page) {
  await box(page, "relay").pressSequentially("/mcp");
  await box(page, "relay").press("Enter");
}

test("Connectors that arrive after the session started show up by themselves", async ({ cue, page }) => {
  await cue.override("mcp_live", (args, _, area) => {
    const n = (window.__asked = (window.__asked || 0) + 1), v = area(args);
    return n < 3 ? { servers: [], filling: true } : { ...v, filling: false };
  });
  await list(page);
  await expect(page.locator(".mcp-pick .mcp-none")).toHaveText("Reading its servers…");
  await page.clock.runFor(6000);
  await expect(row(page, "Linear")).toBeVisible();
  const asked = await page.evaluate(() => window.__asked);
  await page.clock.runFor(10000);
  expect(await page.evaluate(() => window.__asked), "left alone once it's all there").toBe(asked);
});

test("A server this Mac has and the machine doesn't says what's missing, and one click sets it up", async ({ cue, page }) => {
  await cue.override("mcp_live", (args, _, area) => {
    const v = area(args);
    return { ...v, missing: [{ name: "browser", why: "Not set up on build-box", can: true }, { name: "files", why: "Not on build-box: it needs uvx, which isn't installed there", can: false }].filter((m) => !v.servers.some((s) => s.name === m.name)) };
  });
  await list(page);
  await expect(under(page, "browser")).toHaveText("Not set up on build-box. Setting it up restarts this session");
  await expect(under(page, "files")).toHaveText("Not on build-box: it needs uvx, which isn't installed there");
  await expect(row(page, "files").locator("button")).toHaveCount(0);
  await page.locator(".mcp-pick").screenshot({ path: process.env.CUE_SHOT || undefined });
  await row(page, "browser").getByRole("button", { name: "Set it up there" }).click();
  await expect(row(page, "browser").locator(".mcpl-meta")).toHaveText("1 tool");
  expect((await cue.calls("mcp_set_up")).length).toBe(1);
});

test("Setting one up that the machine refuses says why under its line", async ({ cue, page }) => {
  await cue.override("mcp_live", (args, _, area) => ({ ...area(args), missing: [{ name: "browser", why: "Not set up on build-box", can: true }] }));
  await cue.override("mcp_set_up", () => { throw "Claude Code there didn't take it: disk full"; });
  await list(page);
  await row(page, "browser").getByRole("button").click();
  await expect(under(page, "browser")).toHaveText("Claude Code there didn't take it: disk full");
  await expect(row(page, "browser").getByRole("button")).toBeEnabled();
});
