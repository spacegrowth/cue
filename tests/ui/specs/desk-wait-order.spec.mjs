// Waiting on you's order (#1437, ui/desk/list.js deskWaitSorted, ui/desk/c.js deskCOrderArrow): by when each item
// began waiting, newest first; the small arrow beside the heading flips it to oldest first and back, and the window
// keeps that choice when it opens again.
import { test, expect, openDesk } from "./cue.mjs";
import { listOrder } from "./desk.mjs";

const waits = async (page) => {
  const o = await listOrder(page), at = o.indexOf("# WAITING ON YOU");
  const end = o.findIndex((x, n) => n > at && x.startsWith("# "));
  return o.slice(at + 1, end < 0 ? undefined : end);
};
const arrow = (page) => page.locator('.dkn-items .dkn-gh[data-desk-c-fold="you"] [data-desk-c-order]');

test("Waiting on you lists the newest first; its arrow flips it, and the choice is kept", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // d1's question was asked (…160) before d2 went to check (…280): d2 is the newer wait.
  expect(await waits(page)).toEqual(["d2", "d1"]);
  await expect(arrow(page)).toHaveAttribute("aria-label", "Newest first");
  // A small arrow, no hover text.
  await expect(arrow(page)).not.toHaveAttribute("title", /.*/);
  // By when each began waiting: asked again later, d1 goes to the top.
  await cue.change((s) => { s.items.find((i) => i.id === "n-focus-ask").created_ms = 1793984400000; });
  await expect.poll(() => waits(page)).toEqual(["d1", "d2"]);
  await cue.change((s) => { s.items.find((i) => i.id === "n-focus-ask").created_ms = 1793984160000; });
  await expect.poll(() => waits(page)).toEqual(["d2", "d1"]);
  // Its click flips it to oldest first, and leaves the group open.
  await arrow(page).click();
  await expect(arrow(page)).toHaveAttribute("aria-label", "Oldest first");
  expect(await waits(page)).toEqual(["d1", "d2"]);
  await expect(page.locator('.dkn-items .dkn-gh[data-desk-c-fold="you"]')).toHaveAttribute("aria-expanded", "true");
  // Kept when the window opens again.
  await cue.open("desk");
  await openDesk(page);
  await expect(arrow(page)).toHaveAttribute("aria-label", "Oldest first");
  expect(await waits(page)).toEqual(["d1", "d2"]);
  // And back: newest first again.
  await arrow(page).click();
  await expect(arrow(page)).toHaveAttribute("aria-label", "Newest first");
  expect(await waits(page)).toEqual(["d2", "d1"]);
});
