// Items' groups say what each item is doing (#1444, ui/desk/c.js deskCSorted, ui/desk/list.js deskAtWork): Working is
// only what a session is at right now, from the same list the "N working" counts over the sessions and in the
// Dispatcher's header use; Landing is what finished and waits its turn or lands; Waiting on you as before.
import { test, expect, openDesk } from "./cue.mjs";
import { listOrder } from "./desk.mjs";

const count = (page, key) => page.locator(`.dkn-items .dkn-gh[data-desk2b-group="${key}"] > span`).first();

test("one at work, four landing, one waiting on you: 1 working at the top, and the groups say 1, 4 and 1", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  // #d5's session is at work on it; #d2, #d3, #d4 and #d6 are finished and in the landing line; #d1 asks you.
  await cue.change((st, t) => {
    const its = st.desk.projects.find((x) => x.project === "cue").items;
    for (const id of ["d2", "d3", "d4", "d6"]) Object.assign(its.find((i) => i.id === id), { state: "finishing", finish: { step: "line", at: t } });
  }, await page.evaluate(() => now()));
  await expect(count(page, "working")).toHaveText("1");
  await expect(count(page, "landing")).toHaveText("4");
  await expect(count(page, "you")).toHaveText("1");
  const o = await listOrder(page), at = (h) => o.indexOf(`# ${h}`);
  expect(o.slice(at("WORKING"), at("WORKING") + 2)).toEqual(["# WORKING", "d5"]);
  expect(o.slice(at("LANDING") + 1, at("LANDING") + 5).sort()).toEqual(["d2", "d3", "d4", "d6"]);
  expect(o.slice(at("WAITING ON YOU"), at("WAITING ON YOU") + 2)).toEqual(["# WAITING ON YOU", "d1"]);
  // The "1 working" over the sessions, and the Dispatcher's header, from the same list.
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("1 working");
  await expect(page.locator('.dk-pg[data-desk-page="dispatcher"]')).toContainText("6 items · 1 working");
  // Plain headings, no hover text.
  await expect(page.locator(".dkn-items .dkn-gh[title], .dkn-items .dkn-gh [title]")).toHaveCount(0);
});

test("an item whose session isn't at it now sits under Not at work, and Working's count follows the sessions", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  await expect(count(page, "working")).toHaveText("2");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("2 working");
  // host-lead's turn ends: #d5 is still open, nobody at it.
  await cue.change((st) => { Object.assign(st.sessions.find((s) => s.session_id === "host"), { state: "idle", running: "" }); });
  await expect(count(page, "working")).toHaveText("1");
  await expect(count(page, "idle")).toHaveText("1");
  await expect(page.locator(".dkn-side .dkn-cnt")).toHaveText("1 working");
  expect((await listOrder(page)).includes("# NOT AT WORK")).toBe(true);
});
