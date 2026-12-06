// The Desk lead's chat (#1338): only your messages and the lead's answers to them. The lead takes what waits for it
// first in, first out, so a reply is paired with what it took, not with what's above it in the thread: Cue's answer to
// the lead's own lines is stamped as the lead's turn ends, while your message sent during that turn is taken first.
// A reply is decided by what it says (#1370): one with words for you stays in the chat, whatever it took; one of only
// Desk lines, or nothing, goes to Activity under Cue's message it took. Replies with nothing of yours between them share
// one head line, and it says "Desk lead" (#1461), not "Claude Code".
import { test, expect, openDesk } from "./cue.mjs";

const SUMMARY = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>';
const QUEUED = "Queued: #d3 is next for cue-789, after #d2 lands; then it goes to cue-789 if it's free.";
const SHOWN = "#d3 in full, as you asked: - #d3 task: one test runs an item from finish to closed";

/** A replay of a lead chat as Cue keeps it (the order its rows were stamped): you say go ahead, then more while it
 *  works; it answers; Cue answers its lines twice; it answers each of those. */
const replay = (page) => page.evaluate(([summary, queued, shown]) => {
  const lead = sessionOf("lead"), t = Date.now() - 300000;
  lead.thread.push(
    { at_ms: t, role: "you", text: `${summary}\n\nGo ahead` },
    { at_ms: t + 5000, role: "you", text: `${summary}\n\nlets be thorough` },
    { at_ms: t + 39000, role: "agent", text: "I've filed the plan as six items, one after another." },
    { at_ms: t + 39100, role: "you", cue: true, kind: "answer", text: queued },
    { at_ms: t + 42000, role: "agent", text: "Agreed, being thorough fits work like this." },
    { at_ms: t + 43000, role: "you", cue: true, kind: "answer", text: shown },
    { at_ms: t + 53000, role: "agent", text: "All six steps are now one chain.\n\nROUTE: #d3 -> new | why: step 2" },
    { at_ms: t + 56000, role: "agent", text: "ROUTE: #d4 -> new | why: step 3" },
  );
  renderMain();
}, [SUMMARY, QUEUED, SHOWN]);

test("the lead's replies in words stay, under one head saying Desk lead; one of only Desk lines is in Activity under Cue's answer", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await replay(page);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("I've filed the plan as six items");
  await expect(chat).toContainText("Agreed, being thorough");
  await expect(chat).toContainText("All six steps are now one chain");
  for (const words of ["step 3", "#d4"]) await expect(chat).not.toContainText(words);
  for (const words of ["Queued", "in full, as you asked"]) await expect(chat.locator(".cv-you", { hasText: words })).toHaveCount(0);

  // The two answers to you, nothing of yours between them: one head line, "Desk lead" on it (#1461).
  const heads = await chat.evaluate((el) => {
    const you = [...el.querySelectorAll(".mg-you")].filter((x) => /lets be thorough/.test(x.textContent)).pop();
    const all = [...el.querySelectorAll(".mg-th")];
    return all.filter((h) => you && you.compareDocumentPosition(h) & Node.DOCUMENT_POSITION_FOLLOWING).map((h) => h.textContent);
  });
  expect(heads).toHaveLength(1);
  expect(heads[0].startsWith("Desk lead · ")).toBe(true);
  await expect(chat.locator(".mg-th", { hasText: "Claude Code" })).toHaveCount(0);

  // Cue's answers are Activity's; the reply of only a Desk line is there too, its route a row of its own.
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  const moves = page.locator(".dk-moves");
  await expect(moves.locator(".dk-mv", { hasText: "Queued" })).toHaveCount(1);
  await expect(moves.locator(".dk-mv", { hasText: "in full, as you asked" })).toHaveCount(1);
  await expect(moves).toContainText("#d4");
  for (const words of ["Agreed, being thorough", "All six steps"]) await expect(moves.locator(".dk-ans", { hasText: words })).toHaveCount(0);
});

// #1370: the lead's 17:5x reply to a session's note, relayed by Cue (a turn of only Cue's), told you what it found: the
// chat's. Its reply of only a NOTE to the next one is Activity's.
test("a reply in words to a session's note relayed by Cue stays in the chat; a reply of only a NOTE goes to Activity", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate((summary) => {
    const lead = sessionOf("lead"), t = Date.now() - 300000;
    const note = (id, words) => `${summary}\n\nFrom cue-1371 on #${id} (Messages to a session go in):\n${words}\nAnswer it with NOTE: #${id} | <your words>.`;
    lead.thread.push(
      { at_ms: t, role: "you", cue: true, kind: "question", text: note("1361", "Fable's review is in: the cause is the new channel.") },
      { at_ms: t + 20000, role: "agent", text: "Fable has reported. The cause is in Cue itself, not Claude Code:\n\n- **Why messages got stuck.** A channel holds only one." },
      { at_ms: t + 60000, role: "you", cue: true, kind: "question", text: note("1337", "Moved the test; running the full run now.") },
      { at_ms: t + 62000, role: "agent", text: "NOTE: #1337 | Good, keep the move. Say DONE once the full run passes." },
    );
    renderMain();
  }, SUMMARY);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-agent", { hasText: "Fable has reported. The cause is in Cue itself" })).toHaveCount(1);
  await expect(chat).not.toContainText("Good, keep the move");
  for (const words of ["cause is the new channel", "Moved the test"]) await expect(chat.locator(".cv-you", { hasText: words })).toHaveCount(0);
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  const moves = page.locator(".dk-moves");
  await expect(moves).toContainText("Moved the test");
  await expect(moves).toContainText("Good, keep the move");
  await expect(moves.locator(".dk-ans", { hasText: "Fable has reported" })).toHaveCount(0);
});

// #1370: the lead's 17:39 turn. Your "hello" stuck on its way (another send began), so "are you working" went first and
// was answered; Cue's answer to that reply's SHOW: desk then stuck too, Cue restarted the lead, and it took "hello" as its
// turn began and the answer mid-turn. Its reply answers "hello": it's the chat's, though "hello" is first in the thread.
test("a reply to a message of yours that reached the lead late stays in the chat, though a Desk answer came with it", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate((summary) => {
    const lead = sessionOf("lead"), t = Date.now() - 300000;
    lead.thread.push(
      { at_ms: t, role: "you", text: `${summary}\n\nhello`,
        delivery: [{ at_ms: t + 30150, what: "not taken: another send to it began" }, { at_ms: t + 51400, what: "taken: its prompt hook" }] },
      { at_ms: t + 30150, role: "you", text: `${summary}\n\nare you working`, delivery: [{ at_ms: t + 30840, what: "taken: its prompt hook" }] },
      { at_ms: t + 35500, role: "agent", text: "Yes, I'm still running the Desk.\n\nSHOW: desk" },
      { at_ms: t + 35760, role: "you", cue: true, kind: "answer", text: `${summary}\n\nYour whole Desk block, as you asked (SHOW: desk).`,
        delivery: [{ at_ms: t + 59450, what: "taken: its prompt hook" }] },
      { at_ms: t + 63270, role: "agent", text: "Hi there. Almost everything is done and waiting for you to check." },
    );
    renderMain();
  }, SUMMARY);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Yes, I'm still running the Desk");
  await expect(chat).toContainText("Hi there. Almost everything is done");
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  await expect(page.locator(".dk-moves")).not.toContainText("Hi there");
  // Delivery records live only in memory: the thread read back without them (the late show you saw) keeps it too.
  await page.evaluate(() => { for (const e of sessionOf("lead").thread) delete e.delivery; sessionOf("lead").thread = [...sessionOf("lead").thread]; deskTab = "lead"; renderMain(); });
  await expect(page.locator(".dk-chat")).toContainText("Hi there. Almost everything is done");
});

test("a reply with a message of yours still waiting behind it stays in the chat",async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(([summary, queued]) => {
    const lead = sessionOf("lead"), t = Date.now() - 300000;
    lead.thread.push(
      { at_ms: t, role: "agent", text: "Filed it." },
      { at_ms: t + 100, role: "you", cue: true, kind: "answer", text: queued },
      { at_ms: t + 2000, role: "you", text: `${summary}\n\nhow long will it take?` },
      // Took Cue's and yours as one: it answers you.
      { at_ms: t + 9000, role: "agent", text: "About twenty minutes once cue-789 is free." },
    );
    renderMain();
  }, [SUMMARY, QUEUED]);
  await expect(page.locator(".dk-chat")).toContainText("About twenty minutes");
});

test("every message from the lead in its chat says Desk lead: replies, a question card, after a compaction and a hand-off; a session's chat still says Claude Code (#1461)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate((summary) => {
    const lead = sessionOf("lead"), t = Date.now() - 300000;
    lead.thread.push(
      { at_ms: t, role: "you", text: `${summary}\n\nwhere are we?` },
      { at_ms: t + 5000, role: "agent", text: "Two items are at work." },
      { at_ms: t + 9000, role: "agent", text: "One choice for you.\n\nASK: Phrases left or right of Send? | choices: Left / Right" },
      { at_ms: t + 9001, role: "agent", text: "asked: Phrases left or right of Send?" },
    );
    // Compacted in place, then it answers you again.
    lead.compacted_ms = t + 20000;
    lead.thread.push({ at_ms: t + 30000, role: "you", text: `${summary}\n\nand now?` }, { at_ms: t + 40000, role: "agent", text: "Still two at work." });
    renderMain();
  }, SUMMARY);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Still two at work.");
  await expect(chat.locator(".cv-ask")).toHaveCount(1);
  await expect(chat.locator(".cv-ask .mg-who")).toHaveText("Desk lead");
  const whos = () => chat.locator(".mg-who").allTextContents();
  const lead = (await whos()).filter((w) => w !== "Cue");
  expect(lead.length).toBeGreaterThan(2);
  expect(new Set(lead)).toEqual(new Set(["Desk lead"]));
  await expect(chat).not.toContainText("Claude Code");

  // A hand-off under way: the Desk's lead is another session's, and this one is its old side; an earlier lead's
  // messages, its session gone, are drawn the same way.
  await page.evaluate(() => { const d = deskOf("cue"); d.lead = { ...d.lead, sid: "lead-next", handoff: { from: "lead", to: "lead-next" } }; });
  const handoff = await page.evaluate(() => [chatHtml(null, sessionOf("lead"), "claude", false, deskChatPage("lead")), deskEarlierRows("gone", [{ at_ms: Date.now() - 1000, role: "agent", text: "From before." }])]);
  for (const html of handoff) { expect(html).toContain('<span class="mg-who">Desk lead</span>'); expect(html).not.toContain("Claude Code"); }

  // Any other session's chat keeps its tool's name.
  const other = await page.evaluate(() => chatHtml(null, { session_id: "x", harness: "claude", thread: [{ at_ms: Date.now() - 1000, role: "agent", text: "Done." }], team: [] }, "claude", false, {}));
  expect(other).toContain('<span class="mg-who">Claude Code</span>');
});
