// Cancel or Esc on a message you sent that hasn't gone yet (Cue keeps it till the turn ends) puts your words back in the
// box under that chat, the cursor in it, the same in every chat (#1349, chat/compose.js chatTakeBack): a session's on the
// Board, the mini window, the Desk's lead, a session's page and an item's page on the Desk, a loop's lead in Loops and a
// crew lead's page.
import { test, expect, openDesk } from "./cue.mjs";

const hold = (cue, sid, text) => cue.change((st, [sid, text]) => {
  const s = st.sessions.find((x) => x.session_id === sid);
  s.state = "working";
  s.held = { role: "you", text, images: [], at_ms: Date.now() };
}, [sid, text]);

const CHATS = {
  "a session's chat on the Board": { box: (sid) => `.active-pane textarea[data-text="s:${sid}"]`, chat: ".active-pane", async open(page, cue) {
    await cue.open("board-waiting");
    await cue.change((st) => { st.items = st.items.filter((i) => i.kind === "waiting"); });
    await expect(page.locator(".active-pane textarea[data-text]")).toHaveCount(1);
    return (await page.locator("#app .active-pane [data-chat-for]").getAttribute("data-chat-for")).slice(2);
  } },
  "the mini window's chat": { sid: "lead", box: () => ".m-chat textarea[data-text='s:lead']", chat: ".m-chat", async open(page, cue) {
    await cue.openMini("world-team", "rail");
    await page.locator("[data-out]").click();
    await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
  } },
  "the Desk lead's chat": { sid: "lead", box: () => ".dk-right .foot:not(.held) .composer textarea", chat: ".dk-right", async open(page, cue) {
    await cue.open("desk");
    await openDesk(page);
  } },
  "a session's page on the Desk": { sid: "host", box: () => ".dk-right .foot:not(.held) .composer textarea", chat: ".dk-right", async open(page, cue) {
    await cue.open("desk");
    await openDesk(page);
    await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  } },
  "an item's page on the Desk": { sid: "host", item: "d5", box: () => ".dk-right .foot:not(.held) .composer textarea", chat: ".dk-right", async open(page, cue) {
    await cue.open("desk");
    await openDesk(page);
    await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  } },
  "a loop's lead in Loops": { sid: "lead", box: () => ".lpv-mid .lpv-foot textarea", chat: ".lpv-mid", async open(page, cue) {
    await cue.open("world-team", { flags: "runs=crew" });
    await cue.override("session_log_page", () => []);
    await cue.override("transcript_page", () => []);
    await cue.change((st) => { st.items = st.items.filter((i) => i.session_id !== "lead"); });
    await page.locator('[data-view="loops"]').click();
    await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  } },
  "a crew lead's page": { sid: "lead", box: () => '.crew-page textarea[data-text="s:lead"]', chat: ".crew-page", async open(page, cue) {
    await cue.open("world-team");
    await page.locator('.nrow[data-big="n1793984390004"]').click();
    await page.evaluate(() => crewPageOpen("lead"));
  } },
};

for (const [name, c] of Object.entries(CHATS)) {
  for (const how of ["Cancel", "Escape"]) {
    test(`${name}: ${how} puts the message back in its box, the cursor there`, async ({ page, cue }) => {
      const sid = (await c.open(page, cue)) || c.sid;
      const box = page.locator(c.box(sid)).first();
      await expect(box).toBeVisible();
      // On an item's page what you wrote goes to its holder under the item's head; only your words come back.
      const text = c.item ? `About #${c.item} (${await page.evaluate((id) => deskItem("cue", id).title, c.item)}): try the other port` : "try the other port";
      await hold(cue, sid, text);
      const held = page.locator(`${c.chat} .cv-you.held`).first();
      await expect(held).toContainText("try the other port");
      if (how === "Cancel") await held.locator('[data-act="held-x"]').click();
      else {
        await box.click();
        await page.keyboard.press("Escape");
      }
      await cue.called("unhold_message", { sessionId: sid });
      await expect(box).toHaveValue("try the other port");
      await expect(box).toBeFocused();
      await expect(page.locator(`${c.chat} .cv-you.held`)).toHaveCount(0);
      expect(await cue.calls("send_held_now")).toHaveLength(0);
      expect(await cue.calls("interrupt_session")).toHaveLength(0);
    });
  }
}
