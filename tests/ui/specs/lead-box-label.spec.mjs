// #1789 (option C on #1786), restyled by #1898 (option C on #1897): the Desk lead's own message box says who it goes to.
// "TO THE DESK LEAD · name" is a solid accent band that is the box's top edge, and a 2px accent border runs down both
// sides and along the bottom, on the Desk's lead chat in the main window and on its tab in the notch, light and dark. Every other box keeps its 1px line and no such line: an item's box on
// the Desk, a Board session's box, and a crew lead's chat in the notch. Screenshots of the lead's chat in both windows,
// compared with their baselines (shots.mjs).
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";
import { PNG } from "pngjs";

const SCREEN = { width: 1512, height: 982 };
const NOTCH = { width: 560 + 2 * 14, height: Math.round(SCREEN.height * 0.5) };

/** The box's border: the widths of its inset edges (left, right, bottom, top) and whether each is in the accent. */
const ring = (field) => field.evaluate((el) => {
  const cs = getComputedStyle(el), probe = document.createElement("i");
  probe.style.color = "var(--accent)";
  el.appendChild(probe);
  const accent = getComputedStyle(probe).color;
  probe.remove();
  const edges = { left: 0, right: 0, bottom: 0, top: 0 };
  let allAccent = true;
  for (const m of cs.boxShadow.matchAll(/(rgba?\([^)]*\)) (-?[\d.]+)px (-?[\d.]+)px 0px 0px inset/g)) {
    const [, colour, x, y] = m, dx = Number(x), dy = Number(y);
    if (colour !== accent) allAccent = false;
    if (dx > 0) edges.left = dx; else if (dx < 0) edges.right = -dx;
    else if (dy < 0) edges.bottom = -dy; else if (dy > 0) edges.top = dy;
  }
  // An even ring all round (a plain box's 1px line): its spread.
  const even = /0px 0px 0px ([\d.]+)px inset/.exec(cs.boxShadow);
  return { ...edges, even: even ? Number(even[1]) : 0, accent: allAccent && !even, shadow: cs.boxShadow };
});

/** #1898: the line is a solid accent band that is the box's top edge: it meets the box with no gap, spans its width,
 *  and the box's 2px accent border runs down both sides and along the bottom, with none along the top. */
async function expectJoined(field) {
  const at = await field.evaluate((f) => {
    const el = f.parentElement.querySelector(":scope > .field-lead"), l = el.getBoundingClientRect(), r = f.getBoundingClientRect();
    const probe = document.createElement("i");
    probe.style.color = "var(--accent)";
    f.appendChild(probe);
    const accent = getComputedStyle(probe).color;
    probe.remove();
    return { gap: r.top - l.bottom, left: l.left - r.left, right: l.right - r.right, fill: getComputedStyle(el).backgroundColor === accent };
  });
  expect(Math.abs(at.gap), JSON.stringify(at)).toBeLessThan(0.5);
  expect(Math.abs(at.left), JSON.stringify(at)).toBeLessThan(0.5);
  expect(Math.abs(at.right), JSON.stringify(at)).toBeLessThan(0.5);
  expect(at.fill, "the band is filled with the accent").toBe(true);
  const b = await ring(field);
  expect([b.left, b.right, b.bottom, b.top], b.shadow).toEqual([2, 2, 2, 0]);
  expect(b.accent, b.shadow).toBe(true);
}

/** #1812, kept for #1898: the words sit centred in the band. Read from its drawn pixels (the ink, not the line box, whose
 *  leading isn't even): the space over the ink and under it within 1px, and the icon's, the capitals' and the name's
 *  centres within 1px of each other. Run at 2x (a Retina screen), so half pixels count. */
async function expectCentred(page, field) {
  const box = await field.evaluate((f) => {
    const l = f.parentElement.querySelector(":scope > .field-lead"), lr = l.getBoundingClientRect();
    const span = (e) => { const r = e.getBoundingClientRect(); return [r.left, r.right]; };
    return { top: lr.top, bottom: lr.bottom, left: lr.left, width: lr.width,
      icon: span(l.querySelector("svg")), name: span(l.querySelector(":scope > span")) };
  });
  const png = PNG.sync.read(await page.screenshot({ clip: { x: box.left, y: box.top, width: box.width, height: box.bottom - box.top }, scale: "device" }));
  const s = png.width / box.width, px = (x, y) => png.data.subarray((y * png.width + x) * 4, (y * png.width + x) * 4 + 3);
  // The band's own fill, from just right of the name (the headset sits at the far end).
  const bg = px(Math.round((box.name[1] + 4 - box.left) * s), png.height >> 1);
  /** Top, bottom and centre (CSS px from the band's top) of what's drawn between x0 and x1. */
  const ink = (x0, x1) => {
    let top = null, bot = null;
    for (let y = 0; y < png.height; y++) for (let x = Math.max(0, Math.round((x0 - box.left) * s)); x < Math.min(png.width, Math.round((x1 - box.left) * s)); x++) {
      const p = px(x, y);
      if (Math.abs(p[0] - bg[0]) + Math.abs(p[1] - bg[1]) + Math.abs(p[2] - bg[2]) > 60) { if (top == null) top = y; bot = y; }
    }
    return { top: top / s, bottom: (bot + 1) / s, centre: (top + bot + 1) / 2 / s };
  };
  // The words and icon only: from the band's left padding to the end of the name.
  const all = ink(box.icon[0], box.name[1]);
  const at = { over: all.top, under: box.bottom - box.top - all.bottom };
  expect(Math.abs(at.over - at.under), JSON.stringify(at)).toBeLessThanOrEqual(1);
  const c = [ink(...box.icon).centre, ink(box.icon[1] + 1, box.name[0] - 14).centre, ink(box.name[0] + 12, box.name[1]).centre];
  expect(Math.max(...c) - Math.min(...c), JSON.stringify(c)).toBeLessThanOrEqual(1);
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
    await expectJoined(field);
    // The box starts with the quick phrases.
    const quick = await field.evaluate((f) => {
      const q = f.querySelector(".quick");
      return q ? q.getBoundingClientRect().top - f.getBoundingClientRect().top : null;
    });
    expect(quick).not.toBeNull();
    expect(quick).toBeLessThan(12);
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
  expect(b.even, b.shadow).toBe(1);
  expect(b.accent, b.shadow).toBe(false);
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
    await expectJoined(field);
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

// #1812: "This text is actually not centered." The line sat 12px under the band's top and 5px over the box.
test.describe("the words are centred in the band on the lead's box (2x)", () => {
  test.use({ deviceScaleFactor: 2 });
  for (const scheme of ["light", "dark"]) {
    test(`main window (${scheme})`, async ({ page, cue }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize({ width: 1440, height: 900 });
      await cue.open("desk", { frozen: true });
      await openDesk(page);
      await settle(page);
      await expectCentred(page, page.locator('.dk-right [data-desk-page="dispatcher"] .foot .field'));
    });
    test(`notch (${scheme})`, async ({ cue, page }) => {
      await page.emulateMedia({ colorScheme: scheme });
      await page.setViewportSize(NOTCH);
      await page.addInitScript((h) => Object.defineProperty(Screen.prototype, "height", { get: () => h }), SCREEN.height);
      await cue.openMini("desk", "notch", { frozen: true });
      await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
      await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
      await page.waitForTimeout(300);
      await settle(page);
      await expectCentred(page, page.locator(".m-chat .foot .field"));
    });
  }
});
