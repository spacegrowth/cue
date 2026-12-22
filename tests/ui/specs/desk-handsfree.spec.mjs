// Hands-free with the Desk lead (#1890, option A of #1888): a headset at the right end of the "To the Desk lead" line.
// On, it listens (the mic into the box) through pauses; ending with "send it to Cue" sends what came before it, the lead's
// reply is read aloud ("Reading 1/n", the line over the box says Reading), then it listens again; a tap ends it with a
// quiet line in the chat.
import { test, expect, openDesk } from "./cue.mjs";

/** The mic's words as cue-listen sends them (terminal/dictation.rs's "dictation" event). */
const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
/** What the lead gets after words hands-free sent (chat/handsfree.js HF_NOTE): no chat shows it. */
const NOTE = "(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard. Read it for what I mean, and ask if it's unclear. Your reply is read aloud to me: keep what's to be heard short and plain.)";
const noted = (t) => `${t}\n\n${NOTE}`;
/** Settings → Voice → Hands-free with the Desk lead, turned on (off until then). */
const handsFreeOn = async (page) => {
  await page.keyboard.press("Meta+,");
  await page.locator('[data-act="set-tab"][data-tab="voice"]').click();
  const sw = page.locator('[data-set="voice.hands_free"]');
  await expect(sw).toHaveAttribute("aria-checked", "false");
  await sw.click();
  await expect(sw).toHaveAttribute("aria-checked", "true");
  await page.keyboard.press("Escape");
};

test("the headset listens through pauses, “send it to Cue” sends, the reply is read aloud, then it listens again (#1890)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  const line = page.locator(".field-lead");
  const hf = line.locator("[data-hf]");
  // Off until turned on in Settings → Voice: no headset.
  await expect(line).toHaveCount(1);
  await expect(hf).toHaveCount(0);
  await handsFreeOn(page);
  // Off: the headset alone, at the line's right end.
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await expect(hf).toHaveText("");
  const ends = await page.evaluate(() => { const l = document.querySelector(".field-lead").getBoundingClientRect(), b = document.querySelector(".field-lead [data-hf]").getBoundingClientRect(); return Math.round(l.right - b.right); });
  expect(ends).toBeLessThanOrEqual(1);
  await hf.click();
  // The box's own mic, started as its button starts it: nothing more asked of it (voice processing turned a Mac's mic
  // into five channels the recognizer heard nothing in, so hands-free never heard you). What's playing paused.
  await cue.called("dictate_start");
  expect((await cue.calls("dictate_start")).at(-1).args ?? {}).toEqual({});
  await cue.called("music_hold");
  await expect(hf).toContainText("Listening");
  await expect(hf.locator(".hf-bars i")).toHaveCount(5);
  // Your words come into the box, after the helper's own first line; the box's own mic isn't lit (the headset says it).
  await hear(page, { listening: true });
  await hear(page, { text: "what's left before" });
  await hear(page, { text: "what's left before the release" });
  const box = page.locator(".composer.to-lead textarea");
  await expect(box).toHaveValue("what's left before the release");
  await expect(page.locator(".composer.to-lead .mic.on")).toHaveCount(0);
  // A pause sends nothing: it keeps listening, and goes on after what it has.
  await page.waitForTimeout(2000);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await expect(hf).toContainText("Listening");
  // "That's all" or "that's it" is just words now: nothing sent.
  await hear(page, { text: "what's left before the release, that's it." });
  await page.waitForTimeout(1500);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  // Ending with "send it to Cue" (as the recognizer writes it: capitals, a full stop) sends what came before it,
  // without those words; the mic is closed while the lead answers.
  await hear(page, { text: "what's left before the release, that's it. Send it to Cue." });
  // The lead also gets a note that it was spoken (words may be misheard; the reply is read aloud).
  await cue.called("desk_send", { text: noted("what's left before the release, that's it.") });
  await cue.called("dictate_stop");
  // In the lead's chat: your words with a plain headset beside them, never the note.
  const mine = page.locator(".dk-chat .cv-you").last();
  await expect(mine).toContainText("what's left before the release, that's it.");
  await expect(mine).not.toContainText("Hands-free:");
  await expect(mine.locator(".cv-hf svg")).toHaveCount(1);
  await expect(mine.locator(".cv-hf")).not.toHaveAttribute("title", /./);  await hear(page, { done: true });
  await expect(hf).toContainText("Waiting");
  // The lead's reply: read aloud, the pill outlined with how far, the line over the box says Reading.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: "Two items are still going. One asks you about the gap. Everything else is ready.", at_ms: Date.now() });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await expect(hf).toContainText("Reading 1/3");
  await expect.poll(() => page.evaluate(() => CueBridge.spoken.at(-1))).toContain("Two items are still going");
  await expect(page.locator(".ls-line")).toContainText("Reading");
  // Alive while it reads: the outlined pill has the bars, moving, and its count steps on with each sentence said.
  await expect(hf).toHaveClass(/hf-read/);
  const bars = hf.locator(".hf-bars");
  await expect(bars.locator("i")).toHaveCount(5);
  await expect(bars).not.toHaveClass(/still/);
  // (Tests run with animations off, for steady shots: the stylesheet's rule says they move.)
  expect(await page.evaluate(() => [...document.styleSheets].some((ss) => { try { return [...ss.cssRules].some((r) => r.selectorText === ".hf-read .hf-bars i" && r.style.animationName === "hf-say"); } catch { return false; } }))).toBe(true);
  await page.evaluate(() => listenUtter.onend());
  await expect(hf).toContainText("Reading 2/3");
  await expect.poll(() => page.evaluate(() => CueBridge.spoken.at(-1))).toContain("One asks you about the gap");
  if (process.env.SHOT_DIR) await page.locator(".composer.to-lead").screenshot({ path: `${process.env.SHOT_DIR}/handsfree-reading.png` });
  // Paused: the bars hold still; going on, they move again.
  await page.locator(".ls-line [data-listen-toggle]").click();
  await expect(bars).toHaveClass(/still/);
  await page.locator(".ls-line [data-listen-toggle]").click();
  await expect(hf.locator(".hf-bars")).not.toHaveClass(/still/);
  // Read to its end: its turn to listen again.
  const starts = (await cue.calls("dictate_start")).length;
  await page.locator(".ls-line [data-listen-stop]").click();
  await expect(hf).toContainText("Listening");
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(starts + 1);
  // The next "send it to Cue" sends again (Cue written as Q), and hands-free goes on.
  await hear(page, { text: "OK send it to Q" });
  await cue.called("desk_send", { text: noted("OK") });
  await expect(hf).toContainText("Waiting");
  await expect(hf).toHaveAttribute("aria-pressed", "true");
  // What it paused hasn't played again between replies.
  expect(await cue.calls("music_release")).toHaveLength(0);
  // A tap ends it: the headset alone again, the chat says why, and what it paused plays again.
  await hf.click();
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator(".hf-end")).toContainText("Hands-free ended · you tapped the headset");
  expect(await cue.calls("music_release")).toHaveLength(1);
  // What you type and send yourself goes as it is: no note, no headset.
  await box.fill("typed by hand");
  await box.press("Enter");
  await cue.called("desk_send", { text: "typed by hand" });
  const typed = page.locator(".dk-chat .cv-you").last();
  await expect(typed).toContainText("typed by hand");
  await expect(typed.locator(".cv-hf")).toHaveCount(0);
});

test("a tap on the headset ends it, and nothing is sent (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await expect(hf).toContainText("Listening");
  await hf.click();
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator(".hf-end")).toContainText("Hands-free ended · you tapped the headset");
  expect(await cue.calls("desk_send")).toHaveLength(0);
});

test("the mic stopping by itself mid-sentence listens on after what it heard; “send it to Cue” sends it all (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
  await hear(page, { text: "tell 1886 to keep the gap", final: true });
  await hear(page, { done: true });
  // Not sent: the mic starts again, after what it has.
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(2);
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await hear(page, { text: "and the 8 px one too, send it to cue" });
  await cue.called("desk_send", { text: noted("tell 1886 to keep the gap and the 8 px one too") });
  await expect(hf).toContainText("Waiting");
});

test("“send it to Cue” alone sends nothing and it listens on (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { text: "Send it to Cue." });
  await expect(page.locator(".composer.to-lead textarea")).toHaveValue("");
  await expect(hf).toContainText("Listening");
  expect(await cue.calls("desk_send")).toHaveLength(0);
});

test("a mic that can't start ends hands-free and says why (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await hear(page, { error: "Cue isn't allowed to use the microphone." });
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator(".hf-end")).toContainText("Hands-free ended · the mic stopped");
});

test("“send it to Cue” is found however the recognizer writes it, and only at the end (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  const got = await page.evaluate(() => [
    "keep the 12 px gap. Send it to Cue.", "keep the 12 px gap send it to cue", "Keep the gap, send it to Q!",
    "keep the gap. SEND IT TO QUEUE?", "keep the gap — send it to Cue’s.", "keep the gap send it to cue…",
    "keep the gap, “send it to Cue.”", "don’t keep the gap. Send it to Cue", "Send it to Cue.",
    "send it to Cue and also the header", "keep the gap, that’s all.", "keep the gap, that's it.", "resend it to cue",
  ].map(hfBeforeSend));
  expect(got).toEqual([
    "keep the 12 px gap.", "keep the 12 px gap", "Keep the gap",
    "keep the gap.", "keep the gap", "keep the gap",
    "keep the gap", "don’t keep the gap.", "",
    null, null, null, null,
  ]);
});

test("what you said before each pause stays, across two pauses, until “send it to Cue” sends it all (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  const box = page.locator(".composer.to-lead textarea");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
  // Each update is the recognizer's whole text so far, until a pause: then it starts over with the words after it.
  await hear(page, { text: "What's" });
  await hear(page, { text: "What's left" });
  await hear(page, { text: "What's left before the release" });
  await expect(box).toHaveValue("What's left before the release");
  // First pause.
  await hear(page, { text: "And" });
  await hear(page, { text: "And the loop gap" });
  await expect(box).toHaveValue("What's left before the release And the loop gap");
  // Second pause.
  await hear(page, { text: "Keep it at" });
  await hear(page, { text: "Keep it at 12 px." });
  await expect(box).toHaveValue("What's left before the release And the loop gap Keep it at 12 px.");
  expect(await cue.calls("desk_send")).toHaveLength(0);
  await expect(hf).toContainText("Listening");
  // A third start-over ending with the phrase sends all of it, the phrase left out.
  await hear(page, { text: "Send it to Cue." });
  await cue.called("desk_send", { text: noted("What's left before the release And the loop gap Keep it at 12 px.") });
});

test("the box's mic keeps what came before a pause too, and a whole text at the end isn't doubled (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const box = page.locator(".composer.to-lead textarea");
  await page.locator(".composer.to-lead [data-mic]").click();
  await cue.called("dictate_start");
  await hear(page, { text: "Fix the header" });
  await hear(page, { text: "then the footer" });
  await expect(box).toHaveValue("Fix the header then the footer");
  // NVIDIA's model gives the whole of it again at the end: it takes their place.
  await hear(page, { text: "Fix the header, then the footer.", final: true });
  await expect(box).toHaveValue("Fix the header, then the footer.");
});
