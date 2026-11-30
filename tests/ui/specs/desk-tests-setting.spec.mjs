// Each Desk picks how much its sessions test (#780, desk/lands.rs "tests"): a Tests row in its settings with fixed
// choices, All of them (a new Desk's), What they change (Cue's own Desk), Changed, then all, and No tests (#942: Cue
// stops its sessions' test commands). Since a4d48475bb (option F of #943) it's the question "Should sessions write
// tests?" on the Tests and checks tab, its choices in that order, saying Cue holds to it.
// Saved with the rest by Save. At a laptop window and the smallest, light and dark.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const SHOTS = process.env.SHOT_DIR || "";

const open = async (page, cue) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  // On the Tests and checks tab (a4d48475bb).
  await page.locator('.ld-dialog [data-ld-tab="tests"]').click();
  return page.locator(".ld-dialog");
};
const row = (dlg) => dlg.locator('.ld-q[data-ld-key="tests"]');

for (const [name, size] of [["a laptop window", { width: 1440, height: 900 }], ["the smallest window", { width: 900, height: 600 }]]) {
  for (const scheme of ["light", "dark"]) {
    test(`at ${name} (${scheme}): the Tests row has its four choices, Cue's own Desk on Only what changed, and fits`, async ({ page, cue }) => {
      await page.setViewportSize(size);
      await page.emulateMedia({ colorScheme: scheme });
      const dlg = await open(page, cue);
      const tests = row(dlg);
      await expect(tests.locator(".ld-label")).toHaveText("Should sessions write tests?Cue holds to it");
      await expect(tests.locator(".ld-seg button")).toHaveText(["No tests", "What they change", "Changed, then all", "All of them"]);
      await expect(tests.locator("button.on")).toHaveText("What they change");
      // One line of help, as each row of Settings has (#913): what Cue stops (#942).
      await expect(tests.locator(".ld-hint")).toHaveText("Cue stops a run of the whole suite; tests for what changed run.");
      // Fixed choices only: no box to type a command in.
      await expect(tests.locator("textarea, input")).toHaveCount(0);
      await tests.scrollIntoViewIfNeeded();
      // Every choice inside the dialog: nothing runs past its right edge.
      const [d, ...bs] = await Promise.all([dlg.boundingBox(), ...[0, 1, 2, 3].map((i) => tests.locator(".ld-seg button").nth(i).boundingBox())]);
      for (const b of bs) expect(b.x + b.width).toBeLessThanOrEqual(d.x + d.width + 1);
      if (SHOTS) await dlg.screenshot({ path: `${SHOTS}/desk-tests-setting-${size.width}-${scheme}.png` });
      await expect(dlg.locator("[title]")).toHaveCount(0);
    });
  }
}

test("a pick is saved by Save with the rest, and shows next time", async ({ page, cue }) => {
  const dlg = await open(page, cue);
  const tests = row(dlg);
  await tests.locator('[data-ld-pick="changed_full"]').click();
  await expect(tests.locator("button.on")).toHaveText("Changed, then all");
  await expect(dlg.locator(".ld-foot")).toContainText("Unsaved changes");
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  await dlg.locator('[data-ld="save"]').click();
  await expect(dlg).toHaveCount(0);
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toMatchObject({ tests: "changed_full" });
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await expect(row(page.locator(".ld-dialog")).locator("button.on")).toHaveText("Changed, then all");
});

test("None says Cue stops test commands, and is saved", async ({ page, cue }) => {
  const dlg = await open(page, cue);
  const tests = row(dlg);
  await tests.locator('[data-ld-pick="none"]').click();
  await expect(tests.locator(".ld-hint")).toHaveText("Cue stops any test a session starts. Nothing is tested.");
  await dlg.locator('[data-ld="save"]').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toMatchObject({ tests: "none" });
});
