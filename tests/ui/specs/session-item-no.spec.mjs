// A session the Desk started for an item (#1722) is named from the item's title and shows the item's number, small,
// beside that name: in the Sessions tab's tiles, the live list and the session's own header; on the Desk's session
// rows, once, leading the line under the name (#1724).
// The Sessions search finds it by the number, "1413" or "#1413".
import { test, expect, openDesk } from "./cue.mjs";

const named = (cue) => cue.change((st) => {
  Object.assign(st.sessions.find((s) => s.session_id === "host"), { name: "Pi MCP servers", item_no: "1413" });
});

test("the Sessions tab and the live list show #1413 beside its name, and search finds it by the number", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1400, height: 1000 });
  await cue.open("desk");
  await named(cue);
  await page.evaluate(() => { view = "sessions"; renderMain(); });
  const tile = page.locator('.sx-tiles .sx-item[data-sid="host"] .sx-iline');
  await expect(tile.locator(".sx-name")).toHaveText("Pi MCP servers");
  await expect(tile.locator(".item-no")).toHaveText("#1413");
  // One without an item shows none.
  await expect(page.locator('.sx-item[data-sid="site"] .item-no')).toHaveCount(0);
  for (const q of ["1413", "#1413"]) {
    await page.locator('[data-text="find-sessions"]').fill(q);
    await expect(page.locator('.sx-tiles .sx-item[data-sid="host"]')).toHaveCount(1);
    await expect(page.locator('.sx-tiles .sx-item[data-sid="site"]')).toHaveCount(0);
  }
  await page.locator('[data-text="find-sessions"]').fill("");
  // The live list (⌘K): its row the same, and its search too.
  await page.evaluate(() => { view = "board"; lvToggle({ spot: true }); });
  const row = page.locator('.lv-row[data-sid="host"]');
  await expect(row.locator(".lv-name")).toHaveText("Pi MCP servers");
  await expect(row.locator(".item-no")).toHaveText("#1413");
  await page.locator('[data-text="find-live"]').fill("#1413");
  await expect(row).toHaveCount(1);
  await expect(page.locator('.lv-row[data-sid="site"]')).toHaveCount(0);
});

// On the Desk's session row (#1724, pick B of #1723) the number is said once, leading the line under the name, not
// beside it; with no item held it's the one the Desk started the session for.
test("on the Desk its session row shows #1413 once, under its name, and its page's header beside its name", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  await named(cue);
  await cue.change((st) => { st.desk.projects.find((d) => d.project === "cue").items.find((i) => i.id === "d5").holder = null; });
  const ss = page.locator('.dkn-ss[data-desk-chat-of="host"]'), row = ss.locator(".dkn-n");
  await expect(row.locator(".dkn-nm")).toHaveText("Pi MCP servers");
  await expect(ss.locator(".dkn-s")).toHaveText(/^#1413 · \S/);
  await expect(ss.locator(".item-no")).toHaveCount(0);
  await expect(ss).toContainText("#1413", { useInnerText: true });
  expect((await ss.innerText()).split("#1413").length - 1).toBe(1);
  await ss.click();
  const head = page.locator(".dkh .dkh-t").first();
  await expect(head.locator(".dkh-n")).toHaveText("Pi MCP servers");
  await expect(head.locator(".item-no")).toHaveText("#1413");
});
