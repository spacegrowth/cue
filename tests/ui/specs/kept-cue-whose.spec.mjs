// #1725: a message Cue keeps for a busy Desk lead or session (a band from another Desk's lead, the Desk's changes, a
// note) waits in its chat as Cue's, never as a bubble of yours; your own words kept for it wait as your bubble, "Not sent
// yet". The kept message's shapes are the hub's (src-tauri/src/testing/tests/kept_cue_whose.rs): its text, and Cue's
// parts of it (`cue_parts`), the first with the lead's Desk block as it was when kept.
import { test, expect, openDesk } from "./cue.mjs";

const BLOCK = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>';
const FRESH = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\n- #d9 Header jumps\n</desk>';
const RELAY = "From cue-fb on #d2 (Quick phrases at the right of Send):\nShould the footer move too?\nAnswer it with NOTE: #d2 | <your words>.";
const BAND = "[From another Desk: Feature B · lead feature-b-lead]\nThe header moved to the top bar.\n\n(To answer: TELL DESK: Feature B | <your words>.)";
const PAUSED = "The Desk is paused: stop at a safe point.";
const WAIT = "Not sent yet · Cue sends it when its turn ends";
/** The band's quiet line of Cue's: its first line shown, the rest folded. */
const BAND_LINE = { hasText: "[From another Desk: Feature B · lead feature-b-lead]" };

/** Session `sid` at work with `text` kept for it, Cue's `parts` of it. */
async function keptFor(page, sid, text, parts) {
  await page.evaluate(([sid, text, parts]) => {
    const s = sessionOf(sid);
    s.state = "working";
    s.held = { role: "you", text, at_ms: Date.now() - 20000, images: [], delivery: [], cue_parts: parts };
    renderMain();
  }, [sid, text, parts]);
}

test("Cue's messages kept for the busy lead with a session's words for it are Cue's, never your bubble", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const first = `${BLOCK}\n\n${RELAY}`;
  await keptFor(page, "lead", `${first}\n\n${BAND}\n\n${PAUSED}`, [first, BAND, PAUSED]);
  await expect(chat.locator(".cue-quiet", BAND_LINE)).toHaveCount(1);
  await expect(chat.locator(".cue-quiet").first()).toContainText("goes when its turn ends");
  await expect(chat.locator(".msg-held")).toHaveCount(0);
  await expect(chat.locator(".cv-you-text", { hasText: "header moved" })).toHaveCount(0);
  await expect(chat.getByText(WAIT)).toHaveCount(0);
  // Its Desk block made fresh as it goes (#627) and kept again: still Cue's.
  await keptFor(page, "lead", `${FRESH}\n\n${RELAY}\n\n${BAND}`, [first, BAND]);
  await expect(chat.locator(".cue-quiet", BAND_LINE)).toHaveCount(1);
  await expect(chat.locator(".msg-held")).toHaveCount(0);
  // Without the session's words: the same.
  await keptFor(page, "lead", `${FRESH}\n\n${BAND}`, [`${BLOCK}\n\n${BAND}`]);
  await expect(chat.locator(".cue-quiet", BAND_LINE)).toHaveCount(1);
  await expect(chat.locator(".msg-held")).toHaveCount(0);
});

test("your words kept for the busy lead with Cue's and a session's: your bubble holds only yours", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const first = `${BLOCK}\n\n${RELAY}`;
  await keptFor(page, "lead", `${first}\n\n${BAND}\n\nand check the dark theme`, [first, BAND]);
  const mine = chat.locator(".msg-held");
  await expect(mine).toHaveCount(1);
  await expect(mine.locator(".cv-you-text")).toHaveText("and check the dark theme");
  await expect(mine.locator(".ml-words")).toHaveText(WAIT);
  await expect(chat.locator(".cue-quiet", BAND_LINE)).toHaveCount(1);
  await expect(chat).not.toContainText("Should the footer move too?");
});

test("a message of yours kept for a busy lead is your bubble, Not sent yet", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await keptFor(page, "lead", `${BLOCK}\n\nis the footer done?`, []);
  const mine = chat.locator(".msg-held");
  await expect(mine.locator(".cv-you-text")).toHaveText("is the footer done?");
  await expect(mine.locator(".ml-words")).toHaveText(WAIT);
  await expect(chat.locator(".cue-quiet")).toHaveCount(0);
});
