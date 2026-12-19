// A link to an item moved to another Desk (#1730): wherever it shows (the lead's chat, an item's page, Activity, the
// Inbox), a click switches to the Desk the item is on now with the item open; it never stays on this Desk with
// nothing open, and never drops an item's page for the Desk's main view. "w1" stands for an item the cue Desk's lead
// moved to the website Desk: it is on website's list, not cue's.
import { test, expect, openDesk } from "./cue.mjs";

const where = (page) => page.evaluate(() => [view, deskSelection(), deskOpen?.kind, deskOpen?.id]);
const landed = (page) => expect.poll(() => where(page)).toEqual(["desk", "website", "item", "w1"]);
const say = (page, sid, text, role = "agent") => page.evaluate(([s, t, r]) => { sessionOf(s).thread.push({ at_ms: Date.now(), role: r, text: t }); renderMain(); }, [sid, text, role]);
const moved = { id: "mv1", project: "cue", item_id: "w1", by: "lead", sid: "lead", text: "Moved #w1 to website", why: "the website Desk owns it", undo: "none", act: "move" };

test("from the lead's chat: the item's link opens it on the Desk it moved to", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await say(page, "lead", "I moved #w1 to the website Desk; its lead routes it there.");
  const link = page.locator(".dk-chat .cv-agent").last().locator('[data-desk-chk-item="w1"]');
  await expect(link).toHaveAttribute("data-desk-project", "website");
  await link.click();
  await landed(page);
  await expect(page.locator('.dkn-card .dkn-row.on[data-desk-item="w1"]')).toHaveCount(1);
});

// It used to shut this page and leave the Desk's main view (its list and the lead's chat) in its place.
test("from an item's page: a link in its session's chat opens the moved item on its Desk", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  const sid = await page.evaluate(() => { deskShow({ kind: "item", id: "d3" }); return deskHolderSid(deskItem("cue", "d3")); });
  expect(sid).toBeTruthy();
  await say(page, sid, "That part is #w1 now, on the website Desk.");
  await page.locator('.dk2b-open [data-desk-chk-item="w1"]').last().click();
  await landed(page);
});

test("from Activity: the move's item chip opens it on the Desk it went to", async ({ cue, page }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, m) => { const d = st.desk.projects.find((p) => p.project === "cue"); d.decisions.push({ ...m, at: Math.floor(now() / 1000) }); }, moved);
  await page.locator('.dk-right .dk-tab[data-desk-tab="moves"]').click();
  const chip = page.locator('.dk-moves [data-desk-chk-item="w1"]').first();
  await expect(chip).toHaveCount(1);
  await chip.click();
  await landed(page);
});

test("from the Inbox: an item number in a message is a link that opens it on the Desk it's on now", async ({ cue, page }) => {
  await cue.open("desk");
  const at = await page.evaluate(() => now());
  await cue.emit("inbox", [{ id: "m1730", kind: "msg", run_id: "", session_id: "lead", title: "Handed one on", body: "I handed #w1 to the website Desk.", said: "", at_ms: at - 60000, read_ms: null, done_ms: null }]);
  await page.locator('.switch-view [data-view="inbox"]').click();
  await page.locator('.inb-list [data-inb-row="rec:m1730"]').click();
  const link = page.locator('.inb-rd .inb-msg a[data-desk-chk-item="w1"]');
  await expect(link).toHaveText("#w1");
  await link.click();
  await landed(page);
});

test("from the Inbox: Open on the Desk made before the move still opens the item where it went", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // As the Inbox's "Open on the Desk" calls it, with the Desk the item was on when the message came.
  await page.evaluate(() => openInDesk("cue", "w1"));
  await landed(page);
});