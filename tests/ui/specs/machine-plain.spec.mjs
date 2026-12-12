// The machine a session or item runs on, on Desk list rows and Board cards (#1275): plain words in the line's own size
// and colour with the small computer icon, after a " · " on a Desk row, like "#1266 · cue-1266 · studio": no border,
// fill or pill shape, and no hover text. SHOT_DIR=<folder> saves light and dark pictures of those rows.
import { test, expect, openDesk } from "./cue.mjs";

/** `tag` is plain: no border, fill or rounding, the same font size and colour as `line`, and no hover text. */
async function plain(tag, line) {
  const look = await tag.evaluate((el, l) => {
    const cs = getComputedStyle(el), ls = getComputedStyle(l);
    return { border: parseFloat(cs.borderTopWidth) || 0, radius: parseFloat(cs.borderTopLeftRadius) || 0, bg: cs.backgroundColor, pad: parseFloat(cs.paddingLeft) || 0,
      size: cs.fontSize, lineSize: ls.fontSize, color: cs.color, lineColor: ls.color, title: el.closest("[title]") ? 1 : 0 };
  }, await line.elementHandle());
  expect(look.border).toBe(0);
  expect(look.radius).toBe(0);
  expect(look.pad).toBe(0);
  expect(look.bg).toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
  expect(look.size).toBe(look.lineSize);
  expect(look.color).toBe(look.lineColor);
  expect(look.title).toBe(0);
}

async function shots(page, el, name) {
  if (!process.env.SHOT_DIR) return;
  for (const c of ["light", "dark"]) { await page.emulateMedia({ colorScheme: c }); await el.screenshot({ path: `${process.env.SHOT_DIR}/${name}-${c}.png` }); }
  await page.emulateMedia({ colorScheme: "light" });
}

test("Desk list rows name an item's machine as plain words after a dot, in every section", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const its = st.desk.projects.find((d) => d.project === "cue").items, it = (id) => its.find((i) => i.id === id);
    it("d3").machine = "studio";
    it("d4").machine = "studio";
  });
  await openDesk(page);
  // A Working row says it on a line of its own under the number line (#1639), in that line's size and colour.
  const row = page.locator('.dkn-card .dkn-row[data-desk-item="d3"]'), sub = row.locator(".dkn-sub"), where = row.locator(".dkn-where");
  await expect(sub).toHaveText("#d3 · web-lead → search-centre");
  await expect(where).toHaveText("studio");
  await plain(where.locator(".mach"), sub);
  const nx = page.locator('[data-dkn-drawer="next"] .dkn-nx[data-desk-item="d4"] .dkn-a2');
  await expect(nx.locator(".mach")).toHaveText("studio");
  await expect(nx.locator(".mach-dot")).toHaveText("·");
  await plain(nx.locator(".mach"), nx);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
  await shots(page, row, "machine-plain-desk-row");
  await shots(page, page.locator('[data-dkn-drawer="next"] .dkn-nx[data-desk-item="d4"]'), "machine-plain-desk-next");
});

// A card's top line spaces its parts with its gap and no dots: a dot would hang after the name when the machine wraps under it.
test("a Board card names its machine as plain words by the session's name", async ({ page, cue }) => {
  await cue.open("board-waiting");
  const top = page.locator('.nrow[data-big="n2"] .nrow-top');
  const tag = top.locator(".mach");
  await expect(tag).toHaveText("build-box");
  await expect(top).not.toContainText("·");
  await plain(tag, top);
  await shots(page, page.locator('.nrow[data-big="n2"]'), "machine-plain-board-card");
});
