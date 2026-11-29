// #994: an item the Desk lead filed from a report loop's findings says "from loop: <its name>" beside its number, in
// the Desk's list and on the item's page; clicking it opens that loop's run in Loops (and doesn't open the row).
import { test, expect, openDesk } from "./cue.mjs";

test("An item filed from a loop says which loop, and its label opens that loop", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await page.evaluate(() => {
    const d = CueBridge.world.state.desk.projects.find((x) => x.project === "cue");
    const it = JSON.parse(JSON.stringify(d.items.find((i) => i.state === "new") || d.items[0]));
    Object.assign(it, { id: "9940", title: "Spec 994 export does nothing", state: "new", holder: null, ask: null, from_loop: "r994-0", from_loop_name: "Pre-release sweep" });
    d.items.push(it);
    // The run it came from, as Cue sends the window its runs.
    loopRuns = [{ id: "r994-0", loop_id: "l994-0", status: "reported", project: "cue", cwd: "/tmp", goal: "Test before a release", report: true, round: 1, max_rounds: 1, rounds: [{ n: 1, found: ["the export button does nothing"] }], why: "Told the Desk lead: 1 problem." }, ...(loopRuns || [])];
    return it.id;
  });
  await cue.change(() => {});
  const row = page.locator(`.dk-it[data-desk-item="${id}"]`);
  await expect(row.locator(".dkn-id")).toContainText(`#${id}`);
  const label = row.locator(".dkn-loop");
  await expect(label).toHaveText("from loop: Pre-release sweep");
  // An item that didn't come from a loop says nothing of one.
  const other = page.locator(".dk-it[data-desk-item]").filter({ hasNotText: "Spec 994" }).first();
  await expect(other.locator(".dkn-loop")).toHaveCount(0);
  // Its page: the same label on the quiet line under "Task #9940".
  await row.click();
  const meta = page.locator(".dkh-m .dkn-loop");
  await expect(meta).toHaveText("from loop: Pre-release sweep");
  // Clicking it opens that loop's run in Loops.
  await meta.click();
  await expect.poll(() => page.evaluate(() => view)).toBe("loops");
});
