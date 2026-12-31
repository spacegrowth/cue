// Hands-free on, as it is to start with (#1890), does nothing until you press its headset or its speaker: the lead's
// replies come in and nothing listens, nothing is read aloud, the microphone is never asked for, nothing playing is
// paused, no voice is learned and no natural voice is fetched. With the Mac's own voice and with a natural one picked.
import { test, expect, openDesk } from "./cue.mjs";

const QUIET = ["dictate_start", "speak_send", "music_hold", "voice_enroll"];

for (const pick of ["", "af_heart"]) {
  test(`hands-free on, nothing pressed: nothing listens, reads aloud or downloads (voice ${pick || "the Mac's"})`, async ({ page, cue }) => {
    await page.addInitScript(() => {
      window.__mic = 0;
      if (navigator.mediaDevices) navigator.mediaDevices.getUserMedia = () => { window.__mic++; return Promise.reject(new Error("no")); };
    });
    await cue.open("desk");
    await page.evaluate(() => { speechSynthesis.speak = (u) => { CueBridge.spoken.push(u.text); setTimeout(() => u.onend?.({}), 50); }; });
    await cue.change((st, pick) => { st.settings.voice = { ...(st.settings.voice || {}), hands_free: true, pick }; }, pick);
    await openDesk(page);
    // Both there, neither pressed.
    const hf = page.locator(".field-lead [data-hf]"), spk = page.locator(".field-lead [data-hfr]");
    await expect(hf).toHaveAttribute("aria-pressed", "false");
    await expect(spk).toHaveAttribute("aria-pressed", "false");
    const said = await page.evaluate(() => CueBridge.spoken.length);
    // You write to the lead and it answers, twice.
    for (const n of [1, 2]) {
      await cue.change((st, n) => {
        const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now() + n * 10;
        s.thread.push({ role: "you", text: `what's left, ${n}?`, at_ms: t });
        s.thread.push({ role: "agent", text: `Reply ${n}: one item is left before the release.`, answers: "you", at_ms: t + 1 });
        Object.assign(s, { state: "idle", doing: "" });
      }, n);
      await expect(page.locator(".dk-chat")).toContainText(`Reply ${n}: one item is left`);
    }
    await page.waitForTimeout(1500);
    for (const cmd of QUIET) expect(await cue.calls(cmd), cmd).toHaveLength(0);
    expect(await page.evaluate(() => CueBridge.spoken.length), "read aloud").toBe(said);
    expect(await page.evaluate(() => window.__mic), "the microphone asked for").toBe(0);
    await expect(hf).toHaveAttribute("aria-pressed", "false");
    await expect(spk).toHaveAttribute("aria-pressed", "false");
  });
}
