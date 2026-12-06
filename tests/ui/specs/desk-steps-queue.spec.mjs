// Every Desk's "waiting to install" line (#1264): How work lands asks when the steps after landing run (as each item
// lands, or when you say install), shown under steps of your own and not for Cue's own build and install. A Desk whose
// steps wait shows its finished items under WAITING TO INSTALL with Install now, each saying it waits for that;
// a click runs them, and the group says they're running. No hover text.
import { test, expect, openDesk, deskAllSessions } from "./cue.mjs";
import { groupOf, statusOf } from "./desk.mjs";

const qRow = (dlg, key) => dlg.locator(`.ld-q[data-ld-key="${key}"]`);
const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);
const setLands = (cue, set) => cue.change((st, v) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.lands = { ...(d.lands || {}), set: { ...(d.lands?.set || {}), ...v } }; }, set);

test("How work lands asks when the steps after landing run, only for steps of your own, and saves it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await deskAllSessions(page);
  await page.locator(".dk-strip .dk-ab [data-lands-change]").click();
  const dlg = page.locator(".ld-dialog");
  await dlg.locator('[data-ld-q="after"]').click();
  // Cue's own build, install and restart wait for their install already: no question.
  await expect(qRow(dlg, "after_when")).toHaveCount(0);
  await qRow(dlg, "after").locator('[data-ld-pick="deploy"]').click();
  await dlg.locator("[data-ld-deploy]").fill("fly deploy");
  const when = qRow(dlg, "after_when");
  await expect(when.locator(".ld-label")).toHaveText("When do they run?");
  await expect(when.locator(".ld-seg button")).toHaveText(["As each item lands", "Together, in a batch"]);
  await expect(when.locator('[aria-checked="true"]')).toHaveText("As each item lands");
  await when.locator('[data-ld-pick="queue"]').click();
  await expect(when.locator(".ld-hint")).toContainText("Waiting to install");
  await expect(dlg.locator("[title]")).toHaveCount(0);
  // Nothing after landing: no question.
  await qRow(dlg, "after").locator('[data-ld-pick="nothing"]').click();
  await expect(qRow(dlg, "after_when")).toHaveCount(0);
  await qRow(dlg, "after").locator('[data-ld-pick="deploy"]').click();
  // Picked again, it keeps its command, shown as one line.
  await expect(qRow(dlg, "after").locator(".ld-steps-t")).toHaveText("Deploy with fly deploy");
  // A deploy sends work off this Mac: saved only on Yes.
  await expect(dlg.locator(".ld-qa-yes")).toContainText("Each finished item is then deployed.");
  await dlg.locator("[data-ld=qa-yes]").click();
  await expect.poll(async () => (await cue.calls("desk_lands_set")).at(-1)?.args.lands).toMatchObject({ after_when: "queue", after_steps: ["[Deploy] fly deploy"] });
});

test("a Desk whose steps wait shows its items under WAITING TO INSTALL with Install now, which runs them", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await setLands(cue, { after: "command", after_when: "queue", after_steps: ["npm run build"], after_names: { installing: "Install" } });
  await patchItem(cue, "d3", { state: "finishing", finish: { step: "queued", steps_wait: true, commit: "c71e0b4feed", at: Date.now() } });
  expect(await groupOf(page, "d3")).toBe("WAITING TO INSTALL");
  await expect(statusOf(page, "d3")).toHaveText(/^On main · waits for Install now/);
  const bar = page.locator(".dkn-b-install .dkn-gbar");
  const go = bar.locator("[data-desk-install-now]");
  await expect(go).toHaveText("Install now");
  // Cue's own install due elsewhere doesn't show on it.
  await cue.change((st) => { st.desk.install_at = Date.now() + 10 * 60_000; });
  await expect(statusOf(page, "d3")).toHaveText(/^On main · waits for Install now/);
  // Its own batch's time (#1326): it runs by itself then, counting down.
  await cue.change((st) => { st.desk.steps_due = { cue: Date.now() + 20 * 60_000 }; });
  await expect(statusOf(page, "d3")).toHaveText(/^On main · runs together at .+ · in (19|20)m/);
  await expect(page.locator(".dkn-b-install [title]")).toHaveCount(0);
  await go.click();
  await cue.called("desk_install_now", { project: "cue" });
  // Running: the group says so in place of the button.
  await patchItem(cue, "d3", { finish: { step: "installing", steps_wait: true, now: true, commit: "c71e0b4feed", at: Date.now() } });
  await expect(go).toHaveCount(0);
  await expect(page.locator(".dkn-b-install .dkn-grun")).toContainText("Installing");
  // Named by the Desk's last step.
  await setLands(cue, { after_steps: ["[Deploy] fly deploy"], after_names: { installing: "Deploy" } });
  await patchItem(cue, "d3", { finish: { step: "queued", steps_wait: true, commit: "c71e0b4feed", at: Date.now() } });
  expect(await groupOf(page, "d3")).toBe("WAITING FOR DEPLOY");
  await expect(go).toHaveText("Deploy now");
});
