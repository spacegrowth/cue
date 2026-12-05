// Buttons under a reply only when it's long (#988), by the one rule every chat uses (chat/render.js replyLong): a
// heading, a list or a table, or more than 30 words (#1353). A short answer has nothing under it; a long one keeps Listen and
// Read. Send to… is in no row: a right-click on any reply opens its menu, and Send to another session… there opens
// the same Send to as before. Board, Desk and loop chats alike; no hover text.
import { test, expect, openDesk } from "./cue.mjs";

const SHORT = "Done: the footer stays put on narrow windows now, and the tests pass.";
const LONG = "Here's what changed in the footer.\n\n- the grid keeps a minimum width\n- the links wrap as a row\n- the screenshots match";

/** Session `sid`'s thread: your question, then a short reply and a long one. */
const replies = (cue, sid) => cue.change((st, a) => {
  const s = st.sessions.find((x) => x.session_id === a.sid), at = Date.now();
  s.thread = [{ role: "you", text: "How is the footer?", at_ms: at - 90000 }, { role: "agent", text: a.SHORT, at_ms: at - 60000 },
    { role: "you", text: "What changed?", at_ms: at - 40000 }, { role: "agent", text: a.LONG, at_ms: at - 30000 }];
}, { sid, SHORT, LONG });

/** In `chat`: the short reply has no row, the long one Listen and Read and no Send to…; a right-click on the short one
 *  opens its menu, and Send to another session… opens the Send to list. */
async function check(page, chat) {
  const short = chat.locator(".cv-agent", { hasText: "the footer stays put" }), long = chat.locator(".cv-agent", { hasText: "Here's what changed" });
  await expect(short).toHaveCount(1);
  await expect(short.locator(".cv-acts")).toHaveCount(0);
  await expect(short.locator("button[data-listen], button[data-read], button[data-fwd]")).toHaveCount(0);
  await expect(long.locator(".cv-acts [data-listen]")).toHaveCount(1);
  await expect(long.locator(".cv-acts [data-read]")).toHaveCount(1);
  await expect(long.locator("[data-fwd]")).toHaveCount(0);
  await short.locator(".cv-text").click({ button: "right" });
  const menu = page.locator(".msg-menu");
  await expect(menu.locator("[data-msg-fwd]")).toHaveText("Send to another session…");
  // It stays through the window's own redraws and the scrolls they make (#988: it used to shut, or its button did nothing).
  await page.evaluate(() => { renderMain(); document.querySelector(".cv-agent")?.closest("[data-chat], .dk-chat, .lpv-chat")?.dispatchEvent(new Event("scroll")); });
  await expect(menu).toBeVisible();
  await expect(menu.locator("[data-msg-copy]"), "Copy only with words selected").toHaveCount(0);
  await expect(page.locator(".msg-menu [title], .cv-agent [title]")).toHaveCount(0);
  // Esc shuts it; again, and Send to another session… opens the list.
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await short.locator(".cv-text").click({ button: "right" });
  await menu.locator("[data-msg-fwd]").click();
  await expect(menu).toHaveCount(0);
  await expect(page.locator(".fwd-pop")).toBeVisible();
  await page.locator('.fwd-pop [data-act="cancel-forward"]').first().click();
  await expect(page.locator(".fwd-pop")).toHaveCount(0);
}

test("the Board's chat: buttons only under the long reply, Send to… on the right-click", async ({ page, cue }) => {
  await cue.open("desk");
  await replies(cue, "site");
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  await check(page, page.locator(".active-pane"));
});

test("the Desk lead's chat: buttons only under the long reply, Send to… on the right-click", async ({ page, cue }) => {
  await cue.open("desk");
  await replies(cue, "lead");
  await openDesk(page);
  await check(page, page.locator(".dk-chat"));
});

test("a loop's chat: buttons only under the long reply, Send to… on the right-click", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await replies(cue, "lead");
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  await check(page, page.locator(".lpv-mid .lpv-chat"));
});

test("a heading, a list, a table or over 30 words makes a reply long; 30 words or a list in a code block doesn't", async ({ page, cue }) => {
  await cue.open("desk");
  // The rule itself, in the app's own page (#1353: 30 words, was 120).
  const got = await page.evaluate(() => {
    const words = (n) => Array.from({ length: n }, (_, i) => `word${i}`).join(" ");
    return {
      w30: replyLong(words(30)), w31: replyLong(words(31)), short: replyLong("Done, the tests pass."),
      heading: replyLong("## Footer\nIt wraps now."), list: replyLong("Changed:\n- the grid"), table: replyLong("| a | b |\n| - | - |"),
      codeList: replyLong("Run it:\n```\n- not a list\n```"),
    };
  });
  expect(got).toEqual({ w30: false, w31: true, short: false, heading: true, list: true, table: true, codeList: false });
});
