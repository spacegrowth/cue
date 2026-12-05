// The Desk lead's chat (#1338): only your messages and the lead's answers to them. The lead takes what waits for it
// first in, first out, so a reply is paired with what it took, not with what's above it in the thread: Cue's answer to
// the lead's own lines is stamped as the lead's turn ends, while your message sent during that turn is taken first.
// A turn that took only Cue's messages goes to Activity, under them; the replies left, with nothing of yours between
// them, share one head line, and it names the lead, not "Claude Code".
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
    { at_ms: t + 56000, role: "agent", text: "The numbers match, so the chain is right." },
  );
  renderMain();
}, [SUMMARY, QUEUED, SHOWN]);

test("the lead's answers to Cue's messages are in Activity; its answers to you stay, under one head with its name", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await replay(page);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("I've filed the plan as six items");
  await expect(chat).toContainText("Agreed, being thorough");
  for (const words of ["All six steps", "The numbers match", "Queued", "in full, as you asked"]) await expect(chat).not.toContainText(words);

  // The two answers to you, nothing of yours between them: one head line, the lead's name on it.
  const name = await page.evaluate(() => deskLeadName(deskOf("cue")));
  expect(name).toBeTruthy();
  const heads = await chat.evaluate((el) => {
    const you = [...el.querySelectorAll(".mg-you")].filter((x) => /lets be thorough/.test(x.textContent)).pop();
    const all = [...el.querySelectorAll(".mg-th")];
    return all.filter((h) => you && you.compareDocumentPosition(h) & Node.DOCUMENT_POSITION_FOLLOWING).map((h) => h.textContent);
  });
  expect(heads).toHaveLength(1);
  expect(heads[0].startsWith(`${name} · `)).toBe(true);
  await expect(chat.locator(".mg-th", { hasText: "Claude Code" })).toHaveCount(0);

  // Each answer to Cue is in Activity, under the message of Cue's it took.
  await page.evaluate(() => { deskMovesShown.set("cue", 200); deskOpenActivity(); });
  const moves = page.locator(".dk-moves");
  await expect(moves.locator(".dk-mv", { hasText: "Queued" }).locator(".dk-ans")).toContainText("All six steps");
  await expect(moves.locator(".dk-mv", { hasText: "in full, as you asked" }).locator(".dk-ans")).toContainText("The numbers match");
  await expect(moves).not.toContainText("Agreed, being thorough");
});

test("a reply with a message of yours still waiting behind it stays in the chat", async ({ page, cue }) => {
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
