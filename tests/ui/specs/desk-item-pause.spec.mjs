// An item's ⋯ menu has Pause and Park on every item not done or parked, whatever its state (#982, #1727), and Resume
// on a paused one, in its row's ⋯ in the item list and on its page. Pause is the lead's PAUSE: on it (its holder stops
// at a safe point and keeps it), Resume its RESUME:; the item moves into the Paused group at once and back on Resume.
import { test, expect, openDesk } from "./cue.mjs";
import { openMore } from "./desk.mjs";

const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`);
const dots = (page, id) => row(page, id).locator(":scope > .dkn-rwrap > .dkn-rmore");
const menu = (page) => page.locator(".dkn-items .dkn-rwrap .dk-moremenu");
const band = (page, k) => page.locator(`.dkn-items .dkn-b-${k}`);
const TITLE = "Hosted sessions can't open the canvas";

test("a row's ⋯: Pause on an item at work moves it to Paused; Resume there moves it back", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await expect(band(page, "working")).toContainText(TITLE);
  await dots(page, "d5").click();
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Open", "Open its chat", "Pause", "Park", "Drop this item"]);
  await menu(page).locator('[data-desk-act="pause"]').click();
  await cue.called("desk_item_act", { id: "d5", act: "pause" });
  await expect(menu(page)).toHaveCount(0);
  await expect(band(page, "paused")).toContainText(TITLE);
  await expect(band(page, "working")).not.toContainText(TITLE);
  await dots(page, "d5").click();
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Resume", "Park", "Drop this item"]);
  await menu(page).locator('[data-desk-act="resume"]').click();
  await cue.called("desk_item_act", { id: "d5", act: "resume" });
  await expect(band(page, "working")).toContainText(TITLE);
  await expect(band(page, "paused")).toHaveCount(0);
});

test("its page's ⋯: Pause while at work, Resume while paused, and it says you paused it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await row(page, "d5").click();
  const side = page.locator(".dk-right");
  await openMore(side);
  const items = side.locator(".dk-moremenu [role='menuitem']");
  await expect(items).toHaveText(["Pause", "Park"]);
  await items.first().click();
  await cue.called("desk_item_act", { id: "d5", act: "pause" });
  await expect(band(page, "paused")).toContainText(TITLE);
  await expect(side.locator(".dkh-st")).toHaveText("Paused");   // where it stands, in the header since #865 (a1c241a979); its quiet line says who has it
  await openMore(side);
  await expect(items).toHaveText(["Resume", "Park"]);
  await items.first().click();
  await cue.called("desk_item_act", { id: "d5", act: "resume" });
  await expect(band(page, "working")).toContainText(TITLE);
});

test("Pause and Park on an item in every other state: ready to check, queued, new, finishing; Resume on each once paused", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const t = Math.floor(Date.now() / 1000);
    d.items.push({ id: "n1", project: "cue", kind: "task", title: "Tidy the header", state: "new", created: t, updated: t, holder: null, after: null, from: "you" });
    d.items.push({ id: "f1", project: "cue", kind: "bug", title: "Footer overlaps", state: "finishing", created: t, updated: t, holder: { sid: "s2", name: "cue-two", kind: "session" }, after: null, finish: { step: "queued", at: Date.now(), question: "" } });
  });
  // Ready to check (d2), queued (d4), new (n1), finishing (f1): each has Pause and Park in its row's ⋯.
  for (const id of ["d2", "d4", "n1", "f1"]) {
    await dots(page, id).click();
    await expect(menu(page).locator('[data-desk-act="pause"]')).toHaveCount(1);
    await expect(menu(page).locator('[data-desk-act="park"]')).toHaveCount(1);
    await menu(page).locator('[data-desk-act="pause"]').click();
    await cue.called("desk_item_act", { id, act: "pause" });
    await dots(page, id).click();
    await expect(menu(page).locator('[data-desk-act="resume"]')).toHaveCount(1);
    await expect(menu(page).locator('[data-desk-act="pause"]')).toHaveCount(0);
    await menu(page).locator('[data-desk-act="resume"]').click();
    await cue.called("desk_item_act", { id, act: "resume" });
  }
  // Parked: Start, not Pause or Park.
  await dots(page, "n1").click();
  await menu(page).locator('[data-desk-act="park"]').click();
  await cue.called("desk_item_act", { id: "n1", act: "park" });
  await page.locator('.dkn-items [data-desk-c-fold="parked"]').click();
  await dots(page, "n1").click();
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Start", "Drop this item"]);
});

test("no Resume on one paused with the Desk while the Desk is paused", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // The Desk's Pause stopped it: its Resume, not the item's, picks it up.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.paused = { on: true, since: Date.now(), by: "You", held: 0, stopped: 1 };
    Object.assign(d.items.find((i) => i.id === "d5"), { state: "paused", paused: [Math.floor(Date.now() / 1000), "the Desk is paused"] });
  });
  await expect(band(page, "paused")).toContainText(TITLE);
  await dots(page, "d5").click();
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Park", "Drop this item"]);
});

test("Park on an item asking you and on one at work, its session here or on another machine: in its row's ⋯ and its page's (#1782)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const t = Math.floor(Date.now() / 1000);
    const there = (id, title, state) => ({ id, project: "cue", kind: "bug", title, state, created: t, updated: t, now_on: true, after: null, latest: state === "needs_you" ? "A or B?" : "", holder: { sid: "s2", name: "cue-two", kind: "session", machine: "box" }, machine: "box", remote: { machine: "box", folder: "/work/cue", branch: `desk/${id}` } });
    d.items.push(there("r1", "Footer on the other machine", "working"), there("r2", "Sidebar asks which way", "needs_you"));
  });
  // d1 asks you, d5 is at work here; r2 asks you, r1 is at work, both on another machine.
  await expect(band(page, "blocked")).toContainText("Sidebar asks which way");
  for (const id of ["d1", "d5", "r1", "r2"]) {
    await dots(page, id).click();
    await expect(menu(page).locator('[data-desk-act="park"]')).toHaveCount(1);
    await page.keyboard.press("Escape");
    await row(page, id).click();
    const side = page.locator(".dk-right");
    await openMore(side);
    await expect(side.locator('.dk-moremenu [data-desk-act="park"]')).toHaveCount(1);
    await side.locator('.dk-moremenu [data-desk-act="park"]').click();
    await cue.called("desk_item_act", { id, act: "park" });
  }
});
