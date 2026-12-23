// Hands-free listens only to your voice (#1923, chat/handsfree_voice.js). Settings → Voice → Hands-free → Only my
// voice: Learn my voice runs cue-voice enroll (voice/print.rs), whose lines come as "voice-enroll" events ({"status":
// "loading"}, {"listening": true, "seconds": 8}, {"level"}, {"enrolled": true} or {"error"}); learned, the row is a
// toggle (voice.only_me, on), and hands-free's mic is started for your voice alone (dictate_start's onlyMe: the name Tauri reads for its only_me, #1925).
import { test, expect, openDesk } from "./cue.mjs";

const LINE = "“Cue, read me what's left on the board today, then run the tests again and tell me when they pass.”";
const row = (page) => page.locator(".set-row", { hasText: "Only my voice" });

async function voiceTab(page) {
  await page.keyboard.press("Meta+,");
  await page.locator('[data-act="set-tab"][data-tab="voice"]').click();
}
/** voice_enroll held open until the test ends it (window.enrollEnd.res / .rej), its lines sent by the test. */
const enrollByHand = (cue) => cue.override("voice_enroll", () => new Promise((res, rej) => { window.enrollEnd = { res, rej }; }));
const learned = (cue) => cue.change((s) => { (s.settings.voice ||= {}).enrolled = true; });

test("not learned yet: Learn my voice, then getting ready, the line to read with a level and countdown, and the toggle on (#1923)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await enrollByHand(cue);
  await voiceTab(page);
  await expect(row(page)).toContainText("Read a short line once, so hands-free writes down only you, not a TV or someone nearby. Your voice print stays on this Mac.");
  await expect(page.locator('[data-set="voice.only_me"]')).toHaveCount(0);
  await row(page).locator("[data-hfv-learn]").click();
  await cue.called("voice_enroll");
  await expect(row(page)).toContainText("Getting ready…");
  await expect(row(page)).toContainText(LINE);
  await expect(row(page).locator("[data-hfv-cancel]")).toBeVisible();
  await cue.emit("voice-enroll", { status: "loading" });
  await expect(row(page)).toContainText("Getting ready…");
  await cue.emit("voice-enroll", { listening: true, seconds: 8 });
  await expect(row(page)).toContainText("Read the line aloud now");
  await expect(row(page)).toContainText(LINE);
  await expect(row(page).locator("[data-hfv-left]")).toHaveText(/^[0-8] s$/);
  await cue.emit("voice-enroll", { level: 0.6 });
  await expect(row(page).locator("[data-hfv-level]")).toHaveAttribute("style", /width: ?60%/);
  await cue.emit("voice-enroll", { enrolled: true });
  await learned(cue);
  await page.evaluate(() => window.enrollEnd.res(true));
  await expect(page.locator(".toast")).toContainText("Learned your voice");
  const sw = page.locator('[data-set="voice.only_me"]');
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await expect(row(page)).toContainText("Hands-free writes down only you; a TV or someone else talking isn't sent.");
  await expect(row(page).locator("[data-hfv-learn]")).toHaveText("Learn again");
  await expect(row(page).locator("[data-hfv-forget]")).toBeVisible();
});

test("a try that didn't hear enough says so with Try again; Cancel stops it and saves nothing (#1923)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await enrollByHand(cue);
  await voiceTab(page);
  await row(page).locator("[data-hfv-learn]").click();
  await cue.emit("voice-enroll", { listening: true, seconds: 8 });
  await cue.emit("voice-enroll", { error: "I didn't hear enough of you. Try again somewhere quieter." });
  await expect(row(page)).toContainText("I didn't hear enough of you. Try again somewhere quieter.");
  await row(page).locator("[data-hfv-learn]", { hasText: "Try again" }).click();
  await expect.poll(async () => (await cue.calls("voice_enroll")).length).toBe(2);
  await expect(row(page)).toContainText("Getting ready…");
  await row(page).locator("[data-hfv-cancel]").click();
  await cue.called("voice_enroll_cancel");
  await expect(row(page).locator("[data-hfv-learn]")).toHaveText("Learn my voice");
});

test("Forget my voice takes the print away: Learn my voice again (#1923)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await learned(cue);
  await voiceTab(page);
  await row(page).locator("[data-hfv-forget]").click();
  await cue.called("voice_forget");
  await expect(page.locator(".toast")).toContainText("Forgot your voice");
  await expect(row(page).locator("[data-hfv-learn]")).toHaveText("Learn my voice");
  await expect(page.locator('[data-set="voice.only_me"]')).toHaveCount(0);
});

/** Hands-free on in Settings → Voice (Only my voice turned off first when `off`), then its mic started: what
 *  dictate_start was asked for. */
async function micStart(page, cue, { enrolled, off = false }) {
  await cue.open("desk");
  await openDesk(page);
  if (enrolled) await learned(cue);
  await voiceTab(page);
  await page.locator('[data-set="voice.hands_free"]').click();
  if (off) {
    const sw = page.locator('[data-set="voice.only_me"]');
    await expect(sw).toHaveAttribute("aria-checked", "true");
    await sw.click();
    await expect(sw).toHaveAttribute("aria-checked", "false");
  }
  await page.keyboard.press("Escape");
  await page.locator(".field-lead [data-hf]").click();
  await cue.called("dictate_start");
  return (await cue.calls("dictate_start")).at(-1).args;
}

test("hands-free's mic is for your voice alone once it's learned and Only my voice is on (#1923)", async ({ page, cue }) => {
  expect(await micStart(page, cue, { enrolled: true })).toEqual({ run: expect.any(Number), turns: true, onlyMe: true });
});

test("Only my voice turned off: hands-free's mic hears everyone (#1923)", async ({ page, cue }) => {
  const args = await micStart(page, cue, { enrolled: true, off: true });
  expect(args.onlyMe ?? false).toBe(false);
  expect(args.turns).toBe(true);
});

test("not learned yet: hands-free's mic hears everyone, as before (#1923)", async ({ page, cue }) => {
  const args = await micStart(page, cue, { enrolled: false });
  expect(args.onlyMe ?? false).toBe(false);
});

const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
const NOTE = "(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard. Read it for what I mean, and ask if it's unclear. Your reply is read aloud to me: keep what's to be heard short and plain.)";

test("a TV talking while it listens for your voice alone: nothing typed, nothing sent; your words still send (#1925)", async ({ page, cue }) => {
  expect(await micStart(page, cue, { enrolled: true })).toMatchObject({ onlyMe: true });
  await hear(page, { listening: true });
  // What cue-voice listen --only-me sends for each stretch of the TV's talking it drops: no words, only the pause,
  // marked as someone else's (voice/Tests/VoiceCoreTests/SpeakerTests.swift plays the TV's talking to the model).
  for (let i = 0; i < 4; i++) {
    await hear(page, { turn: { talking: true } });
    await hear(page, { turn: { done: true, other: true } });
  }
  await page.waitForTimeout(4800);
  await expect(page.locator(".composer.to-lead textarea")).toHaveValue("");
  expect(await cue.calls("desk_send")).toHaveLength(0);
  // Then you: your words, and the pause after them.
  await hear(page, { turn: { talking: true } });
  await hear(page, { text: "What's left on the board for today?" });
  await hear(page, { turn: { done: true, p: 0.99 } });
  await cue.called("desk_send", { text: `What's left on the board for today?\n\n${NOTE}` });
});
