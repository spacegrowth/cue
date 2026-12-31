// Items to check say what to do with them (#436, #526): waiting for the install, nothing to check yet; once it's in
// the app, its row is Ready to check with the ✓, and its bar over its chat says what to try, in one line: the line its
// session wrote at DONE ("Try: …", "Nothing to try: …", its steps' Do and where), else Cue's words (its You'll see, or
// that nothing said what to try). It changes by itself as the install finishes.
import { test, expect, openDesk } from "./cue.mjs";
import { statusOf } from "./desk.mjs";

const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);
const patchCheck = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").checks.find((c) => c.id === k), p); }, [id, patch]);

/** The How to check bar at the opened item's chat foot (8bdfd866d7 #865: what to try moved there from the bar over
 *  the chat; f722440dec #883: Looks right and Send back with it), its rows' words (Try; or Where, Do, Expect) by their
 *  key, its one-line form (Nothing to try, Nothing said what to try) and its buttons. */
const bar = (page) => page.locator(".dk-right .dkn-hc");
const keys = (page) => bar(page).locator(".dkn-hcl .dkn-hck");
const vals = (page) => bar(page).locator(".dkn-hcl > span:not(.dkn-hck)");
const line = (page) => bar(page).locator(".dkn-hcw");
const btns = (page) => bar(page).locator(".dkn-hcb button");

async function openChecked(page, cue, patch) {
  await cue.open("desk");
  await openDesk(page);
  const at = await page.evaluate(() => now() - 30 * 60000);
  await patchItem(cue, "d2", { finish: { step: "checked", at, commit: "c71e0b4" }, ...patch });
  return { at, row: page.locator('.dk-items [data-desk-item="d2"]') };
}

test("an item installed is Ready to check on its row, and its bar says what to try (#436)", async ({ page, cue }) => {
  const { row } = await openChecked(page, cue, {});
  // Its row's sentence (#896: no short Now words): in the app since when, and what to try.
  await expect(statusOf(page, "d2")).toHaveText(/^In the app since \S+ · Try: Quick phrases sit at the right of Send/);
  await expect(row.locator(".dk-ok")).toHaveAttribute("aria-label", "Looks right");
  // Its session said nothing of what to try: its You'll see.
  await row.click();
  await expect(keys(page)).toHaveText(["Try"]);
  await expect(vals(page)).toHaveText(["Quick phrases sit at the right of Send; More opens the rest."]);
  await expect(bar(page).locator("[title]")).toHaveCount(0);
});

test("an item not in the installed app yet says Waiting for install, and turns to Ready to check when the install is done (#436, #666)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // Its work changed after the running Cue was installed: nothing to try yet.
  await patchCheck(cue, "d2", { edited: 1793984400000 + 60000, at: 1793984400000 + 60000 });
  const row = page.locator('.dk-items [data-desk-item="d2"]');
  await expect(statusOf(page, "d2")).toHaveText(/^Waiting for install/);
  await expect(row.locator(".dk-ok")).toHaveCount(0);
  // The install finishes: the hub says so, and the row changes with nothing pressed.
  const at = await page.evaluate(() => now());
  await patchItem(cue, "d2", { finish: { step: "checked", at, commit: "c71e0b4" } });
  await expect(statusOf(page, "d2")).toHaveText(/^In the app since \S+ · Try: /);
  await expect(row.locator(".dk-ok")).toHaveCount(1);
});

test("an item to check that the app doesn't have says so and why, never In the app (#2067)", async ({ page, cue }) => {
  const { at } = await openChecked(page, cue, {});
  await expect(statusOf(page, "d2")).toHaveText(/^In the app since /);
  await patchItem(cue, "d2", { finish: { step: "checked", at, commit: "c71e0b4", in_app: "missing", app_why: "its install failed" } });
  await expect(statusOf(page, "d2")).toHaveText(/^Not in the app yet: its install failed · Try: /);
  // A later install brings it in.
  await patchItem(cue, "d2", { finish: { step: "checked", at, commit: "c71e0b4", in_app: "installed" } });
  await expect(statusOf(page, "d2")).toHaveText(/^In the app since /);
});

test("a last change that isn't in the project is said on its row and its page, to check and done (#2103)", async ({ page, cue }) => {
  const off = "Its last change (commit 1234567890) isn't in the project: Cue can't find it on this Mac";
  const { row } = await openChecked(page, cue, { late: { commit: "1234567890", off } });
  await expect(statusOf(page, "d2")).toHaveText(off);
  await row.click();
  await expect(page.locator('[data-desk-leftout="d2"]')).toHaveText(`Not all in: ${off}`);
  await expect(btns(page)).toHaveText(["Looks right", "Send back"]);
  // In the project now: nothing more is said.
  await patchItem(cue, "d2", { late: null });
  await expect(page.locator('[data-desk-leftout="d2"]')).toHaveCount(0);
  await expect(statusOf(page, "d2")).toHaveText(/^In the app since /);
});

test("a Try line from its session: on its bar, with Looks right and Send back (#526)", async ({ page, cue }) => {
  const { row } = await openChecked(page, cue, { check: { kind: "try", text: "open any item waiting on you; the top line says what to do" } });
  await row.click();
  await expect(keys(page)).toHaveText(["Try"]);
  await expect(vals(page)).toHaveText(["open any item waiting on you; the top line says what to do"]);
  await expect(btns(page)).toHaveText(["Looks right", "Send back"]);
  await expect(bar(page).locator("[title]")).toHaveCount(0);
  await bar(page).getByRole("button", { name: "Looks right" }).click();
  // Done · Undo takes Looks right's place at the head's right while the bar goes (deskCItemBar, deskCHowTo).
  await expect(page.locator(".dk-right .dkh .dk-soon")).toContainText("Done");
  await expect(bar(page)).toHaveCount(0);
});

test("a Nothing to try line from its session, on its bar (#526, #668)", async ({ page, cue }) => {
  const { row } = await openChecked(page, cue, { check: { kind: "nothing", text: "tests passed, close it" } });
  await row.click();
  await expect(line(page).locator("b")).toHaveText("Ready to check · Nothing to try");
  await expect(line(page).locator("b + span")).toHaveText("tests passed, close it");
  await expect(btns(page)).toHaveText(["Looks right", "Send back"]);
});

test("a finished question's Ready to check card in Activity shows its answer's first lines (#1584)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('.dk-right .dk-tab[data-desk-tab="moves"]').click();
  const card = page.locator('.dk-moves .mg[data-mg="check"]').filter({ has: page.locator('[data-desk-chk-item="d2"]') });
  await expect(card.locator(".mg-t")).toHaveText("Quick phrases at the right of Send");
  // Work with code to land (no answer from Cue): its title only.
  await expect(card.locator(".mg-ans")).toHaveCount(0);
  await patchCheck(cue, "d2", { answer: "Yes: More opens the rest.\nThe list is Settings' own. …" });
  // On its own lines as written, under its title; Check it › still opens the item.
  await expect(card.locator(".mg-ans")).toHaveText("Yes: More opens the rest.\nThe list is Settings' own. …", { useInnerText: true });
  await expect(card.getByRole("button", { name: "Check it ›" })).toHaveCount(1);
});

// Three steps someone new can follow (#668): Where, Do, Expect, a row each on the bar (8bdfd866d7, #865).
const steps = { kind: "try", text: "pick a machine, close and reopen", where: "Desk settings", do: "pick a machine, close and reopen", expect: "it's still picked" };

test("three steps from its session: the Do and where on its bar (#668)", async ({ page, cue }) => {
  const { row } = await openChecked(page, cue, { check: steps });
  await row.click();
  await expect(keys(page)).toHaveText(["Where", "Do", "Expect"]);
  await expect(vals(page)).toHaveText(["Desk settings", "pick a machine, close and reopen", "it's still picked"]);
  await expect(btns(page)).toHaveText(["Looks right", "Send back"]);
});

test("no line from its session: its You'll see to try, else that nothing said what to try (#526)", async ({ page, cue }) => {
  const { row } = await openChecked(page, cue, {});
  await row.click();
  await expect(keys(page)).toHaveText(["Try"]);
  await expect(vals(page)).toHaveText(["Quick phrases sit at the right of Send; More opens the rest."]);
  // No You'll see either.
  await patchItem(cue, "d2", { see: "" });
  await expect(line(page).locator("b")).toHaveText("Ready to check · Nothing said what to try");
  await expect(line(page).locator("b + span")).toHaveText("Send back to ask its session");
  await expect(btns(page)).toHaveText(["Looks right", "Send back"]);
});

test("Dismiss beside Fold hides the Ready to check box; the item stays to check on its row, and a new finish brings it back (#2072)", async ({ page, cue }) => {
  const { row } = await openChecked(page, cue, { check: steps });
  await row.click();
  const dismiss = bar(page).getByRole("button", { name: "Dismiss", exact: true });
  // Quiet, just before Fold, never one of the bar's primary buttons.
  await expect(bar(page).locator(".dkn-hct > button")).toHaveText(["Dismiss", "Fold ▾"]);
  expect(await bar(page).locator("[title]").count()).toBe(0);
  await dismiss.focus();
  await page.keyboard.press("Enter");
  await cue.called("desk_item_act", { id: "d2", act: "dismiss_check" });
  await expect(bar(page)).toHaveCount(0);
  await expect(statusOf(page, "d2")).toHaveText(/^In the app since /);
  await expect(row.locator(".dk-ok")).toHaveCount(1);
  // Folded, it has Dismiss too.
  await cue.change((st) => { delete st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d2").dismissed; });
  await expect(bar(page)).toHaveCount(1);
  await bar(page).getByRole("button", { name: "Fold ▾" }).click();
  await expect(bar(page).getByRole("button", { name: "Dismiss", exact: true })).toHaveCount(1);
});
