// A Codex permission card (#1141): its "Always…" menu shows the choices Codex offers in Codex's own words (this
// session, a rule for commands starting the same way), and the one you pick goes back with your answer.
import { test, expect } from "./cue.mjs";

const SESSION = { type: "codex", decision: "acceptForSession", title: "Allow for this session", where: "this command, until this session ends" };
const RULE = { type: "codex", decision: { acceptWithExecpolicyAmendment: { execpolicy_amendment: ["make"] } }, title: "Always allow “make …”", where: "commands starting this way, in every Codex session" };

test("a Codex card's Always… lists its choices and sends the one picked", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await cue.change((st, s) => { st.items.find((i) => i.id === "n4").suggestions = s; }, [SESSION, RULE]);
  await page.locator('.nrow[data-big="n4"]').click();
  const card = page.locator(".active-pane .act-card");
  await card.locator('[data-act="menu"]').click();
  const menu = card.locator(".always .menu button");
  await expect(menu).toHaveCount(2);
  await expect(menu.nth(0)).toContainText("Allow for this session");
  await expect(menu.nth(0).locator(".sub")).toHaveText("this command, until this session ends");
  await expect(menu.nth(1)).toContainText("Always allow “make …”");
  await menu.nth(1).click();
  expect((await cue.called("respond", { id: "n4" })).args.decision).toEqual({ behavior: "allow_always", permission: RULE });
});
