// A Claude session on another machine asks as one on this Mac does (#1195): its card's "Always…" lists the choices
// Claude offered there, in the same words, and the one you pick goes back with your answer.
import { test, expect } from "./cue.mjs";

const RULE = { type: "addRules", rules: [{ toolName: "Bash", ruleContent: "make test" }], behavior: "allow", destination: "localSettings" };
const MODE = { type: "setMode", mode: "acceptEdits", destination: "session" };

test("a remote Claude card's Always… lists Claude's choices and sends the one picked", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await cue.change((st, s) => {
    const it = st.items.find((i) => i.id === "n4");
    it.suggestions = s;
    if (!st.sessions.find((x) => x.session_id === it.session_id)?.machine) throw new Error("n4 is a session on another machine");
  }, [RULE, MODE]);
  await page.locator('.nrow[data-big="n4"]').click();
  const card = page.locator(".active-pane .act-card");
  await card.locator('[data-act="menu"]').click();
  const menu = card.locator(".always .menu button");
  await expect(menu).toHaveCount(2);
  await expect(menu.nth(0)).toContainText("Always allow Bash(make test)");
  await expect(menu.nth(0).locator(".sub")).toHaveText("this project, just you");
  await expect(menu.nth(1)).toContainText("Switch to acceptEdits mode");
  await menu.nth(0).click();
  expect((await cue.called("respond", { id: "n4" })).args.decision).toEqual({ behavior: "allow_always", permission: RULE });
});
