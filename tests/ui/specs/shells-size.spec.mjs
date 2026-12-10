// Cue's own shells draw at the size the terminal shows (#1588): the shell (tmux) behind a tab is told the size its
// terminal was fitted to, even when that changed while the shell was still opening. Told the old size, wide output
// like df -h wraps where tmux doesn't expect it: the left columns pushed off and blank rows above and below.
import { test, expect } from "./cue.mjs";

test("a window resized while a shell opens: the shell is told the size the terminal shows", async ({ cue, page }) => {
  await cue.open("board-waiting");
  // Its shell_open held until the window has changed size (a slow tmux start, or the pane still settling).
  await page.evaluate(() => { window.zzOpened = new Promise((r) => { window.zzLetOpen = r; }); });
  await cue.override("shell_open", async (args, _a, area) => { await window.zzOpened; return area(args); });
  await page.locator(".shells-btn").click();
  await expect.poll(() => page.evaluate(() => view)).toBe("terminal");
  await expect.poll(() => cue.calls("shell_open").then((c) => c.length)).toBe(1);
  const asked = (await cue.calls("shell_open"))[0].args;
  await page.setViewportSize({ width: 900, height: 600 });
  await expect.poll(() => page.evaluate(() => shellOf(shellCur).term.cols)).toBeLessThan(asked.cols);
  await page.evaluate(() => window.zzLetOpen());
  const sizes = () => page.evaluate(() => {
    const sh = shellOf(shellCur);
    return { shows: [sh.term.cols, sh.term.rows], shell: [CueBridge.world.shellPtys[sh.id]?.cols, CueBridge.world.shellPtys[sh.id]?.rows] };
  });
  await expect.poll(async () => { const s = await sizes(); return s.shell.join("x") === s.shows.join("x"); }).toBe(true);
  // Narrower and shorter than it opened at: the shell lays out df -h's lines for the width you see.
  const s = await sizes();
  expect(s.shows[0]).toBeLessThan(asked.cols);
  expect(s.shows[1]).toBeLessThan(asked.rows);
});

test("a shell opened with nothing changing is told its size once, not again", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.locator(".shells-btn").click();
  await expect.poll(() => cue.calls("shell_open").then((c) => c.length)).toBe(1);
  await expect.poll(() => page.evaluate(() => shellOf(shellCur).term.buffer.active.getLine(0)?.translateToString(true))).toContain("me@mac");
  const asked = (await cue.calls("shell_open"))[0].args;
  expect(await page.evaluate(() => [shellOf(shellCur).term.cols, shellOf(shellCur).term.rows])).toEqual([asked.cols, asked.rows]);
  expect(await cue.calls("term_resize")).toHaveLength(0);
});
