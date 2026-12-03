// New Desk (#1258, design A6 "Calm"): one page, no questions. The folder, its name, the agent and Start Desk; no steps,
// no Next, no Skip. The look at the folder (#927) runs quietly: Start Desk doesn't wait for it, and when it finished in
// time its check steps go with the start. The Desk always starts with the safe settings, sent in desk_start itself:
// nothing goes to GitHub and nothing runs once work is in the project. A folder that's gone still says so.
import { test, expect } from "./cue.mjs";

/** The New Desk sheet open from Desk home, the look's fake steered by `fake` (fakes/desk.js w.lookFake). */
async function openSheet(page, cue, fake = {}) {
  await cue.open("desk");
  await page.evaluate((f) => { CueBridge.world.lookFake = f; }, fake);
  await page.locator('.switch-view [data-view="desk"]').click();
  await page.locator('.top [data-hv-menu="desks"]').click(); await page.locator(".top .hv-menu [data-hv-desk-home]").click();
  await page.locator(".dh-add").click();
  const sheet = page.locator(".nd");
  await expect(sheet).toBeVisible();
  await sheet.locator("#nd-name").fill("my-desk");
  return sheet;
}
const go = (sheet) => sheet.locator('.nd-acts [type="submit"]');
/** Waits until the look's `part` for `folder` has answered. */
const answered = (page, folder, part) => page.waitForFunction(([f, p]) => CueBridge.called("desk_look").some((c) => c.args.folder === f && c.args.part === p && ("result" in c || "error" in c)), [folder, part]);

test("New Desk is one page: Start Desk starts at once, without waiting for the look, with the safe settings", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { github: 3000 } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await expect(sheet.locator(".nd-prog, .nd-sn, [data-nd-skip], [data-nd-back]")).toHaveCount(0);
  await expect(sheet.locator(".nd-hint")).toHaveText("Cue starts a lead in this folder. Finished work stays on this Mac and nothing goes to GitHub until you tell the lead.");
  await expect(go(sheet)).toHaveText("Start Desk");
  await cue.called("desk_look", { folder: "/work/shop-web", part: "github" });   // the look under way, its answer pending
  await expect(go(sheet)).toBeEnabled();
  await go(sheet).click();
  const started = await cue.called("desk_start", { folder: "/work/shop-web", name: "my-desk" });
  // After landing isn't sent: the Desk keeps its own (on Cue's source, its build and install queue).
  expect(started.args.lands).toEqual({ push: "never" });
  await expect(sheet).toHaveCount(0);
  // Ask me before has the usual ticks; nothing saved after the start.
  // Only for a project never asked: one with a Desk already keeps the answer you gave it (#1311).
  const asked = await cue.called("ask_before_set", { project: started.result.project });
  expect(asked.args.kinds).toContain("main");
  expect(asked.args.unasked).toBe(true);
  await answered(page, "/work/shop-web", "github");
  expect(await cue.calls("desk_lands_set")).toEqual([]);
});

test("a look that finished gives the start its check steps; GitHub stays off and what runs after is the Desk's own", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { wait: { files: 20, github: 20, history: 20, sessions: 20 } });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await page.waitForFunction(() => CueBridge.called("desk_look_rows").some((c) => c.args.folder === "/work/shop-web" && "result" in c));
  await sheet.locator("#nd-name").press("Enter");
  const started = await cue.called("desk_start", { folder: "/work/shop-web" });
  expect(started.args.lands).toMatchObject({ push: "never", check: "command" });
  expect(started.args.lands).not.toHaveProperty("after");
  expect(started.args.lands.check_steps).toContain("npm run build");
  expect(started.args.lands).not.toHaveProperty("after_steps");
  expect(started.args.lands).not.toHaveProperty("how");
  await expect(sheet).toHaveCount(0);
  expect(await cue.calls("desk_lands_set")).toEqual([]);
});

test("a Desk that can't start leaves the sheet ready to start again", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue);
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await cue.override("desk_start", () => { throw "no such folder"; });
  await go(sheet).click();
  await cue.called("desk_start", { folder: "/work/shop-web" });
  await expect(go(sheet)).toBeEnabled();
  await expect(go(sheet)).toHaveText("Start Desk");
  await page.evaluate(() => CueBridge.override("desk_start", null));
  await go(sheet).click();
  await expect(sheet).toHaveCount(0);
});

// #1192: a folder that's gone says so in plain words, and Start Desk waits for another; a look that just couldn't
// read the folder says nothing, and the Desk starts all the same.
test("a folder that's gone says so; any other look that couldn't stays quiet", async ({ page, cue }) => {
  const sheet = await openSheet(page, cue, { fail: { files: "No folder at /work/gone" } });
  await sheet.locator("#nd-folder").fill("/work/gone");
  await expect(sheet.locator(".nd-look-err .nd-lk-hd")).toHaveText("That folder isn't there anymore. Pick another one.");
  await expect(go(sheet)).toBeDisabled();
  await page.evaluate(() => { CueBridge.world.lookFake = { fail: { github: "gh didn't answer in 6 seconds" } }; });
  await sheet.locator("#nd-folder").fill("/work/shop-web");
  await answered(page, "/work/shop-web", "github");
  await expect(sheet.locator(".nd-look-err")).toHaveCount(0);
  await expect(sheet.locator(".nd-hint")).toBeVisible();
  await expect(go(sheet)).toBeEnabled();
  await expect(sheet.locator("[title]")).toHaveCount(0);
});
