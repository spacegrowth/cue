// Cancel beside Send again (#1657) only while Cue still holds the message: a Desk send that couldn't go, in the lead's
// chat or an item's. Cancel takes it out of the chat and sends nothing. Once handed to a session or the lead (it didn't
// go in there, or is queued in it), no Cancel: Cue can't take it back. One still on its way has a Cancel of its own
// after a few seconds (#1790, send-cancel.spec.mjs): Cue stops trying. (Kept in Cue for a busy session has its own
// Edit · Send now · Cancel, typing-edges.spec.mjs.)
import { test, expect, openDesk } from "./cue.mjs";

const openCard = (page, id) => page.locator(`.nrow[data-big="${id}"]`).click();
const markLastYours = (cue, sid, fields) => cue.change((st, [sid, fields]) => {
  const s = st.sessions.find((x) => x.session_id === sid);
  Object.assign(s.thread.filter((e) => e.role === "you").pop(), fields);
}, [sid, fields]);

test("a message already handed to a session shows no Cancel: didn't go, didn't wake, just handed over or queued in it", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await openCard(page, "n1");
  const chat = page.locator(".active-pane");
  await markLastYours(cue, "relay", { unsent: true });
  await expect(chat.locator(".cv-you.unsent").last().locator('[data-act="resend"]')).toHaveText("Send again");
  await expect(chat.getByRole("button", { name: "Cancel" })).toHaveCount(0);
  await markLastYours(cue, "relay", { unsent: true, no_wake: true });
  await expect(chat.locator(".cv-you.unsent").last().locator("button")).toHaveText(["Try again", "Send to a fresh session"]);
  await markLastYours(cue, "relay", { unsent: false, no_wake: false, pending: true, step: "delivered", at_ms: Date.now() });
  await expect(chat.locator(".cv-you.pending").last()).toContainText("Delivered");
  await expect(chat.getByRole("button", { name: "Cancel" })).toHaveCount(0);
  await cue.change((st) => { const s = st.sessions.find((x) => x.session_id === "relay"); s.queued = { role: "you", text: "and the footer", at_ms: Date.now(), images: [] }; });
  await expect(chat.locator('[data-act="send-now"]')).toHaveCount(1);
  await expect(chat.getByRole("button", { name: "Cancel" })).toHaveCount(0);
});

test("a message handed to the lead shows no Cancel once it's there", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("desk_send", () => ({ sid: "lead" }));
  const box = page.locator('.dk-right textarea[data-text^="desk:"]');
  await box.fill("Footer too");
  await box.press("Enter");
  await cue.called("desk_send", { project: "cue", text: "Footer too" });
  await expect(page.locator(".dk-chat .msg-failed")).toHaveCount(0);
  await expect(page.locator(".dk-chat").getByRole("button", { name: "Cancel" })).toHaveCount(0);
});

test("the lead's chat: a send that didn't go offers Cancel, which drops it without sending", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.override("desk_send", () => { throw "offline"; });
  const box = page.locator('.dk-right textarea[data-text^="desk:"]');
  await box.fill("Footer too");
  await box.press("Enter");
  const bad = page.locator(".dk-chat .cv-you.msg-failed", { hasText: "Footer too" });
  await expect(bad.locator(".msg-line")).toHaveText("! Couldn't send · offline · Send again · Cancel");
  await bad.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".dk-chat .cv-you", { hasText: "Footer too" })).toHaveCount(0);
  expect(await cue.calls("desk_send")).toHaveLength(1);
});

test("an item's chat: a note Cue says didn't go offers Cancel, which lets it go for good", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), it = d.items.find((i) => i.id === "d5");
    Object.assign(it, { state: "working" });
    d.decisions.unshift({ id: "lost1", project: "cue", item_id: "d5", by: "You", sid: "", text: "Check the narrow window too", why: `to ${it.holder.name}`, at: Date.now() / 1000, undo: "none", call: false, delivery: { session_id: it.holder.sid, text: "About #d5 (x): Check the narrow window too", at_ms: Date.now(), went: "failed: Cue stopped before it went" } });
  });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').click();
  const fail = page.locator(".dk-right .dkn-sp [data-desk-chat] .msg-line.ml-failed");
  await expect(fail).toContainText("Send again · Cancel");
  await fail.getByRole("button", { name: "Cancel" }).click();
  await cue.called("desk_item_act", { id: "d5", act: "cancel_msg", text: "lost1" });
  await expect(fail).toHaveCount(0);
  expect((await cue.calls("desk_item_act")).filter((c) => c.args.act === "retry")).toEqual([]);
});

test("Cue stopped before it went, but its holder has it: Cancel says it went after all, and it's no longer red", async ({ cue, page }) => {
  await cue.open("desk");
  const text = "About #d5 (x): Check the narrow window too";
  await cue.change((st, text) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), it = d.items.find((i) => i.id === "d5");
    Object.assign(it, { state: "working" });
    const at = Date.now();
    d.decisions.unshift({ id: "lost2", project: "cue", item_id: "d5", by: "You", sid: "", text: "Check the narrow window too", why: `to ${it.holder.name}`, at: at / 1000, undo: "none", call: false, delivery: { session_id: it.holder.sid, text, at_ms: at, went: "failed: Cue stopped before it went" } });
    const s = st.sessions.find((x) => x.session_id === it.holder.sid);
    s.thread = [...(s.thread || []), { role: "you", text, at_ms: at, images: [], delivery: [{ at_ms: at, what: "taken: its prompt hook" }] }];
  }, text);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').click();
  const fail = page.locator(".dk-right .dkn-sp [data-desk-chat] .msg-line.ml-failed");
  await expect(fail).toContainText("Send again · Cancel");
  await fail.getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator(".toast")).toContainText("it went after all");
  await expect(fail).toHaveCount(0);
});

test("an item's own send that couldn't go: Cancel takes it off the page and nothing is sent", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.locator('[data-desk-item="d2"]').click();
  await page.locator('.dk-right .dkn-hc [data-desk-act="send_back"]').click();
  await cue.override("desk_item_act", () => { throw "offline"; });
  await page.locator(".dk-right .dkn-ibback .dk-sb textarea").fill("Still loses focus");
  await page.locator('.dk-right .dkn-ibback [data-desk-act="back_go"]').click();
  const bad = page.locator(".dk-right .cv-you.msg-failed", { hasText: "Still loses focus" });
  await expect(bad.locator(".msg-line")).toHaveText("! Couldn't send · offline · Send again · Cancel · sent back");
  const tries = (await cue.calls("desk_item_act")).length;
  await bad.getByRole("button", { name: "Cancel" }).click();
  await expect(bad).toHaveCount(0);
  expect(await cue.calls("desk_item_act")).toHaveLength(tries);
});
