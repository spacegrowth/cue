// A session's ⋯ menu stays a comfortable height (#1481): a session in a project with several Desks gets an Add to /
// Remove from line for each, which made the menu run the window's full height. It stays within about 60% of the
// window, shows its own scrollbar, and its last choice (Delete…) can be scrolled to. Laptop and the smallest window.
import { test, expect } from "./cue.mjs";

const SIZES = [{ width: 1440, height: 900 }, { width: 900, height: 600 }];

for (const size of SIZES) {
  test(`⋯ on a session on several Desks stays inside the window and scrolls to its last choice (${size.width}×${size.height})`, async ({ cue, page }) => {
    await page.setViewportSize(size);
    await cue.open("board-waiting");
    await page.locator('.nrow[data-big="n1"]').click();
    await cue.change((st) => {
      const desk = (project, name, members = []) => ({ project, workspace_project: "agent-relay", name, members, items: [], lead: null });
      st.desk = { ...(st.desk || {}), projects: ["one", "two", "three", "four", "five"].map((n, i) => desk(`desk-${n}`, `desk-${n}`, i === 0 ? ["relay"] : [])) };
    });
    await page.locator('.active-pane [data-more="relay"]').click();
    const menu = page.locator(".active-pane .more-menu");
    // Since #1869 the Desks are one row, opening their own pop-up: the menu no longer grows with them.
    await expect(menu.locator("[data-desk-member-set]")).toHaveCount(0);
    await expect(menu.locator('[data-desk-join="relay"]')).toHaveText("On desk-one");

    const box = await menu.boundingBox();
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(size.height);
    expect(box.height).toBeLessThanOrEqual(size.height * 0.6 + 1);
    // More than fits: it scrolls, with a scrollbar you can see. Headless Chromium never draws scrollbars, so this reads
    // the styles: the window's "no scrollbars" is undone for this menu, and its scrollbar has a width and a thumb.
    const m = await menu.evaluate((e) => {
      const rules = [...document.styleSheets].flatMap((s) => { try { return [...s.cssRules]; } catch { return []; } });
      const rule = (sel) => rules.find((r) => r.selectorText === sel)?.style;
      return { sh: e.scrollHeight, ch: e.clientHeight, oy: getComputedStyle(e).overflowY, sw: getComputedStyle(e).scrollbarWidth,
        bar: rule(".more-menu::-webkit-scrollbar"), thumb: rule(".more-menu::-webkit-scrollbar-thumb")?.background || "" };
    });
    expect(m.sh).toBeGreaterThan(m.ch);
    expect(m.oy).toBe("auto");
    expect(m.sw).toBe("auto");
    expect(m.bar.display).toBe("block");
    expect(parseFloat(m.bar.width)).toBeGreaterThan(0);
    expect(m.thumb).not.toBe("");

    // The last choice can be scrolled to and is then fully inside the menu.
    const last = menu.locator("[data-delete-ask]");
    await last.scrollIntoViewIfNeeded();
    const lb = await last.boundingBox(), mb = await menu.boundingBox();
    expect(lb.y).toBeGreaterThanOrEqual(mb.y - 1);
    expect(lb.y + lb.height).toBeLessThanOrEqual(mb.y + mb.height + 1);
    await expect(last).toBeVisible();
  });
}
