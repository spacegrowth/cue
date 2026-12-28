// Hands-free on recorded speech, for real (#2057): the window with the real cue-voice hearing a sound file in place of
// the mic (voice/Sources/cue-voice/Recorded.swift), a helper per turn as Cue starts them. Ten turns: you talk, it's
// sent by itself, the reply is read, it listens again. No microphone, no speakers, no setting of yours: its own home
// folder. Needs an Apple silicon Mac with cue-voice built and Cue's voice models here, so it runs when asked:
//   CUE_VOICE_BIN=<a built cue-voice> npx playwright test -c tests/ui/playwright.config.mjs desk-handsfree-recorded.spec.mjs
// CUE_VOICE_HOME: the home folder to use, with a voice learned from Samples/you-learn.wav and the models in it.
import { test, expect, openDesk } from "./cue.mjs";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const BIN = process.env.CUE_VOICE_BIN, HOME = process.env.CUE_VOICE_HOME;
const SAMPLES = fileURLToPath(new URL("../../../src-tauri/voice/Tests/VoiceCoreTests/Samples/", import.meta.url));
const TURNS = ["you", "you-short", "you", "you-short", "you-short", "you", "you-short", "you-short", "you", "you-short"];

// Before any page opens: the cue fixture checks its page after a test, and there is none to check in a skipped one.
test.skip(!BIN || !HOME, "needs CUE_VOICE_BIN and CUE_VOICE_HOME");

test("ten turns of recorded speech all go by themselves, through the real cue-voice (#2057)", async ({ page, cue }) => {
  test.setTimeout(240000);
  await cue.open("desk");
  await openDesk(page);
  let turn = 0, helper = null;
  // terminal/dictation.rs's part: a helper started, each line of it with its run, {"done"} once it has quit.
  await page.exposeFunction("micStart", (a) => {
    const args = ["listen", ...(a.turns ? ["--turns"] : []), ...(a.onlyMe ? ["--only-me"] : [])];
    const p = spawn(BIN, args, { env: { ...process.env, CFFIXED_USER_HOME: HOME, CUE_VOICE_SOUND: `${SAMPLES}${TURNS[turn] || "you"}.wav` }, stdio: ["pipe", "pipe", "ignore"] });
    helper = p;
    const tell = (o) => page.evaluate((o) => CueBridge.emit("dictation", o), { ...o, run: a.run }).catch(() => {});
    createInterface({ input: p.stdout }).on("line", (l) => { try { tell(JSON.parse(l)); } catch { /* not a line of its own */ } });
    p.on("exit", () => tell({ done: true }));
  });
  await page.exposeFunction("micStop", () => { helper?.stdin.end(); });
  await cue.override("dictate_start", (a) => window.micStart(a));
  await cue.override("dictate_stop", () => window.micStop());
  await cue.change((s) => { s.settings.voice = { ...(s.settings.voice || {}), hands_free: true, enrolled: true, only_me: true }; });
  await page.locator(".field-lead [data-hf]").click();
  for (; turn < TURNS.length;) {
    await expect.poll(async () => (await cue.calls("desk_send")).length, { timeout: 40000, message: `turn ${turn + 1} sent` }).toBe(turn + 1);
    const text = (await cue.calls("desk_send")).at(-1).args.text;
    expect(text).toMatch(TURNS[turn] === "you" ? /body|garment/i : /work/i);
    turn++;
    if (turn === TURNS.length) break;
    await cue.change((st, n) => {
      const s = st.sessions.find((x) => x.session_id === "lead");
      s.thread.push({ role: "agent", text: `Answer number ${n}.`, answers: "you", at_ms: Date.now() });
      Object.assign(s, { state: "idle", doing: "" });
    }, turn);
    await expect.poll(() => page.evaluate(() => handsFree?.phase)).toBe("read");
    await page.evaluate(() => listenStop());
  }
  await page.locator(".field-lead [data-hf]").click();
});
