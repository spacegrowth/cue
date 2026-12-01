// The Desk lead's chat has a session chat's buttons at its header's right (#1200): ⋯ with its menu, btw, Stop while it
// works (shown once its turn has gone on a second), Close when it can be closed, the two in one place; the same
// buttons in the same place, doing what they do for a session.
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
  await expect(stop).toHaveClass(/\bbtn deny\b/);
  await expect(acts.locator(".sx-close")).toHaveCount(0);
  await expect(acts.locator(":scope > .more-wrap > button, :scope > button, :scope > .hd-end > button")).toHaveText(["⋯", "btw", "Stop"]);
  await expect(acts.locator("[title]")).toHaveCount(0);
  const head = await page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-r').boundingBox();
  const btn = await stop.boundingBox();
  expect(head.x + head.width - (btn.x + btn.width)).toBeLessThan(40);
  // Stop and Close share one place (#1200): ⋯ and btw stay put as Stop goes and Close comes.
  const more = acts.locator(".more-btn");
  const moreX = (await more.boundingBox()).x;
  // A turn that only just started: Stop is there but not shown yet, so a short turn doesn't blink it; ⋯ hasn't moved.
  await cue.change((st, { at }) => { Object.assign(st.sessions.find((x) => x.session_id === "lead"), { state: "working", since_ms: at }); }, { at: await page.evaluate(() => now()) });
  await expect(stop).toBeHidden();
  expect((await more.boundingBox()).x).toBe(moreX);
  // A second on (and drawn again, as every step that lands draws it), it shows.
  await page.clock.runFor(1500);
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").doing = "Reading"; });
  await expect(stop).toBeVisible();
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
  await expect(acts.locator(":scope > .more-wrap > button, :scope > button, :scope > .hd-end > button")).toHaveText(["⋯", "btw", "Close"]);
  expect((await more.boundingBox()).x).toBe(moreX);
});
