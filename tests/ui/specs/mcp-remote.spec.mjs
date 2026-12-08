// #1530: an MCP server turned on or off for a session on another machine never just sits there. While the change is
// under way its line says so and for how long; a slow answer lands; one that never comes, or a refusal, says why and
// what to do under its line; a server turned on is watched while it connects. Nothing restarts.
import { test, expect } from "./cue.mjs";

const box = (page, sid) => page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
const row = (page, name) => page.locator(".mcp-pick .mcpl-row", { has: page.locator(".mcpl-nm", { hasText: new RegExp(`^${name}$`) }) });
const state = (page, name) => row(page, name).locator(".mcpl-meta");
const sw = (page, name) => row(page, name).getByRole("switch");
const fail = (page) => page.locator(".mcp-pick .mcpl-fail");

test.beforeEach(async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "relay"); s.hosted = true; s.machine = "build-box"; });
  await page.locator('.nrow[data-big="n1"]').click();
  await box(page, "relay").pressSequentially("/mcp");
  await box(page, "relay").press("Enter");
  await expect(state(page, "Linear")).toHaveText("2 tools");
});

test("A switch the machine answers slowly says what it's doing and for how long, then shows the new state", async ({ cue, page }) => {
  await cue.override("mcp_act", async (args, _, area) => { await new Promise((r) => setTimeout(r, 8000)); return area(args); });
  await sw(page, "Linear").click();
  await expect(state(page, "Linear")).toHaveText("turning off…");
  await expect(sw(page, "Linear")).toBeDisabled();
  await page.clock.runFor(3000);
  await expect(state(page, "Linear")).toHaveText("turning off… 3s");
  await page.clock.runFor(5500);
  await expect(state(page, "Linear")).toHaveText("off");
  await expect(sw(page, "Linear")).toHaveAttribute("aria-checked", "false");
  await expect(fail(page)).toHaveCount(0);
  expect(await cue.calls("restart_session")).toEqual([]);
});

test("A switch the machine never answers says so, with what to do, and can be flipped again", async ({ cue, page }) => {
  await cue.override("mcp_act", () => new Promise(() => {}));
  await sw(page, "Linear").click();
  await page.clock.runFor(25000);
  await expect(state(page, "Linear")).toHaveText("still turning off · 25s");
  await page.clock.runFor(41000);
  await expect(fail(page)).toHaveText("No word from it after 65 s. Refresh to see where it is; if it hasn't changed, Restart session");
  await expect(sw(page, "Linear")).toBeEnabled();
  await expect(state(page, "Linear")).toHaveText("2 tools");
  // Refresh clears it.
  await page.locator('.mcp-pick [data-mcpl="refresh"]').click();
  await expect(fail(page)).toHaveCount(0);
});

test("A refusal or a machine out of reach shows its reason under the line, not a passing message", async ({ cue, page }) => {
  await cue.override("mcp_act", () => { throw "Cue can't reach the machine right now (it keeps trying), so nothing was changed. Try again once its sessions answer"; });
  await sw(page, "sentry").click();
  await expect(fail(page)).toHaveText(/^Cue can't reach the machine right now/);
  await expect(row(page, "sentry").locator("+ .mcpl-fail")).toHaveCount(1);
  await expect(sw(page, "sentry")).toHaveAttribute("aria-checked", "false");
  await expect(sw(page, "sentry")).toBeEnabled();
});

test("A server turned on that's still connecting is asked about again until it's connected", async ({ cue, page }) => {
  await cue.override("mcp_act", () => ({ status: "pending" }));
  await cue.override("mcp_live", (args, _, area) => {
    const v = area(args);
    const s = v.servers.find((m) => m.name === "sentry");
    s.status = (window.__sentryAsked = (window.__sentryAsked || 0) + 1) < 3 ? "pending" : "connected";
    return v;
  });
  await sw(page, "sentry").click();
  await expect(state(page, "sentry")).toHaveText(/^connecting… \ds$/);
  await page.clock.runFor(6000);
  await expect(state(page, "sentry")).toHaveText("0 tools");
  await expect(fail(page)).toHaveCount(0);
});
