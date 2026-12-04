// Pause (#366): a Pause button in the Items head pauses the whole Desk (desk_pause); while paused, "Paused" shows by
// the Items title and the button reads Resume.
import { test, expect, openDesk } from "./cue.mjs";


test("Pause pauses the Desk; while paused it shows Paused and Resume", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const btn = page.locator(".dk-items .dk2b-ih .dk-pz");
  await expect(btn).toHaveText("Pause");
  await expect(page.locator(".dk-items .dk-pz-tag")).toHaveCount(0);
  await btn.click();
  await cue.called("desk_pause", { desk: "cue", on: true });
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").paused = { on: true, since: Date.now(), by: "You", held: 0 }; });
  await expect(page.locator(".dk-items .dk-pz-tag")).toHaveText("Paused");
  await expect(btn).toHaveText("Resume");
  await btn.click();
  await cue.called("desk_pause", { desk: "cue", on: false });
});

// #969: while paused, only paused items move to a PAUSED group (here one whose session the Pause stopped). A finishing
// item stays with the finishing work even when the Pause holds its landing (its commit, the landing line, waiting to
// install), its row saying "Held till you press Resume" (#1322); the install already building and what's ready for you to
// check keep their groups. A line under the Items head says what's paused and held; Resume takes the line away.
test("A paused Desk groups only paused items; finishing ones stay finishing", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const roles = { stopped: "paused", commit: "commit", line: "line", queued: "queued", building: "building", check: "check" };
  const titles = await page.evaluate((roles) => {
    const d = CueBridge.world.state.desk.projects.find((x) => x.project === "cue");
    const base = d.items.find((i) => i.holder) || d.items[0];
    const out = {};
    let n = 0;
    for (const role of Object.keys(roles)) {
      const it = JSON.parse(JSON.stringify(base));
      Object.assign(it, { id: `969${n++}`, title: `Spec 969 ${role}`, stopped: false, waiting: "", paused: null, ask: null });
      const fin = (step) => ({ step, at: Date.now(), question: "", wait: "" });
      if (role === "stopped") Object.assign(it, { state: "paused", paused: [Math.floor(Date.now() / 1000), "the Desk is paused"] });
      else if (role === "check") Object.assign(it, { state: "to_check", finish: null });
      else Object.assign(it, { state: "finishing", finish: fin(roles[role]) });
      d.items.push(it);
      out[role] = it.title;
    }
    // Sent to the window as cue.change does: without it the rows were never drawn (the spec as written in 411427e244).
    CueBridge.emit("state", CueBridge.world.snapshot());
    return out;
  }, roles);
  const band = (k) => page.locator(`.dkn-b-${k}`);
  const where = async (t) => page.locator(".dkn-band").filter({ hasText: t }).first().getAttribute("data-dkn-band");
  // Before the pause: the landings in the working or install groups, none paused.
  const before = {};
  for (const role of ["commit", "line", "queued", "building", "check"]) before[role] = await where(titles[role]);
  await cue.change((st) => {
    st.desk.projects.find((x) => x.project === "cue").paused = { on: true, since: Date.now() - 12 * 60000, by: "You", held: 1, stopped: 1, lands: 3, starts: 1, sends: 0 };
  });
  const line = page.locator(".dk-items .dk-pz-line");
  await expect(line).toContainText("Paused 12m · 1 item stopped · 3 landings held · 1 waiting to start");
  await expect(line).not.toContainText("message");
  await expect(band("paused").locator(".dkn-gh")).toContainText("PAUSED");
  await expect(band("paused")).toContainText(titles.stopped);
  await expect(band("working")).not.toContainText(titles.stopped);
  // Finishing, held for Resume (#1322): still in its own group, never under Paused, and its row says it's held.
  for (const role of ["commit", "line", "queued"]) {
    await expect(band("paused")).not.toContainText(titles[role]);
    expect(await where(titles[role])).toBe(before[role]);
    await expect(page.locator(".dkn-row").filter({ hasText: titles[role] }).first()).toContainText("Held till you press Resume");
  }
  // Untouched: the install building and what's ready to check keep their groups.
  for (const role of ["building", "check"]) {
    await expect(band("paused")).not.toContainText(titles[role]);
    expect(await where(titles[role])).toBe(before[role]);
  }
  // No hover text on any of it.
  await expect(page.locator(".dk-pz-line [title], .dkn-b-paused .dkn-gh[title], .dkn-b-paused [title]")).toHaveCount(0);
  // Resumed: the line goes, and each held landing is back where it was.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.paused = { on: false };
    const it = d.items.find((i) => i.title === "Spec 969 stopped");
    Object.assign(it, { state: "working", paused: null });
  });
  await expect(line).toHaveCount(0);
  for (const role of ["commit", "line", "queued", "building", "check"]) expect(await where(titles[role])).toBe(before[role]);
  await expect(band("paused")).toHaveCount(0);
});
