// Close at a chat header's right is always there (#1233), as Stop is (#1200): pressable when the session can be
// closed, faded and not pressable while it works or asks you, so it never comes and goes. The gap from Stop to Close
// is the header's own gap between buttons, and arming it ("Close?") moves nothing.
import { test, expect, openDesk } from "./cue.mjs";

/** The gaps between the header's buttons ⋯, btw, Stop, Close, left to right, in one read. */
const gaps = (acts) => acts.evaluate((el) => {
  const b = ["[data-more]", "[data-act=btw]", "[data-act=interrupt]", '[data-sv="close"]'].map((s) => el.querySelector(s).getBoundingClientRect());
  return b.slice(1).map((r, i) => Math.round(r.left - b[i].right));
});

test("a Board session's header: Close always after Stop, faded while it works or asks, the same gap as the others (#1233)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n1"]').click();
  const head = page.locator(".active-pane .ap-head").first();
  const close = head.locator('[data-sv="close"]'), stop = head.locator("[data-act=interrupt]");
  // Its turn finished: Stop faded, Close pressable.
  await expect(close).toHaveText("Close");
  await expect(close).toBeEnabled();
  await expect(stop).toBeDisabled();
  const [g1, g2, g3] = await gaps(head);
  expect(g2).toBe(g1);
  expect(g3, "Stop to Close as btw to Stop").toBe(g1);
  const closeBox = await close.boundingBox();
  // Armed: Close? in the same place and size.
  await close.click();
  await expect(close).toHaveText("Close?");
  expect(await close.boundingBox()).toEqual(closeBox);
  await expect(head.locator("[title]")).toHaveCount(0);
  // Working: Close stays, faded, not pressable, nothing moved.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "relay").state = "working"; });
  await expect(stop).toBeEnabled();
  await expect(close).toHaveText("Close");
  await expect(close).toBeDisabled();
  expect(await close.boundingBox()).toEqual(closeBox);
  expect(await gaps(head)).toEqual([g1, g1, g1]);
});

test("a session asking you: Close is there, faded and not pressable (#1233)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n4"]').click();
  const head = page.locator(".active-pane .ap-head").first();
  await expect(head.locator('[data-sv="close"]')).toHaveText("Close");
  await expect(head.locator('[data-sv="close"]')).toBeDisabled();
});

test("the Desk lead's header: Close always after Stop, the same gap as the others, idle and working (#1233)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1500, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  const acts = page.locator('.dk2b-chat [data-desk-head="desk"] .dkh-acts');
  const close = acts.locator('[data-sv="close"]');
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "waiting"; });
  await expect(close).toBeEnabled();
  const idle = await gaps(acts);
  expect(idle[1]).toBe(idle[0]);
  expect(idle[2]).toBe(idle[0]);
  const closeBox = await close.boundingBox();
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "working"; });
  await expect(acts.locator("[data-act=interrupt]")).toBeEnabled();
  await expect(close).toBeDisabled();
  expect(await close.boundingBox()).toEqual(closeBox);
  expect(await gaps(acts)).toEqual(idle);
});
