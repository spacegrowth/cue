// An item's page header is calm (#1788): its title row holds only its kind, number, title and Stop (and its acts); where it
// stands sits on the one quiet line under it; "How it lands" is on its Activity tab, only for an item that changes the
// repo; "Pick one" is with its options at the chat's foot, not beside the title.
import { test, expect, openDesk } from "./cue.mjs";

const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);
const LANDING = { desk: "cue", place: "repo", where: "copy", how: "squash", onto: "main", check: "steps", check_steps: ["npm test"], words: "Checked with npm test. Then into the project's main branch, then runs Install." };
const plan = (option, title) => ({ option, kind: "task", title, see: "", done_when: "", by: "new" });
const shot = (page, name) => process.env.SHOT_DIR ? page.locator(".dk-right .dkh").screenshot({ path: `${process.env.SHOT_DIR}/1788-${name}.png` }) : null;

/** The title row's own words: none of a state, a pick or how it lands. */
async function calmRow(page) {
  const row = page.locator(".dk-right .dkh-r");
  await expect(row.locator(".dkh-n")).toBeVisible();
  await expect(row.locator(".dkh-st")).toHaveCount(0);
  await expect(row).not.toContainText("Pick one");
  await expect(page.locator(".dk-right .dkh")).not.toContainText("How it lands");
  // Nothing under it but what asks for a click: no Doing now, no how it went or lands (they're on Activity).
  await expect(page.locator(".dk-right .dkn-sp .dkn-ib:not(.dkn-about)")).toHaveCount(0);
}

test("a code item's header is its title and one quiet line; how it lands is on Activity (#1788)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await patchItem(cue, "d5", { kind: "bug", state: "finishing", finish: { step: "line", at: Date.now() }, landing: LANDING });
  await page.locator('.dkn-items [data-desk-item="d5"] .dkn-tt').click();
  await calmRow(page);
  await shot(page, "code");
  const pane = page.locator(".dk-right .dkn-sp");
  await pane.locator(".dkn-stab", { hasText: "Activity" }).click();
  await expect(pane.locator(".dkn-sact .dkn-iblands b")).toHaveText("How it lands");
});

test("a task that changes nothing in the repo has no How it lands, and its Pick one is with its options (#1788)", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  const text = "Two ways:\n- **A**: keep the list\n- **B**: fold it\nPick one: A or B.";
  await patchItem(cue, "d5", { kind: "task", done_when: "a list in the reply; nothing in the repo changes", state: "to_check", landing: LANDING, finish: { step: "checked", at: Date.now() }, next: [plan("A", "Keep the list"), plan("B", "Fold it")], said: [{ at: Date.now(), by: "host-lead", text }] });
  await page.locator('.dkn-items [data-desk-item="d5"] .dkn-tt').click();
  await calmRow(page);
  await shot(page, "task");
  // The pick is where its options are.
  await expect(page.locator(".dk-right .dkn-hc .dkn-hco li")).toHaveCount(2);
  const pane = page.locator(".dk-right .dkn-sp");
  await pane.locator(".dkn-stab", { hasText: "Activity" }).click();
  await expect(pane.locator(".dkn-sact")).toBeVisible();
  await expect(pane.getByText("How it lands")).toHaveCount(0);
});
