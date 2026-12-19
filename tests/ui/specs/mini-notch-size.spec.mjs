// #1759: the folded notch takes the size Cue measured for the display's notch (mini/mod.rs notch_from), rounded up
// so it never shows the camera's black around it, and asks for a window exactly that size once (a notch measured at
// a fraction of a point used to be drawn again on every size). On a screen set below the camera there's no notch on
// it: the spot at the top draws nothing until something needs you.
import { test, expect } from "./cue.mjs";

/** The mini window at the notch with nothing waiting or at work (the island folded), Cue measuring notch `n`. */
async function folded(cue, page, n) {
  await page.setViewportSize({ width: 600, height: 300 });
  await cue.openMini("world-team", "notch", { frozen: true });
  await cue.change((st) => { st.items = []; st.sessions = []; st.desk = { projects: [] }; });
  await cue.override("mini_shape", (_, n) => ({ notch: n }), n);
  await cue.emit("mini-place", null);
  await page.locator("#mini .m-island.idle").waitFor();
}
const shapes = (cue) => cue.calls("mini_shape").then((c) => c.map((x) => x.args));

test("mini: the folded notch is the notch's own size, asked for once", async ({ cue, page }) => {
  // A MacBook Air's notch measured at a fraction of a point: 185.4 wide, 32 tall.
  await folded(cue, page, { w: 185.4, h: 32, real: true, above: false });
  await expect.poll(async () => (await page.locator(".m-island").boundingBox())?.width).toBe(186);
  expect((await page.locator(".m-island").boundingBox()).height).toBe(32);
  await page.waitForTimeout(300);
  const asked = (await shapes(cue)).filter((a) => a.w === 186 && a.h === 32);
  expect(asked, "the window asked for at the notch's size").toHaveLength(1);
  const n = (await shapes(cue)).length;
  await page.waitForTimeout(300);
  expect((await shapes(cue)).length, "no more sizing once it has the notch's").toBe(n);
  const bg = await page.locator(".m-island").evaluate((e) => getComputedStyle(e).backgroundColor);
  expect(bg).not.toBe("rgba(0, 0, 0, 0)");
});

test("mini: on a screen set below the camera the folded notch draws nothing, and still opens when pointed at", async ({ cue, page }) => {
  await folded(cue, page, { w: 185, h: 30, real: false, above: true });
  const island = page.locator(".m-island.idle.above");
  await expect(island).toHaveCount(1);
  expect(await island.evaluate((e) => getComputedStyle(e).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
  expect((await island.boundingBox()).height).toBe(30);
});
