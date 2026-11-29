// The Loops screens, each a screenshot compared with its baseline (tests/ui/baseline), as Cue's own screens are
// (tests/ui/specs/screens.spec.mjs): the clock frozen at the scenarios' NOW and nothing animating.
import { test, expect } from "./cue.mjs";
import { compareShot } from "./shots.mjs";
import { pillProblems } from "./pills.mjs";

/** Loops, then a fresh New loop form. #987 took away its own button (the empty page's + New loop; the ask drafts a
 *  loop instead, Edit on a draft's card opens the form filled in), so it's opened as that button did (ui/loops.js lpOpen). */
const openNewLoop = async (page) => { await page.locator('[data-view="loops"]').click(); await page.evaluate(() => { lpOpen(); renderMain(); }); };

/** Loops, then the row whose key is `key` (a saved loop's id, or a run's id when its loop isn't saved): its session's
 *  chat in the middle, This loop on the right (#952); `tab`, when given, that tab of This loop (now, rounds, rules, runs). */
const pick = async (page, key, tab) => {
  await page.locator('[data-view="loops"]').click();
  await page.locator(`.lpv-row[data-lp-sel="${key}"]`).click();
  await page.locator(`.lpv-mid[data-loop-page="${key}"]`).waitFor();
  if (tab) {
    await page.locator(`.lpv-right[data-loop-side="${key}"] [data-lpv-tab="${tab}"]`).click();
    await page.locator(`.lpv-right[data-loop-side="${key}"] [data-lpv-tab="${tab}"].on`).waitFor();
  }
};
/** The cards at the end of the picked loop's chat: its asks while it waits on you, its result once it ends. */
const END = ".lpv-mid .lpv-endcard";
/** The ask card at the chat's end whose heading is `head`. */
const endAsk = (p, head) => p.locator(`${END} .dk-ask .act-head`, { hasText: head }).waitFor();

const SCREENS = {
  // Before round 1: the check its lead proposed, for you to choose (?runs=more r1); a stop for a file outside its
  // folder, Discard armed on its ask card (r2); a long dictated goal in New loop.
  "loops-check-proposed": { scenario: "board-waiting", flags: "runs=more", setup: (p) => pick(p, "r1"), done: (p) => p.locator(`${END} .dk-ask [data-lp-act="judge"]`).waitFor() },
  "loops-stop-outside": { scenario: "board-waiting", flags: "runs=more", setup: async (p) => { await pick(p, "r2"); await p.locator(`${END} .dk-ask [data-lp-disc]`).click(); }, done: (p) => p.locator(`${END} .dk-ask [data-lp-act="discard"]`).waitFor() },
  "loops-new-long-goal": { scenario: "board-waiting", setup: async (p) => { await openNewLoop(p); await p.locator("#lp-goal").fill("There's a sync plugin that copies my Mac's notes folder to the build box one way. Make sure they're all working: the menu bar item turns green when a sync ran in the last ten minutes, and the log says why when it doesn't. Don't touch the build box's own settings."); await p.locator("#lp-done").fill("The sync shows green in the menu bar, and the log says why when it isn't."); }, done: (p) => expect(p.locator("#lp-name")).toHaveAttribute("placeholder", "There's a sync plugin that copies…") },
  // No loop yet: the ask in the middle, its three starters (#987, in place of the templates' card).
  "loops-empty": { scenario: "board-waiting", setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator(".lpv-mid .lpv-ask [data-lp-ask-start]").nth(2).waitFor() },
  // The Loops view (#300; option B since #952): the list on the left (by name: a window 1500px or wider), the picked
  // loop's session's chat in the middle, This loop on the right. A loop picked (Review each PR); calm (?runs=tcalm,
  // nothing needs you) with nothing picked: the day's summary on the right.
  "loops-list": { scenario: "board-waiting", flags: "runs=t", viewport: { width: 1600, height: 920 }, setup: (p) => pick(p, "lpr"), done: async (p) => { await p.locator('.lpv-row.on[data-lp-sel="lpr"]').waitFor(); await p.locator('[data-loop-page="lpr"]').waitFor(); } },
  "loops-calm": { scenario: "board-waiting", flags: "runs=tcalm", viewport: { width: 1600, height: 920 }, setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator('.lpv-day [data-lp-sel="lparser"]').waitFor() },
  // Two saved loops not run yet; the same with runs, one running, nothing picked (the middle asks what a loop should
  // do since #987; it no longer follows the running loop's chat).
  "loops-ready": { scenario: "board-waiting", flags: "loops=2", setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator(".lpv-row").nth(1).waitFor() },
  "loops-running": { scenario: "board-waiting", flags: "loops=2&runs=all", setup: (p) => p.locator('[data-view="loops"]').click(), done: async (p) => { await p.locator(".lpv-mid .lpv-ask").waitFor(); await p.locator(".lpv-right .lpv-day").waitFor(); } },
  // A loop: a running run's rounds (This loop's Rounds); an ended run's card at its chat's end, waiting on you
  // (green; red, stopped); each kind of stop's card there (no progress, spend, files shared with another loop, the reviewer couldn't
  // run) and the reviewer's findings (in its Rounds).
  "loops-rounds": { scenario: "board-waiting", flags: "runs=all", setup: (p) => pick(p, "r1", "rounds"), done: (p) => p.locator(".lpv-right .lpv-rounds .lpv-step").first().waitFor() },
  "loops-result-green": { scenario: "board-waiting", flags: "runs=all", setup: (p) => pick(p, "r2"), done: (p) => endAsk(p, "Ready to review") },
  "loops-result-red": { scenario: "board-waiting", flags: "runs=all", setup: (p) => pick(p, "r3"), done: (p) => endAsk(p, "Stopped") },
  "loops-stop-progress": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r1"), done: (p) => endAsk(p, "Stuck: no progress") },
  "loops-stop-spend": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r2"), done: (p) => endAsk(p, "Out of budget") },
  "loops-stop-shared": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r3"), done: (p) => p.locator(`${END} .dk-ask .qtext`, { hasText: "Lint sweep is changing too" }).waitFor() },
  "loops-reviewer": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r6", "rounds"), done: (p) => p.locator(".lpv-right .lpv-sl .lpv-sk", { hasText: "reviewer" }).first().waitFor() },
  // A nightly loop's two weeks: This loop's Runs.
  "loops-recurring": { scenario: "board-waiting", flags: "sched=1&runs=sched", setup: (p) => pick(p, "lsched", "runs"), done: (p) => p.locator(".lpv-right .lpv-run").nth(12).waitFor() },
  "loops-stop-reviewer": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r5"), done: (p) => endAsk(p, "Broke: the reviewer couldn't run") },
  // Decisions it made on its own (?dec=1), under Rounds since #952: Undo this on the running run's first, its box typed
  // in; the green run's.
  "loops-decisions": { scenario: "board-waiting", flags: "runs=all&dec=1", setup: async (p) => { await pick(p, "r1", "rounds"); await p.locator('.lpv-right [data-dec="d1"] [data-lp-change]').click(); await p.locator("#lp-change").fill("strip the quotes; callers can add them"); await p.locator(".lpv-right .lpv-rbody").evaluate((b) => { b.scrollTop = b.scrollHeight; }); }, done: (p) => p.locator(".lpv-right .lp-change").waitFor() },
  "loops-decisions-result": { scenario: "board-waiting", flags: "runs=all&dec=1", setup: async (p) => { await pick(p, "r2", "rounds"); await p.locator(".lpv-right .lpv-rh", { hasText: "Decisions" }).scrollIntoViewIfNeeded(); }, done: (p) => p.locator(".lpv-right .dk-dec").nth(1).waitFor() },
  // The running loop's lead's chat on the Board, as its run's Open chat › opens it: a session running a loop has no
  // card on the Board since cbf06d50d7, so neither has it the Board's loop chip (board-loop-chip, gone with it).
  "chat-loop-card": { scenario: "board-waiting", flags: "runs=all&chip=1", setup: async (p) => { await pick(p, "r1"); await p.evaluate(() => { view = "board"; setActive(null, "eng"); renderMain(); }); }, done: (p) => p.locator(".active-pane .lp-rec.run").waitFor() },
  "loops-new": { scenario: "board-waiting", setup: openNewLoop, done: (p) => p.locator("#lp-goal").waitFor() },
  // A one-way decision that waits for you, on the ask card at the chat's end; Change on the other, its box typed in.
  "loops-decide": { scenario: "board-waiting", flags: "runs=decide", setup: (p) => pick(p, "r1"), done: (p) => p.locator(`${END} .dk-ask .qtext`).waitFor() },
  "loops-decide-change": { scenario: "board-waiting", flags: "runs=decide", setup: async (p) => { await pick(p, "r2"); await p.locator(`${END} .dk-ask [data-lp-change]`).click(); await p.locator("#lp-change").fill("leave them; add a new migration"); }, done: (p) => p.locator(`${END} .dk-ask .lp-change`).waitFor() },
  // A lead's crew page (Cue's team_page.js) with Loops in it (a plain crew has no When switch: ⋯ → Make this a loop…
  // makes its task a loop; loops-crew-page.spec.mjs checks it stays out): a loop's lead with its run on top,
  // its band and its decisions; the same run stopped on a push in Needs you; its loop picked in Loops (its crew, under Rules since #952).
  "crew-page-loop": { scenario: "world-team", flags: "runs=crew", viewport: { width: 1280, height: 1240 }, setup: (p) => p.evaluate(() => addOn.openCrewPage("lead")), done: async (p) => { await p.locator(".crew-page .lp-band .lb-m.this").waitFor(); await expect(p.locator(".cp-head .cp-name")).toHaveText("Team view"); } },
  // Its block in the list (SPEC v5 §8): mid-run at the window's own size, open and folded; The loop page with a rule
  // being edited, and a round's page, on the left (in the block's place in a window with no left page of Loops).
  "crew-page-band": { scenario: "world-team", flags: "runs=crew", setup: (p) => p.evaluate(() => addOn.openCrewPage("lead")), done: (p) => p.locator(".crew-page .lp-band .lb-m.this").waitFor() },
  "crew-page-band-folded": { scenario: "world-team", flags: "runs=crew", setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator('[data-lp-fold="lcrew"]').click(); }, done: (p) => p.locator(".crew-page .lp-band.folded").waitFor() },
  "crew-page-loop-page": { scenario: "world-team", flags: "runs=crewdone", viewport: { width: 1280, height: 1000 }, setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator('.lp-goal [data-lp-page="rules"]').click(); await p.locator('[data-lp-rule="lcrew|asks"]').click(); }, done: (p) => p.locator(".lpg [data-lp-rule-text]").waitFor() },
  "crew-page-round": { scenario: "world-team", flags: "runs=crew", setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator('.lp-band [data-lp-round="1"]').click(); }, done: (p) => p.locator(".lpg .lp-out").waitFor() },
  "crew-page-loop-decide": { scenario: "world-team", flags: "runs=crewdecide", viewport: { width: 1280, height: 1240 }, setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator(".cp-bar .cpb-all").click(); }, done: async (p) => { await p.locator('.cpn-row [data-lp-decide="approve"]').waitFor(); await expect(p.locator(".cp-head .cp-name")).toHaveText("Team view"); } },
  "loops-open-crew": { scenario: "world-team", flags: "runs=crew", setup: async (p) => { await pick(p, "lcrew", "rules"); await p.locator(".lpv-right .lpv-rh", { hasText: "Crew" }).evaluate((h) => h.scrollIntoView({ block: "start" })); }, done: (p) => p.locator(".lpv-right .lpv-sec", { has: p.locator(".lpv-rh", { hasText: "Crew" }) }).locator(".lpv-rl").nth(1).waitFor() },
  // Loops like the new Desk (#739): a laptop's window and the smallest, light and dark (both the Desk's strip of dots on
  // the left since #952 moved it up to under 1500px); a loop that waits on you picked, its ask at its chat's end.
  "loops-laptop": { scenario: "board-waiting", flags: "runs=decide", viewport: { width: 1440, height: 900 }, setup: (p) => pick(p, "r1"), done: (p) => p.locator(`${END} .dk-ask .qtext`).waitFor() },
  "loops-laptop-dark": { scenario: "board-waiting", flags: "runs=all", viewport: { width: 1440, height: 900 }, setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await pick(p, "r1"); }, done: (p) => p.locator(".lpv-right .lpv-ks .dkn-kp.cur").waitFor() },
  "loops-narrowest": { scenario: "board-waiting", flags: "runs=decide", viewport: { width: 900, height: 600 }, setup: (p) => pick(p, "r1"), done: (p) => p.locator(`${END} .dk-ask .qtext`).waitFor() },
  "loops-narrowest-dark": { scenario: "board-waiting", flags: "runs=all", viewport: { width: 900, height: 600 }, setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await pick(p, "r1"); }, done: (p) => p.locator(".lpv-right .lpv-now .lpv-nowr").waitFor() },
  "loops-new-errors": { scenario: "board-waiting", setup: async (p) => { await openNewLoop(p); await p.locator("#lp-check").fill(""); await p.locator("#lp-rounds").fill("0"); await p.locator("[data-lp-save]").click(); }, done: (p) => p.locator(".lp-foot .lp-err").waitFor() },};

for (const [name, s] of Object.entries(SCREENS)) {
  test(`screen: ${name}`, async ({ cue, page }) => {
    if (s.viewport) await page.setViewportSize(s.viewport);
    await cue.open(s.scenario, { flags: s.flags, frozen: true });
    // No caret from the start, as Cue's screens.spec.mjs: a box focused just before the shot can keep the caret it
    // painted, even under the screenshot's own caret: "hide" (seen on crew-page-loop's box in some runs).
    await page.addStyleTag({ content: "*, *::before, *::after { caret-color: transparent !important; }" });
    await s.setup?.(page);
    await s.done(page);
    // Nothing under the pointer, fonts in, two frames drawn since the last change (as Cue's screens.spec.mjs).
    await page.mouse.move(0, 0);
    await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
    const png = await page.screenshot({ animations: "disabled", caret: "hide" });
    const r = compareShot(name, png);
    expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
    // Every small label on it is a full capsule, as on Cue's own screens (tests/ui/specs/pills.mjs).
    expect(await pillProblems(page, "body"), `${name}: small labels that aren't a full capsule`).toEqual([]);
    expect(r.differ, `${name}: pixels that differ from baseline/${name}.png (see shots/${name}.diff.png)`).toBe(0);
  });
}
