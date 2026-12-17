// A session's life on each agent where no other spec checked it (#1714, tests/parity/sessions.mjs).
import { test, expect, choose } from "./cue.mjs";

test("+ New's Model row for Claude lists Claude Code's models and passes the model you pick", async ({ cue, page }) => {
  await cue.open("many-sessions", { frozen: true });
  await cue.override("models_list", (a) => a.agent === "pi" || a.agent === "codex" ? { models: [], reading: false }
    : { reading: false, models: [{ value: "default", label: "Default", desc: "Claude Code's own pick" }, { value: "sonnet", label: "Sonnet", desc: "everyday tasks" }] });
  await page.keyboard.press("Meta+n");
  await page.locator('[data-lv="nf-more"]').click();
  await page.locator('[data-lv="agent"][data-agent="claude"]').click();
  const row = page.locator(".nf-row:has(#new-model)");
  await row.locator(".csel-b").click();
  await expect(row.locator(".csel-o")).toHaveText(["Default", "Sonnet", "Other…"]);
  await page.keyboard.press("Escape");
  await choose(page, "[data-model]", "sonnet");
  await expect(row.locator(".nf-hint")).toHaveText("everyday tasks");
  const big = row.locator('[data-lv="model-1m"]');
  if (await big.evaluate((b) => b.classList.contains("on"))) await big.click();
  await page.locator('[data-text="new-name"]').fill("fix-login");
  await page.locator('[data-lv="start"]').click();
  await cue.called("new_session", { agent: "claude", extra: "--model sonnet", name: "fix-login" });
});
