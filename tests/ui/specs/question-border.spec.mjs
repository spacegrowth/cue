// A question's strong border is on the answer you picked (#1184): picking another (a click, its number, ↑ ↓) moves the
// border with the filled dot, never leaving it on the first or the suggested one.
import { test, expect } from "./cue.mjs";

const oneQuestion = (st) => {
  st.items.find((i) => i.id === "n6").tool_input.questions = [
    { question: "Which way?", header: "Way", multiSelect: false, options: [{ label: "First (Recommended)" }, { label: "Second" }, { label: "Third" }] },
  ];
};
async function open(cue, page) {
  await cue.open("board-waiting");
  await cue.change(oneQuestion);
  await page.evaluate(() => setActive("n6", "api"));
  return page.locator(".active-pane .qc-opt");
}
/** Which rows wear the strong border, and which have the filled dot. */
const looks = (opts) => opts.evaluateAll((els) => {
  const probe = document.body.appendChild(document.createElement("i"));
  probe.style.color = "var(--accent)";
  const a = getComputedStyle(probe).color;
  probe.remove();
  return els.map((e) => ({ strong: getComputedStyle(e).borderTopColor === a, on: e.classList.contains("on") }));
});
async function onlyRow(opts, n) {
  await expect(opts.nth(n)).toHaveClass(/\bon\b/);
  const all = await looks(opts);
  all.forEach((r, i) => { expect(r.on).toBe(i === n); expect(r.strong).toBe(i === n); });
}
const noFocus = (page) => page.evaluate(() => document.activeElement?.blur());

test("the suggested answer starts with the border; clicking option 2 moves it there alone", async ({ cue, page }) => {
  const opts = await open(cue, page);
  await onlyRow(opts, 0);
  await opts.nth(1).click();
  await onlyRow(opts, 1);
  await expect(page.locator(".active-pane .qc [title]")).toHaveCount(0);
});

test("a number key and ↑ ↓ move the pick and its border together", async ({ cue, page }) => {
  const opts = await open(cue, page);
  await noFocus(page);
  await page.keyboard.press("3");
  await onlyRow(opts, 2);
  await noFocus(page);
  await page.keyboard.press("ArrowUp");
  await onlyRow(opts, 1);
  await page.keyboard.press("ArrowDown");
  await onlyRow(opts, 2);
  await page.keyboard.press("ArrowDown");
  await onlyRow(opts, 2);
});
