// Read aloud's highlight in lists, tables and code blocks (#2075), as in a paragraph: every sentence read is lit while
// it's read (the word too) and scrolled to, in the Desk lead's chat, a reply's opened Full reply and the reader, in the
// Mac's voice and a natural one. Bullets, numbered and nested lists, an item with bold, code or a link; a table's header
// and rows, a wide one scrolled sideways to the word; a code block. With "Skip code & tables" on, a table and a code
// block are neither read nor marked; flipping it mid-reading keeps the place. A click on an item or a cell reads from there.
import { PNG } from "pngjs";
import { test, expect, openDesk } from "./cue.mjs";

const LEAD = ["The parser is fixed now.", "Here is what changed and why it matters for the reading.", "Each part below was checked by hand.", "The window was narrow and wide.", "Both looked right.", "Nothing else moved."];
const LIST = `- First bullet is plain.
- Second has **bold words** in it. And a second sentence.
- Third has \`ui/chat/listen.js\` code and a [link](https://example.com) too.
  - Nested item one.
  - Nested item two.

1. Numbered one.
2. Numbered two.`;
const TABLE = `| Name | What it does |
| --- | --- |
| Alpha | Reads the reply. |
| Beta | Marks the words. |`;
const WIDE = `| Step | Where | Before | After | Owner | Checked | Window | Theme | Voice | Speed | Option | Result |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| One | everywhere | nothing | everything | crewmates | screenshots | narrowest | darkest | natural | quickest | unticked | scrolls |`;
const WIDE_SAID = "One, everywhere, nothing, everything, crewmates, screenshots, narrowest, darkest, natural, quickest, unticked, scrolls";
const REPLY = `${LEAD.join(" ")}

${LIST}

${TABLE}

\`\`\`
let x = 1;
\`\`\`

The end.`;
// What's said and what's lit, in order. A table row is said cell by cell and lit over its cells; a code block is said
// "Code block." and lit whole.
const ITEMS = [["First bullet is plain."], ["Second has bold words in it."], ["And a second sentence."],
  ["Third has listen code and a link too.", "Third has ui/chat/listen.js code and a link too."], ["Nested item one."], ["Nested item two."], ["Numbered one."], ["Numbered two."]];
const ROWS = [["Name, What it does", "NameWhat it does"], ["Alpha, Reads the reply.", "AlphaReads the reply."], ["Beta, Marks the words.", "BetaMarks the words."], ["Code block.", "let x = 1;"]];
const pairs = (xs) => xs.map(([say, lit]) => [say, lit ?? say]);
const PLAIN = pairs([...LEAD.map((s) => [s]), ...ITEMS, ["The end."]]);
const ALL = pairs([...LEAD.map((s) => [s]), ...ITEMS.map(([say, lit]) => [lit ?? say]), ...ROWS, ["The end."]]);

const thread = (st, [sid, text]) => { const s = st.sessions.find((x) => x.session_id === sid), t = Date.now(); s.thread = [{ role: "you", text: "What changed?", at_ms: t - 60000, images: [] }, { role: "agent", text, answers: "you", at_ms: t - 30000, images: [] }]; };
/** The Mac's voice held: each sentence kept, ended only by `sayOn`. On its prototype: WebKit can hand out a fresh
 *  speechSynthesis object, without a speak put on the old one, and then the real voice read on by itself. */
const holdVoice = (page) => page.evaluate(() => {
  window.__said = [];
  const p = Object.getPrototypeOf(speechSynthesis);
  for (const k of ["speak", "cancel", "pause", "resume"]) delete speechSynthesis[k];
  p.speak = (u) => window.__said.push(u);
  p.cancel = p.pause = p.resume = () => {};
});
const sayOn = (page) => page.evaluate(() => window.__said.at(-1).onend());
const saying = (page) => page.evaluate(() => window.__said.at(-1)?.text);
/** A mark (`name`): its text, and whether it's in view: inside what scrolls it, and sideways inside a wide table. */
const markOf = (page, name) => page.evaluate((name) => {
  const r = [...(CSS.highlights.get(name) || [])][0];
  if (!r) return null;
  const at = r.getClientRects()[0], el = r.startContainer.nodeType === 1 ? r.startContainer : r.startContainer.parentElement;
  if (!at || !r.startContainer.isConnected) return { text: String(r), seen: false };   // on text no longer shown
  let sc = (el.closest(".md-table, pre") || el).parentElement;   // what scrolls it up and down, not a table sideways
  while (sc && !(/(auto|scroll)/.test(getComputedStyle(sc).overflowY) && sc.scrollHeight > sc.clientHeight)) sc = sc.parentElement;
  const box = (sc || document.documentElement).getBoundingClientRect(), md = el.closest(".md-table")?.getBoundingClientRect();
  const seen = at.top >= box.top - 1 && at.bottom <= box.bottom + 1 && (!md || (at.left >= md.left - 1 && at.right <= md.right + 1));
  return { text: String(r), seen };
}, name);
/** Reads it all, one sentence after another: each said as `say`, lit as `lit` and in view while it's said. */
async function readsAll(page, want) {
  for (const [say, lit] of want) {
    await expect.poll(() => saying(page)).toBe(say);
    await expect.poll(() => markOf(page, "cue-say"), `"${say}" lit and in view`).toEqual({ text: lit, seen: true });
    await sayOn(page);
  }
  await expect.poll(() => page.evaluate(() => listening)).toBe(null);
}
const lead = async (page, cue, text = REPLY) => {
  await page.setViewportSize({ width: 1200, height: 1000 });
  await cue.open("desk");
  await cue.change(thread, ["lead", text]);
  await openDesk(page);
  await holdVoice(page);
  return page.locator(".dk-chat .cv-agent", { hasText: "The parser is fixed" });
};
const plain = (page, on) => page.evaluate((on) => { if (listenPlain !== on) listenPlainFlip(); }, on);
/** The word the Mac's voice says now: `word`, the `k`th of it in the sentence. */
const sayWord = (page, word, k = 0) => page.evaluate(([word, k]) => { const u = window.__said.at(-1); let i = -1; for (let n = 0; n <= k; n++) i = u.text.indexOf(word, i + 1); u.onboundary({ name: "word", charIndex: i, charLength: word.length }); }, [word, k]);
const skipTo = async (page, say) => { for (let k = 0; k < 40 && (await saying(page)) !== say; k++) await sayOn(page); expect(await saying(page)).toBe(say); };

test("with Skip code & tables on, every bullet, numbered and nested item is lit and scrolled to; the table and code block are neither read nor lit", async ({ page, cue }) => {
  const msg = await lead(page, cue);
  await plain(page, true);
  await msg.locator("[data-listen]").click();
  await readsAll(page, PLAIN);
});

test("with it off, the table's header and rows and the code block are lit and scrolled to as they're read, the lists too", async ({ page, cue }) => {
  const msg = await lead(page, cue);
  await plain(page, false);
  await msg.locator("[data-listen]").click();
  await readsAll(page, ALL);
});

test("the word is underlined where it's said: in an item with code and a link, in a table cell, and far right in a wide table scrolled to it", async ({ page, cue }) => {
  const msg = await lead(page, cue, `${REPLY}\n\n${WIDE}`);
  await plain(page, true);
  await msg.locator("[data-listen]").click();
  await skipTo(page, "Third has listen code and a link too.");
  await sayWord(page, "code");
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "code", seen: true });
  await sayWord(page, "link");
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "link", seen: true });
  await page.evaluate(() => listenStop());
  await plain(page, false);
  await holdVoice(page);
  await msg.locator("[data-listen]").click();
  await skipTo(page, "Alpha, Reads the reply.");
  await sayWord(page, "Reads");
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "Reads", seen: true });
  expect(await page.evaluate(() => { const t = [...document.querySelectorAll(".dk-chat .md-table")].at(-1); return t.scrollWidth > t.clientWidth * 1.3; }), "the table is wider than the chat").toBe(true);
  await skipTo(page, WIDE_SAID);
  await expect.poll(() => markOf(page, "cue-say")).toMatchObject({ seen: true });
  await sayWord(page, "scrolls");
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "scrolls", seen: true });
  // The table had to scroll sideways for it.
  expect(await page.evaluate(() => [...document.querySelectorAll(".dk-chat .md-table")].at(-1).scrollLeft)).toBeGreaterThan(0);
});

test("in a natural voice the sentence and the word are lit in a list item and a table row", async ({ page, cue }) => {
  const msg = await lead(page, cue);
  await cue.override("speak_send", () => null);
  await page.evaluate(() => { kokoro.have = ["af_heart"]; state.settings = { ...state.settings, voice: { pick: "af_heart" } }; });
  await plain(page, false);
  await msg.locator("[data-listen]").click();
  /** The natural voice says the sentence it was sent, all of it, and the word `word` in it. */
  const hear = (word) => page.evaluate((word) => { const a = kokoroAt, say = a.x.say; kokoroLine({ playing: a.run, ms: 1000 }); kokoroLine({ at: a.run, ms: Math.ceil((say.indexOf(word) / say.length) * 1000) + 1 }); return say; }, word);
  const next = () => page.evaluate(() => kokoroLine({ done: kokoroAt.run, end: true }));
  for (let k = 0; k < LEAD.length + 1; k++) await next();
  expect(await hear("bold")).toBe("Second has bold words in it.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "Second has bold words in it.", seen: true });
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "bold", seen: true });
  for (let k = 0; k < 9; k++) await next();
  expect(await hear("Marks")).toBe("Beta, Marks the words.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "BetaMarks the words.", seen: true });
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "Marks", seen: true });
});

test("flipping Skip code & tables mid-reading keeps the place: on the sentence it's reading, or the next one it still reads", async ({ page, cue }) => {
  const msg = await lead(page, cue);
  await plain(page, true);
  await msg.locator("[data-listen]").click();
  await skipTo(page, "Numbered two.");
  const box = page.locator(".ls-line [data-listen-plain]");
  await box.click();
  await expect(box).not.toBeChecked();
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "Numbered two.", seen: true });
  await sayOn(page);
  await expect.poll(() => saying(page)).toBe("Name, What it does");
  await sayOn(page);
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "AlphaReads the reply.", seen: true });
  // On again while it reads a row: the table is passed over, it reads on from the sentence after it.
  await box.click();
  await expect(box).toBeChecked();
  await expect.poll(() => saying(page)).toBe("The end.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "The end.", seen: true });
});

test("a click on a list item or a table cell reads from there", async ({ page, cue }) => {
  const msg = await lead(page, cue);
  await plain(page, false);
  await msg.locator("[data-listen]").click();
  await msg.getByText("Nested item two.", { exact: true }).click();
  await expect.poll(() => saying(page)).toBe("Nested item two.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "Nested item two.", seen: true });
  await page.waitForFunction(() => !glide);   // the chat still gliding to the item, the click would land on another row
  await msg.locator("td", { hasText: "Marks the words." }).click();
  await expect.poll(() => saying(page)).toBe("Beta, Marks the words.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "BetaMarks the words.", seen: true });
});

test("inside an opened Full reply, and in the reader, the list and the table are lit as they're read", async ({ page, cue }) => {
  const folded = `${LEAD[0]}\n\n<!-- full reply -->\n\n${LEAD.slice(1).join(" ")}\n\n${LIST}\n\n${TABLE}\n\nThe end.`;
  const msg = await lead(page, cue, folded);
  await plain(page, false);
  await msg.locator(".rf-btn").click();
  await msg.locator("[data-listen]").click();
  await readsAll(page, ALL.filter(([say]) => say !== "Code block."));
  // The reader.
  await msg.locator("[data-read]").click();
  await holdVoice(page);
  await page.locator(".rd-listen [data-listen-reader]").click();
  await skipTo(page, "Nested item one.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "Nested item one.", seen: true });
  await skipTo(page, "Beta, Marks the words.");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "BetaMarks the words.", seen: true });
});

test("in a paragraph too: its text patched in place mid-sentence (a reply still coming in), the sentence and the word stay lit", async ({ page, cue }) => {
  const msg = await lead(page, cue);
  await plain(page, true);
  await msg.locator("[data-listen]").click();
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "The parser is fixed now.", seen: true });
  // The paragraph's text node put back as a new one, as the chat's patch does, its element kept.
  await msg.evaluate((m) => { const n = m.querySelector(".msg p").firstChild; n.replaceWith(document.createTextNode(n.data)); });
  await sayWord(page, "parser");
  await expect.poll(() => markOf(page, "cue-say")).toEqual({ text: "The parser is fixed now.", seen: true });
  await expect.poll(() => markOf(page, "cue-word")).toEqual({ text: "parser", seen: true });
});

test("a list item with points under it is lit over all its words, not just its bold (WebKit, Cue's window, painted only that)", async ({ page, cue }) => {
  // Short enough to need no scrolling: a scroll repaints it all, and hid the fault.
  const msg = await lead(page, cue, "The parser is fixed now.\n\n- First bullet is plain.\n- Second has **bold words** in it. And a second sentence.\n  - Nested item one.\n\nThe end.");
  /** "Second", the item's first word, as painted. */
  const second = async () => {
    const r = await msg.evaluate((m) => { const li = [...m.querySelectorAll("li")].find((x) => x.textContent.startsWith("Second")); const n = document.createTreeWalker(li, NodeFilter.SHOW_TEXT).nextNode(), g = document.createRange(); g.setStart(n, 0); g.setEnd(n, 6); return g.getBoundingClientRect().toJSON(); });
    return PNG.sync.read(await page.screenshot({ clip: { x: r.left, y: r.top, width: r.width, height: r.height } })).data;
  };
  const before = await second();
  await msg.locator("[data-listen]").click();
  await skipTo(page, "Second has bold words in it.");
  await page.waitForTimeout(300);
  const lit = await second();
  let moved = 0;
  for (let k = 0; k < before.length; k += 4) if (Math.abs(before[k] - lit[k]) + Math.abs(before[k + 1] - lit[k + 1]) + Math.abs(before[k + 2] - lit[k + 2]) > 40) moved++;
  expect(moved / (before.length / 4), "its first word lit").toBeGreaterThan(0.3);
});
