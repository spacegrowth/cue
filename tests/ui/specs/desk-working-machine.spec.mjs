// Working's rows say where they run (#1639) once the Desk has used more than one machine: "this Mac" for one here,
// the other machine's name for one there, on a line of its own under the number and holder (as Done today's, #1637).
// A Desk that only ever used this Mac shows no machine on them.
import { test, expect, openDesk } from "./cue.mjs";

const working = (page, id) => page.locator(`.dkn-b-working .dkn-row[data-desk-item="${id}"]`);

test("a Desk on more than one machine: each Working row says where it runs, this Mac too", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 1100 });
  await cue.open("desk");
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items;
    its.find((i) => i.id === "d3").machine = "build-vm";
  });
  await openDesk(page);
  await expect(working(page, "d3").locator(".dkn-where")).toHaveText("build-vm");
  await expect(working(page, "d5").locator(".dkn-where")).toHaveText("this Mac");
  // Plain words with the machine's icon, on a line under the number and holder, which no longer carries it.
  await expect(working(page, "d5").locator(".dkn-where .mach.mi-mach")).toHaveCount(1);
  await expect(working(page, "d3").locator(".dkn-sub:not(.dkn-where) .mach")).toHaveCount(0);
  const [sub, where] = await Promise.all([working(page, "d5").locator(".dkn-sub:not(.dkn-where)").boundingBox(), working(page, "d5").locator(".dkn-where").boundingBox()]);
  expect(where.y).toBeGreaterThanOrEqual(sub.y + sub.height - 1);
  await expect(page.locator(".dkn-b-working [title]")).toHaveCount(0);
  await page.locator(".dkn-card").screenshot({ path: test.info().outputPath("working-many-machines.png") });
});

test("a Desk that used only this Mac: no machine on Working's rows", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  await expect(working(page, "d3")).toHaveCount(1);
  await expect(page.locator(".dkn-b-working .dkn-where")).toHaveCount(0);
  await expect(page.locator(".dkn-b-working .mach")).toHaveCount(0);
  await page.locator(".dkn-card").screenshot({ path: test.info().outputPath("working-one-machine.png") });
});

test("a machine picked in Desk settings counts, before any item ran there", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 1100 });
  await cue.open("desk");
  await cue.change((st) => {
    st.desk.projects.find((d) => d.project === "cue").machines = { picked: ["build-vm"], machines: [] };
  });
  await openDesk(page);
  await expect(working(page, "d3").locator(".dkn-where")).toHaveText("this Mac");
});
