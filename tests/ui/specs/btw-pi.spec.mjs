// "By the way" (a side question, btw.rs) works for a Pi session as for a Claude Code one: btw in its header, "/btw" in
// its "/" menu, and "/btw …" typed in its box opens the panel with the answer. An agent it doesn't work for has none.
import { test, expect } from "./cue.mjs";

test("a Pi session: btw in its header, /btw in its menu, and the answer in the panel (#1684)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("board-waiting");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").harness = "pi"; st.items.find((x) => x.id === "n1").harness = "pi"; });
  await page.locator('.nrow[data-big="n1"]').click();
  const head = page.locator(".active-pane .ap-head").first();
  await expect(head.locator("[data-act=btw]")).toBeVisible();
  const box = page.locator('.active-pane [data-text="s:relay"]');
  await box.click();
  await page.keyboard.type("/bt");
  await expect(page.locator('.cmd-menu [data-cmd-name="btw"]')).toBeVisible();
  await page.keyboard.press("Meta+a");
  await page.keyboard.type("/btw why did it skip the export?");
  await page.keyboard.press("Enter");
  await expect(page.locator(".btw-pop .btw-q")).toHaveText("why did it skip the export?");
  await expect(page.locator(".btw-pop .btw-a.msg")).toContainText("finance script");
});

// #1713: a Codex session has it too (Cue asks an ephemeral fork of its thread: btw_codex.rs).
test("a Codex session: btw in its header, /btw in its menu, and the answer in the panel (#1713)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("board-waiting");
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").harness = "codex"; st.items.find((x) => x.id === "n1").harness = "codex"; });
  await page.locator('.nrow[data-big="n1"]').click();
  const head = page.locator(".active-pane .ap-head").first();
  await expect(head.locator("[data-act=interrupt]")).toBeVisible();
  await expect(head.locator("[data-act=btw]")).toBeVisible();
  const box = page.locator('.active-pane [data-text="s:relay"]');
  await box.click();
  await page.keyboard.type("/bt");
  await expect(page.locator('.cmd-menu [data-cmd-name="btw"]')).toBeVisible();
  await page.keyboard.press("Meta+a");
  await page.keyboard.type("/btw why did it skip the export?");
  await page.keyboard.press("Enter");
  await expect(page.locator(".btw-pop .btw-q")).toHaveText("why did it skip the export?");
  await expect(page.locator(".btw-pop .btw-a.msg")).toContainText("finance script");
  await cue.called("btw", { sessionId: "relay", question: "why did it skip the export?" });
});
