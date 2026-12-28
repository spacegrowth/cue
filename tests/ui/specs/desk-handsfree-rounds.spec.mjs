// Hands-free turn after turn (#2057): you talk, it's sent, the reply is read, it listens again, as many times as you
// like. Each test here is a way a second or later message didn't go. The mic's lines are cue-voice's own; the real
// cue-voice hearing recorded speech is desk-handsfree-recorded.spec.mjs.
import { test, expect, openDesk } from "./cue.mjs";

const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
const NOTE = "(Hands-free: I said this aloud and Cue wrote it down, so some words may be misheard. Read it for what I mean, and ask if it's unclear. Your reply is read aloud to me: keep what's to be heard short and plain.)";
const noted = (t) => `${t}\n\n${NOTE}`;
const pill = (page) => page.locator(".field-lead [data-hf]");
const phase = (page) => page.evaluate(() => handsFree?.phase);

/** The Desk with hands-free on and listening; `voice`: more of the voice settings. */
async function listening(page, cue, voice = {}) {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((s, v) => { s.settings.voice = { ...(s.settings.voice || {}), hands_free: true, ...v }; }, voice);
  await pill(page).click();
  await cue.called("dictate_start");
  await hear(page, { listening: true });
}
const sent = async (cue) => (await cue.calls("desk_send")).map((c) => c.args.text);
/** The lead answers `text` and stops. */
const reply = (cue, text) => cue.change((st, text) => {
  const s = st.sessions.find((x) => x.session_id === "lead");
  s.thread.push({ role: "agent", text, answers: "you", at_ms: Date.now() });
  Object.assign(s, { state: "idle", doing: "" });
}, text);
const leadState = (cue, state) => cue.change((st, v) => { st.sessions.find((x) => x.session_id === "lead").state = v; }, state);
const readOut = async (page) => { await expect.poll(() => phase(page)).toBe("read"); await page.evaluate(() => listenStop()); };

for (const [name, voice, say] of [
  ["Only my voice, sent when you stop", { enrolled: true, only_me: true }, async (page, t) => {
    await hear(page, { live: t });
    await hear(page, { text: t, final: false, live: "" });
    await hear(page, { turn: { done: true, p: 0.98 } });
  }],
  ["on the send phrase alone", { smart_turn: false }, async (page, t) => { await hear(page, { text: `${t} Send it.` }); }],
]) {
  test(`ten turns in a row all go: ${name} (#2057)`, async ({ page, cue }) => {
    test.setTimeout(60000);
    await listening(page, cue, voice);
    for (let n = 1; n <= 10; n++) {
      await say(page, `Message number ${n}.`);
      await expect.poll(async () => (await sent(cue)).length).toBe(n);
      expect((await sent(cue)).at(-1)).toBe(noted(`Message number ${n}.`));
      await leadState(cue, "working");
      await reply(cue, `Answer number ${n}.`);
      await readOut(page);
      await expect.poll(() => phase(page)).toBe("listen");
      await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(n + 1);
    }
  });
}

test("a reply that comes while you're talking waits: your words aren't cut off (#2057)", async ({ page, cue }) => {
  await listening(page, cue, { enrolled: true, only_me: true });
  const stops = (await cue.calls("dictate_stop")).length;
  await hear(page, { live: "And one more thing" });
  await reply(cue, "Here is a late answer.");
  await page.waitForTimeout(500);
  expect(await phase(page)).toBe("listen");
  expect((await cue.calls("dictate_stop")).length).toBe(stops);
  await hear(page, { text: "And one more thing, ship it.", final: false, live: "" });
  await hear(page, { turn: { done: true, p: 0.9 } });
  await cue.called("desk_send", { text: noted("And one more thing, ship it.") });
  // Then the reply is read.
  await leadState(cue, "idle");
  await expect.poll(() => phase(page)).toBe("read");
});

test("a reply held back by someone else's talking is read once that's judged not you (#2057)", async ({ page, cue }) => {
  await listening(page, cue, { enrolled: true, only_me: true });
  await hear(page, { live: "more on this after the break" });
  await reply(cue, "Here is a late answer.");
  await page.waitForTimeout(300);
  expect(await phase(page)).toBe("listen");
  await hear(page, { live: "" });
  await expect.poll(() => phase(page)).toBe("read");
});

test("words that come after the pause was judged are still sent (#2057)", async ({ page, cue }) => {
  await listening(page, cue);
  await hear(page, { turn: { done: true, p: 0.95 } });
  await hear(page, { text: "Yes, do it." });
  await cue.called("desk_send", { text: noted("Yes, do it.") });
});

test("a turn the lead ends with nothing to read is your turn again, with nothing redrawn (#2057)", async ({ page, cue }) => {
  await listening(page, cue);
  await hear(page, { text: "Noted, carry on." });
  await hear(page, { turn: { done: true, p: 0.95 } });
  await cue.called("desk_send");
  await leadState(cue, "idle");
  await expect.poll(() => phase(page), { timeout: 9000 }).toBe("listen");
});

test("the box's own mic used between turns doesn't leave hands-free deaf (#2057)", async ({ page, cue }) => {
  await listening(page, cue);
  await cue.override("dictate_stop", () => null);   // the helper takes its time to quit
  await hear(page, { text: "First one." });
  await hear(page, { turn: { done: true, p: 0.95 } });
  await cue.called("desk_send");
  await leadState(cue, "working");
  await page.evaluate(() => { const k = handsFree.key; toggleDictation(k); endDictation(k); });
  const starts = (await cue.calls("dictate_start")).length;
  await reply(cue, "Done.");
  await readOut(page);
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(starts + 1);
});

test("on another page of Cue your next message still goes (#2057)", async ({ page, cue }) => {
  await listening(page, cue);
  await page.locator('.switch-view [data-view="read"]').click();
  await expect(page.locator(".composer.to-lead textarea")).toHaveCount(0);
  await hear(page, { text: "Sent from Read." });
  await hear(page, { turn: { done: true, p: 0.95 } });
  await cue.called("desk_send", { text: noted("Sent from Read.") });
  expect(await phase(page)).toBe("wait");
});

test("a mic helper slow to quit doesn't keep your next turn from being heard (#2057)", async ({ page, cue }) => {
  await listening(page, cue);
  await cue.override("dictate_stop", () => null);   // told to stop, it never says it has quit
  await hear(page, { text: "First one." });
  await hear(page, { turn: { done: true, p: 0.95 } });
  await cue.called("desk_send");
  await reply(cue, "Done.");
  await readOut(page);
  await expect.poll(async () => (await cue.calls("dictate_start")).length).toBe(2);
  await hear(page, { text: "Second one." });
  await hear(page, { turn: { done: true, p: 0.95 } });
  await cue.called("desk_send", { text: noted("Second one.") });
});
