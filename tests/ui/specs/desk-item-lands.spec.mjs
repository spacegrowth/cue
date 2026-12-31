// An item's page says how it lands, as worked out when it said done (#1333): at the top of its Activity tab (#1788: no
// longer in its header), while it's landing and to check, never before it said done, gone once it's closed, and never
// for an item whose done when says nothing in the repo changes.
import { test, expect, openDesk } from "./cue.mjs";

/** Item `id` of the cue Desk changed by `patch` (merged in). */
const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);

const WORDS = "Checked with npm test. Then into the project's web branch, then in a batch, runs Install, and to GitHub once you say yes.";
const LANDING = { desk: "cue", place: "repo", where: "copy", how: "squash", onto: "web", check: "steps", check_steps: ["npm test"], after_steps: ["[Install] make install"], after_when: "queue", push: "ask", words: WORDS };

test("an item's Activity says how it lands from its done on, in the words worked out then; its header never does (#1333, #1788)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"] .dkn-tt').click();
  const pane = page.locator(".dk-right .dkn-sp");
  await pane.locator(".dkn-stab", { hasText: "Activity" }).click();
  const line = pane.locator(".dkn-sact .dkn-iblands");
  // Not said done yet: nothing worked out, nothing said.
  await expect(pane.locator(".dkh-n")).toBeVisible();
  await expect(line).toHaveCount(0);
  // Said done, landing: the answer saved on it, said at the top of Activity, and not in the header.
  await patchItem(cue, "d5", { state: "finishing", finish: { step: "line", at: Date.now() }, landing: LANDING });
  await expect(line).toHaveText(`How it lands${WORDS}`);
  await expect(line.locator("b")).toHaveText("How it lands");
  await expect(pane.locator(".dkh, .dkn-ib:not(.dkn-about)").getByText("How it lands")).toHaveCount(0);
  // To check: still said.
  await patchItem(cue, "d5", { state: "to_check" });
  await expect(line).toHaveCount(1);
  // Closed: gone.
  await patchItem(cue, "d5", { state: "done", done_at: Math.floor(Date.now() / 1000) });
  await expect(line).toHaveCount(0);
});

test("an item that changes nothing in the repo never says how it lands: it builds and installs nothing (#1788)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await patchItem(cue, "d5", { kind: "task", done_when: "a list in the reply; nothing in the repo changes", state: "to_check", landing: LANDING });
  await page.locator('.dkn-items [data-desk-item="d5"] .dkn-tt').click();
  const pane = page.locator(".dk-right .dkn-sp");
  await pane.locator(".dkn-stab", { hasText: "Activity" }).click();
  await expect(pane.locator(".dkn-sact")).toBeVisible();
  await expect(pane.getByText("How it lands")).toHaveCount(0);
});
