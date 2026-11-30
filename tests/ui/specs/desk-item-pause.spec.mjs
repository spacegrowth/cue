// An item's ⋯ menu has Pause on an item at work and Resume on a paused one (#982), in its row's ⋯ in the item list
// and on its page; any other item shows neither. Pause is the lead's PAUSE: on it (its holder stops at a safe point
// and keeps it), Resume its RESUME:; the item moves into the Paused group at once and back to Working on Resume.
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
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Pause", "Drop this item"]);
  await menu(page).locator('[data-desk-act="pause"]').click();
  await cue.called("desk_item_act", { id: "d5", act: "pause" });
  await expect(menu(page)).toHaveCount(0);
  await expect(band(page, "paused")).toContainText(TITLE);
  await expect(band(page, "working")).not.toContainText(TITLE);
  await dots(page, "d5").click();
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Resume", "Drop this item"]);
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
  await expect(items).toHaveText(["Pause"]);
  await items.first().click();
  await cue.called("desk_item_act", { id: "d5", act: "pause" });
  await expect(band(page, "paused")).toContainText(TITLE);
  await expect(side.locator(".dkh-st")).toHaveText("Paused");   // where it stands, in the header since #865 (a1c241a979); its quiet line says who has it
  await openMore(side);
  await expect(items).toHaveText(["Resume"]);
  await items.first().click();
  await cue.called("desk_item_act", { id: "d5", act: "resume" });
  await expect(band(page, "working")).toContainText(TITLE);
});

test("neither Pause nor Resume on an item not at work, nor Resume on one paused with the Desk while it's paused", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // Ready to check, queued: neither.
  for (const id of ["d2", "d4"]) {
    await dots(page, id).click();
    await expect(menu(page).locator('[data-desk-act="pause"], [data-desk-act="resume"]')).toHaveCount(0);
    await page.keyboard.press("Escape");
  }
  // The Desk's Pause stopped it: its Resume, not the item's, picks it up.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.paused = { on: true, since: Date.now(), by: "You", held: 0, stopped: 1 };
    Object.assign(d.items.find((i) => i.id === "d5"), { state: "paused", paused: [Math.floor(Date.now() / 1000), "the Desk is paused"] });
  });
  await expect(band(page, "paused")).toContainText(TITLE);
  await dots(page, "d5").click();
  await expect(menu(page).locator('[role="menuitem"]')).toHaveText(["Drop this item"]);
});
