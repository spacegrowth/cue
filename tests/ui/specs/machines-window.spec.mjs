// The Machines window (#1480, option E): + New ▾ → New machine adds one, Cue running its first connection in Terminal
// and turning it green by itself; an added machine's fields save as you leave each; and the machine dropdown lists
// This Mac and every machine with how it stands, Edit on each, and Add a machine.
import { test, expect } from "./cue.mjs";

test("New machine: Cue opens Terminal for its first connection, turns it green by itself, and Add keeps what you typed", async ({ cue, page }) => {
  await cue.open("many-sessions");
  // Reached only once you've answered in Terminal.
  await cue.override("machine_check", ({ name }) => name === "lab-01" && !CueBridge.called("machine_login").length
    ? { ok: false, needs_login: true, error: "Host key verification failed." }
    : { ok: true, os: "Linux", tools: { claude: true, git: true }, help: {} });
  await page.locator("[data-new-menu]").click();
  await page.locator("[data-mw-open]").click();
  const win = page.locator(".mw-d");
  await expect(win.locator(".mw-h")).toHaveText("New machine");
  await expect(win.locator('[data-mw="connect"]')).toBeDisabled();
  await page.locator("#mw-host").fill("dev@lab-01");
  // Leaving the address starts the first connection.
  await page.locator("#mw-folder").fill("~/code");
  await cue.called("machine_add", { host: "dev@lab-01" });
  await cue.called("machine_login", { name: "lab-01" });
  await page.locator("#mw-label").focus();
  const trust = win.locator('[data-mw="trust"]');
  await trust.click();
  await expect(trust).toHaveAttribute("aria-checked", "true");
  await expect(win.locator(".mw-trust")).toContainText("~/code and every folder in it");
  await expect(win.locator('[data-mw-pick="lab-01"] .mw-li-s')).toHaveText(/New · connecting|Reachable/);
  await expect(win.locator(".mw-box")).toContainText("Answer it there once");
  await expect(win.locator(".mw-box")).toContainText("ssh dev@lab-01");
  await expect(win.locator(".mw-box")).toContainText("Connected", { timeout: 8000 });
  await expect(win.locator('[data-mw-pick="lab-01"] .mw-li-s')).toHaveText("Reachable");
  await page.locator("#mw-label").fill("Lab");
  await win.locator('[data-mw="add"]').click();
  await cue.called("machine_set", { name: "lab-01", changes: { label: "Lab", folder: "~/code", trust: true } });
  await expect(win.locator(".mw-h")).toContainText("Lab");
  await page.keyboard.press("Escape");
  await expect(win).toHaveCount(0);
});

test("The machine dropdown: every machine and how it stands, Edit opens the window on it, and its fields save as you leave each", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.evaluate(() => loadMachines());
  await page.waitForFunction(() => machinesList?.length === 2 && machineState.get("gpu-1")?.needs_login);
  await page.evaluate(() => {
    const el = document.createElement("div");
    el.id = "mp-host";
    el.style.cssText = "position:fixed;left:20px;top:80px;width:320px;z-index:20";
    el.innerHTML = machinePick({ id: "spec", value: "", onPick: (n) => { window.picked = n; } });
    document.body.append(el);
  });
  await page.locator('[data-mp="spec"] [data-mp-toggle]').click();
  const rows = page.locator('[data-mp="spec"] .mp-row');
  await expect(rows.locator(".mw-li-n")).toHaveText(["This Mac", "build-box", "gpu-1"]);
  await expect(rows.nth(2).locator(".mw-li-s")).toHaveText("Needs its first connection");
  await expect(rows.nth(0).locator("[data-mp-edit]")).toHaveCount(0);
  await rows.nth(1).locator(".mw-li-n").click();
  expect(await page.evaluate(() => window.picked)).toBe("build-box");
  await expect(page.locator('[data-mp="spec"] .mp-pop')).toHaveCount(0);
  await page.locator('[data-mp="spec"] [data-mp-toggle]').click();
  await page.locator('[data-mp="spec"] [data-mp-edit="build-box"]').click();
  const win = page.locator(".mw-d");
  await expect(win.locator(".mw-h")).toContainText("build-box");
  await expect(win).toContainText("Reachable · Linux");
  await expect(win.locator('[data-mw="install-codex"]')).toHaveText("Install Codex");
  await page.locator("#mw-folder").fill("~/srv");
  await page.locator("#mw-label").focus();
  await cue.called("machine_set", { name: "build-box", changes: { folder: "~/srv" } });
  await win.locator('[data-mw="trust"]').click();
  await cue.called("machine_set", { name: "build-box", changes: { trust: true } });
  await expect(win.locator('[data-mw="trust"]')).toHaveAttribute("aria-checked", "true");
});
