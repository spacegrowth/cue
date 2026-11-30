// A loop's Files tab in Loops (#983): what the run changed since it began, without the files another session edited
// in the same folder meanwhile; a click on a file opens its diff over the page, "and N more files ›" shows the rest.
// It used to list the session's whole turn (other sessions' files too) and its clicks did nothing: they were the
// Desk's, and the Desk takes clicks only on the Desk. A loop's own log naming few of its files (its crew and shell
// commands did the work) still shows them all.
import { test, expect } from "./cue.mjs";

/** Another session ("other", its log other.jsonl) working in the loop's folder, /work/cue. */
const addOther = (cue) => cue.change((st) => {
  const lead = st.sessions.find((s) => s.session_id === "lead");
  st.sessions.push({ ...structuredClone(lead), session_id: "other", team: [], transcript_path: "/Users/me/.claude/projects/-work/other.jsonl" });
});

/** Loops, the crew's loop (run r1, its lead "lead": tests/ui/fakes/loops.js runs=crew) picked, on its Files tab. */
async function filesTab(page) {
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  await page.locator('.lpv-mid [data-lpv-stab="files"]').click();
  return page.locator(".lpv-mid .dkn-sfiles");
}

test("a loop's Files tab lists its changes, not another session's; a click opens the diff layer, and N more shows the rest", async ({ cue, page }) => {
  // The folder's diff since the run began: its two files, then ui/a.js, ui/b.js and ui/other.js. Its lead's log names
  // only ui/b.js (its crew did the rest); the other session's log names ui/b.js and ui/other.js.
  await cue.open("world-team", { flags: "runs=crew&shared=1&edited=lead:ui/b.js~other:ui/b.js,ui/other.js" });
  await addOther(cue);
  const tab = await filesTab(page);
  await expect(tab.locator("h4")).toHaveText("Changed since it began · 4");
  await expect(page.locator('.lpv-mid [data-lpv-stab="files"] .n')).toHaveText("4");
  const rows = tab.locator(".ib-file code");
  await expect(rows).toHaveCount(3);
  await tab.getByRole("button", { name: "and 1 more files ›" }).click();
  await expect(rows).toHaveCount(4);
  await expect(tab.getByText("ui/b.js")).toHaveCount(1);
  await expect(tab.getByText("ui/other.js")).toHaveCount(0);
  await expect(tab.locator(".ib-link")).toHaveCount(0);
  // A file opens over the page, the loop's other files beside it; Esc closes it and the tab is as it was.
  await tab.locator(".ib-file", { hasText: "ui/a.js" }).click();
  await cue.called("loop_run_diff", { id: "r1" });
  const dov = page.locator(".dov");
  await expect(dov.locator(".dov-sub")).toHaveText("Changed since it began");
  await expect(dov.locator(".dov-f")).toHaveCount(4);
  await expect(dov.locator(".dov-fh .dov-p")).toHaveText("ui/a.js");
  // An added line ("a", as the overlay draws it: diff.js dvLines; ".add" matched nothing, as fa646d7cbe found).
  await expect(dov.locator(".dov-lines .a").first()).toBeVisible();
  await expect(dov.getByText("ui/other.js")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.locator(".dov")).toHaveCount(0);
  await expect(rows).toHaveCount(4);
});

test("a loop in a folder of its own lists every file it changed, though its own log names none", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  const tab = await filesTab(page);
  await expect(tab.locator("h4")).toHaveText("Changed since it began · 2");
  await expect(tab.locator(".ib-file code")).toHaveText(["src/parser.rs", "tests/parser.rs"]);
});

test("a loop that changed nothing itself (a test-only sweep) shows none while another session edits its folder", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew&shared=1&edited=other:src/parser.rs,tests/parser.rs,ui/a.js,ui/b.js,ui/other.js" });
  await addOther(cue);
  const tab = await filesTab(page);
  await expect(tab).toContainText("It hasn't changed a file since it began.");
  await expect(tab.locator(".ib-file")).toHaveCount(0);
  await expect(page.locator('.lpv-mid [data-lpv-stab="files"] .n')).toHaveCount(0);
});
