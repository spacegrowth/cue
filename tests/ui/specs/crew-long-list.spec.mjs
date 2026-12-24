// #1953: a lead with a big crew (74 under All) filled the whole chat with its rows, names cut short. The rows above the
// box stop at ten, with "See all N in Agents ›" under them; the Agents tab shows twenty at a time with ‹ Prev and Next ›.
import { test, expect } from "./cue.mjs";

/** Lead "lead"'s crew: 4 at work, `done` committed in the last hour, one with a long name. */
const crew = (cue, done) => cue.change((st, n) => {
  const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now();
  st.items = st.items.filter((i) => i.session_id !== "lead");
  const m = (name, state) => ({ agent_id: `id-${name}`, call: `call-${name}`, name, state, started_ms: t - 30 * 60000, ended_ms: state === "working" ? 0 : t - 10 * 60000,
    files: ["src/x.rs"], summary: "", step: state === "working" ? "Reading the parser" : "", what: `the ${name} part`, asked: "Do your part." });
  s.team = [
    ...["parser", "lexer", "printer", "settings-sync-for-hosted-sessions"].map((x) => m(x, "working")),
    ...Array.from({ length: n }, (_, i) => m(`part-${String(i + 1).padStart(2, "0")}`, "committed")),
  ];
}, done);
const names = (el) => el.locator(".ag-row .bg-name");
const chip = (el, w) => el.locator(".ag-pick", { hasText: w });

test("the box lists ten at most, then See all N in Agents, which opens the tab on the same chip", async ({ cue, page }) => {
  await cue.open("world-team");
  await crew(cue, 70);
  await page.evaluate(() => openSession("lead"));
  const box = page.locator(".active-pane .ag-board");
  await expect(names(box)).toHaveCount(4);
  await expect(box.locator(".ag-all"), "four at work: no link").toHaveCount(0);
  await chip(box, "All").click();
  await expect(box.locator(".ag-pick", { hasText: "All" })).toHaveText("All 74");
  await expect(names(box)).toHaveCount(10);
  await expect(box.locator(".ag-all")).toHaveText("See all 74 in Agents ›");
  await box.locator(".ag-all").click();
  const tab = page.locator(".bg-slot .ag-list");
  await expect(chip(tab, "All")).toHaveAttribute("aria-pressed", "true");
  await expect(names(tab)).toHaveCount(20);
  await expect(tab.locator(".ag-pgn")).toHaveText("1–20 of 74");
});

test("the Agents tab pages twenty at a time; a chip starts it again at the first page", async ({ cue, page }) => {
  await cue.open("world-team");
  await crew(cue, 70);
  await page.evaluate(() => openSession("lead"));
  await page.locator('.stab[data-bg-tab="agents"]').click();
  const tab = page.locator(".bg-slot .ag-list");
  await expect(tab.locator(".ag-pager"), "four at work: one page").toHaveCount(0);
  await chip(tab, "Done").click();
  const prev = tab.locator(".ag-pg", { hasText: "Prev" }), next = tab.locator(".ag-pg", { hasText: "Next" });
  await expect(tab.locator(".ag-pgn")).toHaveText("1–20 of 70");
  await expect(prev).toBeDisabled();
  await expect(names(tab).first()).toHaveText("part-01");
  await next.click();
  await expect(tab.locator(".ag-pgn")).toHaveText("21–40 of 70");
  await expect(names(tab).first()).toHaveText("part-21");
  await next.click();
  await next.click();
  await expect(tab.locator(".ag-pgn")).toHaveText("61–70 of 70");
  await expect(names(tab)).toHaveCount(10);
  await expect(next).toBeDisabled();
  await prev.click();
  await expect(tab.locator(".ag-pgn")).toHaveText("41–60 of 70");
  await chip(tab, "All").click();
  await expect(tab.locator(".ag-pgn")).toHaveText("1–20 of 74");
});

test("a long name shows whole on its row", async ({ cue, page }) => {
  await cue.open("world-team");
  await crew(cue, 0);
  await page.evaluate(() => openSession("lead"));
  const nm = page.locator(".active-pane .ag-board .bg-name", { hasText: "settings-sync-for-hosted-sessions" });
  await expect(nm).toBeVisible();
  const cut = await nm.evaluate((el) => el.scrollWidth > el.clientWidth);
  expect(cut, "its name isn't cut short").toBe(false);
});
