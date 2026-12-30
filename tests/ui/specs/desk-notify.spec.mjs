// "Tell me when it lands" (#1761): an item you'll hear about shows a small bell before its title, on its row and on its
// page's head (nothing to press there, #865); its page's ⋯ and its row's ⋯ turn it on or off; and the lead's chat says
// once, as one line with Undo, when Cue set it from your words.
import { test, expect, openDesk } from "./cue.mjs";
import { openMore } from "./desk.mjs";

const patchItem = (cue, id, patch) => cue.change((st, [k, p]) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === k), p); }, [id, patch]);
const row = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`);
const openItem = async (page, id) => {
  await row(page, id).click();
  await expect(page.locator(`.dkn-items .on[data-desk-item="${id}"]`)).toHaveCount(1);
  return page.locator(".dk-right .dkn-sp");
};
const YOURS = [{ title: "", body: "", lead_sid: "lead", at_ms: 1, by_you: true }];

test("a row shows a small bell while you'll hear when it lands, and none otherwise (#1761)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await expect(row(page, "d3").locator(".dkn-bell")).toHaveCount(0);
  await patchItem(cue, "d3", { inbox_when: YOURS });
  const bell = row(page, "d3").locator(".dkn-tt .dkn-bell");   // a Working row
  await expect(bell).toHaveCount(1);
  await expect(bell).toHaveAttribute("aria-label", "You'll hear in your Inbox when it lands");
  await expect(page.locator(".dk-items [title], .dkn-items [title]")).toHaveCount(0);   // no tooltips
  // Its bell sits before the title, on the title's line.
  const [b, t] = [await bell.boundingBox(), await row(page, "d3").locator(".dkn-tt").boundingBox()];
  expect(Math.abs(b.y + b.height / 2 - (t.y + t.height / 2))).toBeLessThan(4);
  await expect(row(page, "d4").locator(".dkn-bell")).toHaveCount(0);
  // An Up next row's, and a lead's own INBOX: when shows it too.
  await patchItem(cue, "d4", { inbox_when: [{ title: "Header fix is in", body: "", lead_sid: "lead", at_ms: 1 }] });
  await expect(row(page, "d4").locator(".dkn-tx .dkn-bell")).toHaveCount(1);
});

test("the item's page turns it on and off in its ⋯, its head shows the bell while on, nothing more to press (#1761)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const pane = await openItem(page, "d3");
  const head = pane.locator(".dkh");
  await expect(head.locator(".dkn-bell")).toHaveCount(0);
  await openMore(pane.locator(".dkh-acts"));
  await pane.locator(".dkh-acts .dk-mi-notify").click();
  await cue.called("desk_item_act", { id: "d3", act: "notify_on" });
  await expect(head.locator(".dkh-n .dkn-bell")).toHaveCount(1);
  await expect(row(page, "d3").locator(".dkn-bell")).toHaveCount(1);
  // Working: still nothing to press in its head but ⋯ and Stop (#865), and no tooltip.
  await expect(head.locator("[data-desk-act]")).toHaveCount(0);
  await expect(head.locator("[title]")).toHaveCount(0);
  await openMore(pane.locator(".dkh-acts"));
  await pane.locator(".dkh-acts .dk-mi-notify").click();
  await cue.called("desk_item_act", { id: "d3", act: "notify_off" });
  await expect(head.locator(".dkn-bell")).toHaveCount(0);
  await expect(row(page, "d3").locator(".dkn-bell")).toHaveCount(0);
});

test("its page's ⋯ and its row's ⋯ have Tell me when it lands, ticked while on (#1761)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const pane = await openItem(page, "d4");
  await openMore(pane.locator(".dkh-acts"));
  const mi = pane.locator('.dkh-acts .dk-mi-notify');
  await expect(mi).toHaveText("Tell me when it lands");
  await expect(mi).toHaveAttribute("aria-checked", "false");
  await mi.click();
  await cue.called("desk_item_act", { id: "d4", act: "notify_on" });
  await expect(row(page, "d4").locator(".dkn-bell")).toHaveCount(1);
  // The row's ⋯ (#839): the same choice, ticked now; it turns it off. (A row at work has Tell me when it's done
  // in its place, #2089: desk-tell-when.spec.mjs.)
  await row(page, "d5").hover();
  await row(page, "d4").hover();
  await row(page, "d4").locator(".dkn-rmore").click();
  const rmi = row(page, "d4").locator(".dk-mi-notify");
  await expect(rmi).toHaveAttribute("aria-checked", "true");
  await rmi.click();
  await cue.called("desk_item_act", { id: "d4", act: "notify_off" });
  await expect(row(page, "d4").locator(".dkn-bell")).toHaveCount(0);
});

test("an item ready to check or done has no toggle: it has gone already, or goes at once (#1761)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const pane = await openItem(page, "d2");
  await expect(page.locator(".dk-mi-notify")).toHaveCount(0);
});

test("Cue setting it from your words shows once in the lead's chat as one line with Undo; Undone after (#1761)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    const at = Math.floor(Date.now() / 1000) - 30;
    d.decisions.unshift({ id: "n1", project: "cue", item_id: "d3", by: "Cue", sid: "", text: "You'll hear in your Inbox when #d3 lands", why: "you asked: \"tell me when #d3 lands\"", at, undo: "can", call: false, act: "notify", change: "d3" });
    d.items.find((i) => i.id === "d3").inbox_when = [{ title: "", body: "", lead_sid: "lead", at_ms: at * 1000, by_you: true, decision: "n1" }];
    st.sessions.find((x) => x.session_id === d.lead.sid).thread = [{ role: "you", text: "tell me when #d3 lands", at_ms: (at - 5) * 1000 }, { role: "agent", text: "Will do.", at_ms: (at + 5) * 1000 }];
  });
  const line = page.locator(".dk-chat .dk-ntrow");
  await expect(line).toHaveCount(1);
  await expect(line.locator(".dk-ntrow-t")).toHaveText("You'll hear in your Inbox when #d3 lands");
  // Its number opens the item.
  await expect(line.locator('.dk-ref[data-desk-chk-item="d3"]')).toHaveText("#d3");
  await line.locator(".dk-ntrow-undo").click();
  await cue.called("desk_undo", { decisionId: "n1" });
  // Undone by Cue: the line says so and keeps its place.
  await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").decisions.find((x) => x.id === "n1").undo = "undone"; });
  await expect(line.locator(".dk-ntrow-undo")).toHaveCount(0);
  await expect(line.locator(".dk-ntrow-done")).toHaveText("Undone");
});
