// The Desk lead's chat has a session chat's buttons at its header's right (#1200): ⋯ with its menu, btw, Stop and
// Close. Stop is always there: full while the lead works, faded and not pressable otherwise, so it never comes and
// goes; Close after it the same way, faded while the lead works (#1233).
import { test, expect, openDesk } from "./cue.mjs";

test("the lead chat's header has ⋯, btw, Stop and Close at its right; Stop stays, faded when the lead is idle (#1200)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  const acts = page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-acts');
  const btns = acts.locator(":scope > .more-wrap > button, :scope > button");
  const stop = acts.locator('[data-act="interrupt"]');
  const more = acts.locator(".more-btn");
  // At work: ⋯, btw, Stop, Close, in a session header's order and look; Close faded while it works (#1233).
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "working"; });
  await expect(more).toHaveText("⋯");
  await expect(acts.locator('.btw-btn[data-act="btw"][data-sid="lead"]')).toHaveText("btw");
  await expect(stop).toHaveText("Stop");
  await expect(stop).toHaveClass(/\bbtn deny\b/);
  await expect(stop).toBeEnabled();
  // The Desk's settings gear first, beside ⋯ (#1734): an icon, no words.
  await expect(btns).toHaveText(["", "⋯", "btw", "Stop", "Close"]);
  await expect(btns.first()).toHaveAttribute("aria-label", "Desk settings");
  await expect(acts.locator('[data-sv="close"]')).toBeDisabled();
  await expect(acts.locator("[title]")).toHaveCount(0);
  const head = await page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-r').boundingBox();
  const end = await acts.boundingBox();
  expect(head.x + head.width - (end.x + end.width)).toBeLessThan(40);
  const moreX = (await more.boundingBox()).x, stopX = (await stop.boundingBox()).x;
  // ⋯ opens the session's menu.
  await more.click();
  await expect(acts.locator(".more-menu")).toContainText("Compact");
  await expect(acts.locator(".more-menu")).toContainText("Delete…");
  await more.click();
  await expect(acts.locator(".more-menu")).toHaveCount(0);
  // btw opens its side-question panel over the lead's chat.
  await acts.locator('[data-act="btw"]').click();
  await expect(page.locator(".dk2b-chat .btw-pop")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".dk2b-chat .btw-pop")).toHaveCount(0);
  // Stop stops the lead's turn, as a session's Stop does.
  await stop.click();
  await expect.poll(() => cue.calls("interrupt_session").then((c) => c.map((a) => a.args.sessionId))).toEqual(["lead"]);
  // At its prompt: Stop stays where it was, faded and not pressable; Close after it is pressable; nothing moved.
  await expect(stop).toBeVisible();
  await expect(stop).toBeDisabled();
  // The Desk's settings gear first, beside ⋯ (#1734): an icon, no words.
  await expect(btns).toHaveText(["", "⋯", "btw", "Stop", "Close"]);
  await expect(btns.first()).toHaveAttribute("aria-label", "Desk settings");
  await expect(acts.locator('[data-sv="close"]')).toBeEnabled();
  expect((await more.boundingBox()).x).toBe(moreX);
  expect((await stop.boundingBox()).x).toBe(stopX);
  // Working again: the same Stop, full, in the same place.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "working"; });
  await expect(stop).toBeEnabled();
  expect((await stop.boundingBox()).x).toBe(stopX);
});
