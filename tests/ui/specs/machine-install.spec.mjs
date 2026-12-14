// The machine's page: Pi (or Codex) missing on a machine with npm there gets an Install button; pressing it shows it
// installing, then what it did, and the machine is checked again (Pi then shows as there). A failed install says why.
import { test, expect } from "./cue.mjs";

test("Install Pi on a machine: the button, its progress, the result, and the machine checked again", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machineState.get("build-box")?.ok);
  await page.evaluate(() => openMachines());
  await page.locator('[data-mw-pick="build-box"]').click();
  const win = page.locator(".mw-d");
  const install = win.locator('[data-mw="install-pi"]');
  await expect(install).toHaveText("Install Pi");
  await expect(win.locator('[data-mw="install-codex"]')).toHaveText("Install Codex");
  // Slow on purpose: its progress shows while it runs.
  await cue.override("machine_install", ({ name, tool }) => new Promise((done) => setTimeout(() => done(`Installed Pi on ${name}`), 600)));
  const checks = (await cue.calls("machine_check")).length;
  await install.click();
  await expect(win.locator(".mw-det", { hasText: "Agents there" })).toContainText("Installing Pi…");
  await cue.called("machine_install", { name: "build-box", tool: "pi" });
  await expect(win.locator(".mw-det", { hasText: "Agents there" })).toContainText("Installed Pi on build-box");
  await expect.poll(async () => (await cue.calls("machine_check")).length).toBeGreaterThan(checks);
});

test("A failed install says why, and the button is there to try again", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machineState.get("build-box")?.ok);
  await page.evaluate(() => openMachines());
  await page.locator('[data-mw-pick="build-box"]').click();
  const win = page.locator(".mw-d");
  await cue.override("machine_install", () => { throw "npm's global folder on build-box (/usr/lib/node_modules) isn't yours to write to, and Cue doesn't use sudo."; });
  await win.locator('[data-mw="install-pi"]').click();
  await expect(win.locator(".mw-det", { hasText: "Agents there" })).toContainText("Couldn't install Pi: npm's global folder on build-box (/usr/lib/node_modules) isn't yours to write to");
  await expect(win.locator('[data-mw="install-pi"]')).toBeVisible();
});
