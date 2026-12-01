// The Desk lead's chat has the Stop a session's chat has at its header's right (#1200): there while the lead works,
// the same button in the same place, and it stops the lead's turn as it stops a session's.
import { test, expect, openDesk } from "./cue.mjs";

test("Stop sits at the lead chat header's right while the lead works, and stops its turn (#1200)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  const acts = page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-acts');
  const stop = acts.locator('[data-act="interrupt"]');
  // At its prompt: no Stop.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "waiting"; });
  await expect(stop).toHaveCount(0);
  // At work: Stop, the session header's own button (same classes, same words), at the header's right.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "working"; });
  await expect(stop).toHaveText("Stop");
  await expect(stop).toHaveClass("btn deny");
  await expect(stop).not.toHaveAttribute("title", /./);
  const head = await page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-r').boundingBox();
  const btn = await stop.boundingBox();
  expect(head.x + head.width - (btn.x + btn.width)).toBeLessThan(40);
  // It stops the lead's turn, as a session's Stop does.
  await stop.click();
  await expect.poll(() => cue.calls("interrupt_session").then((c) => c.map((a) => a.args.sessionId))).toEqual(["lead"]);
  await expect(stop).toHaveCount(0);
});
