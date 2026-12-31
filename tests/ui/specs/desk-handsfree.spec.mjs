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
  // Its About says how to send: stopping (the end-of-turn model, on until turned off, #1921) or the send phrase,
  // "send it" until another is set.
  // Every chat has it since #2091: the row says so.
  await expect(page.locator(".set-row", { has: sw })).toContainText("Hands-free and Read only");
  await expect(page.locator(".set-row", { has: sw })).toContainText("A headset and a speaker over each chat's box. The headset reads that chat's replies aloud and listens; stop talking or say “send it” to send. The speaker only reads.");
  await expect(page.locator("[data-hf-phrase]")).toHaveValue("send it");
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
  // Off: the headset alone, at the right end of the band over the box (inside its padding, #1898).
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await expect(hf).toHaveText("");
  const ends = await page.evaluate(() => { const el = document.querySelector(".field-lead"), l = el.getBoundingClientRect(), b = el.querySelector("[data-hf]").getBoundingClientRect(); return Math.round(l.right - parseFloat(getComputedStyle(el).paddingRight) - b.right); });
  expect(ends).toBeLessThanOrEqual(1);
  await hf.click();
  // The box's own mic, started as its button starts it: nothing more asked of it (voice processing turned a Mac's mic
  // into five channels the recognizer heard nothing in, so hands-free never heard you), only that it says when you've
  // finished (#1921). What's playing paused.
  await cue.called("dictate_start");
  expect((await cue.calls("dictate_start")).at(-1).args ?? {}).toEqual({ run: expect.any(Number), turns: true });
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
  // The highlight follows it in the lead's chat, as Listen's does: a short reply too (it has no Listen button).
  const lit = () => page.evaluate(() => [...(CSS.highlights.get("cue-say") || [])].map((r) => r.toString()).join("|"));
  const inChat = () => page.evaluate(() => [...(CSS.highlights.get("cue-say") || [])].every((r) => !!r.startContainer.parentElement?.closest(".dk-chat .cv-agent")));
  await expect.poll(lit).toBe("Two items are still going.");
  expect(await inChat()).toBe(true);
  await page.evaluate(() => listenUtter.onend());
  await expect(hf).toContainText("Reading 2/3");
  await expect.poll(() => page.evaluate(() => CueBridge.spoken.at(-1))).toContain("One asks you about the gap");
  await expect.poll(lit).toBe("One asks you about the gap.");
  expect(await page.evaluate(() => [...(CSS.highlights.get("cue-said") || [])].map((r) => r.toString()).join("|"))).toBe("Two items are still going.");
  if (process.env.SHOT_DIR) await page.locator(".composer.to-lead").screenshot({ path: `${process.env.SHOT_DIR}/handsfree-reading.png` });
  // Paused: the bars hold still; going on, they move again.
  await page.locator(".ls-line [data-listen-toggle]").click();
  await expect(bars).toHaveClass(/still/);
  await page.locator(".ls-line [data-listen-toggle]").click();
  await expect(hf.locator(".hf-bars")).not.toHaveClass(/still/);
  // Read to its end: its turn to listen again.
  const starts = (await cue.calls("dictate_start")).length;
  const holds = (await cue.calls("music_hold")).length;
  await page.locator(".ls-line [data-listen-stop]").click();
  await expect(hf).toContainText("Listening");
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(starts + 1);
  // Listening again pauses again: a video played meanwhile is paused too (#1890).
  expect((await cue.calls("music_hold")).length).toBe(holds + 1);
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

test("only the lead's replies to you are read: its Activity turns stay silent, and of a reply only its short lines without Desk lines (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await expect(hf).toContainText("Listening");
  const spoken = () => page.evaluate(() => CueBridge.spoken.length);
  const before = await spoken();
  // A turn Cue started (a notice), stamped as answering Cue, and one from before the stamp: Activity's, never read.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now();
    s.thread.push({ role: "you", text: "#d3 (Header) stopped: its session ended its turn with no DONE.", cue: true, kind: "desk", at_ms: t - 3000 });
    s.thread.push({ role: "agent", text: "Sending it back to its session to finish the header.", answers: "cue", at_ms: t - 2000 });
    s.thread.push({ role: "you", text: "Desk changes: #d4 added.", cue: true, kind: "desk", at_ms: t - 1000 });
    s.thread.push({ role: "agent", text: "Noted the new item; it waits for a session.", at_ms: t });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await page.waitForTimeout(1000);
  expect(await spoken()).toBe(before);
  await expect(hf).toContainText("Listening");
  // Your message, and the lead's reply to it: read, but only its short lines, without its Desk lines or the fold.
  await hear(page, { text: "what's left before the release send it to Cue" });
  await cue.called("desk_send", { text: noted("what's left before the release") });
  await hear(page, { done: true });
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: "Two items are left before the release.\nROUTE: #d3 -> cue-789 | why: carry on\nDECIDED: kept the gap — you asked for it\n\n<!-- full reply -->\n\nThe long story of both items, step by step.", answers: "you", at_ms: Date.now() + 10 });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await expect(hf).toContainText("Reading");
  const said = await page.evaluate(() => CueBridge.spoken.slice(-3).join(" "));
  expect(said).toContain("Two items are left before the release");
  expect(said).not.toMatch(/ROUTE|cue-789|DECIDED|kept the gap|long story/);
});

test("an Activity turn arriving just before the reply to you stays silent: only replies the chat shows as answers to you are read (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await hear(page, { text: "what's left before the release send it to Cue" });
  await cue.called("desk_send", { text: noted("what's left before the release") });
  await hear(page, { done: true });
  const before = await page.evaluate(() => CueBridge.spoken.length);
  // A teammate finished as your message reached the lead mid-turn: its "Reviewing … in the background." line, which the
  // hub stamps as answering you (your message was in that turn) but the chat puts in Activity, then its answer to you.
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now();
    s.team = [...(s.team || []), { name: "header-fix", agent_id: "a-hf", state: "reviewing", files: [] }];
    s.thread.push({ role: "you", text: "Teammate header-fix finished.", cue: true, kind: "crew", at_ms: t + 1 });
    s.thread.push({ role: "agent", text: "Reviewing header-fix in the background.", answers: "you", at_ms: t + 2 });
    s.thread.push({ role: "agent", text: "One item is left before the release: the header.", answers: "you", at_ms: t + 3 });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await expect(page.locator(".dk-chat .cv-agent", { hasText: "One item is left" })).toHaveCount(1);
  await expect(page.locator(".dk-chat .cv-agent", { hasText: "Reviewing header-fix" })).toHaveCount(0);
  await expect.poll(() => page.evaluate((b) => CueBridge.spoken.slice(b), before)).toEqual(["One item is left before the release: the header."]);
  await page.waitForTimeout(500);
  expect(await page.evaluate((b) => CueBridge.spoken.slice(b).join(" "), before)).not.toContain("Reviewing");
});

test("hands-free's marks: on the reply as it reads, moved in place, and a click on a sentence above leaves nothing lit below (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // The Board's open chat is another session's, as it often is: the lead's chat gets its marks back all the same.
  await page.evaluate(() => { active = { sid: state.sessions.find((s) => s.session_id !== "lead").session_id }; });
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await hear(page, { text: "what's left send it to Cue" });
  await cue.called("desk_send");
  await hear(page, { done: true });
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: "Two items are still going. One asks you about the gap. Everything else is ready.", answers: "you", at_ms: Date.now() + 10 });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await expect(hf).toContainText("Reading 1/3");
  const marks = () => page.evaluate(() => {
    const of = (n) => [...(CSS.highlights.get(n) || [])];
    return { say: of("cue-say").map(String), said: of("cue-said").map(String), word: of("cue-word").map(String), live: ["cue-say", "cue-said"].flatMap(of).every((r) => r.startContainer.isConnected && !!r.startContainer.parentElement?.closest(".dk-chat")) };
  });
  const same = () => page.evaluate(() => { window.__m ||= ["cue-say", "cue-said", "cue-word"].map((n) => CSS.highlights.get(n)); return ["cue-say", "cue-said", "cue-word"].every((n, k) => CSS.highlights.get(n) === window.__m[k]); });
  await expect.poll(marks).toEqual({ say: ["Two items are still going."], said: [], word: [], live: true });
  await same();
  await page.evaluate(() => listenUtter.onboundary({ name: "word", charIndex: 4, charLength: 5 }));
  expect((await marks()).word).toEqual(["items"]);
  await page.evaluate(() => listenUtter.onend());
  await expect.poll(marks).toEqual({ say: ["One asks you about the gap."], said: ["Two items are still going."], word: [], live: true });
  await page.evaluate(() => listenUtter.onend());
  await expect.poll(async () => (await marks()).say).toEqual(["Everything else is ready."]);
  // A click on the first sentence: it reads from there, nothing left lit on the ones below.
  const at = await page.evaluate(() => { const r = [...CSS.highlights.get("cue-said")][0].getBoundingClientRect(); return { x: r.left + 10, y: r.top + r.height / 2 }; });
  await page.mouse.click(at.x, at.y);
  await expect.poll(marks).toEqual({ say: ["Two items are still going."], said: [], word: [], live: true });
  expect(await same()).toBe(true);
});

test("hands-free reads a reply's short lines, and its full reply only once you open it on that reply (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  // A Full reply opened in the lead's chat some time before: every reply of its arrives with its full reply open (#1793).
  await page.evaluate(() => replyFullOpen.add("lead"));
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await hear(page, { text: "what's left send it to Cue" });
  await cue.called("desk_send");
  await hear(page, { done: true });
  const before = await page.evaluate(() => CueBridge.spoken.length);
  const spoken = () => page.evaluate((b) => CueBridge.spoken.slice(b), before);
  const text = "Two items are left. Both are close.\n\n<!-- full reply -->\n\nThe header waits on its tests. The footer needs one more screenshot.";
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text, answers: "you", at_ms: Date.now() + 10 });
    Object.assign(s, { state: "idle", doing: "" });
  }, text);
  const row = page.locator(".dk-chat .cv-agent", { hasText: "Two items are left" });
  // Open on screen, but not by you on this reply: only its short lines are read.
  await expect(row.locator(".rf-full")).toBeVisible();
  await expect(hf).toContainText("Reading 1/2");
  await page.evaluate(() => listenUtter.onend());
  await expect(hf).toContainText("Reading 2/2");
  await page.evaluate(() => listenUtter.onend());
  await expect(hf).toContainText("Listening");
  expect(await spoken()).toEqual(["Two items are left.", "Both are close."]);
  // Folded, then opened by you on the next reply as it reads: its full reply is read after its short lines.
  await page.evaluate(() => { replyFullOpen.delete("lead"); for (const k of [...openAsks]) if (k.startsWith("lead:full:")) openAsks.delete(k); });
  await hear(page, { text: "and the footer send it to Cue" });
  await hear(page, { done: true });
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "lead");
    s.thread.push({ role: "agent", text: text.replace("Two items", "Still two items"), answers: "you", at_ms: Date.now() + 20 });
    Object.assign(s, { state: "idle", doing: "" });
  }, text);
  const next = page.locator(".dk-chat .cv-agent", { hasText: "Still two items" });
  await expect(hf).toContainText("Reading 1/2");
  await expect(next.locator(".rf-full")).toBeHidden();
  await next.locator(".rf-btn").click();
  await expect(next.locator(".rf-full")).toBeVisible();
  await expect(hf).toContainText("Reading 1/4");
  for (let k = 0; k < 3; k++) await page.evaluate(() => listenUtter.onend());
  await expect.poll(spoken).toEqual(["Two items are left.", "Both are close.", "Still two items are left.", "Both are close.", "The header waits on its tests.", "The footer needs one more screenshot."]);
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

test("“send it to Cue”, or “send it” alone, is found however the recognizer writes it, and only at the end (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  const got = await page.evaluate(() => [
    "keep the 12 px gap. Send it to Cue.", "keep the 12 px gap send it to cue", "Keep the gap, send it to Q!",
    "keep the gap. SEND IT TO QUEUE?", "keep the gap — send it to Cue’s.", "keep the gap send it to cue…",
    "keep the gap, “send it to Cue.”", "don’t keep the gap. Send it to Cue", "Send it to Cue.",
    "send it to Cue and also the header", "keep the gap, that’s all.", "keep the gap, that's it.", "resend it to cue",
    // "Send it" alone sends too, only as the last words.
    "keep the gap. Send it.", "keep the gap send it", "Send it!", "send it to the team and keep the gap", "please resend it",
  ].map((s) => hfBeforeSend(s)));
  expect(got).toEqual([
    "keep the 12 px gap.", "keep the 12 px gap", "Keep the gap",
    "keep the gap.", "keep the gap", "keep the gap",
    "keep the gap", "don’t keep the gap.", "",
    null, null, null, null,
    "keep the gap.", "keep the gap", "", null, null,
  ]);
});

test("the send phrase is set in Settings → Voice: the About shows it, only it sends, and emptied it's “send it” again (#1890)", async ({ page, cue }) => {
  await cue.open("desk");
  await handsFreeOn(page);
  await page.keyboard.press("Meta+,");
  await page.locator('[data-act="set-tab"][data-tab="voice"]').click();
  const field = page.locator("[data-hf-phrase]"), about = page.locator(".set-row", { has: page.locator('[data-set="voice.hands_free"]') });
  await field.fill("over to you");
  await field.press("Tab");
  await cue.called("set_setting", { key: "voice.send_phrase", value: "over to you" });
  await expect(about).toContainText("say “over to you” to send");
  // As the recognizer may write it: any case, a comma between its words, a full stop after; only at the end.
  expect(await page.evaluate(() => ["keep the gap, Over, to you.", "keep the gap send it", "over to you and the header", "Over to you"].map((s) => hfBeforeSend(s))))
    .toEqual(["keep the gap", null, null, ""]);
  // A phrase with an apostrophe matches either one the recognizer writes.
  expect(await page.evaluate(() => hfBeforeSend("keep the gap that’s all", "that's all"))).toBe("keep the gap");
  await field.fill("");
  await field.press("Tab");
  await cue.called("set_setting", { key: "voice.send_phrase", value: "" });
  await expect(about).toContainText("say “send it” to send");
  await expect(field).toHaveValue("send it");
  expect(await page.evaluate(() => hfBeforeSend("keep the gap send it"))).toBe("keep the gap");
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

test("words you change in the box while it listens are what's sent, and new words go after them (#1914)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]"), box = page.locator(".composer.to-lead textarea");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
  await hear(page, { text: "tell 1886 to keep the cap" });
  await expect(box).toHaveValue("tell 1886 to keep the cap");
  // You fix a misheard word by hand. The recognizer goes on with its own text, the old word still in it: only the
  // words after what it already gave are added, and yours stay.
  await box.fill("tell 1886 to keep the 12 px gap");
  await hear(page, { text: "tell 1886 to keep the cap" });
  await expect(box).toHaveValue("tell 1886 to keep the 12 px gap");
  await hear(page, { text: "tell 1886 to keep the cap and the header" });
  await expect(box).toHaveValue("tell 1886 to keep the 12 px gap and the header");
  // After a pause it starts over: added after the box as it is, with a word you took out meanwhile staying out.
  await box.fill("tell 1886 to keep the 12 px gap");
  await hear(page, { text: "then the footer" });
  await expect(box).toHaveValue("tell 1886 to keep the 12 px gap then the footer");
  // The mic stops by itself and starts again: still the box as you left it.
  await hear(page, { done: true });
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(2);
  await hear(page, { text: "Send it." });
  await cue.called("desk_send", { text: noted("tell 1886 to keep the 12 px gap then the footer") });
  expect(await cue.calls("desk_send")).toHaveLength(1);
});

test("a box you clear while it listens stays cleared: only what you say after it is there, and sent (#1914)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]"), box = page.locator(".composer.to-lead textarea");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { text: "What's left before the release" });
  await hear(page, { text: "And the loop gap" });
  await expect(box).toHaveValue("What's left before the release And the loop gap");
  await box.fill("");
  // The recognizer goes over the words it has, then goes on: nothing from before the clear comes back.
  await hear(page, { text: "And the loop gap" });
  await expect(box).toHaveValue("");
  await hear(page, { text: "And the loop gap is fine" });
  await expect(box).toHaveValue("is fine");
  await box.fill("");
  await hear(page, { text: "Only the header" });
  await expect(box).toHaveValue("Only the header");
  // A whole text again at the end (as NVIDIA's model gives) doesn't bring back what you cleared either.
  await hear(page, { text: "What's left before the release, and the loop gap is fine. Only the header.", final: true });
  await expect(box).toHaveValue("Only the header");
  await hear(page, { text: "Send it to Cue." });
  await cue.called("desk_send", { text: noted("Only the header") });
  await expect(hf).toContainText("Waiting");
});

test("a tap on the headset clears what it heard, and turning it on again starts with nothing from before (#1914)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]"), box = page.locator(".composer.to-lead textarea");
  // What you typed before turning it on is yours: it's there again after.
  await box.fill("typed before");
  await hf.click();
  await cue.called("dictate_start");
  const run = (await cue.calls("dictate_start")).at(-1).args.run;
  await hear(page, { text: "what's left before the release", run });
  await expect(box).toHaveValue("typed before what's left before the release");
  await hf.click();
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await expect(box).toHaveValue("typed before");
  await box.fill("");
  // On again at once. The mic that was stopped still sends its last words and its end: neither reaches the new one.
  await hf.click();
  await expect(hf).toContainText("Listening");
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(2);
  const next = (await cue.calls("dictate_start")).at(-1).args.run;
  expect(next).not.toBe(run);
  await hear(page, { text: "what's left before the release", final: true, run });
  await hear(page, { done: true, run });
  await expect(box).toHaveValue("");
  await expect(hf).toContainText("Listening");
  expect((await cue.calls("dictate_start")).length).toBe(2);
  await hear(page, { text: "only the header send it", run: next });
  await cue.called("desk_send", { text: noted("only the header") });
  expect(await cue.calls("desk_send")).toHaveLength(1);
});

test("a long silence never ends it: still listening after ten quiet minutes, then your words still send (#1935)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]"), box = page.locator(".composer.to-lead textarea");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
  // Ten minutes on at once: any timer due by then (the minute that used to end it) runs.
  await page.clock.fastForward(10 * 60 * 1000);
  await expect(hf).toContainText("Listening");
  await expect(page.locator(".hf-end")).toHaveCount(0);
  expect(await cue.calls("dictate_stop")).toHaveLength(0);
  await hear(page, { text: "what's left on the board send it" });
  await cue.called("desk_send", { text: noted("what's left on the board") });
});

test("ended by the mic stopping, what it heard stays in the box to send or clear (#1914)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const hf = page.locator(".field-lead [data-hf]"), box = page.locator(".composer.to-lead textarea");
  await hf.click();
  await cue.called("dictate_start");
  await hear(page, { text: "what's left before the release" });
  await page.evaluate(() => handsFreeEnd("the mic stopped"));
  await expect(page.locator(".hf-end")).toContainText("Hands-free ended · the mic stopped");
  await expect(box).toHaveValue("what's left before the release");
  expect(await cue.calls("desk_send")).toHaveLength(0);
  // Cleared by hand, it's cleared; on again, nothing from before comes back.
  await box.fill("");
  await hf.click();
  await expect(hf).toContainText("Listening");
  await hear(page, { text: "the header" });
  await expect(box).toHaveValue("the header");
});

test("the speaker reads new replies with the mic off, pauses a video only while it reads, and a tap ends it (#1902)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1500, height: 950 });
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const spk = page.locator(".field-lead [data-hfr]"), hf = page.locator(".field-lead [data-hf]");
  // Off: the speaker alone, just left of the headset.
  await expect(spk).toHaveAttribute("aria-pressed", "false");
  await expect(spk).toHaveText("");
  const left = await page.evaluate(() => document.querySelector(".field-lead [data-hfr]").getBoundingClientRect().right <= document.querySelector(".field-lead [data-hf]").getBoundingClientRect().left);
  expect(left).toBe(true);
  await spk.click();
  // On, waiting: a "Read only" pill; the mic never starts and nothing is paused yet.
  await expect(spk).toHaveAttribute("aria-pressed", "true");
  await expect(spk).toContainText("Read only");
  await expect(hf).toHaveAttribute("aria-pressed", "false");
  await page.waitForTimeout(500);
  expect(await cue.calls("dictate_start")).toHaveLength(0);
  expect(await cue.calls("music_hold")).toHaveLength(0);
  // You type to the lead and it answers: the answer is read aloud, and a playing video pauses for it. Each sentence
  // ends as soon as it's said, so the reading gets to its end.
  await page.evaluate(() => { speechSynthesis.speak = (u) => { CueBridge.spoken.push(u.text); setTimeout(() => u.onend?.({}), 50); }; });
  const before = await page.evaluate(() => CueBridge.spoken.length);
  await cue.change((st) => {
    const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now();
    s.thread.push({ role: "you", text: "what's left?", at_ms: t + 1 });
    s.thread.push({ role: "agent", text: "One item is left before the release: the header.", answers: "you", at_ms: t + 2 });
    Object.assign(s, { state: "idle", doing: "" });
  });
  await expect.poll(() => page.evaluate((b) => CueBridge.spoken.slice(b).join(" "), before)).toContain("One item is left before the release");
  await cue.called("music_hold");
  // Read to its end: the video plays again, and it waits for the next reply without listening.
  await cue.called("music_release");
  await expect(spk).toContainText("Read only");
  await page.waitForTimeout(500);
  expect(await cue.calls("dictate_start")).toHaveLength(0);
  // A tap on the pill ends it, with a quiet line in the chat.
  await spk.click();
  await expect(spk).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator(".hf-end")).toContainText("Read only ended · you tapped it");
  expect(await cue.calls("dictate_start")).toHaveLength(0);
  expect(await cue.calls("desk_send")).toHaveLength(0);
});

test("the headset while read only is on goes over to talk and listen (#1902)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await handsFreeOn(page);
  const spk = page.locator(".field-lead [data-hfr]"), hf = page.locator(".field-lead [data-hf]");
  await spk.click();
  await expect(spk).toContainText("Read only");
  await hf.click();
  await expect(hf).toContainText("Listening");
  await expect(spk).toHaveAttribute("aria-pressed", "false");
  await cue.called("dictate_start");
});
