// What other Desks sent this Desk (#1123): over Items, every TELL from another Desk's lead and every note on one of
// this Desk's items from someone not of it, as the band between Desks: the sender's Desk, who sent it and its project,
// the item, the words; Dismiss takes one away, Dismiss all every one, and a dismissed one never shows.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const bands = (at) => [
  { from: "website", to: "cue", item: "452", text: "Please pass this design note on: colour dots for Desks.", by: "site-1026", sid: "site", at: at - 60_000, ask: false, answered: 0, asked: 0, reply: false, kind: "note", from_desk: "Docs site", from_project: "website", seen: 0 },
  { from: "desk-gone", to: "cue", item: null, text: "Our API changes on Tuesday.", by: "loops-lead", sid: "x", at: at - 3 * 86_400_000, ask: true, answered: 0, asked: 0, reply: false, kind: "", from_desk: "Loops", from_project: "loops", seen: 0 },
  { from: "website", to: "cue", item: null, text: "Dismissed long ago.", by: "site-lead", sid: "site", at: at - 120_000, ask: false, answered: 0, asked: 0, reply: false, kind: "", from_desk: "Docs site", from_project: "website", seen: at - 100_000 },
  { from: "cue", to: "website", item: null, text: "Sent by this Desk.", by: "lead", sid: "lead", at: at - 30_000, ask: true, answered: 0, asked: 0, reply: false, kind: "", from_desk: "cue", from_project: "cue", seen: 0 },
];

for (const scheme of ["light", "dark"]) {
  test(`messages from other Desks show over Items as bands till dismissed (${scheme}) (#1123)`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1500, height: 950 });
    await cue.open("desk");
    await openDesk(page);
    await cue.change((st, { list }) => {
      const site = st.desk.projects.find((p) => p.project === "website");
      site.name = "Docs site";
      st.desk.projects.find((p) => p.project === "cue").bands = list;
    }, { list: bands(NOW) });
    const strip = page.locator(".dkn-items [data-desk-from-desks]");
    await expect(strip).toHaveCount(1);
    await expect(strip.locator(".dk-fd-h")).toContainText("From other Desks 2");
    const band = strip.locator(".dk-band");
    await expect(band).toHaveCount(2);
    // Newest first: the note on this Desk's item, from a session of the Docs site Desk.
    const note = band.nth(0);
    await expect(note.locator(".dk-band-desk")).toHaveText("Docs site Desk");
    await expect(note.locator(".dk-band-who")).toHaveText("site-1026 · website");
    await expect(note.locator(".dk-band-sub")).toContainText("#452");
    await expect(note.locator(".dk-band-t")).toHaveText("Please pass this design note on: colour dots for Desks.");
    await expect(note.locator(".dk-band-f")).toContainText("A note on #452");
    // From a Desk no longer loaded, three days ago: still shown, by the name it had.
    const old = band.nth(1);
    await expect(old.locator(".dk-band-desk")).toHaveText("Loops Desk");
    await expect(old.locator(".dk-band-who")).toHaveText("loops-lead · loops");
    await expect(old.locator(".dk-band-age")).toHaveText("3d");
    await expect(strip).not.toContainText("Dismissed long ago.");
    await expect(strip).not.toContainText("Sent by this Desk.");
    const css = await note.evaluate((e) => { const c = getComputedStyle(e); return [c.borderLeftWidth, c.backgroundColor, getComputedStyle(e.closest(".dk-card")).backgroundColor]; });
    expect(css[0]).toBe("0px");
    expect(css[1]).not.toBe(css[2]);
    await expect(note.locator("[title]")).toHaveCount(0);
    // Dismiss: that one goes.
    await note.getByRole("button", { name: "Dismiss" }).click();
    expect(cue.called("desk_band_seen", { project: "cue", key: `website>cue@${NOW - 60_000}` })).toBeTruthy();
    await expect(band).toHaveCount(1);
    await expect(strip.getByRole("button", { name: "Dismiss all" })).toHaveCount(0);
    await band.first().getByRole("button", { name: "Dismiss" }).click();
    await expect(page.locator("[data-desk-from-desks]")).toHaveCount(0);
  });
}

test("Dismiss all takes every band from other Desks away (#1123)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, { list }) => { st.desk.projects.find((p) => p.project === "cue").bands = list; }, { list: bands(NOW) });
  await page.locator("[data-desk-from-desks]").getByRole("button", { name: "Dismiss all" }).click();
  expect(cue.called("desk_band_seen", { project: "cue", key: "" })).toBeTruthy();
  await expect(page.locator("[data-desk-from-desks]")).toHaveCount(0);
});
