// Cue's turning mark on an item's row (#948) stays on the same line as its words (#997): while Cue tests main with the
// item on it, a step too long for the row cuts its words short with … and keeps the mark right after them, in view,
// never on a line of its own; the row keeps its height as the step's words change.
import { test, expect, openDesk } from "./cue.mjs";

/** Desk `project`'s landing state as Cue sends it (null: none). */
const setLine = (cue, project, line) => cue.change((st, [p, l]) => { st.desk.projects.find((x) => x.project === p).landing_now = l; }, [project, line]);

for (const size of [{ width: 1440, height: 900 }, { width: 900, height: 600 }]) {
  test(`a long "being tested" line keeps the turning mark on its line, cut short before it, at ${size.width}×${size.height} (#997)`, async ({ page, cue }) => {
    await page.setViewportSize(size);
    await cue.open("desk");
    await openDesk(page);
    const row = page.locator('.dkn-items [data-desk-item="d5"]');
    await cue.change((st) => { Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "finishing", finish: { step: "queued", wait: "waiting for the full run", commit: "abc9999", at: Date.now() } }); });
    const since = (await page.evaluate(() => now())) - 60_000;
    const step = (s) => setLine(cue, "cue", { state: "run", what: "Testing main at 1e01e83", step: s, since, note: "", items: ["d5"], cmd: false, also: "" });
    /** Where the row's sentence, its words and its mark sit, and whether the words are cut short. Read once the row has
     *  slid into its place: the item's new state moves it in the list, and mid-slide its box sits a fraction of a pixel off. */
    const geo = () => row.evaluate(async (r) => {
      for (let a; (a = r.getAnimations()).length;) await Promise.all(a.map((x) => x.finished.catch(() => {})));
      const line = r.querySelector(".dkn-full"), words = line.querySelector(".dkn-fw"), mark = line.querySelector(".dk-turn");
      const box = (el) => { const b = el.getBoundingClientRect(); return { top: b.top, bottom: b.bottom, left: b.left, right: b.right, h: b.height }; };
      return { row: r.getBoundingClientRect().height, line: box(line), words: box(words), mark: box(mark), cut: words.scrollWidth > words.clientWidth, lh: parseFloat(getComputedStyle(line).lineHeight) };
    });

    await step("Rust tests");
    await expect(row).toContainText("On main · being tested · Rust tests");
    await expect(row.locator(".dkn-full .dk-turn")).toHaveCount(1);
    const short = await geo();

    await step("Rust tests, then the UI specs across every pane of the app in light and dark, then the smallest window's");
    await expect(row).toContainText("then the UI specs across every pane");
    const long = await geo();
    // Cut short with …, not wrapped: one line of words, as tall as with the short step.
    expect(long.cut).toBe(true);
    expect(long.line.h).toBeLessThanOrEqual(long.lh + 1);
    expect(long.row).toBe(short.row);
    // The mark right after the words, on their line and inside the sentence's box (not clipped, not under it).
    expect(Math.abs((long.mark.top + long.mark.bottom) / 2 - (long.words.top + long.words.bottom) / 2)).toBeLessThanOrEqual(2);
    expect(long.mark.left).toBeGreaterThanOrEqual(long.words.right);
    expect(long.mark.left - long.words.right).toBeLessThanOrEqual(8);
    expect(long.mark.right).toBeLessThanOrEqual(long.line.right + 0.5);
    expect(long.mark.top).toBeGreaterThanOrEqual(long.line.top - 0.5);
    expect(long.mark.bottom).toBeLessThanOrEqual(long.line.bottom + 0.5);

    // The step done: the mark goes with it.
    await setLine(cue, "cue", null);
    await cue.change((st) => { st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5").finish = { step: "queued", wait: "waiting for the full run", commit: "abc9999", at: Date.now() }; });
    await expect(row.locator(".dk-turn")).toHaveCount(0);
  });
}
