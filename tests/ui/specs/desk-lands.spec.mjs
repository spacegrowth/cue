// How work lands, per project (lands.js, lands.rs): the Desk header's one Change (#417) opens the setting: where an item works, items at once, how it lands, the check,
// after landing, push (your own steps for the check and after landing). Choices Cue can't do yet are shown greyed,
// saying "not yet". A folder that isn't a git
// repository says why it works in place. Since #1354 the settings are six questions down the side, each change saved
// at once with Undo.
import { test, expect, openDesk, deskAllSessions, choose } from "./cue.mjs";

const line = (page) => page.locator(".dk-strip .dk-ab");
/** A question's choices by its key: since a4d48475bb (option F of #943) each row is a question (`.ld-q[data-ld-key]`). */
const segOf = (dlg, key) => dlg.locator(`.ld-q[data-ld-key="${key}"] .ld-seg`);
/** The last how-work-lands save. */
const lastSet = async (cue) => (await cue.calls("desk_lands_set")).at(-1)?.args;

test("the app's own Desk says how its work lands, and Change opens the setting with its steps as its own (#902)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await expect(line(page).locator(".dk-ab-change")).toHaveText("Settings");
  await expect(line(page).locator(".dk-ab-words")).toContainText("lands in");
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator(".move-title")).toHaveText("Settings for cue");
  // Six questions down the side (#1354), and Limits (#1551), each with its answer in a few words; Old working folders
  // at their foot. It opens on Where does work run?
  await expect(dlg.locator(".ld-side-q .ld-side-t")).toHaveText(["Where does work run?", "How is it checked?", "How does it land?", "What happens after?", "When does it stop for you?", "Crew", "Limits"]);
  await expect(dlg.locator(".ld-side-q .ld-side-a")).toHaveCount(7);
  await expect(dlg.locator(".ld-side-old")).toHaveText("Old working folders");
  await expect(dlg.locator(".ld-side-q.on")).toHaveAttribute("data-ld-q", "run");
  const seg = (key) => segOf(dlg, key);
  const q = (k) => dlg.locator(`[data-ld-q="${k}"]`).click();
  await expect(dlg.locator('[data-ld-pane="run"] .ld-label')).toHaveText(["Each item works in", "Lead runs on", "At once", "New sessions start on", "Items waiting on another start"]);
  await expect(seg("where").locator("button.on")).toHaveText("Own copy");
  await expect(dlg.locator(".ld-n")).toHaveText("3");
  // Not built yet: shown, can't be picked.
  for (const [key, name] of [["where", "A branch"]]) {
    const b = seg(key).locator("button", { hasText: name });
    await expect(b).toBeDisabled();
    await expect(b.locator(".ld-not")).toHaveText("not yet");
  }
  await q("check");
  await expect(dlg.locator(".ld-side-q.on")).toHaveAttribute("data-ld-q", "check");
  await expect(dlg.locator('[data-ld-pane="check"] .ld-label')).toHaveText(["Should sessions write tests?Cue holds to it", "Check it before it lands?"]);
  // The same choices as any Desk; its window's check is a step of its own (#902), shown as one line until you edit it.
  await expect(seg("check").locator("button")).toHaveText(["No, land it", "Yes, run my checks"]);
  await expect(seg("check").locator("button.on")).toHaveText("Yes, run my checks");
  // A line per step, its name, the command folded away (#1274); a tap opens it in the step editor, Esc goes back.
  await expect(dlg.locator('[data-ld-step="check"] .ld-step-t')).toHaveText(["Window loads"]);
  await dlg.locator('[data-ld-step="check"]').click();
  const ed = page.locator(".ld-step-ed");
  await expect(ed.locator('[data-ld-step-f="name"]')).toHaveValue("Window loads");
  await expect(ed.locator('[data-ld-step-f="cmd"]')).toHaveValue("test ! -e scripts/check-window.mjs || node scripts/check-window.mjs .");
  await page.keyboard.press("Escape");
  await expect(ed).toHaveCount(0);
  await expect(dlg.getByText(/Rust tests|Cue's own/)).toHaveCount(0);
  await q("land");
  await expect(seg("how").locator("button.on")).toHaveText("One commit");
  await expect(dlg.locator('[data-ld-key="onto"] .ld-label')).toHaveText("Which branch does finished work go on?");
  await q("after");
  await expect(dlg.locator('[data-ld-pane="after"] [data-ld-key] > .ld-label')).toHaveText(["Once it's on main?", "When is it installed?", "Install after", "Send it to GitHub?"]);
  // Its build, install and restart are named steps after landing, as any project's own (#796).
  await expect(seg("after").locator("button.on")).toHaveText("Run my steps");
  await expect(dlg.locator('[data-ld-key="after"] [data-ld-step] .ld-step-t')).toHaveText(["Build", "Install", "Restart"]);
  await dlg.locator('[data-ld-step="after"][data-ld-i="1"]').click();
  await expect(page.locator('.ld-step-ed [data-ld-step-f="cmd"]')).toHaveValue("app:install");
  await page.keyboard.press("Escape");
  await expect(seg("push").locator("button.on")).toHaveText("Ask me");
  // Built: merge, a pull request, and every push choice.
  for (const [key, name] of [["how", "A merge"], ["how", "A pull request"], ["push", "Never"], ["push", "Right away"], ["check", "Yes, run my checks"], ["after", "Run my steps"]]) {
    await q({ how: "land", check: "check" }[key] || "after");
    await expect(seg(key).locator("button", { hasText: name })).toBeEnabled();
  }
  // Pushing is said once, on its own row: Ask me before (always open under When does it stop for you?) has no push to
  // main row (#692).
  await q("stop");
  await expect(dlg.locator("[data-ld-ask-open]")).toHaveCount(0);
  await expect(dlg.locator('[data-ab-kind]')).toHaveCount(3);
  await expect(dlg.locator('[data-ab-kind="main"]')).toHaveCount(0);
  await q("old");
  await expect(dlg.locator('[data-ld-pane="old"] .ld-label')).toHaveText(["Old working folders"]);
  await expect(dlg.locator("[title]")).toHaveCount(0);
  // Nothing changed, nothing saved. Esc closes it.
  expect(await cue.calls("desk_lands_set")).toHaveLength(0);
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
});

test("a change saved shows on the screen next time; you commit means the shared folder", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  // At once is under Where does work run?; the check under How is it checked?; how it gets onto main under How does it
  // land? (#1354). Each saved as it's picked, with Undo.
  await dlg.locator('[data-ld-q="run"]').click();
  await dlg.locator('[data-ld="less"]').click();
  await expect(dlg.locator(".ld-n")).toHaveText("2");
  await expect(dlg.locator(".ld-row", { hasText: "At once" }).locator(".ld-hint")).toHaveText("More than two wait for a free copy.");
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ at_once: 2 });
  await expect(dlg.locator(".ld-undo [data-ld=\"undo\"]")).toBeVisible();
  await dlg.locator('[data-ld-q="check"]').click();
  await dlg.locator('[data-ld-part="check"][data-ld-pick="none"]').click();
  await expect(dlg.locator('[data-ld-steps-list="check"]')).toHaveCount(0);
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ check: "none" });
  await dlg.locator('[data-ld-q="land"]').click();
  await dlg.locator('[data-ld-part="how"][data-ld-pick="owner"]').click();
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ check: "none", how: "owner", where: "shared", at_once: 2 });
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator('[data-ld-part="where"].on')).toHaveText("Shared folder");
  // At once limits the shared folder too (#798): the number stays, and says what happens past it.
  await expect(dlg.locator(".ld-n")).toHaveText("2");
  await expect(dlg.locator(".ld-row", { hasText: "At once" }).locator(".ld-hint")).toHaveText("More than two wait in Up next and start by themselves as one finishes.");
  // One save per change.
  expect((await cue.calls("desk_lands_set")).length).toBeGreaterThanOrEqual(3);
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator('[data-ld-part="where"].on')).toHaveText("Shared folder");
});

test("Merge keeps each item on its own copy: picked with the shared folder, an own copy comes with it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const q = (k) => dlg.locator(`[data-ld-q="${k}"]`).click();
  await q("run");
  await dlg.locator('[data-ld-part="where"][data-ld-pick="shared"]').click();
  // How it gets onto main is under How does it land? (#1354).
  await q("land");
  await dlg.locator('[data-ld-part="how"][data-ld-pick="merge"]').click();
  await expect(dlg.locator('[data-ld-part="how"].on')).toHaveText("A merge");
  await q("run");
  await expect(dlg.locator('[data-ld-part="where"].on')).toHaveText("Own copy");
  // The shared folder picked again: back to one commit per item.
  await dlg.locator('[data-ld-part="where"][data-ld-pick="shared"]').click();
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ how: "squash", where: "shared" });
  await q("land");
  await expect(dlg.locator('[data-ld-part="how"].on')).toHaveText("One commit");
  await dlg.locator('[data-ld-part="how"][data-ld-pick="merge"]').click();
  await expect.poll(async () => (await lastSet(cue))?.lands).toMatchObject({ how: "merge", where: "copy" });
});

test("a folder that isn't a git repository works in place and its settings say why", async ({ page, cue }) => {
  await cue.open("desk");
  const why = "This folder isn't a git repository, so items work in it directly, nothing is checked, and you commit their work yourself.";
  // As lands.rs desk_view gives it for a plain folder: an own copy and one commit per item ruled out by the folder.
  await cue.change((st, why) => {
    const c = (key, label, ok, w = "") => ({ key, label, hint: "", ok, why: w });
    st.desk.projects.find((x) => x.project === "cue").lands = {
      project: "cue", place: "folder", why, summary: "shared folder, not checked, I commit it",
      set: { where: "shared", how: "owner", check: "none", after: "nothing", push: "ask", at_once: 3 },
      parts: [
        { key: "where", label: "Where an item works", ask: "Each item works in", now: "shared", choices: [c("shared", "Shared folder", true), c("copy", "Own copy", false, "needs a git repository"), c("branch", "A branch", false, "not yet")] },
        { key: "how", label: "How it gets onto main", ask: "How does it get onto main?", now: "owner", choices: [c("squash", "One commit", false, "needs a git repository"), c("pr", "A pull request", false, "not yet"), c("owner", "I commit it", true)] },
      ],
      at_once: { min: 1, max: 9 }, steps: [],
    };
  }, why);
  await openDesk(page);
  await deskAllSessions(page);
  // Why is on the settings screen; the header has its one line, with one Change (#417).
  await expect(line(page).locator(".dk-ab-words")).toContainText("lands in shared folder, not checked, I commit it");
  await expect(line(page).locator(".dk-ab-change")).toHaveText("Settings");
  await expect(page.locator(".dk-strip .dk-ab")).toHaveCount(1);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator(".ld-why")).toHaveText(why);
  // What the folder rules out isn't offered; what isn't built yet still says so.
  await expect(dlg.locator(".ld-seg button", { hasText: "Own copy" })).toHaveCount(0);
  await expect(dlg.locator(".ld-seg button", { hasText: "A branch" })).toBeDisabled();
  // How it gets onto main is under How does it land? (#1354).
  await dlg.locator('[data-ld-q="land"]').click();
  await expect(dlg.locator('[data-ld-part="how"]', { hasText: "I commit it" })).toHaveCount(1);
  await expect(dlg.locator(".ld-seg button", { hasText: "One commit" })).toHaveCount(0);
});

test("a Desk on another project offers the same choices, and keeps its own apart from the app's own Desk (#460, #902)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  // A second Desk in Cue's workspace, working in another repository.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    st.desk.projects.push({ ...d, id: "desk-web", project: "desk-web", independent: true, name: "Web app", workspace_project: "cue", folder: "/work/web-app", items: [], decisions: [], lands: undefined });
  });
  await page.evaluate(() => { deskSelect("desk-web"); renderMain(); });
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await expect(dlg.locator(".move-title")).toHaveText("Settings for Web app");
  const seg = (key) => segOf(dlg, key).locator("button");
  // The check under How is it checked?, what follows on main under What happens after? (#1354).
  await dlg.locator('[data-ld-q="check"]').click();
  await expect(seg("check")).toHaveText(["No, land it", "Yes, run my checks"]);
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(seg("after")).toHaveText(["Nothing", "Deploy it", "Run my steps"]);
  await expect(dlg.locator("[title]")).toHaveCount(0);
  // Its own steps saved for it alone.
  await seg("after").filter({ hasText: "Run my steps" }).click();
  // None yet: Add a step opens the step editor, its command box ready to type in (#1274). A redraw on the way (anything
  // changing) keeps the cursor where it was: without that, the box lost it mid-word.
  await expect(dlg.locator('[data-ld-steps-list="after"] .ld-step-none')).toHaveText("No steps yet.");
  await dlg.locator('[data-ld-step-add="after"]').click();
  const box = page.locator('.ld-step-ed [data-ld-step-f="cmd"]');
  await expect(box).toBeFocused();
  await page.keyboard.type("npm run");
  await page.evaluate(() => renderMain());
  await expect(box).toBeFocused();
  await page.keyboard.type(" deploy");
  await expect(box).toHaveValue("npm run deploy");
  // Enter is Done: back on the settings, the step a line of its own, shown by its command as it has no name.
  await page.keyboard.press("Enter");
  await expect(page.locator(".ld-step-ed")).toHaveCount(0);
  await expect(dlg.locator('[data-ld-step="after"] .ld-step-t')).toHaveText(["npm run deploy"]);
  // A step that deploys sends work off this Mac: Yes first, then it's saved.
  await expect(dlg.locator(".ld-qa-yes")).toBeVisible();
  await dlg.locator('[data-ld="qa-yes"]').click();
  await expect.poll(() => lastSet(cue)).toMatchObject({ desk: "desk-web", lands: { after: "command", after_steps: ["npm run deploy"] } });
  await expect(dlg.locator(".ld-qa-yes")).toHaveCount(0);
  // The app's own Desk keeps its own steps: its window's check, and its build, install and restart.
  await page.keyboard.press("Escape");
  await page.evaluate(() => { deskSelect("cue"); renderMain(); });
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  await expect(dlg.locator(".move-title")).toHaveText("Settings for cue");
  await dlg.locator('[data-ld-q="check"]').click();
  await expect(seg("check").and(page.locator(".on"))).toHaveText("Yes, run my checks");
  await expect(dlg.locator('[data-ld-step="check"] .ld-step-t')).toHaveText(["Window loads"]);
  await dlg.locator('[data-ld-q="after"]').click();
  await expect(seg("after").and(page.locator(".on"))).toHaveText("Run my steps");
  await expect(seg("after")).toHaveText(["Nothing", "Deploy it", "Run my steps"]);
});

test("a Desk's model for new sessions is picked in its settings (#620)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  const pick = dlg.locator("[data-ld-model]");
  await dlg.locator('[data-ld-q="run"]').click();
  await expect(dlg.locator('[data-ld-sec="model"] .ld-label')).toHaveText("New sessions start on");
  await expect(pick).toHaveValue("default");
  await choose(dlg, "[data-ld-model]", "opus");
  // Saved as it's picked, with Undo; the sheet stays.
  await expect.poll(async () => (await cue.calls("desk_model_set")).at(-1)?.args).toMatchObject({ model: "opus" });
  await expect(dlg.locator(".ld-undo-t")).toHaveText("Saved: The model");
  await page.keyboard.press("Escape");
  await expect(dlg).toHaveCount(0);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  await page.locator('.ld-dialog [data-ld-q="run"]').click();
  await expect(page.locator(".ld-dialog [data-ld-model]")).toHaveValue("opus");
  await expect(page.locator(".ld-dialog [title]")).toHaveCount(0);
  await page.keyboard.press("Escape");
});

test("Lead hands work off is on unless you turn it off, under When does it stop for you? (#1864)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await line(page).locator("[data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="stop"]').click();
  const sec = dlg.locator('[data-ld-sec="hands-off"]');
  await expect(sec.locator(".ld-label")).toHaveText("Lead hands work off");
  await expect(sec.locator(".ld-hint")).toContainText("Turn off for an emergency fix.");
  const sw = sec.locator('[data-ld="hands-off"]');
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await sw.click();
  // Saved at once, on its own, with Undo.
  await expect.poll(() => lastSet(cue)).toMatchObject({ lands: { lead_hands_off: false } });
  await expect(sw).toHaveAttribute("aria-checked", "false");
  await expect(dlg.locator(".ld-undo-t")).toHaveText("Saved: Lead hands work off: off");
  await page.keyboard.press("Escape");
});
