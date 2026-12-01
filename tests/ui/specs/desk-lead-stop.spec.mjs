// The Desk lead's chat has a session chat's buttons at its header's right (#1200): ⋯ with its menu, btw, Stop while it
// works, Close when it can be closed; the same buttons in the same place, doing what they do for a session.
import { test, expect, openDesk } from "./cue.mjs";

test("the lead chat's header has ⋯, btw, Stop and Close at its right, as a session's chat has (#1200)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  const acts = page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-acts');
  const stop = acts.locator('[data-act="interrupt"]');
  // At work: ⋯, btw, Stop, in a session header's order and look; no Close while it works.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "working"; });
  await expect(acts.locator('.more-btn[data-more="lead"]')).toHaveText("⋯");
  await expect(acts.locator('.btw-btn[data-act="btw"][data-sid="lead"]')).toHaveText("btw");
  await expect(stop).toHaveText("Stop");
  await expect(stop).toHaveClass("btn deny");
  await expect(acts.locator(".sx-close")).toHaveCount(0);
  await expect(acts.locator(":scope > button, :scope > .more-wrap > button")).toHaveText(["⋯", "btw", "Stop"]);
  await expect(acts.locator("[title]")).toHaveCount(0);
  const head = await page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-r').boundingBox();
  const btn = await stop.boundingBox();
  expect(head.x + head.width - (btn.x + btn.width)).toBeLessThan(40);
  // ⋯ opens the session's menu.
  await acts.locator(".more-btn").click();
  await expect(acts.locator(".more-menu")).toContainText("Compact");
  await expect(acts.locator(".more-menu")).toContainText("Delete…");
  await acts.locator(".more-btn").click();
  await expect(acts.locator(".more-menu")).toHaveCount(0);
  // btw opens its side-question panel over the lead's chat.
  await acts.locator('[data-act="btw"]').click();
  await expect(page.locator(".dk2b-chat .btw-pop")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".dk2b-chat .btw-pop")).toHaveCount(0);
  // Stop stops the lead's turn, as a session's Stop does.
  await stop.click();
  await expect.poll(() => cue.calls("interrupt_session").then((c) => c.map((a) => a.args.sessionId))).toEqual(["lead"]);
  await expect(stop).toHaveCount(0);
  // At its prompt: Close, as a session's header has it.
  await expect(acts.locator(":scope > button, :scope > .more-wrap > button")).toHaveText(["⋯", "btw", "Close"]);
});
