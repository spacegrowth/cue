// Read aloud's marks over the reply it reads (#1890: seen missing, or left behind), in the Desk lead's chat:
// (1) put back after a redraw of the chat, there as on the Board (marks put back only for the Board's open chat left
// the Desk's on text a redraw had taken out: nothing lit); (2) moved in place as it reads on, and (3) when you click a
// sentence above, never a new set of marks over the old (Cue's window, WebKit, doesn't always repaint a set taken out,
// so the old sentence stayed lit, as Stop's once did, #1791). Hands-free's own reading: desk-handsfree.spec.mjs.
import { test, expect, openDesk } from "./cue.mjs";

const REPLY = "The footer breaks on narrow windows. The grid has no minimum width. The links wrap under each other. I gave the grid a minimum width. Tests pass now. The screenshots of the footer look right at every width we draw, the narrowest too.";
/** A question of yours and the lead's reply to it, at the end of its chat. */
const reply = (st, text) => { const s = st.sessions.find((x) => x.session_id === "lead"), t = Date.now(); s.thread = [...(s.thread || []), { role: "you", text: "What's wrong with the footer?", at_ms: t - 60000 }, { role: "agent", text, answers: "you", at_ms: t - 30000 }]; };
/** Each mark's text: the sentence read ("cue-say"), those before it ("cue-said"), the word ("cue-word"); and whether
 *  every one of them is over the chat as it is now (not text a redraw took out). */
const marks = (page) => page.evaluate(() => {
  const of = (n) => [...(CSS.highlights.get(n) || [])];
  const all = ["cue-say", "cue-said", "cue-word"].flatMap(of);
  return { say: of("cue-say").map(String), said: of("cue-said").map(String), word: of("cue-word").map(String), live: all.every((r) => r.startContainer.isConnected && !!r.startContainer.parentElement?.closest(".dk-chat")) };
});
/** The mark objects themselves: the same ones as it reads on, emptied and filled in place. */
const markObjects = (page) => page.evaluate(() => { window.__marks = window.__marks || ["cue-say", "cue-said", "cue-word"].map((n) => CSS.highlights.get(n)); return ["cue-say", "cue-said", "cue-word"].map((n, k) => CSS.highlights.get(n) === window.__marks[k]); });

const start = async (page, cue) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await cue.open("desk");
  await cue.change(reply, REPLY);
  await openDesk(page);
  await page.locator(".dk-chat .cv-agent", { hasText: "The footer breaks" }).locator("[data-listen]").click();
  await expect(page.locator(".ls-line")).toContainText("Reading");
  await expect.poll(async () => (await marks(page)).say).toEqual(["The footer breaks on narrow windows."]);
};

test("(1) a reply whose row is drawn after reading began is marked once it's in the Desk lead's chat (#1890)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  // Reading starts from the reply as it will be drawn, its row not in the chat yet (hands-free reads a reply the
  // moment it's in; the window can hold a draw back, as while your message flies into the chat).
  // The Board's open chat is another session's (the last one you opened there), as it often is.
  await page.evaluate(() => { active = { sid: state.sessions.find((s) => s.session_id !== "lead").session_id }; });
  expect(await page.evaluate(() => current()?.s?.session_id)).not.toBe("lead");
  const at = await page.evaluate(() => Date.now() - 30000);
  await page.evaluate(([at, text]) => listenPlay("lead", `lead:${at}`, false, 0, md(text)), [at, REPLY]);
  await expect.poll(() => page.evaluate(() => CueBridge.spoken.at(-1))).toBe("The footer breaks on narrow windows.");
  expect((await marks(page)).say).toEqual([]);
  // Its row is drawn: the sentence being read is lit on it.
  await cue.change((st, a) => { const s = st.sessions.find((x) => x.session_id === "lead"); s.thread.push({ role: "you", text: "What's wrong with the footer?", at_ms: a.at - 30000 }, { role: "agent", text: a.text, answers: "you", at_ms: a.at }); }, { at, text: REPLY });
  await expect(page.locator(".dk-chat .cv-agent", { hasText: "The footer breaks" })).toHaveCount(1);
  await expect.poll(() => marks(page)).toEqual({ say: ["The footer breaks on narrow windows."], said: [], word: [], live: true });
});

test("(2) reading on moves the marks in place: the sentence before is grey, only the new one lit, no word left underlined (#1890)", async ({ page, cue }) => {
  await start(page, cue);
  await markObjects(page);
  await page.evaluate(() => listenUtter.onboundary({ name: "word", charIndex: 4, charLength: 6 }));
  expect((await marks(page)).word).toEqual(["footer"]);
  await page.evaluate(() => listenUtter.onend());
  await expect.poll(async () => (await marks(page)).say).toEqual(["The grid has no minimum width."]);
  expect(await marks(page)).toEqual({ say: ["The grid has no minimum width."], said: ["The footer breaks on narrow windows."], word: [], live: true });
  expect(await markObjects(page)).toEqual([true, true, true]);
});

test("(3) a click on a sentence above the one lit reads from there: only it lit, nothing left on the one below (#1890)", async ({ page, cue }) => {
  await start(page, cue);
  for (let k = 0; k < 3; k++) await page.evaluate(() => listenUtter.onend());
  await expect.poll(async () => (await marks(page)).say).toEqual(["I gave the grid a minimum width."]);
  await markObjects(page);
  // A click on the second sentence.
  const at = await page.evaluate(() => { const r = [...CSS.highlights.get("cue-said")][1].getBoundingClientRect(); return { x: r.left + 10, y: r.top + r.height / 2 }; });
  await page.mouse.click(at.x, at.y);
  await expect.poll(async () => (await marks(page)).say).toEqual(["The grid has no minimum width."]);
  expect(await marks(page)).toEqual({ say: ["The grid has no minimum width."], said: ["The footer breaks on narrow windows."], word: [], live: true });
  expect(await markObjects(page)).toEqual([true, true, true]);
});
