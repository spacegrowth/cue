// Every session's chat has Decisions (step 5 of docs/chat-surfaces-inventory.md): Chat · Activity · Decisions · Agents ·
// Scripts · Files on the Board and on the Desk's session and item pages. Its list is the session's own judgment calls
// and its crew's (its crew log's DECIDED lines, the rows its chat shows with Undo this), then the Desk's calls it made;
// the tab shows no count (#1090). Undo on a logged call does what the chat's Undo this does
// (crew_go_back); on a Desk call, what the Desk's list does (desk_undo). The calls stay in the chat too.
import { test, expect, openDesk } from "./cue.mjs";

const TEAM_ASK = "n1793984390004";
/** The lead's crew log: a step (nothing to undo) and its judgment call. */
const callLog = (cue) => cue.change((st) => {
  const lead = st.sessions.find((s) => s.session_id === "lead"), t = lead.thread;
  lead.crew_log = [
    { id: "d1-0", at_ms: t[1].at_ms + 1, who: "handoff", call: "call-handoff", kind: "fixes", what: "Reviewed: 1 should-fix. Sent the fix back", why: "the list is cut at 8" },
    { id: "d2-0", at_ms: t[1].at_ms + 2, who: "lead", kind: "decided", what: "Kept the list cut at 8", why: "the board has no room for more" },
  ];
});

test("a Board chat has Decisions after Activity, with no count after it; Undo there is the chat's Undo this", async ({ cue, page }) => {
  await cue.open("world-team");
  await page.locator(`.nrow[data-big="${TEAM_ASK}"]`).click();
  await callLog(cue);
  const pane = page.locator(".active-pane");
  const tabs = pane.locator(".stabs .stab");
  await expect(tabs.nth(0)).toHaveText("Chat");
  await expect(tabs.nth(1)).toHaveText("Activity");
  await expect(tabs.nth(2)).toHaveText("Decisions");
  await expect(tabs.nth(3)).toHaveText(/^Agents/);
  await expect(tabs.nth(4)).toHaveText(/^Scripts/);
  // The call is in the chat at its time, with Undo this, as before.
  const inChat = pane.locator('.ap-chat .cp-dec[data-key="cd:d2-0"] [data-act=crew-back]');
  await expect(inChat).toHaveText("Undo this");
  await tabs.nth(2).click();
  await expect(tabs.nth(2)).toHaveClass(/\bon\b/);
  const list = pane.locator("[data-bg-slot] [data-chat-decs]");
  await expect(list.locator(".dk-lr")).toHaveCount(1);
  await expect(list.locator(".dk-lr")).toContainText("Kept the list cut at 8");
  await expect(list.locator(".dk-lr")).toContainText("the board has no room for more");
  await expect(list, "a step isn't a decision").not.toContainText("Reviewed: 1 should-fix");
  await expect(pane.locator(".ap-chat"), "the chat is hidden under the tab").toBeHidden();
  // Undo opens what it would change (#1559); its Undo it is the chat's own button's click (app/clicks_chat.js
  // crew-back), for the same call, and takes no answer.
  await list.locator(".dk-lr [data-desk-undo-pv]").click();
  await expect(list.locator(".dk-uv")).toContainText("Undo would change");
  await expect(list.locator(".dk-uv textarea")).toHaveCount(0);
  const undo = list.locator(".dk-uv [data-act=crew-back]");
  await expect(undo).toHaveText("Undo it");
  for (const k of ["act", "sid", "id"]) await expect(undo, `data-${k}`).toHaveAttribute(`data-${k}`, await inChat.getAttribute(`data-${k}`));
  await undo.click();
  await cue.called("crew_go_back", { sessionId: "lead", id: "d2-0" });
  await expect(list.locator(".dk-u")).toHaveText("Undo asked");
  await expect(list.locator("[title]")).toHaveCount(0);
  // Back on Chat: the call is still there.
  await tabs.nth(0).click();
  await expect(pane.locator('.ap-chat .cp-dec[data-key="cd:d2-0"]')).toBeVisible();
});

test("a Board chat with no calls still shows Decisions, saying it has none", async ({ cue, page }) => {
  await cue.open("board-waiting");
  await page.locator('.nrow[data-big="n1"]').click();
  const tab = page.locator('.active-pane .stab[data-bg-tab="decisions"]');
  await expect(tab).toHaveText("Decisions");
  await tab.click();
  await expect(page.locator(".active-pane [data-chat-decs] .dk-empty")).toHaveText("No decisions in this session yet.");
});

test("a Desk session's and item's chat have Decisions too: its Desk calls (desk_undo) and its own logged ones (crew_go_back)", async ({ cue, page }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const host = st.sessions.find((s) => s.session_id === "host");
    host.crew_log = [{ id: "h1", at_ms: Date.now() - 60000, who: "lead", kind: "decided", what: "Kept the old cache", why: "the new one needs a migration" }];
  });
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const sp = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await expect(sp.locator(".dkn-stab")).toHaveText(["Chat", "Activity", "Decisions", "Agents", "Scripts", /^Files/]);
  await sp.locator('[data-desk-c-stab="decisions"]').click();
  const rows = sp.locator("[data-chat-decs] .dk-lr");
  await expect(rows).toHaveCount(2);
  const decs = sp.locator("[data-chat-decs]");
  await rows.filter({ hasText: "An environment setting" }).locator("[data-desk-undo-pv]").click();
  await decs.locator('[data-desk-undo-go="c1"]').click();
  await cue.called("desk_undo", { decisionId: "c1" });
  await rows.filter({ hasText: "Kept the old cache" }).locator("[data-desk-undo-pv]").click();
  await expect(decs.locator('.dk-uv [data-act="crew-back"]')).toHaveAttribute("data-id", "h1");
  await decs.locator('.dk-uv [data-act="crew-back"]').click();
  await cue.called("crew_go_back", { sessionId: "host", id: "h1" });
  // Item d5's page (host holds it): that item's calls only.
  await page.evaluate(() => deskShow({ kind: "item", id: "d5" }));
  const ip = page.locator('.dk-right .dkn-sp[data-desk-page="session"]');
  await expect(ip.locator('[data-desk-c-stab="decisions"]')).toHaveText("Decisions");
  await ip.locator('[data-desk-c-stab="decisions"]').click();
  await expect(ip.locator("[data-chat-decs] .dk-lr")).toHaveCount(1);
  await expect(ip.locator("[data-chat-decs] .dk-lr")).toContainText("An environment setting");
  await expect(ip.locator("[title]")).toHaveCount(0);
});
