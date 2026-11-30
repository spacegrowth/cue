// What the lead moved (#374): the Dispatcher's "Activity" tab (named so in #688; "Dispatcher Actions" since #390) lists every move the lead made on its own, newest first, each
// with its item, why and time; older ones load from Cue as you scroll; Clear asks once, then empties it.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";
import { backToLead } from "./desk.mjs";

const s = (ms) => Math.floor(ms / 1000);
const act = (id, item, act, text, why, at) => ({ id, project: "cue", item_id: item, by: "web-lead", sid: "lead", text, why, at: s(at), undo: "none", act });
const DAY = 24 * 60 * 60 * 1000;

test("the lead's own moves stay in a list, newest first, older ones load as you scroll, until you clear it", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1728, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  // The lead's chat has no panel (692dc421): no Hide/Show panel, so Activity is reached by its tab.
  await expect(page.locator('.dk2b-chat [data-desk-panel="dispatcher-hidden"]')).toHaveCount(0);
  // Today's in the Desk's state; 70 older ones only in Cue's database.
  const today = [
    act("t1", "d3", "send_back", "Sent #d3 to web again", "the header still jumps", NOW - 60 * 1000),
    act("t2", "d4", "start", "Started #d4 now, without waiting for a copy", "the user needs it now", NOW - 5 * 60 * 1000),
  ];
  const older = Array.from({ length: 70 }, (_, k) => act(`o${String(k).padStart(2, "0")}`, "d8", "close", `Closed #d8: its work is on main (old ${k})`, "it landed by hand", NOW - (k + 2) * DAY));
  await cue.change((st, { today, older }) => {
    const d = st.desk.projects.find((p) => p.project === "cue");
    d.decisions.push(...today);
    d.moves = older;
  }, { today, older });
  // Its tab and the list's title say "Activity" (#688), never "Moves".
  const all = page.locator('.dk-right .dk-tab[data-desk-tab="moves"]');
  await expect(all).toHaveText("Activity");
  await all.click();
  const list = page.locator(".dk-moves");
  await expect(list.locator(".dk-mv-t")).toHaveText("Activity");
  expect(await page.locator(".dk-right").innerText()).not.toMatch(/\bmoves\b/i);
  const rows = list.locator(".dk-mv:not(.dk-mv-ln)");   // the lead's moves (Activity also holds the lines out of its chats)
  await expect(rows.first()).toContainText("Sent #d3 to web again · the header still jumps");
  await expect(rows.nth(1)).toContainText("Started #d4 now");
  await expect(rows.nth(2)).toContainText("Closed #d8: its work is on main (old 0) · it landed by hand");
  await expect(rows.nth(2).locator(".dk-mv-at")).toContainText(",");   // an older day says its date
  // A page is 30 of Activity's rows (DESK_MOVES_STEP), the ready-to-check line among them since #789.
  const shown = list.locator(".dk-mv");
  await expect(shown).toHaveCount(30);
  // Scrolled to its end: more load. The window is drawn anew whenever older ones come in from Cue, which can take the
  // list's end away mid-scroll (#719): it's looked up again, and the count waited for, until it's there.
  const toEnd = (count, of = shown) => expect(async () => {
    await list.locator("[data-desk-moves-more]").scrollIntoViewIfNeeded({ timeout: 1000 });
    await expect(of).toHaveCount(count, { timeout: 1000 });
  }).toPass({ timeout: 10000 });
  await toEnd(60);
  await toEnd(72, rows);
  await expect(rows.last()).toContainText("(old 69)");
  // Its item's number opens the item: its holder's chat with its bar, its row lit.
  await rows.first().locator('[data-desk-chk-item="d3"]').click();
  // The item's own head leads its holder's chat (#865, 8bdfd866d7): its kind and number.
  await expect(page.locator('.dk-right .dkn-sp[data-desk-page="session"] .dkh[data-desk-head="feature"] .dkh-k')).toHaveText("Feature #d3");
  await expect(page.locator('.dkn-items .dkn-row.on[data-desk-item="d3"]')).toHaveCount(1);
  await backToLead(page);
  await page.locator('.dk-right .dk-tab[data-desk-tab="moves"]').click();
  // Clear asks once; Keep leaves it; Clear again empties it.
  await list.locator("[data-desk-moves-clear]").click();
  await expect(list.locator(".dk-mv-ask")).toHaveText("Clear the whole list?");
  await list.locator("[data-desk-moves-keep]").click();
  await expect(list.locator(".dk-mv-ask")).toHaveCount(0);
  await list.locator("[data-desk-moves-clear]").click();
  await list.locator("[data-desk-moves-clear]").click();
  await expect(rows).toHaveCount(0);
  await expect(list.locator(".dk-empty")).toContainText("stays until you clear it");
  expect((await cue.calls("desk_moves_clear")).length).toBe(1);
});
