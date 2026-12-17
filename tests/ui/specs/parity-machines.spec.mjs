// The agent parity table's machine rows (#1714, tests/parity/machines.mjs): Claude Code missing on a machine gets an
// Install button as Pi and Codex do. Cue runs Claude Code's own installer there (machines/install.rs), npm or not.
import { test, expect } from "./cue.mjs";

test("Install Claude Code on a machine: the button, without npm there, and the machine checked again", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await cue.override("machine_check", () => ({ ok: true, os: "Linux", tools: { claude: false, codex: true, pi: true, tmux: true, node: false, npm: false }, help: { claude: "curl -fsSL https://claude.ai/install.sh | bash" } }));
  await page.evaluate(() => loadMachines());
  await page.evaluate(() => checkMachine("build-box"));
  await page.waitForFunction(() => machineState.get("build-box")?.tools?.claude === false);
  await page.evaluate(() => openMachines());
  await page.locator('[data-mw-pick="build-box"]').click();
  const win = page.locator(".mw-d");
  const install = win.locator('[data-mw="install-claude"]');
  await expect(install).toHaveText("Install Claude Code");
  await cue.override("machine_install", ({ name }) => new Promise((done) => setTimeout(() => done(`Installed Claude Code on ${name}`), 400)));
  const checks = (await cue.calls("machine_check")).length;
  await install.click();
  await expect(win.locator(".mw-det", { hasText: "Agents there" })).toContainText("Installing Claude Code…");
  await cue.called("machine_install", { name: "build-box", tool: "claude" });
  await expect(win.locator(".mw-det", { hasText: "Agents there" })).toContainText("Installed Claude Code on build-box");
  await expect.poll(async () => (await cue.calls("machine_check")).length).toBeGreaterThan(checks);
});

test("Install Codex on a machine: the button with npm there, its progress, the result, and the machine checked again", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await cue.override("machine_check", () => ({ ok: true, os: "Linux", tools: { claude: true, codex: false, pi: true, tmux: true, node: true, npm: true }, help: { codex: "npm install -g @openai/codex" } }));
  await page.evaluate(() => loadMachines());
  await page.evaluate(() => checkMachine("build-box"));
  await page.waitForFunction(() => machineState.get("build-box")?.tools?.codex === false);
  await page.evaluate(() => openMachines());
  await page.locator('[data-mw-pick="build-box"]').click();
  const win = page.locator(".mw-d");
  const agents = win.locator(".mw-det", { hasText: "Agents there" });
  const install = win.locator('[data-mw="install-codex"]');
  await expect(install).toHaveText("Install Codex");
  await expect(agents).toContainText("Cue runs npm install -g @openai/codex there for you");
  await cue.override("machine_install", ({ name }) => new Promise((done) => setTimeout(() => done(`Installed Codex on ${name}`), 400)));
  const checks = (await cue.calls("machine_check")).length;
  await install.click();
  await expect(agents).toContainText("Installing Codex…");
  await cue.called("machine_install", { name: "build-box", tool: "codex" });
  await expect(agents).toContainText("Installed Codex on build-box");
  await expect.poll(async () => (await cue.calls("machine_check")).length).toBeGreaterThan(checks);
  // Without npm there, no button: what to run there instead.
  await cue.override("machine_check", () => ({ ok: true, os: "Linux", tools: { claude: true, codex: false, pi: true, tmux: true, node: false, npm: false }, help: { codex: "npm install -g @openai/codex" } }));
  await page.evaluate(() => checkMachine("build-box"));
  await expect(agents).toContainText("To add Codex, run there: npm install -g @openai/codex");
  await expect(install).toHaveCount(0);
});
