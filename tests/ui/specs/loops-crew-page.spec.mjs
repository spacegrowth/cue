// A lead's crew page with Loops in it (ui/loops/crew.js lpCrew*, through core/addon.js addOn.crewPage*): a plain crew has
// no When row; on a loop's lead, the run on the same page (its head, its band: rules, runs, this run's rounds, its notes,
// its limits; its gates in Needs you, its decisions in the lead's stream with Undo this as the run's Change);
// a run's mark on its band, like every way into a run, opens the Loops tab with its loop picked and that run on its
// page (#300: no page of its own from Loops). world-team: the lead "lead", its teammate hub asking (?runs=crew: "lead" runs the
// nightly loop "Team view", round 2 of 3; ?runs=crewdecide: stopped on a push; ?runs=crewdone: committed on green).
import { test, expect } from "./cue.mjs";

const openPage = (page) => page.evaluate(() => addOn.openCrewPage("lead"));

test("a plain crew's page has no When row: making its task a loop is the ⋯ menu's, not a switch here", async ({ cue, page }) => {
  await cue.open("world-team");
  await openPage(page);
  await expect(page.locator(".crew-page .lp-cp-row").filter({ hasText: "When" })).toHaveCount(0);
  await expect(page.locator(".crew-page [data-lp-crew-when]")).toHaveCount(0);
});

/** The page's way back to the lead's chat: the crew page's own ‹ The lead's chat on the left, else Loops' ‹ Back. */
const pageBack = (page) => page.locator(".lpg .cpv-back, .lpg [data-lp-page-close]").first();

test("a loop's lead: its head is a word, its Goal and When are one line each, and its block says runs, this run, limits, notes and On green", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  const head = page.locator(".crew-page .cp-head");
  await expect(head.locator(".cp-name")).toHaveText("Team view");
  await expect(head.locator(".lp-pill"), "a word: no round, no step, no schedule").toHaveText("running");
  await expect(head.locator(".lb-when")).toHaveCount(0);
  await expect(head.locator("[data-cp-back]"), "Back to the board stays").toBeVisible();
  // Goal: the four rules on one line, Rules › to open them; When: the schedule lit, the check and how it started.
  // In the page's goal row's place when the window takes it from addOn (addOn.crewPageGoal), else under it.
  if (await page.evaluate(() => LP_GOAL)) await expect(page.locator(".crew-page .cp-goal")).toHaveCount(0);
  // The run's card atop the lead's chat: in its normal chat, not on its crew page (the head says it).
  expect(await page.evaluate(() => [addOn.chatTop("lead", { crew: true }), addOn.chatTop("lead").includes("lp-rec")])).toEqual(["", true]);
  const goal = page.locator(".crew-page .lp-goal");
  await expect(goal.locator(".lp-gt")).toHaveText("Build the team view. Done well when cargo test passes; each part reviewed Alone Edit ui/, hub/, run cargo test, commit on its branch Asks first Anything one-way: a push, a deploy, deleting data, a file outside ui/, hub/");
  await expect(goal.locator('[data-lp-page="rules"]')).toHaveText("Rules ›");
  const when = page.locator(".crew-page .lp-when");
  await expect(when.locator(".lp-seg button.on")).toHaveText("Every day 02:00");
  await expect(when.locator(".lp-cp-said")).toHaveText(/^Check cargo test · this run started by you, today \d+:\d+$/);
  const band = page.locator(".crew-page .lp-band");
  // Runs: the loop's last 14, oldest first, this one ringed and under way; the key names the squares shown; next, once.
  const marks = band.locator(".lb-strip .lb-m");
  await expect(marks).toHaveCount(14);
  await expect(band.locator(".lb-runs .lb-h > .lb-hs")).toHaveText("last 14");
  await expect(marks.last()).toHaveClass(/now/);
  await expect(marks.last()).toHaveClass(/this/);
  await expect(band.locator(".lb-key")).toHaveText("greengreen after fixesset asiderunning");
  await expect(band.locator(".lb-next")).toHaveText("Next tonight 02:00");
  // This run: a line per round, its check, work time and spend, what it did; adding up to the title's.
  const part = band.locator('[data-lp-part-of="this"]');
  await expect(part.locator(".lb-h .lb-hs")).toHaveText("round 2 of 3 · 14m working · $1.20");
  const rds = band.locator(".lb-rd");
  await expect(rds).toHaveCount(2);
  await expect(rds.nth(0).locator(".lp-mark")).toHaveText("2 failing in hub");
  await expect(rds.nth(0).locator(".lb-tc")).toHaveText("8m working · $0.70");
  await expect(rds.nth(0).locator(".lb-did")).toHaveText("Rows kept their place; hub left alone (its tests fail on order).");
  await expect(rds.nth(1).locator(".lp-mark")).toHaveText("working");
  await expect(rds.nth(1).locator(".lb-tc")).toHaveText("6m working · $0.50");
  // Limits as three bars with their numbers; when it stops.
  await expect(band.locator(".lb-lt")).toHaveText(["Rounds 2 of 3", "Work 14m of 45m", "Spend $1.20 of $10"]);
  await expect(band.locator('[data-lp-part-of="limits"] .lb-hs')).toHaveText("per run · waiting on you isn't work");
  await expect(band.locator(".lb-stops")).toHaveText("Stops and asks you if round 3 fails, the same test fails twice, or it wants a file outside ui/, hub/.");
  // What it carries: three notes with who and when; On green as the loop has it.
  await expect(band.locator('[data-lp-part-of="carries"] .lb-hs')).toHaveText("3");
  await expect(band.locator(".lb-note .lb-from")).toHaveText([/^you · \w{3} \d+$/, /^you · \w{3} \d+$/, /^it learned · \w{3} \d+ run$/]);
  await expect(band.locator(".lb-new"), "nothing new this run yet").toHaveCount(0);
  await expect(band.locator(".lb-green .lp-seg button.on")).toHaveText("Commit on its branch");
  await head.locator('[data-lp-act="pause"]').click();
  await cue.called("loop_act", { id: "r1", act: "pause" });
});

test("Rules › opens The loop page; a rule edited there is saved from the next run, its count said; Esc leaves an edit", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  await page.locator('.lp-goal [data-lp-page="rules"]').click();
  const pg = page.locator(".crew-page .lpg");
  await expect(pg.locator(".lpg-title")).toHaveText("Team view");
  await expect(pg.locator(".lpg-part .lpg-t")).toHaveText(["Rules", "Runs", "This run", "Limits", "It carries to the next run", "On green"]);
  await expect(pg.locator(".lpg-rule")).toHaveCount(4);
  await pg.locator('[data-lp-rule="lcrew|asks"]').click();
  const box = pg.locator("[data-lp-rule-text]");
  await expect(box).toBeFocused();
  await expect(box).toHaveValue("Anything one-way: a push, a deploy, deleting data, a file outside ui/, hub/");
  await expect(pg.locator("[data-lp-rule-count]")).toHaveText("75 of 500");
  await box.fill("Push, a file outside ui/, a new package");
  await expect(pg.locator("[data-lp-rule-count]"), "as typed").toHaveText("39 of 500");
  await pg.locator("[data-lp-rule-save]").click();
  await cue.called("loop_rules", { id: "lcrew", key: "asks", text: "Push, a file outside ui/, a new package" });
  await expect(pg.locator("[data-lp-rule-text]")).toHaveCount(0);
  await expect(pg.locator(".lpg-rule").nth(3)).toContainText("Push, a file outside ui/, a new package");
  await expect(page.locator(".lp-goal .lp-gt"), "the Goal line follows").toContainText("Asks first Push, a file outside ui/, a new package");
  // Esc in an edit leaves it, its words dropped; the page stays.
  await pg.locator('[data-lp-rule="lcrew|goal"]').click();
  await pg.locator("[data-lp-rule-text]").fill("something else");
  await page.keyboard.press("Escape");
  await expect(pg.locator("[data-lp-rule-text]")).toHaveCount(0);
  await expect(pg.locator(".lpg-rule").first()).toContainText("Build the team view");
  // On green switched from the block mid-run: the loop's, from the next run (this run keeps its own).
  await pageBack(page).click();
  const band = page.locator(".crew-page .lp-band");
  await band.locator('[data-lp-green="lcrew|wait"]').click();
  await cue.called("loop_rules", { id: "lcrew", key: "on_green", text: "wait" });
  await expect(band.locator(".lb-green .lp-seg button.on")).toHaveText("Wait for me");
  await expect(band.locator(".lb-green")).toContainText("from the next run");
});

test("a rule saved as its settings already say it stays theirs: it follows them, not your words", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  await page.locator('.lp-goal [data-lp-page="rules"]').click();
  const pg = page.locator(".crew-page .lpg");
  await pg.locator('[data-lp-rule="lcrew|alone"]').click();
  await expect(pg.locator("[data-lp-rule-text]")).toHaveAttribute("maxlength", "500");
  // Saved unchanged (spaces aside): "" goes, so it keeps following the loop's scope, check and On green.
  await pg.locator("[data-lp-rule-text]").fill("Edit ui/, hub/, run cargo test, commit on its branch ");
  await pg.locator("[data-lp-rule-save]").click();
  await cue.called("loop_rules", { id: "lcrew", key: "alone", text: "" });
  // Your own words go as typed; the note box is kept short too.
  await pg.locator('[data-lp-rule="lcrew|alone"]').click();
  await pg.locator("[data-lp-rule-text]").fill("Edit ui/ only");
  await pg.locator("[data-lp-rule-save]").click();
  await cue.called("loop_rules", { id: "lcrew", key: "alone", text: "Edit ui/ only" });
  await pg.locator('[data-lp-note-add="lcrew"]').click();
  await expect(pg.locator("[data-lp-note-text]")).toHaveAttribute("maxlength", "300");
});

test("a note added in the block carries to the next run; Edit and × are on The loop page; N more › opens it there", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  const band = page.locator(".crew-page .lp-band");
  await band.locator('[data-lp-note-add="lcrew"]').click();
  const box = band.locator("[data-lp-note-text]");
  await expect(box).toBeFocused();
  // Its box under the last note: nothing above moves.
  await expect(band.locator('[data-lp-part-of="carries"] > :last-child')).toHaveClass(/edit/);
  await box.fill("keep the lanes in their order");
  await box.press("Enter");
  await cue.called("loop_note", { loopId: "lcrew", text: "keep the lanes in their order" });
  // Four now: three shown, 1 more ›.
  await expect(band.locator("button.lb-note")).toHaveCount(3);
  await band.locator(".lb-more").click();
  const pg = page.locator(".crew-page .lpg");
  await expect(pg.locator(".lpg-note")).toHaveCount(4);
  await pg.locator('[data-lp-note="lcrew|n1"]').click();
  await pg.locator("[data-lp-note-text]").fill("never skip or delete a test");
  await pg.locator("[data-lp-note-save]").click();
  await cue.called("loop_note", { loopId: "lcrew", id: "n1", text: "never skip or delete a test" });
  await expect(pg.locator('.lpg-note[data-key="lb-note:n1"]')).toContainText("never skip or delete a test");
  await pg.locator('[data-lp-note-del="lcrew|n2"]').click();
  await cue.called("loop_note_del", { loopId: "lcrew", id: "n2" });
  await expect(pg.locator('.lpg-note[data-key="lb-note:n2"]')).toHaveCount(0);
});

test("a round opens its page: its check, the last lines of its output, what was done, its files; back to the chat", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  await page.locator('.crew-page .lp-band [data-lp-round="1"]').click();
  const pg = page.locator(".crew-page .lpg");
  await expect(pg.locator(".lpg-title")).toHaveText("Round 1 of 3 2 failing in hub10 of 12 pass");
  await expect(pg.locator(".lpg-fails code")).toHaveText(["hub::keeps_order", "hub::sets_aside"]);
  await expect(pg.locator(".lpg-cap")).toHaveText("The last lines of its output");
  await expect(pg.locator(".lp-out")).toContainText("✕ hub › keeps_order: expected [a, b, c], got [a, c, b]");
  await expect(pg.locator('[data-lp-part="did"]')).toContainText("Rows kept their place; hub left alone (its tests fail on order).");
  await expect(pg.locator('[data-lp-part="decided"]'), "the call made in round 1").toContainText("Rows keep their place when a teammate is set aside");
  // The loop › goes to The loop page at This run; ‹ back to the chat.
  await pg.locator('.lpg-crumb [data-lp-page="this"]').click();
  await expect(page.locator(".crew-page .lpg .lpg-title")).toHaveText("Team view");
  await pageBack(page).click();
  await expect(page.locator(".crew-page .lpg")).toHaveCount(0);
  await expect(page.locator(".crew-page .lp-band .lb-rd")).toHaveCount(2);
});

test("on the left, the page has the lead's row unlit, and Esc or that row goes back to the lead's chat", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  await page.locator('.crew-page [data-lp-page="limits"]').first().click();
  await expect(page.locator(".crew-page .cp-left .lpg")).toBeVisible();
  await expect(page.locator('.crew-page textarea[data-text="s:lead"]'), "the box stays").toBeVisible();
  await expect(page.locator(".cp-lead.on")).toHaveCount(0);
  await page.locator(".cp-lead[data-cp-lead]").click();
  await expect(page.locator(".crew-page .lpg")).toHaveCount(0);
  await expect(page.locator(".cp-lead.on")).toHaveCount(1);
  await page.locator('.crew-page [data-lp-round="2"]').click();
  await page.locator("body").click({ position: { x: 5, y: 5 } });
  await page.keyboard.press("Escape");
  await expect(page.locator(".crew-page .lpg")).toHaveCount(0);
  await expect(page.locator(".crew-page"), "Esc went back to the chat, not out").toBeVisible();
});

test("the block folds to three lines, kept per loop; it starts folded in a small window", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  const band = page.locator(".crew-page .lp-band");
  await band.locator('[data-lp-fold="lcrew"]').click();
  await expect(band).toHaveClass(/folded/);
  await expect(band.locator(".lb-strip .lb-m")).toHaveCount(14);
  await expect(band.locator(".lb-h")).toHaveText(["This runround 2 of 3 · 14m working · $1.20", "LimitsRounds 2 of 3 · Work 14m of 45m · Spend $1.20 of $10"]);
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem(LP_FOLD_KEY)))).toEqual({ lcrew: true });
  await band.locator('[data-lp-fold="lcrew"]').click();
  await expect(band).not.toHaveClass(/folded/);
  await page.evaluate(() => { delete lpFolds.lcrew; });
  await page.setViewportSize({ width: 900, height: 600 });
  await page.evaluate(() => renderMain());
  await expect(band).toHaveClass(/folded/);
});

test("a finished run: committed after 2 rounds; Run now and Pause the loop in the head; what it learned this run is new", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crewdone" });
  await openPage(page);
  const head = page.locator(".crew-page .cp-head"), band = page.locator(".crew-page .lp-band");
  await expect(head.locator(".lp-pill")).toHaveText("committed");
  await expect(head.locator('[data-lp-sched="lcrew"]')).toHaveText("Pause the loop");
  await expect(head.locator('[data-lp-start="lcrew"]')).toBeEnabled();
  await expect(band.locator('[data-lp-part-of="this"] .lb-h .lb-hs')).toHaveText("2 rounds · 31m working · $1.52");
  const rds = band.locator(".lb-rd");
  await expect(rds.nth(1).locator(".lp-mark")).toHaveText("green");
  await expect(rds.nth(1).locator(".lb-did")).toHaveText("Hub keeps its order now; all 12 pass. Review: nothing blocking. Committed 4f2a9c1 to crew/team-view.");
  await expect(band.locator(".lb-strip .lb-m.this")).toHaveClass(/fix/);
  // Its rounds' spend adds up to the run's: $0.70 + ($0.40 + its review $0.42).
  await expect(rds.locator(".lb-tc")).toHaveText(["8m working · $0.70", "23m working · $0.82"]);
  const learned = band.locator('.lb-note[data-key="lb-note:n4"]');
  await expect(learned.locator(".lb-new")).toHaveText("new");
  await expect(learned.locator(".lb-from")).toHaveText("it learned · this run");
  // On green commits on its own and nothing asked: it didn't need you.
  await expect(band.locator(".lb-stops")).toHaveText("Didn't need you. It stops and asks you if the same test fails twice, a budget runs out, or it wants a file outside ui/, hub/.");
  // Its result, with what's still possible, on The loop page under This run.
  await band.locator('[data-lp-page="this"]').first().click();
  await expect(page.locator(".lpg .lp-res-t")).toContainText("Committed on green: 4f2a9c1");
  await expect(page.locator(".lpg [data-lp-fix-open]")).toHaveCount(1);
  await pageBack(page).click();
  // What it learned sits in the chat at its time: older than the chat's first message, it waits for Earlier messages.
  const older = page.locator('.crew-page [data-chat] [data-act="load-older"]');
  while (await older.count()) await older.click();
  const row = page.locator('.crew-page [data-chat] .cp-dec .cd-row[data-key="lp-learned:n4"]');
  await expect(row).toContainText("Noted for next time: hub's tests need the crew's folder made first");
  await expect(row.locator(".cd-tag")).toHaveText("learned");
  await row.locator("[data-lp-note-del]").click();
  await cue.called("loop_note_del", { loopId: "lcrew", id: "n4" });
  await expect(row).toHaveCount(0);
});

test("its decisions sit in the lead's chat at their time; Undo this is the run's Change", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  // The page's left is the lead's chat; each decision (the crew's own and the run's two) one row in it.
  const log = page.locator(".crew-page .cp-left .active-pane > [data-chat]");
  const own = await page.evaluate(() => sessionOf("lead").crew_log?.length || 0);
  // All of them are older than the chat's first message: each waits for Earlier messages to reach its time, the run's
  // as the crew's own, none stacked at the top first.
  const first = await page.evaluate(() => Math.min(...sessionOf("lead").thread.map((e) => e.at_ms)));
  expect(await page.evaluate((f) => [...sessionOf("lead").crew_log.map((d) => d.at_ms), ...loopRuns.find((r) => r.id === "r1").decisions.map((d) => d.at_ms)].every((a) => a < f), first)).toBe(true);
  await expect(log.locator(".cp-dec")).toHaveCount(0);
  const older = log.locator('[data-act="load-older"]');
  while (await older.count()) await older.click();
  await expect(log.locator(".cp-dec")).toHaveCount(own + 2);
  const row = log.locator('.cd-row[data-key="lp-dec:r1:d1"]');
  await expect(row).toContainText("Rows keep their place when a teammate is set aside");
  await expect(row.locator(".cd-tag")).toHaveText("round 1");
  await row.locator("[data-lp-change]").click();
  await expect(log.locator(".lp-change .lp-hint")).toContainText("made in round 1 of 2");
  await page.locator("#lp-change").fill("move them to the end");
  await log.locator('[data-lp-decide="change"]').click();
  await cue.called("loop_decide", { id: "r1", decision: "d1", act: "change", text: "move them to the end" });
  await expect(log.locator(".lp-cp-under")).toContainText("will apply next round");
  await expect(row.locator("[data-lp-change]"), "answered: read only").toHaveCount(0);
});

test("a loop's one-way gate is in the bar first, answered with a click only; All 2 › has its whole row with Change", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crewdecide" });
  await openPage(page);
  const bar = page.locator(".crew-page .cp-bar");
  // One-way asks come before the oldest: the push before hub's ask.
  await expect(bar.locator(".cpb-n")).toHaveText("1 of 2");
  await expect(bar.locator(".cpb-tag")).toHaveText("one-way");
  await expect(bar.locator(".cpb-who")).toHaveText("The lead");
  await expect(bar.locator(".cpb-what")).toHaveText("wants to push crew/hub so CI runs on it");
  await expect(bar.locator(".cpb-cmd")).toHaveText("git push origin crew/hub");
  await expect(bar.locator(".cpb-ow")).toHaveText("one-way: answered with a click, never a key");
  await expect(bar.locator("[data-bar-key]"), "no key answers a one-way ask").toHaveCount(0);
  await expect(bar.locator(".cpb-btns button")).toHaveText(["Change ›", "Stop", "Approve"]);
  // Its whole row on the Needs you page: what it would run, why Cue counts it one-way, and Change's box.
  await bar.locator(".cpb-all").click();
  const row = page.locator('.cpn-row .mt-row.need[data-key="lp-need:r1:d3"]');
  await expect(row.locator(".lp-code")).toHaveText("git push origin crew/hub");
  await expect(row.locator(".lp-kind")).toHaveText("one-way");
  await row.locator("[data-lp-change]").click();
  await expect(page.locator("#lp-change")).toBeVisible();
  await page.locator("[data-lp-change-close]").click();
  await page.locator(".cpv-back").click();
  await bar.locator('[data-lp-decide="approve"]').click();
  await cue.called("loop_decide", { id: "r1", decision: "d3", act: "approve" });
  await expect(bar.locator(".cpb-tag")).toHaveCount(0);
  await expect(bar.locator(".cpb-who")).toHaveText("hub");
});

test("a reversible gate's Approve takes ⌘⇧A; Stop never takes a key", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crewdecide" });
  await page.evaluate(() => { const d = loopRuns[0].decisions.find((x) => x.id === "d3"); Object.assign(d, { kind: "reversible", cue: "" }); });
  await openPage(page);
  const bar = page.locator(".crew-page .cp-bar");
  await expect(bar.locator('[data-bar-key="a"]')).toHaveText("Approve");
  await expect(bar.locator('[data-bar-key="d"]')).toHaveCount(0);
});

test("Loops: a run opens as its loop picked in the Loops tab, never a page of its own; Open its chat", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await page.locator('[data-view="loops"]').click();
  const row = page.locator('.lpv-left [data-lp-sel="lcrew"]');
  await row.click();
  await expect(row).toHaveClass(/\bon\b/);
  const loop = page.locator('.lpv-mid[data-loop-page="lcrew"]');
  await expect(loop).toHaveAttribute("data-run", "r1");
  await expect(loop.locator(".dkh-n")).toHaveText("Team view");
  await expect(page.locator(".crew-page"), "no full-window page from Loops").toHaveCount(0);
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
  // No ‹ back at the top of the right column.
  await expect(page.locator(".lpv-right .lpv-rhd button.dk-back")).toHaveCount(0);
  // Opened again, nothing picked, so coming back from the crew page is seen to pick this loop.
  await cue.open("world-team", { flags: "runs=crew" });
  await page.locator('[data-view="loops"]').click();
  await expect(row).not.toHaveClass(/\bon\b/);
  // From its lead's crew page (the Desk's), this run's mark is the same: Loops with its loop picked, the page closed.
  await page.evaluate(() => addOn.openCrewPage("lead"));
  await page.locator('.crew-page .lp-band [data-lp-band-run="r1"]').click();
  await expect(page.locator(".crew-page")).toHaveCount(0);
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
  await expect(loop).toHaveAttribute("data-run", "r1");
  await expect(row).toHaveClass(/\bon\b/);
  // Its chat is the middle of the page already: no Open its session over it (#1011).
  await expect(page.locator(".lpv-mid [data-lp-chat]")).toHaveCount(0);
});
test("a run whose lead is gone opens in Loops: its loop picked, that run on its page and in Runs, no chat to open", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  await openPage(page);
  await page.locator('.crew-page .lp-band [data-lp-band-run="rn5"]').click();
  await expect(page.locator(".crew-page")).toHaveCount(0);
  const loop = page.locator('.lpv-mid[data-loop-page="lcrew"]');
  await expect(loop).toHaveAttribute("data-run", "rn5");
  await expect(loop.locator(".dkh-n")).toHaveText("Team view");
  await expect(page.locator('.lpv-left .lpv-row.on[data-lp-sel="lcrew"]')).toHaveCount(1);
  // Its runs (This loop's Runs tab, #952): this one picked.
  const side = page.locator('.lpv-right[data-loop-side="lcrew"]');
  await side.locator('[data-lpv-tab="runs"]').click();
  await expect(side.locator('.lpv-run.on')).toHaveAttribute("data-lpv-run", "rn5");
  // Its lead's session is gone: the middle says its chat closed; no Open its chat, no box.
  await expect(page.locator(".lpv-mid")).toContainText("Its chat has closed.");
  await expect(page.locator(".lpv-mid [data-lp-chat]")).toHaveCount(0);
  await expect(page.locator(".lpv-mid textarea")).toHaveCount(0);
  // The live run, picked in Runs, has its chat again.
  await side.locator('[data-lpv-run="r1"]').click();
  await expect(loop).toHaveAttribute("data-run", "r1");
  // Its chat is the middle of the page, open again: no Open its session over it (#1011, 1ec586339b).
  await expect(page.locator('.lpv-mid .lpv-chat[data-scroll-key="lpv-chat:lead"]')).toBeVisible();
  await expect(page.locator(".lpv-mid")).not.toContainText("Its chat has closed.");
});

test("two runs of one session: an older one opens in Loops on its own, with Open its chat to that session", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crew" });
  // Last night's run (rn13) ran in the same session as tonight's (r1): the loop runs in "lead" each time.
  await page.evaluate(() => { loopRuns.find((r) => r.id === "rn13").session_id = "lead"; });
  await openPage(page);
  await page.locator('.crew-page .lp-band [data-lp-band-run="rn13"]').click();
  const loop = page.locator('.lpv-mid[data-loop-page="lcrew"]');
  await expect(loop, "rn13 on the page, not the newest run").toHaveAttribute("data-run", "rn13");
  // A new state (its session is the window's, and leads a newer run): the page stays on this run.
  await cue.change((st) => { st.sessions.find((x) => x.session_id === "lead").since_ms += 1000; });
  await expect(page.locator(".lpv-right")).toBeVisible();
  await expect(loop).toHaveAttribute("data-run", "rn13");
  // Its chat is that session's chat, in the middle of the page: no Open its session over it (#1011, 1ec586339b).
  await expect(page.locator('.lpv-mid .lpv-chat[data-scroll-key="lpv-chat:lead"]')).toBeVisible();
  await expect(page.locator(".lpv-mid [data-lp-chat]")).toHaveCount(0);
  // A run whose session is gone has no Open its chat: nothing to open.
  await page.evaluate(() => addOn.openCrewPage("lead"));
  await page.locator('.crew-page .lp-band [data-lp-band-run="rn5"]').click();
  await expect(loop).toHaveAttribute("data-run", "rn5");
  await expect(page.locator(".lpv-mid [data-lp-chat]")).toHaveCount(0);
});

test("the lead's answer, a draft that repeats, says when it runs on its card, and Edit carries the schedule", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  const draft = { name: "Team view nightly", goal: "Build the team view", done_when: "each part reviewed", project: "web", folder: "/Users/me/web", check: "", schedule: { every: "daily", at: "02:00" } };
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "names");
    s.thread.push({ role: "agent", text, at_ms: s.since_ms + 2000 });
  }, `Here it is.\n\n\`\`\`cue-loop\n${JSON.stringify(draft)}\n\`\`\``);
  await page.evaluate(() => setActive(null, "names"));
  const card = page.locator(".active-pane .lp-rec");
  await expect(card.locator(".lp-kv-k", { hasText: "Runs" }).locator("xpath=following-sibling::span[1]")).toHaveText("every day 02:00");
  await card.locator("[data-lp-dedit]").click();
  await expect(page.locator("#lp-goal")).toHaveValue("Build the team view");
  expect(await page.evaluate(() => lp.every)).toBe("daily");
  expect(await page.evaluate(() => lp.at)).toBe("02:00");
});

test("what a run says of itself is what it recorded: asked and waited, work time, spend that adds up, how it started, what's next", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crewdone" });
  await openPage(page);
  const band = page.locator(".crew-page .lp-band"), head = page.locator(".crew-page .cp-head");
  // The owner's run: 32m of work, three one-way decisions it asked and you approved, 36h waiting on you, committed;
  // the commit landed long after its work ended. Only this run of its loop; the loop runs once, by you.
  await page.evaluate(() => {
    const r = loopRuns[0], asked = (id, text) => ({ id, text, why: "", files: [], by: "", round: 1, of: 3, at_ms: r.created_ms, status: "approved", asked: true, told: true, kind: "one-way" });
    Object.assign(r, { clock_ms: 32 * 60000, waits: 0, waited_ms: 36 * 3600000, decisions: [asked("d1", "Copy the notes folder to the build box"), asked("d2", "Push the sync script"), asked("d3", "Restart the sync job")],
      spent_usd: 7.22, before_usd: 0.31, commit_usd: 0.2, rounds: [{ ...r.rounds[0], n: 1, usd: 4.42, review_usd: 2.29, work_ms: 32 * 60000, said: "Copied the notes folder and wrote the sync check." }], round: 1 });
    loopRuns.splice(1);
    loopsList.find((l) => l.id === "lcrew").schedule = null;
    renderMain();
  });
  await expect(band.locator(".lb-stops"), "it asked, so never \"didn't need you\"").toHaveText(/^Asked you 3 times · waited 36h 0m for you\. It stops/);
  await expect(band.locator('[data-lp-part-of="this"] .lb-h .lb-hs')).toHaveText("1 round · 32m working · waited 36h 0m for you · $7.22");
  // The round (its lead and reviewer), before round 1 and the commit: $6.71 + $0.31 + $0.20 = $7.22.
  await expect(band.locator(".lb-tc")).toHaveText(["32m working · $6.71", "$0.31", "$0.20"]);
  await expect(band.locator(".lb-setup > span:first-child")).toHaveText(["before round 1: reading the notes, setting up", "the commit"]);
  await expect(band.locator(".lb-runs .lb-h > .lb-hs")).toHaveText("1 run");
  await expect(page.locator(".crew-page .lp-when .lp-cp-said")).toHaveText(/this run started by you, /);
  await expect(band.locator(".lb-next")).toHaveText("Not scheduled");
  await expect(head.locator("[data-lp-start]")).toHaveText("Run now");
  // Its decisions are yours, answered: never "on its own". Older than the chat's first message, they wait for Earlier
  // messages to reach their time.
  const older = page.locator('.crew-page [data-chat] [data-act="load-older"]');
  while (await older.count()) await older.click();
  await expect(page.locator('.crew-page [data-chat] .cp-dec .cd-row[data-key="lp-dec:r1:d1"] .cd-tag')).toHaveText("it asked you · round 1");
  await expect(page.locator('.crew-page [data-chat] .cp-dec .cd-row[data-key="lp-dec:r1:d1"] [data-lp-change]')).toHaveCount(0);
  // A run from before Cue kept these: no per-round numbers that don't add up, said so; nothing said about needing you.
  await page.evaluate(() => { const r = loopRuns[0]; Object.assign(r, { books: 0, decisions: [], ended_ms: r.created_ms + (36 * 60 + 26) * 60000 }); renderMain(); });
  await expect(band.locator(".lb-rd .lb-tc")).toHaveText([""]);
  await expect(band.locator(".lb-setup"), "no parts that don't add up").toHaveCount(0);
  await expect(band.locator(".lb-old")).toHaveText("This run is from before Cue kept each round's work time and spend: only the run's totals are known.");
  await expect(band.locator('[data-lp-part-of="this"] .lb-h .lb-hs')).toHaveText("1 round · 32m working · 36h 26m start to end · $7.22");
  await expect(band.locator(".lb-stops")).toHaveText(/^It stops and asks you/);
  // Its loop deleted: no Next, no Run now.
  await page.evaluate(() => { loopsList = loopsList.filter((l) => l.id !== "lcrew"); renderMain(); });
  await expect(band.locator(".lb-next")).toHaveText("Loop deleted");
  await expect(head.locator("[data-lp-start]")).toHaveCount(0);
});

test("on the Loops page the owner's run reads true: its outcome, what it asked under It asked you, work time", async ({ cue, page }) => {
  await cue.open("world-team", { flags: "runs=crewdone" });
  await page.evaluate(() => {
    const r = loopRuns[0];
    Object.assign(r, { decisions: [{ id: "d1", text: "Push the sync script", why: "", files: [], by: "", round: 1, of: 3, at_ms: r.created_ms, status: "approved", asked: true, told: true }],
      rounds: [{ ...r.rounds[0], n: 1, said: "Round 1 is finished, and the copy you just approved had already been made last turn." }], round: 1, waited_ms: 36 * 3600000 });
    renderMain();
  });
  await page.locator('[data-view="loops"]').click();
  await page.locator('.lpv-row[data-lp-sel="lcrew"]').click();
  const loop = page.locator('.lpv-mid[data-loop-page="lcrew"]');
  // A committed run (#952: where it stands is said once, in This loop's Now; a scheduled loop between runs, as its Last
  // run): committed; its result card at the chat's end says where it committed, in its own work time.
  const side = page.locator('.lpv-right[data-loop-side="lcrew"]');
  await expect(side.locator(".lpv-sec").filter({ hasText: "Last run" }).locator(".lpv-txt")).toContainText(" · committed");
  await expect(loop.locator(".lpv-endcard .lp-result .lp-res-t")).toHaveText("Committed on green: 4f2a9c1 on crew/team-view, not pushed.");
  await expect(loop.locator(".lpv-endcard .lp-result")).toContainText("1 round · 31m working · waited 36h 0m for you");
  // What it asked you, on its Rounds tab's Decisions: the one, by you, nothing decided on its own.
  await side.locator('[data-lpv-tab="rounds"]').click();
  await expect(side.locator(".lpv-body .dk-dec")).toHaveCount(1);
  await expect(side.locator(".lpv-body .dk-dec .dk-lby")).toContainText("by you");
});
