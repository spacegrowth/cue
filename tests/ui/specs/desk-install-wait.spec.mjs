// Install after (#1550, desk/lands_wait.rs): how long a Desk's batch waits after the first item lands before its steps,
// or Cue's own build, install and restart, run for every item waiting. A Desk's own setting in How work lands,
// 5 minutes unless changed, saved at once as the other rows are; shown only while something runs in a batch.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args;
const row = (dlg) => dlg.locator('.ld-q[data-ld-key="install_wait"]');

/** The Desk's settings opened at Once it's on main. */
async function openAfter(page) {
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="after"]').click();
  return dlg;
}

test("the app's own Desk shows Install after at 5 minutes, and a change is saved for that Desk", async ({ page, cue }) => {
  await cue.open("desk");
  const dlg = await openAfter(page);
  await expect(row(dlg).locator(".ld-label")).toHaveText("Install after");
  await expect(row(dlg).locator(".ld-n")).toHaveText("5");
  await expect(row(dlg)).toContainText("minutes after the first item lands");
  await expect(row(dlg).locator(":scope > .ld-hint")).toHaveText("Items that land meanwhile go in the same run. Install now skips the wait.");
  await row(dlg).locator('[aria-label="More"]').click();
  await expect(row(dlg).locator(".ld-n")).toHaveText("10");
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ install_wait: 10 });
  // Down to none: it says what that means.
  await row(dlg).locator('[aria-label="Fewer"]').click();
  await row(dlg).locator('[aria-label="Fewer"]').click();
  await expect(row(dlg).locator(".ld-n")).toHaveText("0");
  await expect(row(dlg).locator('[aria-label="Fewer"]')).toBeDisabled();
  await expect(row(dlg).locator(":scope > .ld-hint")).toHaveText("No wait: Cue builds and installs at the next check, about a minute after an item lands.");
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ install_wait: 0 });
  // Opened again, it shows what was saved.
  await page.keyboard.press("Escape");
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(row(dlg).locator(".ld-n")).toHaveText("0");
});

test("a Desk's own steps show Install after only when they run together, in a batch", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.lands.set = { ...d.lands.set, after: "command", after_steps: ["make docs"], after_when: "each" }; });
  const dlg = await openAfter(page);
  await expect(row(dlg)).toHaveCount(0);
  await dlg.locator('[data-ld-part="after_when"][data-ld-pick="queue"]').click();
  await expect(row(dlg).locator(".ld-n")).toHaveText("5");
  await expect(row(dlg).locator('[aria-label="Fewer"]')).toBeEnabled();
});
