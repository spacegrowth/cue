// #1126: an item routed to another repository says so on its page: "in <that project>" on its header's quiet line,
// and the folder it works in (its own copy there, else that repository until its copy is made) at that line's right.
import { test, expect, openDesk } from "./cue.mjs";

/** An item of the "cue" Desk with `extra`, added to the scenario: its id. */
async function addItem(page, cue, extra) {
  const id = await page.evaluate((extra) => {
    const d = CueBridge.world.state.desk.projects.find((x) => x.project === "cue");
    const it = JSON.parse(JSON.stringify(d.items.find((i) => i.state === "new") || d.items[0]));
    Object.assign(it, { state: "new", holder: null, ask: null, tree: null, in_repo: null }, extra);
    d.items.push(it);
    return it.id;
  }, extra);
  await cue.change(() => {});
  return id;
}

test("An item routed to another repository shows that repository and the folder it works in", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await addItem(page, cue, { id: "11260", title: "Spec 1126 login", in_repo: { repo: "/src/other-app", project: "other-app" },
    tree: { repo: "/src/other-app", path: "/src/other-app/.claude/worktrees/desk-1", branch: "desk/11260", base: "", slot: 1 } });
  await page.locator(`.dk-it[data-desk-item="${id}"]`).click();
  const line = page.locator(".dkh-m2");
  await expect(line.locator(".dkh-ml")).toContainText("in other-app");
  await expect(line.locator(".dkh-side")).toContainText("/src/other-app/.claude/worktrees/desk-1");
});

test("Before its copy is made it shows the repository it was routed to; an item of the Desk's own shows neither", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const id = await addItem(page, cue, { id: "11261", title: "Spec 1126 waiting", in_repo: { repo: "/src/other-app", project: "other-app" } });
  await page.locator(`.dk-it[data-desk-item="${id}"]`).click();
  await expect(page.locator(".dkh-m2 .dkh-side")).toContainText("/src/other-app");
  const own = await addItem(page, cue, { id: "11262", title: "Spec 1126 own" });
  await page.locator(`.dk-it[data-desk-item="${own}"]`).click();
  await expect(page.locator(".dkh .dkh-t")).toContainText("Spec 1126 own");
  await expect(page.locator(".dkh-side")).toHaveCount(0);
  await expect(page.locator(".dkh-m")).not.toContainText("in other-app");
});
