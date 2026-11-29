// Each Desk picks how much its sessions test (#780, desk/lands.rs "tests"): a Tests row in its settings with three
// fixed choices, All tests (a new Desk's), Only what changed (Cue's own Desk) and Changed, all before done, and None
// (#942: Cue stops its sessions' test commands).
// Saved with the rest by Save. At a laptop window and the smallest, light and dark.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const SHOTS = process.env.SHOT_DIR || "";

const open = async (page, cue) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  // On the More tab (#913).
  await page.locator('.ld-dialog [data-ld-tab="more"]').click();
  return page.locator(".ld-dialog");
};
const row = (dlg) => dlg.locator(".ld-row", { has: dlg.page().locator(".ld-label", { hasText: /^Tests$/ }) });

for (const [name, size] of [["a laptop window", { width: 1440, height: 900 }], ["the smallest window", { width: 900, height: 600 }]]) {
  for (const scheme of ["light", "dark"]) {
    test(`at ${name} (${scheme}): the Tests row has its four choices, Cue's own Desk on Only what changed, and fits`, async ({ page, cue }) => {
      await page.setViewportSize(size);
      await page.emulateMedia({ colorScheme: scheme });
      const dlg = await open(page, cue);
      const tests = row(dlg);
      await expect(tests.locator(".ld-seg button")).toHaveText(["All tests", "Only what changed", "Changed, all before done", "None"]);
      await expect(tests.locator("button.on")).toHaveText("Only what changed");
      // One line of help, as each row of Settings has (#913).
      await expect(tests.locator(".ld-hint")).toHaveText("Sessions run the tests for what they changed.");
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
  await expect(tests.locator("button.on")).toHaveText("Changed, all before done");
  await expect(dlg.locator(".ld-foot")).toContainText("Unsaved changes");
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  await dlg.locator('[data-ld="save"]').click();
  await expect(dlg).toHaveCount(0);
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toMatchObject({ tests: "changed_full" });
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await expect(row(page.locator(".ld-dialog")).locator("button.on")).toHaveText("Changed, all before done");
});

test("None says Cue stops test commands, and is saved", async ({ page, cue }) => {
  const dlg = await open(page, cue);
  const tests = row(dlg);
  await tests.locator('[data-ld-pick="none"]').click();
  await expect(tests.locator(".ld-hint")).toHaveText("Sessions run no tests. Cue stops a test command.");
  await dlg.locator('[data-ld="save"]').click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toMatchObject({ tests: "none" });
});
