// An agent's judgment calls (`DECIDED: what — why` lines): in a chat they leave its message, with no "Decided on its own"
// box (an intended change: the chat's Decisions tab lists them); the Desk lead's go to its Activity
// (desk-chat-modes.spec.mjs); a one-line preview says "Decided:".
import { test, expect } from "./cue.mjs";

const TEXT = "Done.\n\nDECIDED: Kept per-key limits — keys are what the docs promise\n- DECIDED: skipped the flaky date test -- it needs a fixed clock\nDECIDED: no reason given here\n\nInstalling now.";

test("DECIDED lines leave a chat's reply, with no Decided on its own box; text around them stays as it was", async ({ cue, page }) => {
  await cue.open("board-waiting");
  const html = await page.evaluate((t) => md(t), TEXT);
  await page.setContent(`<div class="msg">${html}</div>`);
  await expect(page.locator(".decided")).toHaveCount(0);
  for (const w of ["Decided on its own", "Kept per-key limits", "skipped the flaky date test", "no reason given here"]) await expect(page.locator("body")).not.toContainText(w);
  await expect(page.locator("p")).toHaveText(["Done.", "Installing now."]);
  expect(await page.evaluate(() => document.body.textContent.includes("DECIDED"))).toBe(false);
});

test("a one-line preview says Decided:, not DECIDED:", async ({ cue, page }) => {
  await cue.open("board-waiting");
  expect(await page.evaluate((t) => plain(t), TEXT)).toContain("Decided: Kept per-key limits");
});

test("in a code block it stays as written", async ({ cue, page }) => {
  await cue.open("board-waiting");
  const html = await page.evaluate(() => md("```\nDECIDED: x — y\n```"));
  expect(html).not.toContain("decided");
});
