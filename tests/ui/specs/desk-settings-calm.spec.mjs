// A Desk's settings, calm (#1258, design A6): its Settings opens three plain lines (desk_view's lands.lines), a box to
// tell the lead what to change, and a quiet All settings that opens every tab as before. The line under the Desk's
// name says where its finished work goes, the second of the three.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";

const LINES = ["Checked with build and lint.", "Then into the project. Nothing goes to GitHub.", "Asks you before a release or deleting anything."];
async function open(page, cue) {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => { for (const d of st.desk.projects) if (d.lands) d.lands.lines = ["Checked with build and lint.", "Then into the project. Nothing goes to GitHub.", "Asks you before a release or deleting anything."]; });
  await deskAllSessions(page);
}

test("the Desk's line says where its work goes; Settings opens three lines, a box for the lead and All settings", async ({ page, cue }) => {
  await open(page, cue);
  const line = page.locator(".dk-strip .dk-ab");
  await expect(line.locator(".dk-ab-words")).toHaveText(LINES[1]);
  await expect(line.locator(".dk-ab-change")).toHaveText("Settings");
  await line.locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator("#ld-title")).toHaveText(/^Settings for /);
  await expect(dlg.locator(".ld-esc")).toHaveText("Esc");
  await expect(dlg.locator(".ld-ln")).toHaveText(LINES);
  await expect(dlg.locator(".ld-tell-box")).toHaveAttribute("placeholder", "Tell the lead what to change…");
  // No tabs, no Save or Cancel here.
  await expect(dlg.locator("[data-ld-tab], [data-ld=save], [data-ld=cancel]")).toHaveCount(0);
  // All settings: every tab as before, with Save and Cancel.
  await dlg.locator("[data-ld=all]").click();
  await expect(dlg.locator("[data-ld-tab]")).toHaveCount(7);
  await expect(dlg.locator("[data-ld=save]")).toBeDisabled();
  await dlg.locator("[data-ld=cancel]").click();
  await expect(dlg).toHaveCount(0);
  // Opened again, it's the calm view; Esc closes it.
  await line.locator("[data-lands-change]").click();
  await expect(dlg.locator(".ld-ln")).toHaveCount(3);
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
});

test("what you tell the lead goes to it as a message; the sheet closes on the lead's chat", async ({ page, cue }) => {
  await open(page, cue);
  const desk = await page.evaluate(() => deskOf(deskSelection())?.project);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator("[data-ld=tell]").click();   // nothing typed: nothing sent
  await expect(dlg).toHaveCount(1);
  await dlg.locator(".ld-tell-box").fill("only 2 at a time");
  await dlg.locator("[data-ld=tell]").click();
  await expect(dlg).toHaveCount(0);
  const sent = await cue.called("desk_send", { project: desk });
  expect(sent.args.text).toBe("only 2 at a time");
  await expect(page.locator(".dk-right, .dk-board").first()).toContainText("only 2 at a time");
  // Enter sends too.
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  await dlg.locator(".ld-tell-box").fill("send finished work to GitHub too");
  await dlg.locator(".ld-tell-box").press("Enter");
  await expect(dlg).toHaveCount(0);
  await cue.called("desk_send", { project: desk, text: "send finished work to GitHub too" });
});
