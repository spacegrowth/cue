// #1644: every chat shows only its conversation, as the Desk lead's does (#1624). A session's reply to Cue's upkeep
// alone (a "Done?" nudge, a check line to write again) leaves its chat for Activity, under the message it answers, on
// the Desk, an item's page and the Board; its work on its hand-off and the lead's notes stays. A loop's round prompts
// are its work: they stay. Lines Cue shows in a place of their own (PREVIEW, INBOX, ATTACH, a loop's DECISION, FOUND,
// NOTE FOR NEXT TIME) are never drawn as text.
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`'s thread: `msgs` ({ at, took: minutes ago }) after what it has. */
const thread = async (cue, sid, msgs) => {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await cue.change((st, [sid, msgs]) => {
    const now = Date.now(), s = st.sessions.find((x) => x.session_id === sid);
    s.thread.push(...msgs.map(({ at, took, ...m }) => ({ images: [], ...m, at_ms: now - at * 60000, ...(took ? { took: took.map((t) => now - t * 60000) } : {}) })));
  }, [sid, msgs]);
};
/** A Desk session's work, then Cue's upkeep and the replies to it. */
const UPKEEP = [
  { role: "you", text: "Note from the Desk lead on Desk item #d2 (Footer): the owner wants it centred.", cue: true, kind: "note", at: 9 },
  { role: "agent", text: "Centring the footer now, as you asked.", answers: "cue", took: [9], at: 8 },
  { role: "you", text: "Your DONE for #d2 is in, but its check line needs another go: it names code.", cue: true, kind: "followup", at: 6 },
  { role: "agent", text: "Rewrote the check line in plain words.\n\nCHECK: #d2 | Where: the footer | Do: look | Expect: centred", answers: "cue", took: [6], at: 5 },
  { role: "you", text: "Done? Write DONE: #d2, or say what's left", cue: true, kind: "nudge", at: 3 },
  { role: "agent", text: "Not done yet: the footer test still runs.", answers: "cue", took: [3], at: 2 },
];
async function upkeepOut(page, chat, sid) {
  await expect(chat.locator(".cv-agent", { hasText: "Centring the footer now" })).toHaveCount(1);
  await expect(chat).not.toContainText("Rewrote the check line");
  await expect(chat).not.toContainText("the footer test still runs");
  const act = await page.evaluate((sid) => dkActivityOf(sid).map((r) => r.html).join("\n"), sid);
  expect(act).toContain("Rewrote the check line");
  expect(act).toContain("the footer test still runs");
}

test("a Desk session's chat: its replies to Cue's upkeep go to Activity under it; its work stays", async ({ page, cue }) => {
  await cue.open("desk");
  await thread(cue, "site", UPKEEP);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  await upkeepOut(page, page.locator('.dk-right [data-desk-chat="site"]'), "site");
});

test("an item's page: its holder's replies to Cue's upkeep go to Activity; its work stays", async ({ page, cue }) => {
  await cue.open("desk");
  await thread(cue, "host", UPKEEP);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await upkeepOut(page, page.locator('.dk-right [data-desk-chat="host"]'), "host");
});

test("the Board's chat: a session's replies to Cue's upkeep are in its Activity tab, not the chat", async ({ page, cue }) => {
  await cue.open("desk");
  await thread(cue, "site", UPKEEP);
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  const pane = page.locator(".active-pane");
  await upkeepOut(page, pane.locator("[data-chat]"), "site");
  await pane.locator('[data-bg-tab="activity"]').click();
  await expect(pane.locator(".bg-acts")).toContainText("the footer test still runs");
});

test("a loop's chat: its answer to a round prompt is its work and stays", async ({ page, cue }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await thread(cue, "lead", [
    { role: "you", text: "Round 2 of 5: `npm test` failed.", cue: true, kind: "nudge", at: 3 },
    { role: "agent", text: "Round 2: fixed the failing test.", answers: "cue", took: [3], at: 2 },
  ]);
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-left [data-lp-sel="lcrew"]').click();
  await expect(page.locator(".lpv-mid .lpv-chat .cv-agent", { hasText: "Round 2: fixed the failing test." })).toHaveCount(1);
});

test("lines Cue shows elsewhere (PREVIEW, INBOX, ATTACH, DECISION, FOUND, NOTE FOR NEXT TIME) are never drawn as text", async ({ page, cue }) => {
  await cue.open("desk");
  await thread(cue, "site", [
    { role: "you", text: "Show me the footer", at: 4 },
    { role: "agent", text: ["The footer is centred.", "PREVIEW: #d2 8742", "INBOX: Footer | It's centred now.", "ATTACH: /tmp/footer.png",
      "DECISION: one-way | why: kept the old colour", "FOUND: high | footer overlaps | where: Board", "NOTE FOR NEXT TIME: the footer test is slow"].join("\n"), answers: "you", took: [4], at: 3 },
  ]);
  await openDesk(page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "site" }));
  const reply = page.locator('.dk-right [data-desk-chat="site"] .cv-agent', { hasText: "The footer is centred." });
  await expect(reply).toHaveCount(1);
  for (const w of ["PREVIEW", "8742", "INBOX", "ATTACH", "DECISION", "FOUND", "NOTE FOR NEXT TIME", "footer overlaps"]) await expect(reply, w).not.toContainText(w);
});
