// Hands-free with the Desk lead (#1890, option A of #1888): a headset at the right end of the "To the Desk lead" line.
// On, it listens (the mic into the box), a 1.5 s pause sends, the lead's reply is read aloud ("Reading 1/n", the line
// over the box says Reading), then it listens again; "that's all" or a tap ends it with a quiet line in the chat.
import { test, expect, openDesk } from "./cue.mjs";

/** The mic's words as cue-listen sends them (terminal/dictation.rs's "dictation" event). */
const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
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

test("the headset listens, a pause sends, the reply is read aloud, then it listens; “that's all” ends it (#1890)", async ({ page, cue }) => {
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
  // The mic with the Mac's voice processing (echo cancellation, other sound lowered); what's playing paused.
  await cue.called("dictate_start", { handsFree: true });
  await cue.called("music_hold");
  await expect(hf).toContainText("Listening");
  await expect(hf.locator(".hf-bars i")).toHaveCount(5);
  // Your words come into the box; the box's own mic isn't lit (the headset says it).
  await hear(page, { text: "what's left before" });
  await hear(page, { text: "what's left before the release" });
  const box = page.locator(".composer.to-lead textarea");
  await expect(box).toHaveValue("what's left before the release");
  await expect(page.locator(".composer.to-lead .mic.on")).toHaveCount(0);
  // The recognizer going over the same words again (sound in the room) doesn't hold off the pause.
  await hear(page, { text: "what's left before the release" });
  // A pause sends it, and the mic is closed while the lead answers.
  await cue.called("desk_send", { text: "what's left before the release" });
  await cue.called("dictate_stop");
  await hear(page, { done: true });
  await expect(hf).toContainText("Waiting");
  // The lead's reply: read aloud, the pill outlined with how far, the line over the box says Reading.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: "Two items are still going. One asks you about the gap. Everything else is ready.", at_ms: Date.now() });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await expect(hf).toContainText(/Reading \d\/3/);
  await expect.poll(() => page.evaluate(() => CueBridge.spoken.at(-1))).toContain("Two items are still going");
  await expect(page.locator(".ls-line")).toContainText("Reading");
  // Read to its end: its turn to listen again.
  const starts = (await cue.calls("dictate_start")).length;
  await page.locator(".ls-line [data-listen-stop]").click();
  await expect(hf).toContainText("Listening");
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(starts + 1);
  // "That's all": it ends, the headset alone again, and the chat says why.
  await hear(page, { text: "OK that's all" });
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await cue.called("desk_send", { text: "OK" });
  await expect(page.locator(".hf-end")).toContainText("Hands-free ended · you said “that's all”");
  // What it paused plays again only now, not between replies.
  expect(await cue.calls("music_release")).toHaveLength(1);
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
