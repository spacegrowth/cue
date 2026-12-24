// "Open in its terminal" for a session running in a tab of Cue's own terminal (#1952): Cue says which tab
// (a "shell" event, terminal/go_to.rs) and the Terminal view comes up on it, never "Couldn't jump".
import { test, expect } from "./cue.mjs";

const cur = (page) => page.evaluate(() => ({ view, tab: shellCur, tabs: shells.map((s) => s.id) }));

test("the Terminal view opens on the session's tab, another tab on show before", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.evaluate(() => { ensurePip(); addShell({ id: "shell:mine", kept: true }); addShell({ id: "shell:other", kept: true }); showShell("shell:other", false); });
  await cue.emit("shell", { id: "shell:mine", show: true });
  await expect.poll(() => cur(page)).toEqual({ view: "terminal", tab: "shell:mine", tabs: ["shell:mine", "shell:other"] });
  await expect(page.locator(".pip")).toBeVisible();
  await cue.called("shell_open", { id: "shell:mine" });
  // Asked again while it's up: still there, not toggled away.
  await cue.emit("shell", { id: "shell:mine", show: true });
  await expect.poll(() => cur(page).then((c) => c.view)).toBe("terminal");
  // The terminal button goes back to where you were.
  await page.locator(".shells-btn").click();
  await expect.poll(() => cur(page).then((c) => c.view)).toBe("board");
});

test("a tab this window doesn't have yet is added and attached, with no other shell started", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await cue.emit("shell", { id: "shell:mine", show: true });
  await expect.poll(() => cur(page)).toEqual({ view: "terminal", tab: "shell:mine", tabs: ["shell:mine"] });
  await cue.called("shell_open", { id: "shell:mine" });
  expect(await cue.calls("shell_open")).toHaveLength(1);
});
