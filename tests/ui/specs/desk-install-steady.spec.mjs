// Install now, through the install's steps (#966): the group's line goes to "Building Cue" once, at the press, and after
// that only its step word changes; each item's own sentence says where it stands on main (desk/desk.js deskFinStep: the
// Now column whose words matched the group's line went in 688d38d0ad, #896); no row moves, however each step stamps
// them; a moment where the Desk briefly has no word of the install yet doesn't bring Install now back.
import { test, expect, openDesk } from "./cue.mjs";
import { listOrder, statusOf } from "./desk.mjs";

const names = (cue, n) => cue.change((st, v) => { const d = st.desk.projects.find((x) => x.project === "cue"); d.lands = { ...(d.lands || {}), set: { ...(d.lands?.set || {}), after_names: v } }; }, n);
/** Items `ids` at install step `step`, each stamped now (as the hub stamps every step), the last one first in the store. */
const step = (cue, ids, step) => cue.change((st, [ids, step]) => {
  const d = st.desk.projects.find((x) => x.project === "cue"), t = Date.now();
  for (const id of ids) Object.assign(d.items.find((i) => i.id === id).finish, { step, at: t, tag: "desk-1" });
  d.items.reverse();
}, [ids, step]);
const install = (cue, step, began) => cue.change((st, [step, began]) => { st.desk.install = step && { step, tag: "desk-1", at: Date.now(), began, items: ["d3", "d5"], project: "cue" }; }, [step, began]);

test("Install now: the line reads Building Cue at once and then changes only its step; rows keep their places (#966)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await names(cue, { building: "Build", installing: "Install", starting: "Restart" });
  const t0 = Date.now();
  await cue.change((st, t0) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    for (const [id, at] of [["d3", t0 - 120000], ["d5", t0 - 60000]]) Object.assign(d.items.find((i) => i.id === id), { state: "finishing", finish: { step: "queued", commit: "c71e0b4feed", at } });
  }, t0);
  const bar = page.locator(".dkn-b-install .dkn-gbar");
  const rows = async () => (await listOrder(page)).filter((x) => x === "d3" || x === "d5");
  await expect.poll(rows).toEqual(["d3", "d5"]);
  const y = async () => page.locator('.dkn-items [data-desk-item="d3"]').evaluate((el) => Math.round(el.getBoundingClientRect().top));
  // d3 and d5 just went into the waiting group, gliding there (board_motion.js): their place is where they come to rest.
  await expect.poll(() => page.locator('.dkn-items [data-desk-item="d3"]').evaluate((el) => el.getAnimations().length)).toBe(0);
  const y0 = await y();

  await bar.locator("[data-desk-install-now]").click();
  await expect(bar).toHaveText(/^Building Cue · /);
  await expect(statusOf(page, "d3")).toHaveText("On main · Install now: starting. Next: it's yours to check");
  expect(await y()).toBe(y0);
  // The Desk has no word of the install yet (its items still waiting, Install now said): still Building Cue.
  await expect(bar.locator("[data-desk-install-now]")).toHaveCount(0);

  const began = Date.now();
  // Each step by the name the Desk gives it (after_names), since when (the clock is fixed at 5pm).
  for (const [s, word, name] of [["building", "Building Cue", "Build"], ["installing", "Installing", "Install"], ["starting", "Restarting", "Restart"]]) {
    await install(cue, s, began);
    await step(cue, ["d5", "d3"], s);
    await expect(bar).toHaveText(new RegExp(`^${word} · `));
    await expect(bar.locator("[data-desk-install-now]")).toHaveCount(0);
    for (const id of ["d3", "d5"]) await expect(statusOf(page, id)).toHaveText(`On main · ${name} · since 5pm. Next: it's yours to check`);
    // The order they got there, and the same place on screen, whatever each step stamped.
    expect(await rows()).toEqual(["d3", "d5"]);
    expect(await y()).toBe(y0);
  }
  // Between two of the installer's words, a look that finds none (the items still say their step): no flicker back.
  await install(cue, null);
  await expect(bar).toHaveText(/^Restarting · /);
  await expect(page.locator(".dkn-items [title]")).toHaveCount(0);
});
