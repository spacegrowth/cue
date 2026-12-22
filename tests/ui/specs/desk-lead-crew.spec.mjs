// The Desk lead's crew (#1864): the members its CREW: lines start sit under its name in the sessions column, as any
// session's crew do; finished ones left out (folded in All sessions); the lead counts as working while they work.
import { test, expect, openDesk } from "./cue.mjs";
import { compareShot } from "./shots.mjs";
import { openSessions } from "./desk.mjs";

/** The lead idle itself and asking nothing, its two crew members (desk.json) at work, and one finished. */
const leadIdle = (st) => {
  const l = st.sessions.find((x) => x.session_id === "lead");
  l.state = "idle";
  st.items = st.items.filter((i) => i.session_id !== "lead");
  l.team.push({ ...l.team[0], agent_id: "id-old", call: "id-old", name: "release-check", state: "committed" });
};
const crewDone = (st) => { for (const t of st.sessions.find((x) => x.session_id === "lead").team) t.state = "committed"; };

test("the Desk lead's crew sit under it in the sessions column, finished ones left out, and the lead works while they do (#1864)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1600, height: 900 });   // under 1500 the column is a strip of dots, no crew rows
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await cue.change(leadIdle);
  const side = page.locator(".dkn-side");
  await expect(side.locator('.dkn-lead + .dkn-cr[data-lead="lead"]')).toHaveCount(1);
  await expect(side.locator('.dkn-cr[data-lead="lead"]')).toHaveCount(2);
  await expect(side.locator('[data-desk-crew="id-old"]')).toHaveCount(0);
  await expect(side.locator('.dkn-cr[data-desk-crew="id-search"] .dkn-st')).toHaveText("working");
  await expect(side.locator(".dkn-lead .dkn-d.work")).toHaveCount(1);
  await page.mouse.move(0, 0);
  const r = compareShot("desk-lead-crew", await side.screenshot({ animations: "disabled" }));
  expect(r.baseline, "baseline for desk-lead-crew").not.toBe("missing");
  expect(r.differ, "desk-lead-crew: pixels that differ from tests/ui/baseline/desk-lead-crew.png").toBe(0);
  // A crew row opens that member's page, as any session's crew row does.
  await side.locator('.dkn-cr[data-desk-crew="id-search"]').click();
  await expect(page.locator(".dk-right .dkn-crew .dkh-n")).toHaveText("search-centre");
  // Its crew done: no rows under it, and the lead no longer counts as working.
  await cue.change(crewDone);
  await expect(side.locator('.dkn-cr[data-lead="lead"]')).toHaveCount(0);
  await expect(side.locator(".dkn-lead .dkn-d.work")).toHaveCount(0);
});

test("All sessions: the lead's crew under its card, the finished one folded (#1864)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await openSessions(page);
  await cue.change(leadIdle);
  const left = page.locator(".dk-sessions");
  await expect(left.locator('.dk-strip .dk-lcard + .dk-srow.crew')).toHaveCount(1);
  await expect(left.locator(".dk-strip .dk-srow.crew")).toHaveCount(2);
  await expect(left.locator('[data-desk-done-fold="lead"]')).toHaveText("1 done · show");
  await expect(left.locator('[data-desk-crew="id-old"]')).toHaveCount(0);
  await expect(left.locator(".dk-lcard .dk-st")).toContainText("working");
});
