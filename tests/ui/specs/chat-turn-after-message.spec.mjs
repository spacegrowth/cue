// A turn answering your message is drawn after it, while it works with steps and no words yet (#1179): in a
// session's chat, the Desk lead's chat and an item's chat. Cue stamps your message and the session's transcript
// stamps its steps, so the two clocks can disagree a little: steps stamped a moment before the message still go
// under it, never above.
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`: you wrote `text`, then a turn answering it, at work, with two steps and nothing said yet. `skew`:
 *  how far the transcript's clock is off Cue's (ms), so its steps can be stamped before your message. */
async function sentThenWorking(cue, sid, text, skew) {
  await cue.override("session_steps", ({ sessionId }, [sid, text, skew]) => {
    const t0 = (globalThis.__sentAt ??= Date.now() - 20000);
    const at = t0 + skew;
    return sessionId !== sid ? { version: 1, turns: [] } : { version: 1, turns: [{ at_ms: at, prompt: text, more: 0, items: [
      { t: "step", id: "w1", kind: "read", verb: "Read", subject: "header.js", mono: true, result: "40 lines", bad: false, done: true, at_ms: at + 1000 },
      { t: "step", id: "w2", kind: "run", verb: "Running", subject: "npm test", mono: true, result: "", bad: false, done: false, at_ms: at + 2000 }] }] };
  }, [sid, text, skew]);
  await cue.change((st, [sid, text]) => {
    const t0 = (globalThis.__sentAt ??= Date.now() - 20000);
    const s = st.sessions.find((x) => x.session_id === sid);
    s.thread = [...(s.thread || []).filter((e) => e.at_ms < t0 - 60000), { role: "you", text, at_ms: t0 }];
    s.state = "working";
  }, [sid, text]);
}

/** Where the turn's steps are drawn against your bubble with `text` in `pane`: "after" or "before". */
const stepsSide = (pane, text) => pane.evaluate((p, text) => {
  const you = [...p.querySelectorAll(".cv-you")].find((e) => e.textContent.includes(text));
  const steps = [...p.querySelectorAll(".stx")].find((e) => e.textContent.includes("header.js"));
  if (!you || !steps) return `missing (${you ? "" : "message "}${steps ? "" : "steps"})`;
  return you.compareDocumentPosition(steps) & Node.DOCUMENT_POSITION_FOLLOWING ? "after" : "before";
}, text);

const CHATS = {
  "a session's chat": async (cue, page, skew) => {
    await cue.open("board-waiting");
    await sentThenWorking(cue, "eng", "please fix the header", skew);
    await page.locator('.working[data-session="eng"]').first().click();
    return { pane: page.locator(".active-pane"), text: "please fix the header" };
  },
  "the Desk lead's chat": async (cue, page, skew) => {
    await cue.open("desk");
    await sentThenWorking(cue, "lead", "please fix the header", skew);
    await openDesk(page);
    await page.evaluate(() => { deskOpen = null; deskTab = "lead"; renderMain(); });
    return { pane: page.locator(".dk-chat"), text: "please fix the header" };
  },
  "an item's chat": async (cue, page, skew) => {
    await cue.open("desk");
    await sentThenWorking(cue, "host", "About #d5 (x): please fix the header", skew);
    await cue.change((st) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [], latest: "" }); });
    await openDesk(page);
    await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
    return { pane: page.locator('.dk-right .dkn-sp[data-desk-page="session"] [data-desk-chat="host"]'), text: "please fix the header" };
  },
};

for (const [chat, open] of Object.entries(CHATS)) {
  for (const [when, skew] of [["stamped after it", 300], ["stamped a moment before it", -3000]]) {
    test(`${chat}: a working turn's steps, ${when}, show under your message (#1179)`, async ({ cue, page }) => {
      const { pane, text } = await open(cue, page, skew);
      await expect.poll(() => stepsSide(pane, text)).toBe("after");
    });
  }
}
