// An item's holder on another machine (#1255): its machine's outlined label beside the item's number and session in
// every section of the Desk's item list (waiting on you, working, up next, done today), another Mac or a Linux machine
// alike; a holder on this Mac shows nothing extra. The hub's `machine` first, else the holder session's own.
import { test, expect, openDesk } from "./cue.mjs";

test("a holder on any other machine shows that machine in every section; this Mac's show nothing", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    st.sessions.find((s) => s.session_id === "host").machine = "studio";
    const its = st.desk.projects.find((d) => d.project === "cue").items, it = (id) => its.find((i) => i.id === id);
    // Working, no `machine` from the hub: its session's own is shown.
    delete it("d5").machine;
    it("d1").machine = "build-vm";
    it("d3").machine = "build-vm";
    it("d4").machine = "studio";
    it("d7").machine = "build-vm";
  });
  await openDesk(page);
  const card = page.locator(".dkn-card");
  await expect(card.locator('.dkn-row[data-desk-item="d1"] .dkn-sub .mach')).toHaveText("build-vm");
  // Working's rows say it on a line of their own (#1639), under the number and holder.
  await expect(card.locator('.dkn-row[data-desk-item="d5"] .dkn-where .mach')).toHaveText("studio");
  await expect(card.locator('.dkn-row[data-desk-item="d3"] .dkn-where .mach')).toHaveText("build-vm");
  await expect(card.locator('.dkn-row[data-desk-item="d3"] .dkn-sub:not(.dkn-where)')).toHaveText("#d3 · web-lead → search-centre");
  await expect(page.locator('[data-dkn-drawer="next"] .dkn-nx[data-desk-item="d4"] .dkn-a2 .mach')).toHaveText("studio");
  await expect(page.locator('[data-dkn-drawer="done"] .dkn-nx[data-desk-item="d7"] .dkn-a3 .mach')).toHaveText("build-vm");
  // This Mac's: nothing, and never the words "This Mac".
  for (const id of ["d2"]) await expect(card.locator(`.dkn-row[data-desk-item="${id}"] .mach`)).toHaveCount(0);
  await expect(page.locator('[data-dkn-drawer="done"] .dkn-nx[data-desk-item="d8"] .mach')).toHaveCount(0);
  await expect(page.locator(".dkn-items")).not.toContainText("This Mac");
  // Plain words (#1275): no border, no fill; no hover text.
  const tag = card.locator('.dkn-row[data-desk-item="d3"] .mach');
  expect(await tag.evaluate((e) => getComputedStyle(e).backgroundColor)).toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
  expect(await tag.evaluate((e) => parseFloat(getComputedStyle(e).borderTopWidth) || 0)).toBe(0);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});
