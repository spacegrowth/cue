// Each Desk and project has its own dot (#1122, core/colors.js nameDot): picked from its name, the same every time,
// beside its name in the Projects picker, the Desks menu and the Board's Desks drawer. Pins across Projects and
// Desks: three at most in all.
import { test, expect, openDesk } from "./cue.mjs";

const dotOf = (loc) => loc.locator(".name-dot").first().evaluate((e) => e.style.getPropertyValue("--d"));

test("the Projects picker: a dot beside each project, the same after a reload", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.locator('[data-pj="toggle"]').click();
  const rows = page.locator('.pj-pop .pj-row[data-pj="pick"]:not([data-project=""])');
  expect(await rows.count()).toBeGreaterThan(1);
  for (const r of await rows.all()) await expect(r.locator(".name-dot")).toHaveCount(1);
  await expect(page.locator('.pj-pop [data-project=""] .name-dot')).toHaveCount(0);
  const before = await rows.evaluateAll((els) => els.map((e) => [e.dataset.project, e.querySelector(".name-dot").style.getPropertyValue("--d")]));
  expect(before.every(([, d]) => /^var\(--pcp\d\)$/.test(d))).toBe(true);
  await page.reload();
  await page.locator('[data-pj="toggle"]').click();
  const after = await rows.evaluateAll((els) => els.map((e) => [e.dataset.project, e.querySelector(".name-dot").style.getPropertyValue("--d")]));
  expect(after).toEqual(before);
});

test("a fourth pin across Projects and Desks says to unpin one first", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.locator('[data-pj="toggle"]').click();
  const projects = await page.locator('.pj-pop [data-pjpin]').evaluateAll((els) => els.map((e) => e.dataset.pjpin));
  expect(projects.length).toBeGreaterThan(3);
  for (const p of projects.slice(0, 3)) await page.locator(`.pj-pop [data-pjpin="${p}"]`).click();
  await expect(page.locator(`.pj-pop [data-pjpin="${projects[2]}"]`)).toHaveAttribute("aria-pressed", "true");
  await page.locator(`.pj-pop [data-pjpin="${projects[3]}"]`).click();
  await expect(page.locator(".toast")).toContainText("3 pins at most across Projects and Desks: unpin one first");
  await expect(page.locator(`.pj-pop [data-pjpin="${projects[3]}"]`)).toHaveAttribute("aria-pressed", "false");
});

test("the Desks menu and the Board's Desks drawer: each Desk's dot, the same in both; Desk pins count with project pins", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => { ((st.settings ||= {}).project ||= {}).pins = ["website", "cue"]; });
  await openDesk(page);
  // Two projects pinned: one Desk chip until you pin more, and a second Desk pin is a fourth pin.
  await expect(page.locator(".top .hv-chip[data-hv-desk]")).toHaveCount(1);
  await page.locator('.top [data-hv-menu="desks"]').click();
  const rows = page.locator(".top .hv-menu .hv-row[data-hv-desk]");
  for (const r of await rows.all()) await expect(r.locator(".name-dot")).toHaveCount(1);
  const unpinned = page.locator('.top .hv-menu [data-hv-pin][aria-pressed="false"]').first();
  await unpinned.click();
  await expect(page.locator(".toast")).toContainText("3 pins at most across Projects and Desks");
  const menuDot = await dotOf(page.locator('.top .hv-menu .hv-row[data-hv-desk="cue"]'));
  expect(menuDot).toMatch(/^var\(--pcp\d\)$/);
  // The Board's Desks drawer: the same swatch, in its lighter tone for the window's ground.
  await page.locator('.switch-view [data-view="board"]').click();
  const fold = page.locator('[data-fold="desks"]');
  if ((await fold.getAttribute("aria-expanded")) !== "true") await fold.click();
  const line = page.locator('.dkw-line[data-desk-hand="cue"]');
  await expect(line.locator(".name-dot")).toHaveCount(1);
  expect(await dotOf(line)).toBe(menuDot.replace("--pcp", "--pcb"));
});
