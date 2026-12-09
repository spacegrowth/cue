// How long an item has waited on you (#1543, ui/desk/list.js deskWaitedHtml): a quiet "10m", "2h" in the bottom right
// corner of rows waiting on you (a question, or to check), from when each began waiting; other rows show none; no hover text.
import { test, expect, openDesk } from "./cue.mjs";

const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`);
const waited = (page, id) => row(page, id).locator(".dk-waited");

test("rows waiting on you show how long they've waited in their bottom right corner; other rows show none", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const t = await page.evaluate(() => now());
  // d1's question was asked 10 minutes ago; d2 went to check 2 hours ago.
  await cue.change((s, at) => { s.items.find((i) => i.id === "n-focus-ask").created_ms = at - 10 * 60000; }, t);
  await cue.change((st, at) => {
    const i = st.desk.projects.find((x) => x.project === "cue").items.find((x) => x.id === "d2");
    i.finish = { ...(i.finish || {}), step: "checked", at: at - 2 * 3600000 };
  }, t);
  await expect(waited(page, "d1")).toHaveText("10m");
  await expect(waited(page, "d2")).toHaveText("2h");
  // In the row's bottom right corner, quiet: not bold; the number's line has no time in it.
  for (const id of ["d1", "d2"]) {
    const look = await waited(page, id).evaluate((el) => {
      const r = el.getBoundingClientRect(), row = el.closest(".dkn-row").getBoundingClientRect();
      return { right: row.right - r.right, bottom: row.bottom - r.bottom, weight: getComputedStyle(el).fontWeight };
    });
    expect(look.right).toBeGreaterThanOrEqual(0);
    expect(look.right).toBeLessThan(20);
    expect(look.bottom).toBeGreaterThanOrEqual(0);
    expect(look.bottom).toBeLessThan(12);
    expect(look.weight).toBe("400");
    await expect(row(page, id).locator(".dkn-sub .dk-waited")).toHaveCount(0);
  }
  // Just asked: "1m", never seconds.
  await cue.change((s, at) => { s.items.find((i) => i.id === "n-focus-ask").created_ms = at - 5000; }, t);
  await expect(waited(page, "d1")).toHaveText("1m");
  // Rows not waiting on you: no time beside the number.
  const others = page.locator(".dkn-items .dk-it[data-desk-item]").filter({ hasNot: page.locator(".dk-waited") });
  expect(await others.count()).toBeGreaterThan(0);
  await expect(page.locator(".dkn-items .dk-waited")).toHaveCount(2);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});
