// What the Items card's Cards view (#666) tested, on the one layout left since #748 (desk/c.js): one view, no List |
// Cards switch; its own Strip | Line switch two buttons side by side, the picked one filled, flipping both ways at
// once and kept across a reload (gone in desk-live, 5ba37d4889: Strip is the one view); the items with sessions in the white card, Up next and Done today side by side on
// the green with each one's line, the calls while away when Away is on; a row opens its item lit in place, back
// returns to the lead's chat; narrow, Up next and Done today stack.
import { test, expect, openDesk, deskPick } from "./cue.mjs";
import { backToLead } from "./desk.mjs";

const items = (page) => page.locator(".dkn-items");
const card = (page) => items(page).locator(".dkn-card");
const box = (page, k) => items(page).locator(`[data-dkn-drawer="${k}"]`);
/** The Desk shown again after a reload. */
const reopen = async (page) => {
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await deskPick(page, "cue");
  await card(page).waitFor();
};

// Strip is the one progress view since desk-live (5ba37d4889 "Strip is the one progress view; the Strip · Line switch
// is gone"): what the two tests of the Strip | Line switch checked is now that there is none, and Strip stays.
test("no List | Cards switch and no Strip | Line switch: Strip on every row, kept across a reload", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await expect(page.locator("[data-desk-cards-view], .dkc-sw, .dkc-card")).toHaveCount(0);
  await expect(card(page).locator("[data-desk-c-line], .dkn-lsw")).toHaveCount(0);
  await expect(card(page).locator(".dkn-row .dkn-ks").first()).toBeVisible();
  await expect(card(page).locator(".dkn-row .dkn-tline")).toHaveCount(0);
  await reopen(page);
  await expect(card(page).locator("[data-desk-c-line], .dkn-lsw")).toHaveCount(0);
  await expect(card(page).locator(".dkn-row .dkn-ks").first()).toBeVisible();
  await expect(card(page).locator(".dkn-row .dkn-tline")).toHaveCount(0);
});

test("with no switch, the card's head over the rows reads Item and now, and Progress, and every row has its strip", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await expect(card(page).locator(".dkn-th > span")).toHaveText(["Item and now", "Progress", "", ""]);   // the ✓ its own column (4c16416df0, #915)
  const rows = card(page).locator(".dkn-row[data-desk-item]");
  const n = await rows.count();
  expect(n).toBeGreaterThan(0);
  await expect(card(page).locator(".dkn-row[data-desk-item] .dkn-pl .dkn-ks")).toHaveCount(n);
});

test("the items with sessions in the card; Up next, Done today and the calls while away beside it, side by side", async ({ page, cue }) => {
  await page.setViewportSize({ width: 2600, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  // #d1 asks, #d2 is ready to check, #d3 and #d5 are at work; #d4 waits on #d3 and #d6 couldn't be given out; #d7–#d9
  // done today.
  expect((await card(page).locator(".dkn-row[data-desk-item]").evaluateAll((els) => els.map((e) => e.dataset.deskItem))).sort()).toEqual(["d1", "d2", "d3", "d5"]);
  const d5 = card(page).locator('.dkn-row[data-desk-item="d5"]');
  await expect(d5.locator(".dkn-sub")).toContainText("#d5");
  await expect(d5.locator(".dkn-sub .dkn-k")).toHaveAttribute("aria-label", "bug");
  await expect(d5.locator(".dkn-sub")).toContainText("host-lead");
  await expect(d5.locator(".dkn-ks .dkn-kp")).toHaveCount(6);
  await expect(d5.locator(".dkn-ks")).toHaveAttribute("aria-label", /^Step \d of 6, /);
  await expect(box(page, "next").locator(".dkn-dh")).toHaveText(/^▾UP NEXT 2/);
  await expect(box(page, "next").locator('[data-desk-item="d4"] .dkn-a2 > span:last-child')).toHaveText("After #d3");
  await expect(box(page, "next").locator('[data-desk-item="d6"] .dkn-a2 > span:last-child')).toHaveText("Couldn't give it out · No session in this project could take it.");
  await expect(box(page, "done").locator(".dkn-dh")).toHaveText(/^▾DONE TODAY 3$/);
  // Each done one says when it landed, by the app's clock.
  const first = box(page, "done").locator(".dkn-nx").first();
  const id = await first.getAttribute("data-desk-item");
  const at = await page.evaluate((id) => { const i = deskItem("cue", id); return clockAt(deskMs(i.done_at || i.updated)); }, id);
  await expect(first.locator(".dkn-a2 > span:last-child")).toHaveText(new RegExp(`(^|· )landed ${at.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}$`));
  // No calls in the card, Away on or off: since 9ae58da29f (#863) they come back in the lead's chat once Away goes off.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const since = Math.min(...d.decisions.filter((c) => c.call).map((c) => c.at)) * 1000 - 1000;
    d.away = { on: true, active: true, ended: "", since, until: since + 9 * 3600000, budget: 10, spent: 1 };
  });
  await expect(page.locator(".dk-items .dk-aw-sw")).toHaveAttribute("aria-pressed", "true");
  await expect(card(page).locator('[data-desk2b-group="away"], .dk-aw-calls')).toHaveCount(0);
  // Up next and Done today side by side, under the card.
  const [c, nx, dn] = await Promise.all([card(page).boundingBox(), box(page, "next").boundingBox(), box(page, "done").boundingBox()]);
  expect(nx.y).toBeGreaterThan(c.y + c.height - 1);
  expect(dn.x).toBeGreaterThan(nx.x + nx.width - 1);
  expect(Math.abs(dn.y - nx.y)).toBeLessThan(2);
});

test("a row opens its item, lit in place, and back goes to the lead's chat", async ({ page, cue }) => {
  await page.setViewportSize({ width: 2600, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  const row = card(page).locator('.dkn-row[data-desk-item="d3"]');
  const before = await row.boundingBox();
  await row.locator(".dkn-tt").click();
  const sp = page.locator(".dk-c > .dk-right .dkn-sp");
  await expect(sp.locator(".dkh-k")).toHaveText("Feature #d3");   // the one header (a1c241a979, #865)
  // In the middle, left of Items, which stays where it is; the row lit in the same place.
  expect((await sp.boundingBox()).x).toBeLessThan((await items(page).boundingBox()).x);
  await expect(row).toHaveClass(/\bon\b/);
  // Lit in the same place and size: its sentence is always under its title (#896), so nothing opens under it.
  const after = await row.boundingBox();
  expect(after).toEqual(before);
  // A row in Up next opens its item too.
  await box(page, "next").locator('[data-desk-item="d4"]').click();
  await expect(page.locator(".dk-c > .dk-right .dkn-sp .dkh-k")).toHaveText("Bug #d4");
  await expect(box(page, "next").locator('[data-desk-item="d4"]')).toHaveClass(/\bon\b/);
  await expect(row).not.toHaveClass(/\bon\b/);
  await backToLead(page);
  await expect(page.locator(".dk-c > .dk-right .dkn-sp")).toHaveCount(0);
  await expect(page.locator(".dk-c > .dk2b-chat")).toBeVisible();
  await expect(items(page).locator(".dkn-row.on, .dkn-nx.on")).toHaveCount(0);
});

test("narrow, Up next and Done today stack into one column", async ({ page, cue }) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await cue.open("desk");
  await openDesk(page);
  expect(await items(page).evaluate((el) => el.getBoundingClientRect().width)).toBeLessThanOrEqual(460);
  const [n, d] = await Promise.all([box(page, "next").boundingBox(), box(page, "done").boundingBox()]);
  expect(d.y).toBeGreaterThan(n.y + n.height - 1);
  expect(Math.abs(d.x - n.x)).toBeLessThan(2);
  expect(Math.abs(d.width - n.width)).toBeLessThan(2);
});
