// #1497, a session's crew on its box: each crew row is one line (its name, "crew · 3 findings · round 2", Review or
// Diff at its right); two or more rows fold away together under one line with their count ("4 crew ›"), the Agents
// tab's "N done ›" control; one row alone has no fold. A long name is cut short with …, with no hover text.
import { test, expect } from "./cue.mjs";

const TEAM_ASK = "n1793984390004";

async function crewOf(cue, page, n, width = 1280) {
  await page.setViewportSize({ width, height: 800 });
  await cue.open("world-team");
  await page.locator(`.nrow[data-big="${TEAM_ASK}"]`).click();
  await page.locator('.ag-board .ag-row.need [data-act="allow"]').click();
  await page.waitForFunction((id) => !state.items.some((i) => i.id === id), TEAM_ASK);
  await cue.change((st, n) => {
    const lead = st.sessions.find((s) => s.session_id === "lead");
    const keep = ["handoff", "hub", "docs", "rows"].slice(0, n);
    lead.team = lead.team.filter((t) => keep.includes(t.name));
    const h = lead.team.find((t) => t.name === "handoff");
    h.findings = ["ui/a.js:3 — the name is cut — should-fix", "ui/b.js:9 — no test — should-fix", "c — note"];
    h.fix_rounds = 1;
    h.recommendation = "fixes";
    const r = lead.team.find((t) => t.name === "rows");
    if (r) r.name = "crew-rows-take-one-line-each-and-fold-away";
  }, n);
}

const lines = (rows) => rows.evaluateAll((els) => els.map((r) => {
  const name = r.querySelector(".bg-name").getBoundingClientRect(), meta = r.querySelector(".bg-meta").getBoundingClientRect();
  return { text: r.textContent, h: r.getBoundingClientRect().height, sameLine: Math.abs(name.top + name.height / 2 - (meta.top + meta.height / 2)) < 4 };
}));

test("one crew row: one line, its findings and round on it, Review at its right, no fold", async ({ cue, page }) => {
  await crewOf(cue, page, 1);
  const board = page.locator(".ag-board");
  const row = board.locator(".ag-row.ag-crew");
  await expect(row).toHaveCount(1);
  await expect(row.locator(".bg-meta")).toHaveText("· crew · 3 findings · round 2");
  await expect(row.locator(".ag-fx-lk")).toHaveText("Review");
  for (const b of await lines(row)) { expect(b.sameLine, `${b.text}: its detail beside its name`).toBe(true); expect(b.h).toBeLessThan(34); }
  await expect(board.locator('[data-ag-done="lead|box-all"]'), "no fold for one row").toHaveCount(0);
});

test("four crew rows: one line each; Hide folds them all to one line with the counts, and brings them back", async ({ cue, page }) => {
  await crewOf(cue, page, 4);
  const board = page.locator(".ag-board"), rows = board.locator(".ag-row.ag-crew");
  // Working is the default (#1937): the two at work; All has the two reviewed too.
  await expect(rows).toHaveCount(2);
  await board.locator(".ag-pick", { hasText: "All" }).click();
  await expect(rows).toHaveCount(4);
  for (const b of await lines(rows)) { expect(b.sameLine, `${b.text}: one line`).toBe(true); expect(b.h).toBeLessThan(34); }
  await expect(board.locator(".ag-w", { hasText: "docs" }).locator('[data-mt-act="diff"]')).toHaveCount(1);
  const fold = board.locator('[data-ag-done="lead|box-all"]');
  await expect(fold).toHaveText("Hide");
  await fold.click();
  await expect(board.locator('[data-ag-done="lead|box-all"]')).toHaveText("All 4 · 2 working · 2 to review ›");
  await expect(board.locator(".ag-row"), "every row folded away").toHaveCount(0);
  await board.locator('[data-ag-done="lead|box-all"]').click();
  await expect(board.locator(".ag-row.ag-crew")).toHaveCount(4);
});

test("a narrow pane: a long name is cut short with …, no hover text, its row still one line", async ({ cue, page }) => {
  await crewOf(cue, page, 4, 560);
  const row = page.locator(".ag-board .ag-row.ag-crew", { hasText: "crew-rows-take" });
  const name = row.locator(".bg-name");
  const cut = await name.evaluate((e) => ({ over: e.scrollWidth > e.clientWidth, ell: getComputedStyle(e).textOverflow }));
  expect(cut).toEqual({ over: true, ell: "ellipsis" });
  await expect(row.locator("[title]")).toHaveCount(0);
  await expect(row).not.toHaveAttribute("title");
  for (const b of await lines(row)) expect(b.sameLine, `${b.text}: one line`).toBe(true);
});
