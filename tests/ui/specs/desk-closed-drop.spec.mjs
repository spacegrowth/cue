// A closed Desk (#1144) shows its items with no box or item menus, but an item there can still be dropped: its page's
// ⋯ and its row's hold Drop this item alone (two presses, as everywhere), and nothing else of an open Desk's menu.
import { test, expect, openDesk } from "./cue.mjs";
import { openMore } from "./desk.mjs";

const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`);

/** The Desk open, then closed under it: its sessions gone. */
async function closed(page, cue) {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").closed = true; });
}

test("an item on a closed Desk can be dropped from its page: its ⋯ holds Drop this item alone", async ({ page, cue }) => {
  await closed(page, cue);
  await row(page, "d6").first().click();
  const right = page.locator('.dk-right .dkn-sp[data-desk-page="item"]');
  await openMore(right);
  const items = right.locator(".dk-moremenu [role='menuitem']");
  await expect(items).toHaveText(["Drop this item"]);
  await items.click();
  await expect(items).toHaveText(["Drop it"]);
  await items.click();
  await cue.called("desk_item_act", { id: "d6", act: "drop" });
});

test("an item on a closed Desk can be dropped from its row's ⋯ too", async ({ page, cue }) => {
  await closed(page, cue);
  const dots = row(page, "d5").locator(":scope > .dkn-rwrap > .dkn-rmore");
  await row(page, "d5").hover();
  await dots.click();
  const menu = page.locator(".dkn-items .dkn-rwrap .dk-moremenu [role='menuitem']");
  await expect(menu).toHaveText(["Drop this item"]);
});
