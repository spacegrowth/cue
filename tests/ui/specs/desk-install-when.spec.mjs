// Every item waiting to install says when it goes in (#999): "installs at 7:36am · in 12m", counting down, while main
// is being tested too; once its half hour is up, what holds it (tests, a session mid-turn, the Desk paused). Its time is
// its own repository's batch (install_due), not another Desk's. An item to check that waits for the install says when.
import { test, expect, openDesk } from "./cue.mjs";
import { fullOf, groupOf } from "./desk.mjs";

const REPO = "/r/cue", OTHER = "/r/site";
/** Item `id` of the cue Desk finishing with `finish` (repo REPO unless it says). */
const fin = (cue, id, f) => cue.change((st, [k, ff]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), { state: "finishing", stopped: false, finish: { repo: "/r/cue", commit: "abc9999", at: Date.now(), ...ff } }); }, [id, f]);
const due = (cue, map) => cue.change((st, m) => { st.desk.install_due = m; const v = Object.values(m); st.desk.install_at = v.length ? Math.min(...v) : 0; }, map);
const testing = (cue, items) => cue.change((st, it) => { st.desk.projects.find((x) => x.project === "cue").landing_now = it && { state: "run", what: "Testing main at 1e01e83", step: "Rust tests", since: Date.now(), note: "", items: it, cmd: false, also: "" }; }, items);

test("a waiting item says when it installs, while tests run too, and what holds it once due (#999)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const t = (await page.evaluate(() => now())) + 12 * 60_000, clock = await page.evaluate((x) => clockAt(x), t);
  const st = fullOf(page, "d5");
  // The row's one sentence (688d38d0ad, #896) says what's next after where it stands: a finishing item is yours to check next.
  const NEXT = ". Next: it's yours to check";
  // Its own repository's time, not the soonest other one's.
  await due(cue, { [REPO]: t, [OTHER]: t - 10 * 60_000 });
  await fin(cue, "d5", { step: "queued" });
  await expect(st).toHaveText(`On main · installs at ${clock} · in 12m${NEXT}`);
  // Main being tested meanwhile: still when it installs, and the test step after it.
  await testing(cue, ["d5"]);
  await expect(st).toHaveText(`On main · installs at ${clock} · in 12m · being tested · Rust tests${NEXT}`);
  // Its turn came and only what a full run passed went in: it waits on tests, and says it installs once they pass.
  await fin(cue, "d5", { step: "queued", wait: "waiting for the full run" });
  await expect(st).toHaveText(`On main · being tested · Rust tests · installs once it passes${NEXT}`);
  await testing(cue, null);
  await expect(st).toHaveText(`On main · waiting on tests · installs once a full run on main passes${NEXT}`);
  // Due, and a session is mid-turn (an install restarts Cue): when it was due and what it waits for.
  const past = (await page.evaluate(() => now())) - 60_000, was = await page.evaluate((x) => clockAt(x), past);
  await due(cue, { [REPO]: past });
  await fin(cue, "d5", { step: "queued" });
  await expect(st).toHaveText(`On main · due ${was} · installs once no session is mid-turn${NEXT}`);
  // The Desk paused: held till Resume.
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").paused = { on: true, since: Date.now(), by: "You", held: 1 }; });
  await expect(st).toHaveText(/^Held till you press Resume · the Desk is paused/);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});

test("an item to check waiting for the install says when the install is (#999)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const t = (await page.evaluate(() => now())) + 20 * 60_000, clock = await page.evaluate((x) => clockAt(x), t);
  await cue.change((st, at) => {
    st.desk.installed_ms = 1;
    st.desk.install_at = at;
    const i = st.desk.projects.find((x) => x.project === "cue").items.find((x) => x.id === "d5");
    Object.assign(i, { state: "to_check", finish: null, commit: "", designs: "", checks: [{ id: "d5", cue: true, at: Date.now(), edited: Date.now() }] });
  }, t);
  const row = page.locator('.dkn-items [data-desk-item="d5"]');
  await expect(row).toContainText(`Waiting for install · installs at ${clock} · in 20m`);
  await cue.change((st) => { st.desk.install_at = 0; });
  await expect(row).toContainText("Waiting for install");
  await expect(row).not.toContainText("installs at");
});

test("an item held by a failed full run stays under Waiting to install, says why, with Install now (#1158)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const st = fullOf(page, "d5");
  await fin(cue, "d5", { step: "queued", wait: "held: a check fails on main" });
  expect(await groupOf(page, "d5")).toBe("WAITING TO INSTALL");
  await expect(st).toHaveText("On main · held: a check fails on main · installs once a full run passes, or with Install now. Next: it's yours to check");
  await expect(page.locator(".dkn-b-install [data-desk-install-now]")).toBeVisible();
  // Installed: to check, under Waiting on you.
  await cue.change((st) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "to_check", finish: { step: "checked", repo: "/r/cue", commit: "abc9999", at: Date.now() } }); });
  expect(await groupOf(page, "d5")).not.toBe("WAITING TO INSTALL");
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});
