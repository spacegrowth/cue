// Ready to check's order (#1437, ui/desk/list.js deskWaitSorted, ui/desk/c.js deskCOrderArrow): by when each item
// began waiting, newest first; the small arrow beside the heading flips it to oldest first and back, and the window
// keeps that choice when it opens again. (Questions are under Asking you since #1586: two items to check here.)
import { test, expect, openDesk } from "./cue.mjs";
import { listOrder } from "./desk.mjs";

const waits = async (page) => {
  const o = await listOrder(page), at = o.indexOf("# READY TO CHECK");
  const end = o.findIndex((x, n) => n > at && x.startsWith("# "));
  return o.slice(at + 1, end < 0 ? undefined : end);
};
const arrow = (page) => page.locator('.dkn-items .dkn-gh[data-desk-c-fold="you"] [data-desk-c-order]');
/** A second item to check, d10, that went to check at `updated` (seconds). */
const older = (cue, updated) => cue.change((st, updated) => {
  const items = st.desk.projects.find((x) => x.project === "cue").items, d2 = items.find((i) => i.id === "d2");
  const d10 = items.find((i) => i.id === "d10");
  if (d10) d10.updated = updated;
  else items.push({ ...d2, id: "d10", title: "Ten", updated });
}, updated);

test("Ready to check lists the newest first; its arrow flips it, and the choice is kept", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // d10 went to check (…160) before d2 did (…280): d2 is the newer wait.
  await older(cue, 1793984160);
  await expect.poll(() => waits(page)).toEqual(["d2", "d10"]);
  await expect(arrow(page)).toHaveAttribute("aria-label", "Newest first");
  // A small arrow, no hover text.
  await expect(arrow(page)).not.toHaveAttribute("title", /.*/);
  // By when each began waiting: gone to check again later, d10 goes to the top.
  await older(cue, 1793984400);
  await expect.poll(() => waits(page)).toEqual(["d10", "d2"]);
  await older(cue, 1793984160);
  await expect.poll(() => waits(page)).toEqual(["d2", "d10"]);
  // Its click flips it to oldest first, and leaves the group open.
  await arrow(page).click();
  await expect(arrow(page)).toHaveAttribute("aria-label", "Oldest first");
  expect(await waits(page)).toEqual(["d10", "d2"]);
  await expect(page.locator('.dkn-items .dkn-gh[data-desk-c-fold="you"]')).toHaveAttribute("aria-expanded", "true");
  // Kept when the window opens again.
  await cue.open("desk");
  await openDesk(page);
  await older(cue, 1793984160);
  await expect(arrow(page)).toHaveAttribute("aria-label", "Oldest first");
  await expect.poll(() => waits(page)).toEqual(["d10", "d2"]);
  // And back: newest first again.
  await arrow(page).click();
  await expect(arrow(page)).toHaveAttribute("aria-label", "Newest first");
  expect(await waits(page)).toEqual(["d2", "d10"]);
});
