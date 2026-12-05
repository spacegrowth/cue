// A lead's change to how work lands with your own steps (#1217): its card in the lead's chat says it in plain words
// ("Change the check steps to:") with each step in its own code block under it, not one run of shell text. Answered, it
// keeps the same layout; a step's own markup is shown as text.
import { test, expect, openDesk } from "./cue.mjs";

/** Entries added to the lead's thread, as the hub notes them, a millisecond apart. */
const push = (page, entries) => page.evaluate((es) => {
  const th = sessionOf("lead").thread, t = Date.now();
  es.forEach((e, n) => th.push({ at_ms: t + n, ...e }));
  renderMain();
}, entries);

const STEPS = [
  `d="$TMPDIR/cue-landcheck"; git worktree remove --force "$d" 2>/dev/null; git worktree add --detach "$d" HEAD && ln -s "$PWD/node_modules" "$d/node_modules" && node scripts/check-window.mjs "$d"`,
  `[Escape] sh -c 'cd "$1" && node tests/html_escape.test.js' _ "$d" <b>bold</b>; rc=$?; git worktree remove --force "$d"; exit $rc`,
];
const Q = `Change how work lands on cue: check before it lands → yes, run my checks: ${STEPS.join(" ;; ")}?`;

test("a landing change's steps each sit in a code block under the plain question, asked and answered", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  await push(page, [{ role: "agent", text: `asked: ${Q}` }]);
  const card = chat.locator(".cv-ask").last();
  const look = async () => {
    await expect(card.locator(".ask-q")).toHaveText("Change the checks to:");
    await expect(card.locator(".ask-steps .mg-code")).toHaveText([STEPS[0], STEPS[1].replace("[Escape] ", "")]);
    await expect(card.locator(".ask-step-name")).toHaveText(["Escape"]);
    // Escaped like any card text: the step's <b> is its words, not bold.
    await expect(card.locator(".ask-steps b")).toHaveCount(0);
    // Wrapped in its box, not running past the card.
    const [box, code] = await Promise.all([card.boundingBox(), card.locator(".ask-steps .mg-code").first().boundingBox()]);
    expect(code.x + code.width).toBeLessThanOrEqual(box.x + box.width + 1);
    expect(code.height).toBeGreaterThan(30);
  };
  await look();
  await push(page, [{ role: "you", text: "answered: Yes", decision: true }]);
  await expect(card.locator(".mg-st")).toHaveText(/Answered: Yes/);
  await look();
});

test("any other question the lead asks stays its words", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await push(page, [{ role: "agent", text: "asked: Change how work lands on cue: check → none?" }]);
  const card = page.locator(".dk-chat .cv-ask").last();
  await expect(card.locator(".ask-q")).toHaveText("Change how work lands on cue: check → none?");
  await expect(card.locator(".ask-steps")).toHaveCount(0);
});
