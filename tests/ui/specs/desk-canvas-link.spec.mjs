// "Open canvas" is for an item whose work is mocks on a canvas (#1539). A build of a picked option keeps the canvas it
// was built from as its designs (its session says DESIGNS:), but its work is in the app: to check, its row says what to
// try, not "Mocks · open the canvas". The fields below are a real build item's as it waited to check (#1532).
import { test, expect, openDesk } from "./cue.mjs";

const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);
const plan = (option, title = "") => ({ option, kind: "feature", title, see: "", done_when: "", by: "new" });
const CANVAS = "https://claude.ai/artifact/CANVAS#page-replybox";
const canvasIn = (l) => l.locator(".dk-dlink", { hasText: /open (the )?canvas|Open the mocks/i });

test("a build of a picked option, to check, says what to try, not Open canvas (#1539, from #1532)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const at = Date.now();
  await patchItem(cue, "d5", {
    state: "to_check", kind: "feature", title: "The inbox's reply box looks like option B", from_pick: "B",
    see: "the reply box under a message is one line until you click it", designs: CANVAS, made: [], next: [],
    finish: { step: "checked", at, commit: "448a6a44cfe", repo: "/repo", checked: "f7f0a5c6478", made: true },
  });
  const row = page.locator('.dkn-items [data-desk-item="d5"]');
  await expect(row).toContainText("the reply box under a message is one line");
  await expect(row).not.toContainText("Mocks");
  await expect(canvasIn(row)).toHaveCount(0);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});

test("mocks on a canvas show Open canvas on their row while they wait on you: to check, or to pick (#1539)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const row = page.locator('.dkn-items [data-desk-item="d5"]');
  // Mocks to check: their canvas from the DESIGNS: line.
  await patchItem(cue, "d5", { state: "to_check", title: "Mocks: the reply box", designs: CANVAS, made: [CANVAS], next: [], finish: { step: "checked", at: Date.now(), mocks: true }, mocks_only: true });
  await expect(canvasIn(row)).toHaveCount(1);
  await expect(canvasIn(row)).toHaveAttribute("data-href", CANVAS);
  // Mocks waiting on your pick: the same link on its row.
  const text = "Two ways on the canvas.\nPick one: A or B.";
  await patchItem(cue, "d5", { state: "needs_you", finish: null, next: [plan("A", "Build: A"), plan("B", "Build: B")], said: [{ at: Date.now(), by: "host-lead", text }] });
  await expect(canvasIn(row)).toHaveCount(1);
  await expect(canvasIn(row)).toHaveAttribute("data-href", CANVAS);
  // A click on it opens the canvas.
  await canvasIn(row).click();
  await cue.called("open_link", { url: CANVAS });
  // A plan with nothing in the app and no canvas: no link.
  await patchItem(cue, "d5", { state: "to_check", title: "Plan: landing by pull request", designs: "", made: [], next: [], said: [], finish: { step: "checked", at: Date.now(), mocks: true }, mocks_only: true });
  await expect(row).toContainText("Nothing to install");
  await expect(canvasIn(row)).toHaveCount(0);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});
