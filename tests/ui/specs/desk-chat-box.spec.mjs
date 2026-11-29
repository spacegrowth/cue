// Every chat's box on the Desk is the Board's (chat/compose.js chatSendBox, plan step 6): a session's page, an item's and a
// crew member's gain the "/" menu, Send at (the clock) and Queue while the session works. Only where Send goes differs:
// an item's words still go as a note on the item, a crew member's through its lead, and a "/" line as the session's.
import { test, expect, openDesk } from "./cue.mjs";

const foot = (page) => page.locator(".dk-right .foot:not(.held) .composer");
const box = (page) => foot(page).locator("textarea");
const send = (page) => foot(page).locator(".btn.send");
const clock = (page) => foot(page).locator("[data-send-at-open]");
const toSession = (cue) => cue.calls("send_to_session").then((c) => c.map((x) => ({ sid: x.args.sessionId, text: x.args.text })));
const itemActs = (cue) => cue.calls("desk_item_act").then((c) => c.map((x) => ({ id: x.args.id, act: x.args.act, text: x.args.text })));

test("a session's chat on the Desk: the \"/\" menu, the Send-at clock, and Queue while it works", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  await expect(clock(page)).toHaveCount(1);
  await expect(clock(page)).toHaveAttribute("aria-label", "Send at a time");
  await expect(clock(page)).not.toHaveAttribute("title", /.*/);
  // At work: Send says Queue, as on the Board.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "host").state = "working"; });
  await expect(send(page)).toHaveText("Queue");
  await box(page).click();
  await page.keyboard.type("/");
  await expect(foot(page).locator(".cmd-menu .cmd-row").first()).toBeVisible();
  // Esc closes the menu and keeps what's typed.
  await page.keyboard.press("Escape");
  await expect(foot(page).locator(".cmd-menu")).toHaveCount(0);
  await expect(box(page)).toHaveValue("/");
  // The clock opens Send at under the box, for this session.
  await box(page).fill("look at the logs");
  await clock(page).click();
  await expect(foot(page).locator(".send-at-bar")).toBeVisible();
  await foot(page).locator("[data-send-at-go]").click();
  await cue.called("send_at", { sessionId: "host", text: "look at the logs" });
  // Idle: Send.
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await expect(send(page)).toHaveText("Send");
  await expect(clock(page)).toHaveCount(1);
});

test("an item's page: its words still go as a note on the item, a \"/\" line to its holder's session", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect(clock(page)).toHaveCount(1);
  await box(page).click();
  await page.keyboard.type("Check the narrow window too");
  await send(page).click();
  await expect.poll(() => itemActs(cue)).toEqual([{ id: "d5", act: "note", text: "Check the narrow window too" }]);
  expect(await toSession(cue), "a note, not a plain message to the session").toEqual([]);
  await expect(box(page)).toHaveValue("");
  // A "/" command runs as its holder's, never as a note.
  const holder = await page.evaluate(() => deskHolderSid(deskItem(deskSelection(), "d5")));
  await box(page).fill("/compact");
  await page.keyboard.press("Escape");
  await send(page).click();
  await expect.poll(() => toSession(cue)).toEqual([{ sid: holder, text: "/compact" }]);
  expect(await itemActs(cue), "no second note").toHaveLength(1);
});

test("a crew member's page: the clock; Send at keeps it for its lead, about the crew member", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "crew", lead: "lead", agent: "id-search" }));
  await box(page).fill("keep the field narrow");
  await clock(page).click();
  await foot(page).locator("[data-send-at-go]").click();
  await cue.called("send_at", { sessionId: "lead", text: "About search-centre: keep the field narrow" });
});
