// A stop square under a paused reply (#2074): pause a reply being read aloud and a small square shows right after its
// ▶; ▶ goes on from the same place, the square ends the reading as the Stop above the box does and goes away.
import { test, expect } from "./cue.mjs";

const FIRST = "Here is what I found in the footer code, and it was not what I expected at all. ".repeat(2) + "\n\n" + "The layout breaks because the grid has no minimum width, so the columns collapse on narrow windows. ".repeat(4);
const SECOND = "I changed the grid to keep a minimum width and let the links wrap as a row instead of a column. ".repeat(4) + "\n\n" + "Tests pass and the screenshots look right in both light and dark. ".repeat(3);

/** The relay chat on the Board with two long replies (each has Listen), each sentence held until the test ends it. */
async function open(page, cue, scheme = "light") {
  await page.emulateMedia({ colorScheme: scheme });
  await cue.open("board-waiting");
  await cue.change((st, a) => {
    const s = st.sessions.find((x) => x.session_id === "relay");
    s.thread.push({ role: "you", text: "What's wrong with the footer?", at_ms: Date.now() - 120000 }, { role: "agent", text: a.FIRST, at_ms: Date.now() - 90000 },
      { role: "you", text: "Fix it", at_ms: Date.now() - 60000 }, { role: "agent", text: a.SECOND, at_ms: Date.now() - 30000 });
  }, { FIRST, SECOND });
  await page.locator('.nrow[data-big="n1"]').click();
  await page.evaluate(() => { window.__spoken = []; speechSynthesis.speak = (u) => { window.__spoken.push(u.text); window.__end = () => u.onend?.(); }; speechSynthesis.cancel = () => {}; });
  const reply = (text) => page.locator(".active-pane .cv-agent", { hasText: text });
  return { a: reply("found in the footer code"), b: reply("I changed the grid") };
}
const chipOf = (reply) => reply.locator("[data-listen]");
const squareOf = (reply) => reply.locator('.cv-acts [aria-label="Stop reading"]');
const spoken = (page) => page.evaluate(() => window.__spoken);

test("reading: no square; paused: the square right after ▶, sized like it, ▶ not moved; resumed: gone (#2074)", async ({ page, cue }) => {
  const { a } = await open(page, cue);
  const chip = chipOf(a), square = squareOf(a);
  await chip.click();
  await expect(chip).toHaveAttribute("aria-label", "Pause");
  await expect(square).toHaveCount(0);
  // Where ▶ sits in its reply (the chat may scroll along meanwhile).
  const inReply = () => chip.evaluate((el) => { const r = el.getBoundingClientRect(), m = el.closest(".cv-agent").getBoundingClientRect(); return { x: Math.round(r.left - m.left), y: Math.round(r.top - m.top), w: r.width, h: r.height }; });   // whole px: a glide mid-way (#2081) can put both a hair off
  const before = await inReply();
  await chip.click();
  await expect(chip).toHaveAttribute("aria-label", "Resume");
  await expect(square).toBeVisible();
  // Right after ▶, in the same row, the same size; ▶ where it was; a line icon, as ▶ and ‖ are; no hover text.
  expect(await square.evaluate((el) => el.previousElementSibling?.matches("[data-listen]"))).toBe(true);
  expect(await inReply()).toEqual(before);
  // Both read in one go: the chat may be gliding to its end meanwhile (#2081), moving the two together.
  // (The square is ▶'s next sibling, checked above.)
  const [at, sq] = await chip.evaluate((el) => [el, el.nextElementSibling].map((x) => { const r = x.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height }; }));
  expect(sq.width).toBe(at.width);
  expect(sq.height).toBe(at.height);
  expect(Math.round(sq.y)).toBe(Math.round(at.y));
  expect(await square.locator("svg").getAttribute("stroke")).toBe("currentColor");
  await expect(square).not.toHaveAttribute("title", /./);
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/listen-stop-light.png`, clip: await a.boundingBox() });
  // A second quick press of pause goes on from the same sentence: the square goes.
  const said = (await spoken(page)).length;
  await chip.click();
  await expect(chip).toHaveAttribute("aria-label", "Pause");
  await expect(square).toHaveCount(0);
  await expect.poll(async () => (await spoken(page)).length).toBe(said + 1);
  expect((await spoken(page)).at(-1)).toBe((await spoken(page))[0]);
  await expect(page.locator(".ls-line [data-listen-stop]")).toBeVisible();
});

test("the square stops as the Stop above the box does: the line goes, what played comes back, ▶ starts from the top (#2074)", async ({ page, cue }) => {
  const { a } = await open(page, cue);
  const chip = chipOf(a), square = squareOf(a);
  await chip.click();
  await expect.poll(async () => (await spoken(page)).length).toBe(1);
  await page.evaluate(() => window.__end());
  await expect.poll(async () => (await spoken(page)).length).toBe(2);
  const first = (await spoken(page))[0];
  await chip.click();
  await expect(square).toBeVisible();
  // While paused the line above the box keeps its Stop, as now.
  await expect(page.locator(".ls-line [data-listen-stop]")).toBeVisible();
  // From the keyboard: Tab from ▶ lands on it, Enter stops.
  await chip.focus();
  await page.keyboard.press("Tab");
  await expect(square).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(square).toHaveCount(0);
  await expect(page.locator(".ls-line")).toHaveCount(0);
  await expect(chip).toHaveAttribute("aria-label", "Listen");
  expect(await page.evaluate(() => listening)).toBe(null);
  await cue.called("music_release");
  // ▶ after a stop reads the reply from its beginning.
  await chip.click();
  await expect.poll(async () => (await spoken(page)).length).toBe(3);
  expect((await spoken(page)).at(-1)).toBe(first);
});

test("another reply started while one is paused: the paused one's square goes, none on the new one (#2074)", async ({ page, cue }) => {
  const { a, b } = await open(page, cue);
  await chipOf(a).click();
  await chipOf(a).click();
  await expect(squareOf(a)).toBeVisible();
  await chipOf(b).click();
  await expect(chipOf(b)).toHaveAttribute("aria-label", "Pause");
  await expect(chipOf(a)).toHaveAttribute("aria-label", "Listen");
  await expect(squareOf(a)).toHaveCount(0);
  await expect(squareOf(b)).toHaveCount(0);
  await chipOf(b).click();
  await expect(squareOf(b)).toBeVisible();
  await expect(page.locator('.active-pane [aria-label="Stop reading"]')).toHaveCount(1);
});

test("hands-free: the square goes on as the Stop above the box does, to the next reply or your turn (#2074)", async ({ page, cue }) => {
  const { a } = await open(page, cue);
  await chipOf(a).click();
  // Hands-free reading this reply (its own steps held, desk-handsfree.spec has them): the square hands back to
  // hands-free as the line's Stop does, and what it paused stays paused till hands-free ends.
  await page.evaluate(() => { handsFree = { sid: "relay", phase: "read", ro: false }; window.__hfDone = 0; window.handsFreeTick = () => {}; window.handsFreeReadDone = () => { window.__hfDone++; }; });
  await chipOf(a).click();
  await squareOf(a).click();
  await expect.poll(() => page.evaluate(() => window.__hfDone)).toBe(1);
  expect(await cue.calls("music_release")).toHaveLength(0);
  await page.evaluate(() => { handsFree = null; });
});

test("the square in dark (#2074)", async ({ page, cue }) => {
  const { a } = await open(page, cue, "dark");
  await chipOf(a).click();
  await chipOf(a).click();
  await expect(squareOf(a)).toBeVisible();
  if (process.env.SHOT_DIR) await page.screenshot({ path: `${process.env.SHOT_DIR}/listen-stop-dark.png`, clip: await a.boundingBox() });
});
