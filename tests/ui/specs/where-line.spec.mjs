// Where things are (#1625, desk/where_line.js): the quiet line under the Desk lead's chat header says the first item
// at work and its step, how many are ready to check, and follows the items as they move; nothing at work says so.
import { test, expect, openDesk } from "./cue.mjs";

const NOW = 1793984400000, MIN = 60000;
const line = (page) => page.locator('[data-desk-page="dispatcher"] [data-desk-where]');

/** The scenario: the Desk scenario's "cue" Desk with only these items open (the rest done): `patch` per item id. */
function deskItems(cue, patch) {
  return cue.change((s, p) => {
    const d = s.desk.projects.find((x) => x.project === "cue");
    for (const i of d.items) {
      if (p[i.id]) Object.assign(i, p[i.id]);
      else if (i.state !== "done" && i.state !== "dropped") Object.assign(i, { state: "done", done_at: 1793979000, ask: null });
    }
  }, patch);
}
// One item at work on its third step (Tests), two ready to check.
const atTests = {
  d3: { state: "working", steps: [NOW - 30 * MIN, NOW - 20 * MIN, NOW - 5 * MIN] },
  d2: { state: "to_check" },
  d1: { state: "to_check", ask: null },
};

test("the line shows the item at work with its step and the ready-to-check count, under the header", async ({ page, cue }) => {
  await cue.open("desk");
  await deskItems(cue, atTests);
  await openDesk(page);
  await expect(line(page)).toHaveText("Search stays centred in the header: Tests, step 3 of 6 · 2 ready to check");
  await expect(line(page).locator("b")).toHaveText("Search stays centred in the header:");
  // Directly under the header (and its tabs), over the chat: it isn't part of what scrolls.
  const pg = page.locator('[data-desk-page="dispatcher"]');
  const [head, where, chat] = await Promise.all([pg.locator(".dk-ph").boundingBox(), line(page).boundingBox(), pg.locator(".dk-chat").boundingBox()]);
  expect(where.y).toBeGreaterThanOrEqual(head.y + head.height - 1);
  expect(where.y + where.height).toBeLessThanOrEqual(chat.y + 1);
  await expect(pg.locator(".dk-chat [data-desk-where]")).toHaveCount(0);
  // Only on its chat: Decisions has none.
  await pg.locator('[data-desk-tab="decisions"]').click();
  await expect(line(page)).toHaveCount(0);
});

test("the line follows the item as it moves on", async ({ page, cue }) => {
  await cue.open("desk");
  await deskItems(cue, atTests);
  await openDesk(page);
  await expect(line(page)).toContainText("Tests, step 3 of 6");
  // It reaches Commit.
  await deskItems(cue, { ...atTests, d3: { state: "working", steps: [NOW - 30 * MIN, NOW - 20 * MIN, NOW - 5 * MIN, NOW - MIN] } });
  await expect(line(page)).toHaveText("Search stays centred in the header: Commit, step 4 of 6 · 2 ready to check");
  // A second item starts: the first stays named, the other is a count.
  await deskItems(cue, { ...atTests, d3: { state: "working", steps: [NOW - 30 * MIN, NOW - 20 * MIN, NOW - 5 * MIN, NOW - MIN] }, d5: { state: "working", steps: [NOW - MIN] } });
  await expect(line(page)).toHaveText(/^Search stays centred in the header: Commit, step 4 of 6 · 1 more at work · 2 ready to check$/);
  // Both finish and wait for you to check them: nothing at work, four ready to check.
  await deskItems(cue, { ...atTests, d3: { state: "to_check" }, d5: { state: "to_check" } });
  await expect(line(page)).toHaveText("Nothing at work · 4 ready to check");
});

test("nothing at work and nothing waiting says so", async ({ page, cue }) => {
  await cue.open("desk");
  await deskItems(cue, {});
  await openDesk(page);
  await expect(line(page)).toHaveText("Nothing at work");
  await expect(line(page)).not.toHaveClass(/\bon\b/);
});
