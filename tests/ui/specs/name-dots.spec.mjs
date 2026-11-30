// Each Desk and project has its own dot (#1122, core/colors.js nameDot): the same every time, a different color for each
// in its list while there are colors enough, before its name in the Projects picker and its pinned chips, the Desks menu,
// its pinned chips and the Board's Desks drawer. Three pinned at most, Desks and projects each.
import { test, expect, openDesk } from "./cue.mjs";

const dotsOf = (rows, key) => rows.evaluateAll((els, key) => els.map((e) => [e.dataset[key], e.querySelector(".name-dot")?.style.getPropertyValue("--d")]), key);

test("the Projects picker and pinned projects: a dot before each name, different colors, the same after a reload", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.locator('[data-pj="toggle"]').click();
  const rows = page.locator('.pj-pop .pj-row[data-pj="pick"]:not([data-project=""])');
  await expect(page.locator('.pj-pop [data-project=""] .name-dot')).toHaveCount(0);
  const before = await dotsOf(rows, "project");
  expect(before.length).toBeGreaterThan(1);
  expect(before.every(([, d]) => /^var\(--pcp\d\)$/.test(d))).toBe(true);
  // Eight colors: the first eight names (in order) all differ.
  const first8 = [...before].sort(([a], [b]) => (a < b ? -1 : 1)).slice(0, 8).map(([, d]) => d);
  expect(new Set(first8).size).toBe(Math.min(8, before.length));
  // Pinned: the chip has the same dot before its name.
  const [p, d] = before[0];
  await page.locator(`.pj-pop [data-pjpin="${p}"]`).click();
  const chip = page.locator(`.top .pj-pinned [data-project="${p}"]`);
  await expect(chip.locator(".name-dot")).toHaveCount(1);
  expect(await chip.locator(".name-dot").evaluate((e) => e.style.getPropertyValue("--d"))).toBe(d);
  await page.reload();
  await page.locator('[data-pj="toggle"]').click();
  expect(await dotsOf(rows, "project")).toEqual(before);
});

test("a fourth pinned project says to unpin one first", async ({ cue, page }) => {
  await cue.open("many-sessions");
  await page.locator('[data-pj="toggle"]').click();
  const projects = await page.locator(".pj-pop [data-pjpin]").evaluateAll((els) => els.map((e) => e.dataset.pjpin));
  expect(projects.length).toBeGreaterThan(3);
  for (const p of projects.slice(0, 3)) await page.locator(`.pj-pop [data-pjpin="${p}"]`).click();
  await expect(page.locator(`.pj-pop [data-pjpin="${projects[2]}"]`)).toHaveAttribute("aria-pressed", "true");
  await page.locator(`.pj-pop [data-pjpin="${projects[3]}"]`).click();
  await expect(page.locator(".toast")).toContainText("3 pinned at most: unpin one first");
  await expect(page.locator(`.pj-pop [data-pjpin="${projects[3]}"]`)).toHaveAttribute("aria-pressed", "false");
});

test("Desks: each its own dot in the menu, on its chip and in the Board's Desks drawer, the same color in each; project pins don't count against Desk pins", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => { ((st.settings ||= {}).project ||= {}).pins = ["website", "cue", "other"]; });
  await openDesk(page);
  await expect(page.locator(".top .hv-chip[data-hv-desk]")).toHaveCount(2);
  await page.locator('.top [data-hv-menu="desks"]').click();
  const rows = page.locator(".top .hv-menu .hv-row[data-hv-desk]");
  const menu = await dotsOf(rows, "hvDesk");
  expect(menu.length).toBeGreaterThan(1);
  expect(new Set(menu.map(([, d]) => d)).size).toBe(menu.length);
  const cueDot = menu.find(([p]) => p === "cue")[1];
  expect(await page.locator('.top .hv-chip[data-hv-desk="cue"] .name-dot').evaluate((e) => e.style.getPropertyValue("--d"))).toBe(cueDot);
  await page.keyboard.press("Escape");
  await page.locator('.switch-view [data-view="board"]').click();
  const fold = page.locator('[data-fold="desks"]');
  if ((await fold.getAttribute("aria-expanded")) !== "true") await fold.click();
  const line = page.locator('.dkw-line[data-desk-hand="cue"] .name-dot');
  await expect(line).toHaveCount(1);
  expect(await line.evaluate((e) => e.style.getPropertyValue("--d"))).toBe(cueDot);
});
