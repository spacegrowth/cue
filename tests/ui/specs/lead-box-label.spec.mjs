// #1789 (option C on #1786): the Desk lead's own message box says who it goes to. A small "TO THE DESK LEAD · name"
// line just above the box's top edge (outside it, in the band behind it), in the accent, and a 1.5px accent border, on the Desk's lead chat in the main window
// and on its tab in the notch, light and dark. Every other box keeps its 1px line and no such line: an item's box on
// the Desk, a Board session's box, and a crew lead's chat in the notch. Screenshots of the lead's chat in both windows,
// compared with their baselines (shots.mjs).
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

const SCREEN = { width: 1512, height: 982 };
const NOTCH = { width: 560 + 2 * 14, height: Math.round(SCREEN.height * 0.5) };

/** The box's border: its inset ring's width and colour, and the accent it should be in. */
const ring = (field) => field.evaluate((el) => {
  const cs = getComputedStyle(el), m = /inset 0px 0px 0px ([\d.]+)px/.exec(cs.boxShadow) || /([\d.]+)px inset/.exec(cs.boxShadow);
  const probe = document.createElement("i");
  probe.style.color = "var(--accent)";
  el.appendChild(probe);
  const accent = getComputedStyle(probe).color;
  probe.remove();
  return { width: m ? Number(m[1]) : 0, accent: cs.boxShadow.includes(accent), shadow: cs.boxShadow };
});

/** The line sits just above the box's top edge, outside its border, left-aligned with the box. */
async function expectAbove(field) {
  const at = await field.evaluate((f) => {
    const l = f.parentElement.querySelector(":scope > .field-lead").getBoundingClientRect(), r = f.getBoundingClientRect();
    return { gap: r.top - l.bottom, left: l.left - r.left };
  });
  expect(at.gap).toBeGreaterThanOrEqual(0);
  expect(at.gap).toBeLessThan(10);
  expect(Math.abs(at.left)).toBeLessThan(2);
}

/** Settled for a screenshot: no focus, fonts in, two frames drawn. */
const settle = (page) => page.evaluate(() => { document.activeElement?.blur(); return document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))); });

async function shot(page, locator, name) {
  await page.mouse.move(0, 0);
  await settle(page);
  const r = compareShot(name, await locator.screenshot({ animations: "disabled", caret: "hide" }));
  expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
  expect(r.differ, `${name}: pixels that differ from tests/ui/baseline/${name}.png (see tests/ui/shots/${name}.diff.png)`).toBe(0);
}

for (const scheme of ["light", "dark"]) {
  test(`main window: the Desk lead's box says "To the Desk lead" with its name, in an accent border (${scheme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1440, height: 900 });
    await cue.open("desk", { frozen: true });
    await openDesk(page);
    const pageEl = page.locator('.dk-right [data-desk-page="dispatcher"]');
    const field = pageEl.locator(".foot .field");
    await expect(field).toHaveClass(/\bto-lead\b/);
    await expect(field.locator(".field-lead")).toHaveCount(0);
    const line = pageEl.locator(".foot .composer > .field-lead");
    await expect(line).toHaveCount(1);
    const name = await page.evaluate(() => deskLeadName(state.desk.projects.find((p) => p.project === "cue")));
    expect(name).not.toBe("");
    await expect(line).toHaveText(`To the Desk lead· ${name}`);
    await expectAbove(field);
    // The box starts with the quick phrases.
    const quick = await field.evaluate((f) => {
      const q = f.querySelector(".quick");
      return q ? q.getBoundingClientRect().top - f.getBoundingClientRect().top : null;
    });
    expect(quick).not.toBeNull();
    expect(quick).toBeLessThan(12);
    const b = await ring(field);
    expect(b.width, b.shadow).toBe(1.5);
    expect(b.accent, b.shadow).toBe(true);
    // Typing into it keeps the border the accent's.
    await field.locator("textarea").focus();
    expect((await ring(field)).accent).toBe(true);
    await shot(page, pageEl, `lead-box-main-${scheme}`);
  });
}

test("main window: an item's box on the Desk keeps its plain look", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // An item's chat: its box goes to the lead about the item, or to its holder; either way, not the lead's own.
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect(page.locator('.dk-right [data-desk-page="dispatcher"]')).toHaveCount(0);
  const item = page.locator(".dk-right .foot .field").first();
  await expect(item).toHaveCount(1);
  await expect(item).not.toHaveClass(/\bto-lead\b/);
  await expect(item.locator(".field-lead")).toHaveCount(0);
  const b = await ring(item);
  expect(b.width).toBe(1);
});

test("main window: a Board session's box keeps its plain look", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n4"]').click();
  await expect(page.locator(".active-pane .foot .field, .active-pane .act-card").first()).toBeVisible();
  await expect(page.locator(".field-lead")).toHaveCount(0);
  await expect(page.locator(".field.to-lead")).toHaveCount(0);
});

for (const scheme of ["light", "dark"]) {
  test(`notch: the Desk lead's tab shows the same line and border (${scheme})`, async ({ cue, page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize(NOTCH);
    await page.addInitScript((h) => Object.defineProperty(Screen.prototype, "height", { get: () => h }), SCREEN.height);
    await cue.openMini("desk", "notch", { frozen: true });
    await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
    await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
    const field = page.locator(".m-chat .foot .field");
    await expect(field).toHaveClass(/\bto-lead\b/);
    const name = await page.evaluate(() => deskLeadNameOf("lead"));
    await expect(page.locator(".m-chat .foot .composer > .field-lead")).toHaveText(`To the Desk lead· ${name}`);
    await expectAbove(field);
    const b = await ring(field);
    expect(b.width, b.shadow).toBe(1.5);
    expect(b.accent, b.shadow).toBe(true);
    await page.waitForTimeout(300);
    await shot(page, page.locator("body"), `lead-box-notch-${scheme}`);
  });
}

test("notch: a crew lead that runs no Desk keeps the plain box", async ({ cue, page }) => {
  await page.setViewportSize(NOTCH);
  await cue.openMini("world-team", "notch");
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
  await expect(page.locator('.m-chat textarea[data-text="s:lead"]')).toHaveCount(1);
  await expect(page.locator(".m-chat .field-lead")).toHaveCount(0);
  await expect(page.locator(".m-chat .field.to-lead")).toHaveCount(0);
});
