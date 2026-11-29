// The Loops screens, each a screenshot compared with its baseline (tests/ui/baseline), as Cue's own screens are
// (tests/ui/specs/screens.spec.mjs): the clock frozen at the scenarios' NOW and nothing animating.
import { test, expect } from "./cue.mjs";
import { compareShot } from "./shots.mjs";
import { pillProblems } from "./pills.mjs";

/** Loops → + New loop (the empty state's button). */
const openNewLoop = async (page) => { await page.locator('[data-view="loops"]').click(); await page.locator(".lp-card [data-lp-new]").click(); };

/** Loops, then the row whose key is `key` (a saved loop's id, or a run's id when its loop isn't saved): its page in the
 *  middle; `tab`, when given, that tab of it. */
const pick = async (page, key, tab) => {
  await page.locator('[data-view="loops"]').click();
  await page.locator(`.lpv-row[data-lp-sel="${key}"]`).click();
  if (tab) await page.locator(`[data-loop-page="${key}"] [data-lpv-tab="${tab}"]`).click();
};

const SCREENS = {
  // Before round 1: the check its lead proposed, for you to choose (?runs=more r1); a stop for a file outside its
  // folder, Discard armed on its ask card (r2); a long dictated goal in New loop.
  "loops-check-proposed": { scenario: "board-waiting", flags: "runs=more", setup: (p) => pick(p, "r1"), done: (p) => p.locator('.dk-ask [data-lp-act="judge"]').waitFor() },
  "loops-stop-outside": { scenario: "board-waiting", flags: "runs=more", setup: async (p) => { await pick(p, "r2"); await p.locator(".dk-ask [data-lp-disc]").click(); }, done: (p) => p.locator('.dk-ask [data-lp-act="discard"]').waitFor() },
  "loops-new-long-goal": { scenario: "board-waiting", setup: async (p) => { await openNewLoop(p); await p.locator("#lp-goal").fill("There's a sync plugin that copies my Mac's notes folder to the build box one way. Make sure they're all working: the menu bar item turns green when a sync ran in the last ten minutes, and the log says why when it doesn't. Don't touch the build box's own settings."); await p.locator("#lp-done").fill("The sync shows green in the menu bar, and the log says why when it isn't."); }, done: (p) => p.locator("#lp-done").waitFor() },
  "loops-empty": { scenario: "board-waiting", setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator(".lp-tpl").nth(3).waitFor() },
  // The Loops view (#300, option G): the list on the left, the picked loop's page in the middle, its lead's last words
  // on the right. A loop picked (Review each PR); calm (?runs=tcalm, nothing needs you) with nothing picked: the day's
  // summary in the middle.
  "loops-list": { scenario: "board-waiting", flags: "runs=t", viewport: { width: 1280, height: 920 }, setup: (p) => pick(p, "lpr"), done: async (p) => { await p.locator('.lpv-row.on[data-lp-sel="lpr"]').waitFor(); await p.locator('[data-loop-page="lpr"]').waitFor(); } },
  "loops-calm": { scenario: "board-waiting", flags: "runs=tcalm", viewport: { width: 1280, height: 920 }, setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator('.lpv-day [data-lp-sel="lparser"]').waitFor() },
  // Two saved loops not run yet; the same with runs, one running (the right panel follows it).
  "loops-ready": { scenario: "board-waiting", flags: "loops=2", setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator(".lpv-row").nth(1).waitFor() },
  "loops-running": { scenario: "board-waiting", flags: "loops=2&runs=all", setup: (p) => p.locator('[data-view="loops"]').click(), done: (p) => p.locator(".lpv-mid .lpv-chw b").waitFor() },
  // A loop's page: a running run's rounds; an ended run's Result tab (green; out of rounds); each kind of stop's card
  // there (no progress, spend, files shared with another loop, the reviewer couldn't run) and the reviewer's findings.
  "loops-rounds": { scenario: "board-waiting", flags: "runs=all", setup: (p) => pick(p, "r1", "rounds"), done: (p) => p.locator('[data-loop-page="r1"] .lpv-rl').first().waitFor() },
  "loops-result-green": { scenario: "board-waiting", flags: "runs=all", setup: (p) => pick(p, "r2", "result"), done: (p) => p.locator(".lpv-body .lp-result").waitFor() },
  "loops-result-red": { scenario: "board-waiting", flags: "runs=all", setup: (p) => pick(p, "r3", "result"), done: (p) => p.locator(".lpv-body .lp-result.stop").waitFor() },
  "loops-stop-progress": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r1", "result"), done: (p) => p.locator(".lpv-body .lp-two").waitFor() },
  "loops-stop-spend": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r2", "result"), done: (p) => p.locator(".lpv-body .lp-bud").first().waitFor() },
  "loops-stop-shared": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r3", "result"), done: (p) => p.locator(".lpv-body .lp-ft-wrap").waitFor() },
  "loops-reviewer": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r6", "result"), done: (p) => p.locator(".lpv-body .lp-review").waitFor() },
  // A nightly loop's two weeks: its Runs tab.
  "loops-recurring": { scenario: "board-waiting", flags: "sched=1&runs=sched", setup: (p) => pick(p, "lsched", "runs"), done: (p) => p.locator(".lpv-run").nth(12).waitFor() },
  "loops-stop-reviewer": { scenario: "board-waiting", flags: "runs=stops", setup: (p) => pick(p, "r5", "result"), done: (p) => p.locator(".lpv-body .lp-result.stop").waitFor() },
  // Decisions it made on its own (?dec=1): Undo this on the running run's first, its box typed in; the green run's.
  "loops-decisions": { scenario: "board-waiting", flags: "runs=all&dec=1", setup: async (p) => { await pick(p, "r1", "decisions"); await p.locator('[data-dec="d1"] [data-lp-change]').click(); await p.locator("#lp-change").fill("strip the quotes; callers can add them"); }, done: (p) => p.locator(".lpv-body .lp-change").waitFor() },
  "loops-decisions-result": { scenario: "board-waiting", flags: "runs=all&dec=1", setup: (p) => pick(p, "r2", "decisions"), done: (p) => p.locator(".lpv-body .dk-dec").nth(1).waitFor() },
  "chat-loop-card": { scenario: "board-waiting", flags: "runs=all&chip=1", setup: (p) => p.locator('.working[data-session="eng"]').click(), done: (p) => p.locator(".active-pane .lp-rec.run").waitFor() },
  "board-loop-chip": { scenario: "board-waiting", flags: "runs=all&chip=1", done: (p) => p.locator(".lp-chip[data-lp-goto]").waitFor() },
  "loops-new": { scenario: "board-waiting", setup: openNewLoop, done: (p) => p.locator("#lp-goal").waitFor() },
  // A one-way decision that waits for you, on the ask card at the page's foot; Change on the other, its box typed in.
  "loops-decide": { scenario: "board-waiting", flags: "runs=decide", setup: (p) => pick(p, "r1"), done: (p) => p.locator(".dk-ask .qtext").waitFor() },
  "loops-decide-change": { scenario: "board-waiting", flags: "runs=decide", setup: async (p) => { await pick(p, "r2"); await p.locator(".dk-ask [data-lp-change]").click(); await p.locator("#lp-change").fill("leave them; add a new migration"); }, done: (p) => p.locator(".dk-ask .lp-change").waitFor() },
  // A lead's crew page (Cue's team_page.js) with Loops in it: a crew's When switch; a loop's lead with its run on top,
  // its band and its decisions; the same run stopped on a push in Needs you; its loop picked in Loops (its crew).
  "crew-page-when": { scenario: "world-team", viewport: { width: 1280, height: 1000 }, setup: (p) => p.evaluate(() => addOn.openCrewPage("lead")), done: (p) => p.locator(".crew-page .lp-cp-row .lp-seg").waitFor() },
  "crew-page-loop": { scenario: "world-team", flags: "runs=crew", viewport: { width: 1280, height: 1240 }, setup: (p) => p.evaluate(() => addOn.openCrewPage("lead")), done: async (p) => { await p.locator(".crew-page .lp-band .lb-m.this").waitFor(); await expect(p.locator(".cp-head .cp-name")).toHaveText("Team view"); } },
  // Its block in the list (SPEC v5 §8): mid-run at the window's own size, open and folded; The loop page with a rule
  // being edited, and a round's page, on the left (in the block's place in a window with no left page of Loops).
  "crew-page-band": { scenario: "world-team", flags: "runs=crew", setup: (p) => p.evaluate(() => addOn.openCrewPage("lead")), done: (p) => p.locator(".crew-page .lp-band .lb-m.this").waitFor() },
  "crew-page-band-folded": { scenario: "world-team", flags: "runs=crew", setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator('[data-lp-fold="lcrew"]').click(); }, done: (p) => p.locator(".crew-page .lp-band.folded").waitFor() },
  "crew-page-loop-page": { scenario: "world-team", flags: "runs=crewdone", viewport: { width: 1280, height: 1000 }, setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator('.lp-goal [data-lp-page="rules"]').click(); await p.locator('[data-lp-rule="lcrew|asks"]').click(); }, done: (p) => p.locator(".lpg [data-lp-rule-text]").waitFor() },
  "crew-page-round": { scenario: "world-team", flags: "runs=crew", setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator('.lp-band [data-lp-round="1"]').click(); }, done: (p) => p.locator(".lpg .lp-out").waitFor() },
  "crew-page-loop-decide": { scenario: "world-team", flags: "runs=crewdecide", viewport: { width: 1280, height: 1240 }, setup: async (p) => { await p.evaluate(() => addOn.openCrewPage("lead")); await p.locator(".cp-bar .cpb-all").click(); }, done: async (p) => { await p.locator('.cpn-row [data-lp-decide="approve"]').waitFor(); await expect(p.locator(".cp-head .cp-name")).toHaveText("Team view"); } },
  "loops-open-crew": { scenario: "world-team", flags: "runs=crew", setup: (p) => pick(p, "lcrew", "crew"), done: (p) => p.locator('[data-loop-page="lcrew"] .dk-itab.on[data-lpv-tab="crew"]').waitFor() },
  // Loops like the new Desk (#739): a laptop's window (the loops keep their names) and the smallest (the Desk's strip of
  // dots), light and dark; a loop that waits on you picked.
  "loops-laptop": { scenario: "board-waiting", flags: "runs=decide", viewport: { width: 1440, height: 900 }, setup: (p) => pick(p, "r1"), done: (p) => p.locator(".lpv-right .dk-ask .qtext").waitFor() },
  "loops-laptop-dark": { scenario: "board-waiting", flags: "runs=all", viewport: { width: 1440, height: 900 }, setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await pick(p, "r1"); }, done: (p) => p.locator(".lpv-right .lpv-ks .dkn-kp.cur").waitFor() },
  "loops-narrowest": { scenario: "board-waiting", flags: "runs=decide", viewport: { width: 900, height: 600 }, setup: (p) => pick(p, "r1"), done: (p) => p.locator(".lpv-right .dk-ask .qtext").waitFor() },
  "loops-narrowest-dark": { scenario: "board-waiting", flags: "runs=all", viewport: { width: 900, height: 600 }, setup: async (p) => { await p.emulateMedia({ colorScheme: "dark" }); await pick(p, "r1"); }, done: (p) => p.locator(".lpv-mid .lpv-st").waitFor() },
  "loops-new-errors": { scenario: "board-waiting", setup: async (p) => { await openNewLoop(p); await p.locator("#lp-check").fill(""); await p.locator("#lp-rounds").fill("0"); await p.locator("[data-lp-save]").click(); }, done: (p) => p.locator(".lp-foot .lp-err").waitFor() },};

for (const [name, s] of Object.entries(SCREENS)) {
  test(`screen: ${name}`, async ({ cue, page }) => {
    if (s.viewport) await page.setViewportSize(s.viewport);
    await cue.open(s.scenario, { flags: s.flags, frozen: true });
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
