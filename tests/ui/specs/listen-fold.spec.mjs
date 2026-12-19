// Play reads what's shown (#1791): a reply with a folded Full reply (How they write's Short + full) is heard as its
// short lines while the fold is closed, and as its short lines and then the full reply once it's open. Opened while it
// reads, the full reply comes after the short lines. The fold's marker line is never said. The same in a session's
// chat, the Desk lead's chat and the notch.
import { test, expect, openDesk } from "./cue.mjs";

const SHORT = "Fixed the header: it centres on its own box now.\nTests pass.";
const FULL = "What changed:\n\n- header.js returns its own box, not its parent's\n- a test for a narrow window\n\nNothing else moved.";
const FOLDED = `${SHORT}\n\n<!-- full reply -->\n\n${FULL}`;
const SHORT_SAID = ["Fixed the header: it centres on its own box now.", "Tests pass."];
const FULL_SAID = ["What changed:", "header.js returns its own box, not its parent's", "a test for a narrow window", "Nothing else moved."];

/** Session `sid`'s thread: your question, then the folded reply. */
const reply = (cue, sid) => cue.change((st, [sid, text]) => {
  const s = st.sessions.find((x) => x.session_id === sid), t0 = Date.now() - 600000;
  s.thread = [{ role: "you", text: "Fix the header?", at_ms: t0, images: [] }, { role: "agent", text, at_ms: t0 + 60000, images: [] }];
}, [sid, FOLDED]);
/** The Mac's voice held: each sentence kept, ended only by `sayOn`. */
const holdVoice = (page) => page.evaluate(() => { window.__said = []; speechSynthesis.speak = (u) => window.__said.push(u); });
/** The sentence being said ends: it goes on to the next. */
const sayOn = (page) => page.evaluate(() => window.__said.at(-1).onend());
const saidSoFar = (page) => page.evaluate(() => window.__said.map((u) => u.text));
/** The marks left on the page: each highlight's ranges (read gray, the sentence lime, the word underlined). */
const marksLeft = (page) => page.evaluate(() => ["cue-said", "cue-say", "cue-word"].reduce((n, h) => n + (CSS.highlights.get(h)?.size || 0), 0));
/** Every sentence to the end of the reply, then what was said. Once it has ended, no sentence stays marked. */
async function sayAll(page) {
  expect(await marksLeft(page), "a sentence marked while it reads").toBeGreaterThan(0);
  for (let k = 0; k < 20 && (await page.evaluate(() => !!listening)); k++) await sayOn(page);
  expect(await page.evaluate(() => listening)).toBe(null);
  expect(await marksLeft(page), "no mark left once reading ends").toBe(0);
  return saidSoFar(page);
}
const noMarker = (said) => expect(said.join(" ")).not.toMatch(/<!--|full reply/);

/** In `where` (a chat), the reply's Listen: folded, its short lines alone; open, the short lines then the full reply;
 *  opened while reading, it goes on into the full reply. */
async function readsWhatsShown(page, where) {
  const msg = where.locator(".cv-agent", { hasText: "Fixed the header" });
  const play = msg.locator("[data-listen]"), fold = msg.locator(".rf-btn");
  await holdVoice(page);
  // Folded: the short lines only.
  await play.click();
  let said = await sayAll(page);
  expect(said).toEqual(SHORT_SAID);
  noMarker(said);
  // Open: the short lines, then the full reply.
  await fold.click();
  await expect(fold).toHaveAttribute("aria-expanded", "true");
  await holdVoice(page);
  await play.click();
  said = await sayAll(page);
  expect(said).toEqual([...SHORT_SAID, ...FULL_SAID]);
  noMarker(said);
  // Closed again, then opened while it reads the first short line: it carries on into the full reply.
  await fold.click();
  await expect(fold).toHaveAttribute("aria-expanded", "false");
  await holdVoice(page);
  await play.click();
  expect(await saidSoFar(page)).toEqual([SHORT_SAID[0]]);
  await fold.click();
  await expect(fold).toHaveAttribute("aria-expanded", "true");
  said = await sayAll(page);
  expect(said).toEqual([...SHORT_SAID, ...FULL_SAID]);
  noMarker(said);
  // Stopped partway: no mark left either.
  await play.click();
  await sayOn(page);
  expect(await marksLeft(page)).toBeGreaterThan(0);
  await page.evaluate(() => listenStop());
  expect(await marksLeft(page), "no mark left after Stop").toBe(0);
}

test("a session's chat: Listen reads the short lines folded, and the full reply too once it's open", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await reply(cue, "site");
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  await readsWhatsShown(page, page.locator(".active-pane"));
});

test("the Desk lead's chat: the same", async ({ page, cue }) => {
  await cue.open("desk");
  await reply(cue, "lead");
  await openDesk(page);
  await readsWhatsShown(page, page.locator(".dk-chat"));
});

test("the reader shows the full reply, so Listen there reads it all", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  await reply(cue, "site");
  await page.evaluate(() => { view = "board"; setActive(null, "site"); renderMain(); });
  await page.locator(".active-pane .cv-agent [data-read]").click();
  await holdVoice(page);
  await page.locator('.rd-listen [data-listen-reader]').click();
  const said = await sayAll(page);
  expect(said).toEqual([...SHORT_SAID, ...FULL_SAID]);
  noMarker(said);
});

test("the notch: the same", async ({ page, cue }) => {
  await page.setViewportSize({ width: 900, height: 900 });
  await cue.openMini("world-team", "notch");
  await reply(cue, "lead");
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent("mouseenter")));
  await page.locator('.m-tab.on[data-mopen="lead"]').waitFor();
  // Its turn over, nothing asking you: the reply is the chat's last word.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").state = "idle"; st.items = st.items.filter((i) => i.session_id !== "lead"); });
  await readsWhatsShown(page, page.locator(".m-chat"));
});
