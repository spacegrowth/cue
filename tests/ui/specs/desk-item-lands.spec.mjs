// An item's page says how it lands, as worked out when it said done (#1333): under its header while it's landing and
// to check, never before it said done, and gone once it's closed.
import { test, expect, openDesk } from "./cue.mjs";

/** Item `id` of the cue Desk changed by `patch` (merged in). */
const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);

const WORDS = "Checked with npm test. Then into the project's web branch, then in a batch, runs Install, and to GitHub once you say yes.";

test("an item's page says how it lands from its done on, in the words worked out then (#1333)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"] .dkn-tt').click();
  const pane = page.locator(".dk-right .dkn-sp");
  const line = pane.locator(".dkn-iblands");
  // Not said done yet: nothing worked out, nothing said.
  await expect(pane.locator(".dkh-n")).toBeVisible();
  await expect(line).toHaveCount(0);
  // Said done, landing: the answer saved on it, said under its header.
  await patchItem(cue, "d5", { state: "finishing", finish: { step: "line", at: Date.now() }, landing: { desk: "cue", place: "repo", where: "copy", how: "squash", onto: "web", check: "steps", check_steps: ["npm test"], after_steps: ["[Install] make install"], after_when: "queue", push: "ask", words: WORDS } });
  await expect(line).toHaveText(`How it lands${WORDS}`);
  await expect(line.locator("b")).toHaveText("How it lands");
  // To check: still said.
  await patchItem(cue, "d5", { state: "to_check" });
  await expect(line).toHaveCount(1);
  // Closed: its done line takes the place.
  await patchItem(cue, "d5", { state: "done", done_at: Math.floor(Date.now() / 1000) });
  await expect(line).toHaveCount(0);
});
