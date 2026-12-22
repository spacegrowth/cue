// A session that moves from a closed item to its follow-on (#1903): the closed item's page shows only its own work,
// ending with a line that says where its session went ("host-lead now builds #d5"), with nothing live on it (no
// steps of the next item, no status line, no Stop, no "working"). The follow-on's page starts where it went to that
// session, and its running step shows once: in the line under the chat, not also nested under its bullet.
import { test, expect, openDesk } from "./cue.mjs";

/** #d9 (done, picked) was host-lead's; it went on to #d5, which it works on now with a step running. */
async function wentOn(cue, page, { bullets = false } = {}) {
  await cue.open("desk", { frozen: true });
  const at = await page.evaluate(() => Date.now());
  await cue.change((st, [t, bullets]) => {
    const H = 3600e3, d = st.desk.projects.find((x) => x.project === "cue");
    const d9 = d.items.find((i) => i.id === "d9" && i.state === "done"), d5 = d.items.find((i) => i.id === "d5");
    Object.assign(d9, { picked: "A", stints: [{ sid: "host", from: t - 3 * H, until: t - 1 * H, next: "d5" }] });
    Object.assign(d5, { stints: [{ sid: "host", from: t - 1 * H }] });
    if (bullets) st.settings = { ...st.settings, steps: { ...(st.settings?.steps || {}), bullets: true } };
    Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "Running tests", doing_ms: t - 60e3, thread: [
      { at_ms: t - 3 * H + 1000, role: "you", text: "About #d9: no terminal card" },
      { at_ms: t - 2 * H, role: "agent", text: "The terminal card is gone for hosted sessions." },
      { at_ms: t - 1 * H + 1000, role: "you", text: "About #d5: hosted canvas" },
      { at_ms: t - 30 * 60e3, role: "agent", text: "Found the canvas opener." }] });
  }, [at, bullets]);
  await cue.override("session_steps", ({ sessionId }, t) => (sessionId !== "host" ? { version: 1, turns: [] } : { version: 1, turns: [
    { at_ms: t - 2 * 3600e3 - 600e3, prompt: "About #d9: no terminal card", more: 0, items: [
      { t: "step", id: "n1", kind: "edit", verb: "Edited", subject: "card.js", mono: true, result: "+3 −9", bad: false, done: true, at_ms: t - 2 * 3600e3 - 300e3 }] },
    { at_ms: t - 10 * 60e3, prompt: "go on", more: 0, items: [
      { t: "step", id: "a1", kind: "read", verb: "Read", subject: "canvas.js", mono: true, result: "40 lines", bad: false, done: true, at_ms: t - 9 * 60e3 },
      { t: "say", text: "Now the tests.", at_ms: t - 5 * 60e3 },
      { t: "step", id: "a0", kind: "read", verb: "Read", subject: "open.js", mono: true, result: "4 lines", bad: false, done: true, at_ms: t - 3 * 60e3 },
      { t: "step", id: "a2", kind: "run", verb: "Running", subject: "tests/run.sh card", mono: true, result: "", bad: false, done: false, at_ms: t - 60e3 }] }] }), at);
  for (const cmd of ["transcript_page", "session_log_page", "session_log"]) await cue.override(cmd, () => []);
  await openDesk(page);
}
const open = (page, id) => page.locator(`.dkn-items [data-desk-item="${id}"]`).first().click();
const chat = (page) => page.locator('.dk-right [data-desk-chat="host"]');

test("a closed item's page shows only its own work, ending where its session went on to the next item", async ({ page, cue }) => {
  await wentOn(cue, page);
  await open(page, "d9");
  const c = chat(page);
  await expect(c).toContainText("The terminal card is gone for hosted sessions.");
  await expect(c.locator(".stx-line")).toHaveText([/Edited card\.js/]);
  // Nothing of #d5's: its messages, its steps, its status line.
  await expect(c).not.toContainText("About #d5");
  await expect(c).not.toContainText("Found the canvas opener.");
  await expect(c).not.toContainText("canvas.js");
  await expect(c.locator(".cv-status")).toHaveCount(0);
  await expect(c.locator(".dot-live")).toHaveCount(0);
  // Its last line: where its session went, the item and the session a click away.
  const went = c.locator(".dk-wenton");
  await expect(went).toHaveCount(1);
  await expect(went.locator(".dk-hoff-a")).toContainText("host-lead now builds");
  await expect(went.locator('.dk-hoff-a [data-desk-chk-item="d5"]')).toContainText("Hosted sessions can't open the canvas");
  await expect(went.locator(".dk-hoff-b")).toContainText("its work on this item ends here");
  expect(await c.evaluate((el) => el.lastElementChild?.classList.contains("dk-wenton"))).toBe(true);
  // Its header: who had it, not what that session does now, and no Stop.
  const head = page.locator(".dk-right .dkn-sp");
  await expect(head.locator(".dkh .dkh-m")).toContainText("host-lead");
  await expect(head.locator(".dkh .dkh-m")).not.toContainText("working");
  await expect(head.locator('[data-act="interrupt"]')).toHaveCount(0);
  // The line takes you to the item it builds now, which has the live work.
  await went.locator('[data-desk-chk-item="d5"]').click();
  await expect(chat(page)).toContainText("Found the canvas opener.");
  await expect(chat(page).locator(".dk-wenton")).toHaveCount(0);
});

test("the follow-on's page starts where it went to that session, with its live work and none of the closed item's", async ({ page, cue }) => {
  await wentOn(cue, page);
  await open(page, "d5");
  const c = chat(page);
  await expect(c).toContainText("Found the canvas opener.");
  await expect(c.locator(".stx-line")).toHaveText([/Read canvas\.js/, /Read open\.js/, /Running tests\/run\.sh card/]);
  await expect(c.locator(".cv-status")).toContainText("Running tests");
  await expect(c).not.toContainText("The terminal card is gone for hosted sessions.");
  await expect(c).not.toContainText("About #d9");
  await expect(c).not.toContainText("card.js");
  await expect(c.locator(".dk-wenton")).toHaveCount(0);
});
