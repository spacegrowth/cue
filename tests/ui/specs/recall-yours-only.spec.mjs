// ↑ and ↓ in a chat's box step only through what you typed and sent there (#1453, chat/compose.js recallWords): never
// Cue's notices or routes (sent to the session as user messages, marked Cue's), nor Cue's words from before those marks,
// nor how you answered an ask, nor your words about an item (they're its page's box's, as you typed them).
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`'s thread: your messages and Cue's, oldest first, a minute apart, each answered. */
const thread = (cue, sid, msgs) => cue.change((st, [sid, msgs]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - msgs.length * 120000;
  s.state = "waiting";
  delete s.held;
  delete s.queued;
  s.thread = msgs.flatMap((m, n) => [{ images: [], ...m, at_ms: t0 + n * 120000 }, { role: "agent", text: `Noted ${n}.`, at_ms: t0 + n * 120000 + 60000 }]);
}, [sid, msgs]);

/** Cue's messages of every sort a chat gets, mixed in with yours. */
const MIXED = (about) => [
  { role: "you", text: "first thing I typed" },
  { role: "you", text: "Desk changes: #d4 added.", cue: true, kind: "desk" },
  { role: "you", text: "Route #d2 to host-lead.", cue: true, kind: "route" },
  { role: "you", text: "second thing I typed" },
  { role: "you", text: "allow", decision: true },
  { role: "you", text: `About #d5 (${about}): words from the item's page` },
  { role: "you", text: "A note from Cue about #d3.", cue: true, kind: "note" },
  { role: "you", text: "third thing I typed" },
  { role: "you", text: "Your turn ended without a reply.", kind: "nudge" },
];
const YOURS = ["third thing I typed", "second thing I typed", "first thing I typed"];

/** ↑ through box `box` from empty: each step's words, then ↓ back down to the empty box. */
async function steps(box) {
  await box.click();
  await box.fill("");
  const up = [];
  for (let i = 0; i < 5; i++) {
    await box.press("ArrowUp");
    const v = await box.inputValue();
    if (up.at(-1) === v) break;
    up.push(v);
  }
  const down = [];
  for (let i = 0; i < 4; i++) { await box.press("ArrowDown"); down.push(await box.inputValue()); }
  return { up, down };
}

test("the Desk lead's chat: ↑ ↓ step through your messages only, Cue's notices skipped", async ({ page, cue }) => {
  await cue.open("desk");
  // Only this thread: none of the scenario's earlier pages (they hold messages of yours from before).
  await cue.override("session_log_page", () => []);
  await openDesk(page);
  const title = await page.evaluate(() => deskItem("cue", "d5").title);
  await thread(cue, "lead", MIXED(title));
  const box = page.locator(".dk-right .foot:not(.held) .composer textarea");
  await expect(page.locator(".dk-right")).toContainText("third thing I typed");
  const { up, down } = await steps(box);
  expect(up).toEqual(YOURS);
  expect(down).toEqual(["second thing I typed", "third thing I typed", "", ""]);
});

test("a session's chat on the Board: ↑ ↓ step through your messages only, Cue's notices skipped", async ({ page, cue }) => {
  await cue.open("board-waiting");
  await cue.change((st) => { st.items = st.items.filter((i) => i.kind === "waiting"); });
  await expect(page.locator(".active-pane textarea[data-text]")).toHaveCount(1);
  const sid = (await page.locator("#app .active-pane [data-chat-for]").getAttribute("data-chat-for")).slice(2);
  await thread(cue, sid, MIXED("Some item"));
  const box = page.locator(`.active-pane textarea[data-text="s:${sid}"]`);
  await expect(page.locator(".active-pane")).toContainText("third thing I typed");
  const { up, down } = await steps(box);
  expect(up).toEqual(YOURS);
  expect(down).toEqual(["second thing I typed", "third thing I typed", "", ""]);
});

test("an item's page: ↑ brings back only what you wrote on it, as you typed it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const title = await page.evaluate(() => deskItem("cue", "d5").title);
  const holder = await page.evaluate(() => deskHolderSid(deskItem("cue", "d5")));
  await thread(cue, holder, MIXED(title));
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const box = page.locator(".dk-right .foot:not(.held) .composer textarea");
  const { up } = await steps(box);
  expect(up).toEqual(["words from the item's page"]);
});
