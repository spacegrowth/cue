// Every install while it runs (#1161, desk/c.js deskCInstallFloat): one line at the window's bottom right, wherever
// you are, with its step (Building Cue, Installing, Restarting) and its time, read from the same install state as the
// Desk's Waiting to install group; with no item waiting and with one; gone once Cue has restarted. No hover text.
import { test, expect, openDesk } from "./cue.mjs";

const install = (cue, step, began, items = []) => cue.change((st, [step, began, items]) => { st.desk.install = step && { step, tag: "lead-1", at: Date.now(), began, items, project: "cue" }; }, [step, began, items]);
const float = (page) => page.locator("[data-cue-install-float]");
/** Inside the window, at its bottom right. */
async function atCorner(page) {
  const b = await float(page).boundingBox(), v = page.viewportSize();
  expect(b.x + b.width).toBeLessThanOrEqual(v.width);
  expect(b.x + b.width).toBeGreaterThan(v.width - 40);
  expect(b.y + b.height).toBeLessThanOrEqual(v.height);
  expect(b.y + b.height).toBeGreaterThan(v.height - 40);
}

test("an install with no item waiting shows at the bottom right on the Board and the Desk, through each step (#1161)", async ({ page, cue }) => {
  await cue.open("desk");
  await expect(float(page)).toHaveCount(0);
  const began = (await page.evaluate(() => now())) - 3 * 60_000;
  await install(cue, "building", began);
  await expect(float(page)).toHaveText(/^Building Cue\s*·\s*3m/);
  await atCorner(page);
  await page.locator('.switch-view [data-view="board"]').click();
  await expect(float(page)).toHaveText(/^Building Cue/);
  await atCorner(page);
  await page.locator('.switch-view [data-view="desk"]').click();
  await openDesk(page);
  await expect(page.locator(".dkn-b-landing .dkn-gbar")).toHaveCount(0);
  for (const [s, word] of [["installing", "Installing"], ["starting", "Restarting"]]) {
    await install(cue, s, began);
    await expect(float(page)).toHaveText(new RegExp(`^${word}\\s*·\\s*3m`));
  }
  // A click opens its log.
  await float(page).click();
  await expect(page.locator(".cu-sheet")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator("[data-cue-install-float] [title], [data-cue-install-float][title]")).toHaveCount(0);
  // Restarted: gone.
  await cue.change((st) => { st.desk.install = { ...st.desk.install, step: "installed", at: Date.now() }; });
  await expect(float(page)).toHaveCount(0);
});

test("an install with an item waiting: the corner line says what the Waiting to install group says (#1161)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const t = Date.now();
  await cue.change((st, t) => { const d = st.desk.projects.find((x) => x.project === "cue"); Object.assign(d.items.find((i) => i.id === "d3"), { state: "finishing", finish: { step: "queued", commit: "c71e0b4feed", at: t } }); }, t);
  const bar = page.locator(".dkn-b-landing .dkn-gbar");
  await expect(bar.locator("[data-desk-install-now]")).toBeVisible();
  await expect(float(page)).toHaveCount(0);
  // Install now: both say Building Cue at once, before the installer says anything.
  await bar.locator("[data-desk-install-now]").click();
  await expect(bar).toHaveText(/^Building Cue · /);
  await expect(float(page)).toHaveText(/^Building Cue/);
  await atCorner(page);
  const began = (await page.evaluate(() => now())) - 60_000;
  await install(cue, "installing", began, ["d3"]);
  await cue.change((st) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d3").finish, { step: "installing", at: Date.now() }); });
  await expect(bar).toHaveText(/^Installing · 1m/);
  await expect(float(page)).toHaveText(/^Installing\s*·\s*1m/);
  // Off the Desk it stays.
  await page.locator('.switch-view [data-view="board"]').click();
  await expect(float(page)).toHaveText(/^Installing/);
});
