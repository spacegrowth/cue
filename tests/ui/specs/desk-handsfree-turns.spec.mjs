// Hands-free knows when you've finished talking (#1921, chat/handsfree_turns.js). Its mic (cue-voice listen --turns)
// says at each pause whether the Smart Turn model judged your turn finished ({"turn": {"done": …}}), and when you go
// on ({"turn": {"talking": true}}). The lines here are those the helper sends for the recorded samples its own tests
// play to the model (voice/Tests/VoiceCoreTests/TurnTests.swift: finished 0.99, mid-sentence 0.01, "… Send it." 0.64).
import { test, expect, openDesk } from "./cue.mjs";

const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
const NOTE = "(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard. Read it for what I mean, and ask if it's unclear. Your reply is read aloud to me: keep what's to be heard short and plain.)";
const noted = (t) => `${t}\n\n${NOTE}`;

/** Settings → Voice: hands-free on, and "Send when I've finished" as `turns` (on until turned off). */
async function handsFreeOn(page, turns = true) {
  await page.keyboard.press("Meta+,");
  await page.locator('[data-act="set-tab"][data-tab="voice"]').click();
  await page.locator('[data-set="voice.hands_free"]').click();
  const sw = page.locator('[data-set="voice.smart_turn"]');
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await expect(page.locator(".set-row", { has: sw })).toContainText("Send when I've finished");
  if (!turns) {
    await sw.click();
    await expect(sw).toHaveAttribute("aria-checked", "false");
    await expect(page.locator(".set-row", { has: page.locator('[data-set="voice.hands_free"]') })).toContainText("listens; say “send it” to send.");
  }
  await page.keyboard.press("Escape");
}

async function listening(page, cue, turns = true) {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page, turns);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
  return hf;
}

test("a thinking pause mid-sentence doesn't send; finishing the sentence and stopping sends it (#1921)", async ({ page, cue }) => {
  const hf = await listening(page, cue);
  expect((await cue.calls("dictate_start")).at(-1).args).toEqual({ run: expect.any(Number), turns: true });
  // "So I was thinking we could, um" and a pause: the model says not finished.
  await hear(page, { text: "So I was thinking we could, um" });
  await hear(page, { turn: { done: false, p: 0.01 } });
  await page.waitForTimeout(1500);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await expect(hf).toContainText("Listening");
  // You go on, then stop at the end of the sentence: finished, and sent a moment later.
  await hear(page, { turn: { talking: true } });
  await hear(page, { text: "So I was thinking we could, um, ship the gap fix today." });
  await hear(page, { turn: { done: true, p: 0.99 } });
  await cue.called("desk_send", { text: noted("So I was thinking we could, um, ship the gap fix today.") });
  await cue.called("dictate_stop");
  await hear(page, { done: true });
  await expect(hf).toContainText("Waiting");
});

test("talking again right after a finished pause keeps listening (#1921)", async ({ page, cue }) => {
  const hf = await listening(page, cue);
  await hear(page, { text: "What's left on the board for today?" });
  await hear(page, { turn: { done: true, p: 0.99 } });
  await hear(page, { turn: { talking: true } });
  await page.waitForTimeout(1000);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await expect(hf).toContainText("Listening");
});

test("a pause judged unfinished sends anyway after a long quiet (#1921)", async ({ page, cue }) => {
  await listening(page, cue);
  await hear(page, { text: "and the header" });
  await hear(page, { turn: { done: false, p: 0.2 } });
  await page.waitForTimeout(2500);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await cue.called("desk_send", { text: noted("and the header") });
});

test("with no model downloaded yet, a pause waits the same long quiet before it sends (#1921)", async ({ page, cue }) => {
  await listening(page, cue);
  await hear(page, { text: "the footer too" });
  await hear(page, { turn: { done: null } });
  await page.waitForTimeout(2500);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await cue.called("desk_send", { text: noted("the footer too") });
});

test("the send phrase still sends at once, and isn't sent itself when the model ends the turn on it (#1921)", async ({ page, cue }) => {
  const hf = await listening(page, cue);
  // "Run the tests again. Send it." with no pause yet: sent on the words.
  await hear(page, { text: "Run the tests again. Send it." });
  await cue.called("desk_send", { text: noted("Run the tests again.") });
  await hear(page, { turn: { done: true, p: 0.64 } });
  await page.waitForTimeout(800);
  expect(await cue.calls("desk_send")).toHaveLength(1);
  await expect(hf).toContainText("Waiting");
  // Through the model alone (its pause came before the phrase's own short wait ended): the phrase is still left out.
  expect(await page.evaluate(() => hfBeforeSend("Run the tests again. Send it.") ?? "")).toBe("Run the tests again.");
});

test("nothing heard yet: a pause sends nothing (#1921)", async ({ page, cue }) => {
  const hf = await listening(page, cue);
  await hear(page, { turn: { done: true, p: 0.9 } });
  await page.waitForTimeout(800);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await expect(hf).toContainText("Listening");
});

test("turned off in Settings → Voice: the mic starts without it, and only the send phrase sends (#1921)", async ({ page, cue }) => {
  await listening(page, cue, false);
  expect((await cue.calls("dictate_start")).at(-1).args).toEqual({ run: expect.any(Number) });
  await hear(page, { text: "What's left on the board for today?" });
  await hear(page, { turn: { done: true, p: 0.99 } });
  await page.waitForTimeout(1000);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await hear(page, { text: "What's left on the board for today? Send it." });
  await cue.called("desk_send", { text: noted("What's left on the board for today?") });
});
