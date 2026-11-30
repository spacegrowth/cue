// Settings → Agents, the cue-host row: a machine's name is shown as text, never read as markup (#1047).
import { test, expect } from "./cue.mjs";

test("a machine name with markup shows as plain text in Settings → Agents", async ({ cue, page }) => {
  await cue.open("board-waiting");
  const name = '<button data-act="host-restart">x</button><img src=x>';
  await cue.override("host_status", (_a, n) => ({ reachable: true, build: "test", running: 0, older: [], inside_cue: 0, machines: [{ machine: n, reachable: true, running: 2 }] }), name);
  await page.keyboard.press(",");
  await page.locator('[data-act="set-tab"][data-tab="agents"]').click();
  const row = page.locator(".sheet .set-row", { hasText: "Keeps the sessions Cue runs going" });
  await expect(row).toContainText(`On your machines: ${name}: 2 sessions.`);
  await expect(row.locator("img")).toHaveCount(0);
  await expect(row.locator('[data-act="host-restart"]')).toHaveCount(1);
});
