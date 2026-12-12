// Done today's rows (#1637): an item done on another machine shows that machine on a line of its own under the
// number and time, so the line isn't squeezed; a row done on this Mac keeps its two lines. Narrow and wide windows.
import { test, expect, openDesk } from "./cue.mjs";

for (const [name, width] of [["narrow", 900], ["wide", 1500]]) {
  test(`Done today (${name}): the machine sits on its own line under the number and time`, async ({ page, cue }) => {
    await page.setViewportSize({ width, height: 760 });
    await cue.open("desk");
    await cue.change((st) => {
      const its = st.desk.projects.find((d) => d.project === "cue").items, it = (id) => its.find((i) => i.id === id);
      it("d7").machine = "build-vm";
    });
    await openDesk(page);
    const row = page.locator('[data-dkn-drawer="done"] .dkn-nx[data-desk-item="d7"]');
    await expect(row.locator(".dkn-a3 .mach")).toHaveText("build-vm");
    await expect(row.locator(".dkn-a2 .mach")).toHaveCount(0);
    // Under the number line, whole, not cut.
    const [a2, a3] = await Promise.all([row.locator(".dkn-a2").boundingBox(), row.locator(".dkn-a3").boundingBox()]);
    expect(a3.y).toBeGreaterThanOrEqual(a2.y + a2.height - 1);
    expect(await row.locator(".dkn-a3 .mach").evaluate((e) => e.scrollWidth <= e.clientWidth + 1)).toBe(true);
    // A row done on this Mac: no machine line.
    await expect(page.locator('[data-dkn-drawer="done"] .dkn-nx[data-desk-item="d8"] .dkn-a3')).toHaveCount(0);
    await page.locator('[data-dkn-drawer="done"]').screenshot({ path: test.info().outputPath(`done-machine-${name}.png`) });
  });
}
