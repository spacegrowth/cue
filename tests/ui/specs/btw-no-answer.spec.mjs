// "By the way" never shows nothing (#1745): in a Claude Code, Pi or Codex session, an ask that fails shows why in red,
// a blank answer or a failure with no reason says so, and a question still waiting when Cue restarts comes back
// saying it went unanswered, rather than "Thinking…" for good or an empty panel.
import { test, expect } from "./cue.mjs";

/** The "relay" session's chat, open, as a session of `harness`, with its by-the-way panel open. */
async function openBtw(cue, page, harness) {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("board-waiting");
  await cue.change((st, h) => { st.sessions.find((x) => x.session_id === "relay").harness = h; st.items.find((x) => x.id === "n1").harness = h; }, harness);
  await page.locator('.nrow[data-big="n1"]').click();
  await page.locator(".active-pane .ap-head [data-act=btw]").first().click();
  return page.locator('.btw-pop [data-text="btw:relay"]');
}

for (const [harness, agent] of [["claude", "Claude Code"], ["pi", "Pi"], ["codex", "Codex"]]) {
  test(`a ${agent} session: an ask that fails shows why, never nothing`, async ({ cue, page }) => {
    const box = await openBtw(cue, page, harness);
    await cue.override("btw", (_args, why) => { throw why; }, `${agent} didn't answer within 180 s, so Cue stopped it`);
    await box.fill("why did it skip the export?");
    await box.press("Enter");
    await expect(page.locator(".btw-pop .btw-a.bad")).toHaveText(`${agent} didn't answer within 180 s, so Cue stopped it`);
    await expect(page.locator(".btw-pop .btw-a.dim")).toHaveCount(0);
  });
}

test("a blank answer, or a failure with no reason, says so in red", async ({ cue, page }) => {
  const box = await openBtw(cue, page, "claude");
  await cue.override("btw", () => "  \n");
  await box.fill("first?");
  await box.press("Enter");
  await expect(page.locator(".btw-pop .btw-a.bad").first()).toHaveText("No answer came back");
  await cue.override("btw", () => { throw ""; });
  await box.fill("second?");
  await box.press("Enter");
  await expect(page.locator(".btw-pop .btw-a.bad").first()).toHaveText("No answer, and no reason given");
  await expect(page.locator(".btw-pop .btw-a.msg")).toHaveCount(0);
});

test("a question still waiting when Cue restarts comes back saying it went unanswered; answers stay", async ({ cue, page }) => {
  const box = await openBtw(cue, page, "pi");
  await box.fill("why did it skip the export?");
  await box.press("Enter");
  await expect(page.locator(".btw-pop .btw-a.msg")).toContainText("finance script");
  await cue.override("btw", () => new Promise(() => {}));
  await box.fill("and the footer?");
  await box.press("Enter");
  await expect(page.locator(".btw-pop .btw-a.dim")).toContainText("Thinking");
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").harness = "pi"; st.items.find((x) => x.id === "n1").harness = "pi"; });
  await page.locator('.nrow[data-big="n1"]').click();
  await page.locator(".active-pane .ap-head [data-act=btw]").first().click();
  await expect(page.locator(".btw-pop .btw-q")).toHaveText(["and the footer?", "why did it skip the export?"]);
  await expect(page.locator(".btw-pop .btw-a.bad")).toHaveText("No answer: Cue restarted before it came. Ask again.");
  await expect(page.locator(".btw-pop .btw-a.msg")).toContainText("finance script");
  await expect(page.locator(".btw-pop .btw-a.dim")).toHaveCount(0);
});
