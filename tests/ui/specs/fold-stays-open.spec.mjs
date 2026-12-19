// A session's full replies stay open once you open one (#1793): every reply's Full reply there opens, new ones too,
// after a restart too, until you close one, which folds them all again; another session's stay as they were.
import { test, expect } from "./cue.mjs";

const reply = (n) => `Reply ${n}: the short lines.\n\n<!-- full reply -->\n\n- the full part of reply ${n}\n- one more line`;

/** Session `sid`'s thread: `n` folded replies, each after a question. */
const thread = (cue, sid, n) => cue.change((st, [sid, texts]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 6_000_000;
  s.thread = texts.flatMap((text, i) => [{ role: "you", text: `Question ${i}?`, at_ms: t0 + i * 120000, images: [] }, { role: "agent", text, at_ms: t0 + i * 120000 + 60000, images: [] }]);
}, [sid, Array.from({ length: n }, (_, i) => reply(i + 1))]);

/** Shows session `sid`'s chat with `n` folded replies; resolves with its chat. */
async function show(page, cue, sid, n) {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await thread(cue, sid, n);
  await page.evaluate((sid) => { view = "board"; setActive(null, sid); renderMain(); }, sid);
  const chat = page.locator(".active-pane [data-chat]");
  await expect(chat.locator(".rf-btn")).toHaveCount(n);
  return chat;
}
const opened = (chat) => chat.locator('.rf-btn[aria-expanded="true"]');

test("opening one full reply opens the session's others, new ones and after a restart, until one is closed", async ({ page, cue }) => {
  await cue.open("desk");
  let chat = await show(page, cue, "site", 2);
  await expect(opened(chat)).toHaveCount(0);
  await chat.locator(".rf-btn").first().click();
  await expect(opened(chat)).toHaveCount(2);
  await expect(chat.locator(".rf-full").nth(1)).toBeVisible();

  // A new reply comes in open.
  chat = await show(page, cue, "site", 3);
  await expect(opened(chat)).toHaveCount(3);

  // Another session's stay folded.
  const other = await page.evaluate(() => state.sessions.find((s) => s.session_id !== "site" && s.session_id !== "lead")?.session_id);
  if (other) {
    const oc = await show(page, cue, other, 1);
    await expect(opened(oc)).toHaveCount(0);
  }

  // After a restart, still open.
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  chat = await show(page, cue, "site", 2);
  await expect(opened(chat)).toHaveCount(2);

  // Closing one folds them all, and they stay folded.
  await chat.locator(".rf-btn").last().click();
  await expect(opened(chat)).toHaveCount(0);
  chat = await show(page, cue, "site", 3);
  await expect(opened(chat)).toHaveCount(0);
});
