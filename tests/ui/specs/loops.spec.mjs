// The Loops tab (#300, laid out like the Desk since #465, option B since #952): a loop is written in the New loop form,
// saved, and shown in the Loops view's three columns. Left, every loop once as a plain row under its state (Needs you,
// Running, Scheduled, Not run, Ran), the picked one lit in place, a + beside Loops (#987; under 1500px the strip of
// dots). With nothing picked, the middle asks what a loop should do. Middle, the loop's session's chat under the Desk's
// header (its name, Open its session) and the session's tabs, Cue's rounds as bands in it, and at its end the asks
// waiting on you as cards, or its result once it ends. Right, "This loop" with Now (where it stands, Spend, Done when,
// Up next, Pause and Stop), Rounds (its steps, then what it decided), Rules (its rules, notes and crew) and Runs; with
// nothing picked, how the day went.
// Every way into a run (Start, the chat's loop card, the Board's Loops drawer, a notification) opens Loops with
// that loop picked (ui/loops/form.js lpGoto): a loop never takes the whole window.
import { test, expect } from "./cue.mjs";

const toLoops = (page) => page.locator('[data-view="loops"]').click();
const rowOf = (page, key) => page.locator(`.lpv-row[data-lp-sel="${key}"]`);
/** The middle card (option B, #952): the picked loop's session's chat, its name in the Desk's header; its asks and its
 *  result as cards at the chat's end. */
const pageOf = (page) => page.locator(".lpv-mid[data-loop-page]");
const nameOf = (page) => pageOf(page).locator(".dkh-n");
const endOf = (page) => page.locator(".lpv-mid .lpv-endcard");
const askOf = (page) => endOf(page).locator(".dk-ask");
/** With nothing picked: the day's card on the right, the oldest ask at its foot. */
const dayAskOf = (page) => page.locator(".lpv-right .dk-ask");
/** The right card, This loop: Now · Rounds · Rules · Runs. */
const sideOf = (page) => page.locator(".lpv-right[data-loop-side]");
/** Now, at its top: where the run stands in a word, then its round ("round 2 of 3", "once"). */
const nowOf = (page) => sideOf(page).locator(".lpv-now .lpv-nowr");
const expectNow = async (page, word, sub) => {
  await tab(page, "now");
  await expect(nowOf(page).locator("b")).toHaveText(word);
  if (sub !== undefined) await expect(nowOf(page).locator(":scope > .lpv-meta")).toHaveText(sub);
};
/** Its own buttons, under Now (Pause, Stop; Start or Run now). */
const actsOf = (page) => sideOf(page).locator(".lpv-rcb .btn");
const tab = (page, t) => sideOf(page).locator(`[data-lpv-tab="${t}"]`).click();
/** Loops, then a fresh New loop form. #987 took away its own button (the empty page's + New loop): the ask drafts a
 *  loop instead, and Edit on a draft's card opens the form filled in. The form itself stays, so these open it as that
 *  button did (data-lp-new, ui/loops.js lpOpen). */
const openNewLoop = async (page) => { await toLoops(page); await page.evaluate(() => { lpOpen(); renderMain(); }); await page.locator(".lp-form").waitFor(); };
/** A running loop's session's chat on the Board, as its run's "Open chat ›" opens it (the loop chat's header has no
 *  Open its session since #1011): since cbf06d50d7 a session running a loop is the Loops view's, with no card on the
 *  Board (board/desk_cards.js loopsOwn). */
const openLoopChat = async (page, key, sid) => {
  await toLoops(page);
  await rowOf(page, key).click();
  await page.evaluate((sid) => { view = "board"; setActive(null, sid); renderMain(); }, sid);
  await page.locator(`.active-pane .lp-rec.lp-rec-top`).waitFor();
};

test("a loop that tells the Desk lead has a Checks page box: Choose… keeps the file's path from its folder, Copy template copies one, Save keeps it (#1402)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  // Only for a loop that tells the Desk lead.
  await expect(page.locator("#lp-checks")).toHaveCount(0);
  await page.locator('[data-lp-set="report:tell"]').click();
  await expect(page.locator("#lp-checks")).toHaveValue("");
  await page.locator("#lp-cwd").fill("/Users/me/web");
  await cue.override("pick_file", () => "/Users/me/web/docs/checks.md");
  await page.locator("[data-lp-checks-pick]").click();
  await expect(page.locator("#lp-checks")).toHaveValue("docs/checks.md");
  await expect(page.locator(".lp-form")).toContainText("Each problem goes to the Desk lead under the name of the check it breaks");
  if (process.env.OUT) await page.locator(".lp-form").screenshot({ path: `${process.env.OUT}/checks-page.png` });
  await page.locator("[data-lp-checks-copy]").click();
  expect((await cue.called("copy_text")).args.text).toContain("- send-long: ");
  await page.locator("#lp-goal").fill("Test what the page lists; change nothing");
  await page.locator("#lp-done").fill("Every check was tried");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ report: true, checks: "docs/checks.md", cwd: "/Users/me/web" });
});

test("a loop that tells the Desk lead can watch a log: Choose… keeps the log's path, its rules are saved with it (#1407)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await expect(page.locator("#lp-watch-log")).toHaveCount(0);
  await page.locator('[data-lp-set="report:tell"]').click();
  await page.locator("#lp-cwd").fill("/Users/me/web");
  await cue.override("pick_file", () => "/Users/me/web/logs/sends.log");
  await page.locator("[data-lp-watch-pick]").click();
  await expect(page.locator("#lp-watch-log")).toHaveValue("logs/sends.log");
  await page.locator("#lp-watch-rules").fill("slow-send: total=(\\d+)ms > 10000\nnever-taken: taken=never");
  await expect(page.locator(".lp-form")).toContainText("Each rule's lines come to the Desk lead as one problem");
  if (process.env.OUT) await page.locator(".lp-form").screenshot({ path: `${process.env.OUT}/watch-log.png` });
  await page.locator("#lp-goal").fill("Read the send log; change nothing");
  await page.locator("#lp-done").fill("The log was read");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ report: true, watch_log: "logs/sends.log", watch_rules: "slow-send: total=(\\d+)ms > 10000\nnever-taken: taken=never" });
});

test("a loop written in the form is saved with its check and shown as a row under Not run; its page has Start and its rules", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await page.locator("#lp-goal").fill("Make the suite pass");
  await page.locator("#lp-done").fill("The whole suite passes");
  await page.locator("#lp-rounds").fill("3");
  await page.locator('[data-lp-set="green:commit"]').click();
  // The check box starts empty here (this scenario's project has no folder the fake knows); typed by hand.
  await page.locator("#lp-check").fill("cargo test");
  await page.locator("[data-lp-save]").click();
  // The only loop is a row under Not run: its name (no name given: its goal's start). Nothing needs you.
  await expect(page.locator(".lpv-row")).toHaveCount(1);
  await expect(page.locator(".lpv-left .dk-gh")).toHaveText(["Not run 1"]);
  await expect(page.locator(".lpv-row .dk-nm")).toHaveText("Make the suite pass");
  await expect(page.locator(".lpv-row .dk-st i.ask")).toHaveCount(0);
  await expect(page.locator(".lpv-left .dk-sub")).toHaveText("1 loop");
  await expect(page.locator(".lpv-right .dk-pnr")).toHaveText("Nothing needs you");
  const saved = (await cue.called("loop_save")).args.l;
  expect(saved).toMatchObject({ name: "", summary: "", plan: [], goal: "Make the suite pass", done_when: "The whole suite passes", check_cmd: "cargo test", max_rounds: 3, on_green: "commit" });
  // Its page: Start, not run yet; its Rules say how it stops and what happens once it passes.
  await page.locator(".lpv-row").click();
  await expect(nameOf(page)).toHaveText("Make the suite pass");
  await expect(actsOf(page)).toHaveText(["Start"]);
  await expectNow(page, "Not run yet", "once");
  await tab(page, "rules");
  await expect(sideOf(page).locator(".lpv-body")).toContainText("3 rounds · 45 min · $10.");
  await expect(sideOf(page).locator(".lpv-body")).toContainText("It commits on its branch");
});

test("an empty goal and done-when keep the form open and name what's missing; words in the command box are refused", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await page.locator("[data-lp-save]").click();
  await expect(page.locator(".lp-foot .lp-err")).toHaveText("2 things to fix before it can be saved.");
  await expect(page.locator(".lp-form")).toContainText("Say what the loop is for.");
  await expect(page.locator(".lp-form")).toContainText("Say when it's done, in plain words.");
  await page.locator("#lp-goal").fill("x");
  await expect(page.locator(".lp-foot .lp-err")).toHaveText("1 thing to fix before it can be saved.");
  // Done when, said as a command: never run in a shell; the box says where it belongs.
  await page.locator("#lp-done").fill("The sync shows green");
  await page.locator("#lp-check").fill("I want the sync to come up as green on the menu bar");
  await expect(page.locator(".lp-form")).toContainText("That reads as words, not a command");
  await page.locator("#lp-check").fill("");
  await expect(page.locator(".lp-foot .lp-err")).toHaveCount(0);
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ goal: "x", done_when: "The sync shows green", check_cmd: "" });
});

test("With no loop open, the middle asks what a loop should do; the + beside Loops brings it back; a starter fills the box", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  const ask = page.locator(".lpv-mid .lpv-ask");
  await expect(ask.locator(".lpv-ask-h")).toHaveText("What should a loop do for you?");
  await expect(page.locator(".lpv-left [data-lp-qa]")).toHaveCount(0);
  await rowOf(page, "l2").click();
  await expect(ask).toHaveCount(0);
  // No + in the list (#987): + New ▾ → New loop brings the ask back.
  await expect(page.locator(".lpv-left [data-lp-ask-open]")).toHaveCount(0);
  await page.locator("[data-new-menu]").click();
  await page.locator(".nw-pop [data-lp-ask-open]").click();
  await expect(ask).toBeVisible();
  await expect(page.locator(".lpv-row.on")).toHaveCount(0);
  // The suggestions are the chat's quick-phrase pills.
  await expect(ask.locator(".quick .qp[data-lp-ask-start]")).toHaveText(["Fix until the tests pass", "Check every morning", "Find problems, don't fix"]);
  // The folder is Cue's own dropdown, not the system's menu.
  await expect(ask.locator("select")).toHaveCount(0);
  await ask.locator(".csel-b").click();
  await expect(ask.locator(".csel-pop .csel-o").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(ask.locator(".csel-pop")).toHaveCount(0);
  await ask.locator("[data-lp-ask-start]").first().click();
  const box = ask.locator('textarea[data-text="lp-ask"]');
  await expect(box).toHaveValue("Keep fixing until the tests pass: ");
  await expect(box).toBeFocused();
});

test("Draft it starts a hosted Claude chat in the folder, told to write a cue-loop block; its Draft row opens with its chat", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  const sid = await page.evaluate(() => state.sessions[0].session_id);
  await cue.override("new_session", (_args, sid) => ({ session_id: sid, detail: "Started Claude Code, runs in Cue" }), sid);
  await toLoops(page);
  const box = page.locator('.lpv-ask textarea[data-text="lp-ask"]');
  await box.fill("Keep the docs links working");
  await box.press("Enter");
  const call = await cue.called("new_session");
  expect(call.args).toMatchObject({ agent: "claude" });
  expect(call.args.message).toContain("I need a loop: Keep the docs links working");
  expect(call.args.message).toContain("cue-loop block");
  await expect(page.locator(".lpv-left .dk-gh").first()).toHaveText("Draft 1");
  await expect(page.locator(`.lpv-row[data-lp-sel="ask:${sid}"]`)).toHaveClass(/\bon\b/);
  await expect(page.locator(`.lpv-mid[data-loop-ask="${sid}"]`)).toBeVisible();
  // Not now: the row goes, back to the ask; the chat itself stays.
  await page.locator(".lpv-right [data-lp-ask-drop]").click();
  await expect(page.locator(`.lpv-row[data-lp-sel="ask:${sid}"]`)).toHaveCount(0);
  await expect(page.locator(".lpv-mid .lpv-ask")).toBeVisible();
});

// #1037: Start loop on a Draft row's card opens the new loop's own page, picked in the list (not back to the ask once the
// saved loops are read and its row changes from the run's key to the loop's).
test("Start loop on a Draft row's card opens the new loop's page, picked in the list", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  const sid = await page.evaluate(() => state.sessions[0].session_id);
  await cue.override("new_session", (_args, sid) => ({ session_id: sid, detail: "Started Claude Code, runs in Cue" }), sid);
  await toLoops(page);
  const box = page.locator('.lpv-ask textarea[data-text="lp-ask"]');
  await box.fill("Keep the docs links working");
  await box.press("Enter");
  await expect(page.locator(`.lpv-mid[data-loop-ask="${sid}"]`)).toBeVisible();
  const d = { name: "Docs links", project: "web", folder: "/Users/me/web", goal: "Keep the docs links working", done_when: "no link is broken", check: "npm test", decisions: "none", rounds: 3, time_min: 30, spend_usd: 5 };
  await cue.change((st, a) => {
    const s = st.sessions.find((x) => x.session_id === a.sid);
    s.thread.push({ role: "agent", text: `Here it is.\n\n\`\`\`cue-loop\n${JSON.stringify(a.d)}\n\`\`\``, at_ms: Date.now() });
  }, { sid, d });
  const start = page.locator(`.lpv-mid[data-loop-ask="${sid}"] .lp-rec [data-lp-dstart]`);
  await expect(start).toHaveText("Start loop");
  await start.click();
  await cue.called("loop_start_draft");
  const ids = await page.evaluate(() => ({ run: loopRuns[0].id, loop: loopRuns[0].loop_id }));
  await expect(pageOf(page)).toHaveAttribute("data-loop-page", ids.loop);
  await expect(pageOf(page)).toHaveAttribute("data-run", ids.run);
  await expect(nameOf(page)).toHaveText("Docs links");
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", ids.loop);
  await expect(rowOf(page, `ask:${sid}`)).toHaveCount(0);
  // Drawn again once the saved loops are read: still its page.
  await page.evaluate(() => renderMain());
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", ids.loop);
  await expect(page.locator(".lpv-mid .lpv-ask")).toHaveCount(0);
});

test("Start runs the loop and opens it in Loops, picked, on its run; Delete, on its Rules, takes a second press", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  // Neither ran: two rows under Not run, the newer first.
  await expect(page.locator(".lpv-left .dk-gh")).toHaveText(["Not run 2"]);
  await expect(page.locator(".lpv-row")).toHaveCount(2);
  await expect(page.locator(".lpv-row").first()).toHaveAttribute("data-lp-sel", "l2");
  await rowOf(page, "l2").click();
  await sideOf(page).locator(".lpv-rcb [data-lp-start]").click();
  expect((await cue.called("loop_start")).args).toMatchObject({ id: "l2" });
  const run = await page.evaluate(() => loopRuns[0].id);
  await expect(pageOf(page)).toHaveAttribute("data-loop-page", "l2");
  await expect(pageOf(page)).toHaveAttribute("data-run", run);
  await expect(nameOf(page)).toHaveText("Parser tests green");
  await expectNow(page, "Working", "round 1 of 3");
  await expect(askOf(page)).toHaveCount(0);
  // Pause and Stop top right; no Start while it runs. Its row is under Running, still lit; the list says one runs.
  await expect(actsOf(page)).toHaveText(["Pause", "Stop"]);
  await expect(page.locator(".lpv-left .dk-gh")).toHaveText(["Running 1", "Not run 1"]);
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "l2");
  await expect(page.locator(".lpv-left .dk-sub")).toHaveText("2 loops · 1 running");
  // Delete l1, from its Rules.
  await rowOf(page, "l1").click();
  await tab(page, "rules");
  await page.locator("[data-lp-del]").click();
  await expect(page.locator("[data-lp-del]")).toHaveText("Delete it");
  expect(await cue.calls("loop_delete")).toEqual([]);
  await page.locator("[data-lp-del]").click();
  await cue.called("loop_delete", { id: "l1" });
  await expect(rowOf(page, "l1")).toHaveCount(0);
  await expect(page.locator(".lpv-row")).toHaveCount(1);
  await expect(pageOf(page)).toHaveCount(0);
});

test("Start, then its session reaches the window: Loops stays, and the right panel offers its chat", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l2").click();
  await sideOf(page).locator(".lpv-rcb [data-lp-start]").click();
  await cue.called("loop_start", { id: "l2" });
  const run = await page.evaluate(() => ({ id: loopRuns[0].id, sid: loopRuns[0].session_id }));
  // Its session isn't the window's yet.
  await expect(page.locator(".lpv-mid .dk-ended")).toHaveText("Its chat has closed.");
  // The session arrives (a new state, no click): still Loops, still its page, its chat in the middle; no Open its
  // session over it (#1011: that's already its chat).
  await cue.change((st, sid) => { st.sessions.push({ ...st.sessions[0], session_id: sid, project: "api", name: "Parser tests green", state: "working", thread: [], team: [], since_ms: st.sessions[0].since_ms }); }, run.sid);
  await expect(page.locator(".lpv-mid .lpv-stabs")).toBeVisible();
  await expect(pageOf(page)).toHaveAttribute("data-run", run.id);
  await expect(page.locator(".lpv-mid .lpv-dkh")).not.toContainText("Open its session");
  await expect(page.locator(".lpv-mid [data-lp-chat]")).toHaveCount(0);
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
});

test("a running loop shows once, and Start never runs it twice", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  await toLoops(page);
  // l1 runs (r3, working); two runs of loops no longer saved wait on you; l2 never ran.
  await expect(page.locator(".lpv-left .dk-sub")).toHaveText("4 loops · 1 running · 2 need you");
  await expect(page.locator(".lpv-row")).toHaveCount(4);
  await expect(rowOf(page, "l1")).toHaveCount(1);
  await rowOf(page, "l1").click();
  await expect(pageOf(page)).toHaveAttribute("data-run", "r3");
  await expect(sideOf(page).locator(".lpv-rcb [data-lp-start]")).toHaveCount(0);
  await rowOf(page, "l2").click();
  await expect(sideOf(page).locator(".lpv-rcb [data-lp-start]")).toHaveCount(1);
  // A Start left over for it (a second click on a page drawn before it ran) opens its run instead of a second one.
  await page.evaluate(() => lpStart("l1"));
  await expect(pageOf(page)).toHaveAttribute("data-run", "r3");
  // The run goes by its loop's name; l1 was saved before names, so its goal's start.
  await expect(nameOf(page)).toHaveText("Make npm test pass on this…");
  expect(await cue.calls("loop_start")).toEqual([]);
  // Cue refuses it too, when the window hasn't heard of the run yet: said, and nothing starts.
  await page.evaluate(() => { loopRuns = loopRuns.filter((r) => r.loop_id !== "l1"); });
  await page.evaluate(() => lpStart("l1"));
  await expect(page.locator(".toast")).toContainText("Couldn't start it: It's already running: Open it");
  expect((await cue.calls("loop_start")).map((c) => c.error)).toEqual(["It's already running: Open it"]);
});

test("rows go under Needs you, Running and Not run, counted on the tab; a row picked lights where it is and nothing moves", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  await expect(page.locator('[data-view="loops"]')).toHaveText("Loops");
  await toLoops(page);
  // Needs you first (the one that ended last first, each with its red dot), then Running, then Not run.
  await expect(page.locator(".lpv-left .dk-gh")).toHaveText(["Needs you 2", "Running 1", "Not run 1"]);
  expect(await page.locator(".lpv-row").evaluateAll((rs) => rs.map((r) => r.dataset.lpSel))).toEqual(["r5", "r4", "l1", "l2"]);
  await expect(page.locator(".lpv-row .dk-st i.ask")).toHaveCount(2);
  await expect(rowOf(page, "r5").locator(".dk-st i.ask")).toHaveCount(1);
  await expect(rowOf(page, "r5").locator(".dk-s2 > .dk-w")).toHaveText("api · stopped");
  await expect(rowOf(page, "r4").locator(".dk-s2 > .dk-w")).toHaveText("web · result waiting");
  await expect(rowOf(page, "l1").locator(".dk-s2 > .dk-w")).toHaveText("web · round 2 of 3");
  // Nothing picked: the day's summary, and the oldest thing that waits on you, answerable there.
  await expect(page.locator(".lpv-row.on")).toHaveCount(0);
  await expect(page.locator(".lpv-right .dk-pnr")).toHaveText("2 need you · 1 running");
  await expect(page.locator(".lpv-right .lpv-drow")).toHaveCount(3);
  await expect(page.locator(".lpv-right .lpv-for")).toHaveText("Fix the failing export tests ›");
  await expect(dayAskOf(page).locator(".act-head")).toHaveText("Ready to review");
  await expect(dayAskOf(page).locator(".row-btns .btn")).toHaveText(["Discard", "Diff", "Send fixes", "Commit"]);
  const where = () => page.locator(".lpv-row").evaluateAll((cs) => cs.map((c) => `${c.dataset.lpSel}@${Math.round(c.getBoundingClientRect().top)},${Math.round(c.getBoundingClientRect().left)}`));
  const before = await where();
  await rowOf(page, "r4").click();
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "r4");
  await expect(pageOf(page)).toHaveAttribute("data-loop-page", "r4");
  // Nothing moved; the lit row takes the selected fill, and nothing has a left edge unlike its right (a stripe); the
  // ask card's even outline is not one.
  await expect.poll(where).toEqual(before);
  const lookOf = () => page.locator(".lpv-row.on").evaluate((el) => { const s = getComputedStyle(el), probe = document.createElement("i"); probe.style.color = "var(--sel)"; document.body.append(probe); const sel = getComputedStyle(probe).color; probe.remove(); return { bg: s.backgroundColor, sel }; });
  await expect.poll(async () => { const l = await lookOf(); return l.bg !== "" && l.bg === l.sel; }).toBe(true);
  // (Read in one go: the page may draw again between finding an element and reading it.)
  await expect.poll(() => page.locator(".lpv-row, .lpv-left, .lpv-drow, .dk-ask").evaluateAll((cs) => cs.filter((el) => { const s = getComputedStyle(el); return s.borderLeftStyle !== "none" && s.borderLeftWidth !== "0px" && (s.borderLeftWidth !== s.borderRightWidth || s.borderLeftColor !== s.borderRightColor || s.borderLeftStyle !== s.borderRightStyle); }).length)).toBe(0);
  // The right column's top has no ‹ back: it is the loop's own card, as the Desk's item card.
  await expect(page.locator(".lpv-right .lpv-rhd")).toHaveCount(1);
  await expect(page.locator(".lpv-right .lpv-rhd button.dk-back")).toHaveCount(0);
  await expect(page.locator(".lpv-right .lpv-rhd b")).toHaveText("This loop");
  // A line in the day's summary (nothing picked, as the page first opens) picks its loop the same way.
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  await toLoops(page);
  await expect(page.locator(".lpv-row.on")).toHaveCount(0);
  await page.locator('.lpv-right .lpv-drow[data-lp-sel="r5"]').click();
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "r5");
  await expect.poll(where).toEqual(before);
  // Its stop's first choices in the card at its foot.
  await expect(askOf(page).locator(".row-btns .btn")).toHaveText(["Discard", "Diff", "Take over", "Send fixes"]);
});

test("a run's page: its steps top to bottom with each check, Pause and Stop", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  await tab(page, "rounds");
  // Setup first, then each round as it went, the one under way marked now, the round still to come last.
  await expect(sideOf(page).locator(".lpv-step > .lpv-k")).toHaveText(["setup", "round 1", "round 2now", "round 3"]);
  await expect(sideOf(page).locator(".lpv-step").nth(1)).toContainText("2 failing");
  await expect(sideOf(page).locator(".lpv-step").nth(1).locator(".lpv-out")).toContainText("parser::keeps_quotes");
  await expect(sideOf(page).locator(".lpv-step").nth(2).locator(".lpv-now")).toHaveCount(1);
  // Pause and Stop are under Now.
  await tab(page, "now");
  await sideOf(page).locator('.lpv-rcb [data-lp-act="pause"]').click();
  await cue.called("loop_act", { id: "r1", act: "pause" });
  await expect(sideOf(page).locator('.lpv-rcb [data-lp-act="resume"]')).toBeVisible();
  await expectNow(page, "Paused");
  await sideOf(page).locator('.lpv-rcb [data-lp-act="stop"]').click();
  await cue.called("loop_act", { id: "r1", act: "stop" });
  await expectNow(page, "Stopped");
});

test("Now's Changed: each file in plain type, a click opens its diff over the page (#959)", async ({ cue, page }) => {
  // r2: green after 2 rounds, its two changed files (tests/ui/fakes/loops.js).
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r2").click();
  const files = sideOf(page).locator(".lpv-file");
  await expect(files).toHaveText(["src/parser.rs", "tests/parser.rs"]);
  // Body type, not the code font or bold.
  const look = await files.first().evaluate((el) => { const s = getComputedStyle(el), b = getComputedStyle(document.body); return { family: s.fontFamily === b.fontFamily, size: s.fontSize === b.fontSize, weight: s.fontWeight }; });
  expect(look).toEqual({ family: true, size: true, weight: "400" });
  await files.nth(1).click();
  await cue.called("loop_run_diff", { id: "r2" });
  await expect(page.locator(".dov .dov-f")).toHaveCount(2);
  await expect(page.locator(".dov-fh .dov-p")).toHaveText("tests/parser.rs");
  await expect(page.locator(".dov .dov-lines .a").first()).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".dov")).toHaveCount(0);
});

test("every Diff of a loop opens the run's own changes over the page, never its session's Files tab (#976)", async ({ cue, page }) => {
  // r2 (Fix the failing export tests, green) and r3 (stopped): each with its two changed files since it began
  // (tests/ui/fakes/loops.js, ?runs=all).
  const expectLayer = async (id) => {
    await cue.called("loop_run_diff", { id });
    const dov = page.locator(".dov");
    await expect(dov.locator(".dov-sub")).toHaveText("Changed since it began");
    await expect(dov.locator(".dov-f .dov-p")).toHaveText(["src/parser.rs", "tests/parser.rs"]);
    // An added line ("a", as the overlay draws it: diff.js dvLines; ".add" matched nothing).
    await expect(dov.locator(".dov-lines .a").first()).toBeVisible();
    await expect(page.locator(".stab.on", { hasText: "Files" }), "not the session's Files tab").toHaveCount(0);
    await page.keyboard.press("Escape");
    await expect(page.locator(".dov")).toHaveCount(0);
  };
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  // Loops: the review card at a run's foot (Discard, Diff, Send fixes, Commit), and a stop's card.
  await toLoops(page);
  await rowOf(page, "r2").click();
  await askOf(page).getByRole("button", { name: "Diff", exact: true }).click();
  await expectLayer("r2");
  // The stopped run of ?runs=all is r3 (Make the date tests pass; r1 is the one still working, no card at its end).
  await rowOf(page, "r3").click();
  await askOf(page).getByRole("button", { name: "Diff", exact: true }).click();
  await expectLayer("r3");
});

test("Now's Done when and values read in plain body type, not bold (#973)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  const now = sideOf(page).locator(".lpv-body.lpv-now");
  const done = now.locator(".lpv-sec").filter({ has: page.locator(".lpv-rh", { hasText: "Done when" }) }).locator(".lpv-txt");
  const look = await done.evaluate((el) => { const s = getComputedStyle(el), b = getComputedStyle(document.body); return { size: s.fontSize === b.fontSize, weight: s.fontWeight }; });
  expect(look).toEqual({ size: true, weight: "400" });
  // Only the section heads and the state word ("Working") are bold; every other text on Now is normal weight.
  const bold = await now.evaluate((root) => [...root.querySelectorAll("*")]
    .filter((el) => [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()))
    .filter((el) => !el.closest(".lpv-rh, .lpv-nowr > b, button") && +getComputedStyle(el).fontWeight >= 600)
    .map((el) => el.textContent.trim()));
  expect(bold).toEqual([]);
});

test("the result: green offers Commit; a stop offers Send fixes", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r2").click();
  await expect(askOf(page).locator(".act-head")).toHaveText("Ready to review");
  await expect(askOf(page).locator(".qtext")).toHaveText("Passed after 2 rounds.");
  await expect(askOf(page).locator(".why")).toContainText("npm test passes after 2 rounds. Nothing is committed yet.");
  await expect(askOf(page).locator(".why")).toContainText("2 files · src/parser.rs, tests/parser.rs");
  await askOf(page).locator('[data-lp-act="commit"]').click();
  await cue.called("loop_act", { id: "r2", act: "commit" });
  await rowOf(page, "r3").click();
  await expect(askOf(page).locator(".act-head")).toHaveText("Stopped");
  await askOf(page).locator("[data-lp-fix-open]").click();
  await page.locator("#lp-fix").fill("trim before quoting");
  await page.locator('[data-lp-act="fixes"]').click();
  await cue.called("loop_act", { id: "r3", act: "fixes", text: "trim before quoting" });
  await expectNow(page, "Working", "round 3 of 3");
});

test("Discard on a stopped run, and on a green one, asks once more before it puts the folder back", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r3").click();
  await askOf(page).locator("[data-lp-disc]").click();
  expect(await cue.calls("loop_act")).toEqual([]);
  await expect(askOf(page).locator('[data-lp-act="discard"]')).toHaveText("Discard: undo 2 files in its folder (kept in git first)");
  await askOf(page).locator('[data-lp-act="discard"]').click();
  await cue.called("loop_act", { id: "r3", act: "discard" });
  await expect(page.locator(".toast")).toContainText("Discarded: its folder is back as it was");
  await expectNow(page, "Discarded");
  await rowOf(page, "r2").click();
  await askOf(page).locator("[data-lp-disc]").click();
  await askOf(page).locator('[data-lp-act="discard"]').click();
  await cue.called("loop_act", { id: "r2", act: "discard" });
});

test("each stop's card has its own first choices: no progress, spend, shared files, edited tests, the reviewer", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=stops" });
  await toLoops(page);
  const btns = (key) => rowOf(page, key).click().then(() => askOf(page).locator(".row-btns .btn"));
  await expect(await btns("r1")).toHaveText(["Discard", "Diff", "Change the plan", "Take over"]);
  await expect(askOf(page).locator(".act-head")).toHaveText("Stuck: no progress");
  await expect(await btns("r2")).toHaveText(["Discard", "Diff", "Take over", "Send fixes"]);
  await expect(askOf(page).locator(".act-head")).toHaveText("Out of budget");
  await expect(await btns("r3")).toHaveText(["Discard", "Diff", "Leave those files out", "Wait for Lint sweep"]);
  await expect(askOf(page).locator(".qtext")).toHaveText("It changed the files ui/core.js and ui/styles/board.css that Lint sweep is changing too.");
  await askOf(page).locator('[data-lp-act="leave"]').click();
  await cue.called("loop_act", { id: "r3", act: "leave" });
  await expect(await btns("r4")).toHaveText(["Discard", "Diff", "Take over", "Fine, continue"]);
  // Wait for the other: the run is held, and says so.
  await cue.open("board-waiting", { frozen: true, flags: "runs=stops" });
  await toLoops(page);
  await rowOf(page, "r3").click();
  await askOf(page).locator('[data-lp-act="wait"]').click();
  await cue.called("loop_act", { id: "r3", act: "wait" });
  await expect(rowOf(page, "r3").locator(".dk-s2 > .dk-w")).toHaveText("api · waiting");
});

test("a green run on main commits on a new branch", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=stops" });
  await toLoops(page);
  await rowOf(page, "r6").click();
  await expect(askOf(page).locator(".act-head")).toHaveText("Ready to review");
  await expect(askOf(page).locator("[data-lp-branch-open]")).toHaveText("Commit on a new branch");
  await askOf(page).locator("[data-lp-branch-open]").click();
  await expect(page.locator("#lp-branch")).toHaveValue(/^loop\/export-to-csv-\d{4}$/);
  await page.locator("#lp-branch").fill("loop/csv");
  await askOf(page).locator('[data-lp-act="commit"]').click();
  expect((await cue.called("loop_act")).args).toMatchObject({ id: "r6", act: "commit", text: "loop/csv" });
});

// A running loop's session has no card on the Board since cbf06d50d7 (board/desk_cards.js loopsOwn: it's the Loops
// view's until its run ends), so no chip under its name there either. Since #1113 no loop is a card on the Board at
// all, not even a stop or a green run: what waits on you stays on the loop's page and the Loops tab, and the Board's
// Loops drawer, folded under Desks, lists every loop and opens it.
test("loops sit in the Board's folded Loops drawer, never as cards in Newest first; a line opens its run in Loops (#1113)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all&chip=1" });
  await expect(page.locator(".lp-wait")).toHaveCount(0);
  await expect(page.locator(".col-waiting")).not.toContainText("All checks pass");
  await expect(page.locator(".col-waiting")).not.toContainText("Make the date tests pass");
  await expect(page.locator('.board [data-session="eng"]')).toHaveCount(0);
  await expect(page.locator(".lp-chip")).toHaveCount(0);
  // The drawer: folded, right under Desks' place, its count every loop of ?runs=all (each run's loop is no saved one).
  const head = page.locator('.sec-loops [data-fold="loops"]');
  await expect(head).toHaveText(/LOOPS\s*3$/);
  await expect(head).toHaveAttribute("aria-expanded", "false");
  await expect(page.locator(".col-sessions .sec-drawer").first()).toHaveClass(/sec-loops/);
  await expect(page.locator(".sec-loops [title]")).toHaveCount(0);
  await head.click();
  const lines = page.locator(".sec-loops .lp-bline");
  await expect(lines).toHaveCount(3);
  await expect(lines.filter({ hasText: "Fix the failing export tests" }).locator("svg.lp-ic")).toHaveCount(1);
  // The Loops tab is a plain word like Board, Read and the rest: no icon, its count kept.
  await expect(page.locator('[data-view="loops"] svg')).toHaveCount(0);
  await expect(page.locator('[data-view="loops"]')).toHaveText(/^Loops\d*$/);
  // A line opens Loops with the run's row picked and the run on its page; never a crew page.
  await lines.filter({ hasText: "Fix the failing export tests" }).click();
  await expect(page.locator('[data-view="loops"]')).toHaveClass(/\bon\b/);
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "r2");
  await expect(pageOf(page)).toHaveAttribute("data-run", "r2");
});

test("the Loops drawer lists the five latest loops and N more; their order holds while it stays open, afresh once folded (#1113)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  const runs = (moved) => page.evaluate((moved) => {
    loopRuns = Array.from({ length: 7 }, (_, i) => ({ id: `rr${i}`, loop_id: `gone${i}`, session_id: `s${i}`, project: "", goal: `Loop ${i}`, status: "committed", round: 1, max_rounds: 3, rounds: [], created_ms: 1000 + i, updated_ms: i === moved ? 9999 : 1000 + i, ended_ms: 1000 + i }));
    renderMain();
  }, moved);
  await runs(-1);
  const head = page.locator('[data-fold="loops"]');
  await expect(head).toHaveText(/LOOPS\s*7$/);
  await head.click();
  const keys = () => page.locator(".sec-loops [data-lp-line]").evaluateAll((ls) => ls.map((l) => l.dataset.lpLine));
  await expect.poll(keys).toEqual(["rr6", "rr5", "rr4", "rr3", "rr2"]);
  await expect(page.locator(".sec-loops .dkw-all")).toHaveText(/2 more in Loops/);
  // rr0 moves: the open drawer keeps its lines where they were.
  await runs(0);
  expect(await keys()).toEqual(["rr6", "rr5", "rr4", "rr3", "rr2"]);
  // Folded and opened again: the latest first.
  await head.click();
  await head.click();
  await expect.poll(keys).toEqual(["rr0", "rr6", "rr5", "rr4", "rr3"]);
  await page.locator(".sec-loops .dkw-all").click();
  await expect(page.locator('[data-view="loops"]')).toHaveClass(/\bon\b/);
});

test("round dots: filled done, ringed under way, open to go; past 8 rounds only the words; the icon still with reduced motion", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all&chip=1" });
  const dots = (r) => page.evaluate((r) => { const d = document.createElement("div"); d.innerHTML = lpDots(r); return [...d.querySelectorAll("i")].map((i) => i.className || "o").join(""); }, r);
  expect(await dots({ status: "working", round: 2, max_rounds: 3 })).toBe("dco");
  expect(await dots({ status: "stopped", stop: "rounds", round: 3, max_rounds: 3 })).toBe("ddd");
  // Once it ended, its dots are the rounds it took: none left open to read as still to come.
  expect(await dots({ status: "green", round: 2, max_rounds: 5 })).toBe("dd");
  expect(await page.evaluate(() => lpRoundWords({ status: "green", round: 2, max_rounds: 3 }))).toBe("2 rounds");
  expect(await dots({ status: "working", round: 0, max_rounds: 2 })).toBe("oo");
  expect(await dots({ status: "working", round: 8, max_rounds: 8 })).toBe("dddddddc");
  expect(await dots({ status: "working", round: 9, max_rounds: 12 })).toBe("");
  expect(await page.evaluate(() => lpRoundWords({ status: "working", round: 9, max_rounds: 12 }))).toBe("round 9 of 12");
  expect(await page.evaluate(() => lpRoundWords({ status: "stopped", stop: "rounds", round: 3, max_rounds: 3 }))).toBe("used all 3 rounds");
  // The page opens still (tests/ui/load.js ?still=1); without that, the dot travels round the ring unless motion is
  // reduced. The ring turns round its own center, so the dot stays on it.
  await page.evaluate(() => [...document.querySelectorAll("style")].filter((s) => s.textContent.includes("animation:none!important")).forEach((s) => s.remove()));
  // The running loop's icon on its card in its lead's chat (no Board chip since cbf06d50d7).
  await openLoopChat(page, "r1", "eng");
  const ic = page.locator(".active-pane .lp-rec-top .lp-rec-name svg.lp-ic.run g");
  const turning = () => ic.evaluate((g) => getComputedStyle(g).animationName);
  expect(await turning()).toBe("lp-turn");
  expect(await ic.evaluate((g) => getComputedStyle(g).transformOrigin)).toBe("8px 8px");
  await page.emulateMedia({ reducedMotion: "reduce" });
  expect(await turning()).toBe("none");
});

test("the empty Loops page asks what a loop should do, with three starters; + New ▾ → New loop opens it from anywhere", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await page.locator("[data-new-menu]").click();
  await expect(page.locator(".nw-pop [data-lp-ask-open]")).toHaveText("New loop");
  await page.locator(".nw-pop [data-lp-ask-open]").click();
  const ask = page.locator(".lpv-mid .lpv-ask");
  await expect(ask.locator(".lpv-ask-h")).toHaveText("What should a loop do for you?");
  await expect(ask.locator("[data-lp-ask-start]")).toHaveCount(3);
  await expect(ask.locator('textarea[data-text="lp-ask"]')).toBeFocused();
});

test("Make this a loop starts from the same limits as New loop: 5 rounds, 45 min, $10", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await page.evaluate(() => lpDraft("api"));
  await expect(page.locator("#lp-rounds")).toHaveValue("5");
  await expect(page.locator("#lp-time")).toHaveValue("45");
  await expect(page.locator("#lp-spend")).toHaveValue("10");
  await page.locator("[data-lp-close]").first().click();
  await openNewLoop(page);
  await expect(page.locator("#lp-rounds")).toHaveValue("5");
  await expect(page.locator("#lp-time")).toHaveValue("45");
  await expect(page.locator("#lp-spend")).toHaveValue("10");
});

test("templates fill New loop; a chat's draft opens it with where each line came from", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  // The empty page's template cards went with it (#987): a fresh New loop form's first line offers the same four.
  await openNewLoop(page);
  await expect(page.locator(".lp-tpl-line [data-lp-tpl]")).toHaveText(["Fix until green", "Build from a spec", "Bug bash over a list", "Keep a branch green"]);
  await page.locator('[data-lp-tpl="3"]').click();
  await expect(page.locator(".lp-form-top")).toContainText("from the template Keep a branch green");
  await expect(page.locator('[data-lp-set="every:daily"]')).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("#lp-at")).toHaveValue("02:00");
  await page.locator("[data-lp-close]").first().click();
  await page.evaluate(() => lpDraft("api"));
  await expect(page.locator("#lp-goal")).toHaveValue("Fix the date parser so the suite passes");
  await expect(page.locator(".lp-form")).toContainText("seen run in this chat at 14:02");
  await expect(page.locator("#lp-scope")).toHaveValue("src/dates.rs");
  await page.locator("#lp-spend").fill("80");
  await expect(page.locator(".lp-warn")).toHaveCount(0);
  await page.locator('[data-lp-mate-add]').click();
  await page.locator('[data-lp-mate="0:name"]').fill("hub");
  await page.locator('[data-lp-mate="0:files"]').fill("src/hub/**");
  await page.locator('[data-lp-set="reviewer:sonnet"]').click();
  await page.locator("#lp-done").fill("The date tests pass");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ session_id: "api", reviewer_model: "sonnet", spend_usd: 80, scope: ["src/dates.rs"], mates: [{ name: "hub", files: ["src/hub/**"] }] });
});

test("a recurring loop: under Needs you while a run waits, Let tonight's run go, answer, then Scheduled; its runs on its Runs tab; Pause schedule", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "sched=1&runs=sched" });
  await toLoops(page);
  // Today's run waits for your review: the loop is under Needs you. A result waiting doesn't hold the next run back
  // (src-tauri/src/hub/loops/loop_sched.rs).
  await expect(page.locator(".lpv-left .dk-gh")).toHaveText(["Needs you 1"]);
  const row = rowOf(page, "lsched");
  await expect(row.locator(".dk-s2 > .dk-w")).toHaveText("api · result waiting");
  await row.click();
  await expect(pageOf(page).locator(".dkh-m")).toHaveText("api · loop · every day 02:00");
  await expect(endOf(page).locator('[data-lp-act="let_next"]')).toHaveCount(0);
  // A run that asks you something holds the next (Cue skips a due time while it waits), and says so.
  await page.evaluate(() => { Object.assign(loopRuns[0], { status: "stopped", stop: "ask", why: "It asks you: Which config should I use?" }); renderMain(); });
  await expect(row.locator(".dk-s2 > .dk-w")).toHaveText("api · asks you");
  await expect(askOf(page).locator(".act-head")).toHaveText("Its lead asks you");
  await expect(askOf(page).locator(".qtext")).toHaveText("Which config should I use?");
  await expect(endOf(page)).toContainText("Its next run waits for your answer.");
  // Let tonight's run go: it starts at 02:00 anyway (src-tauri/src/hub/loops/loop_sched.rs loop_let_next); the question stays.
  await expect(endOf(page).locator('[data-lp-act="let_next"]')).toHaveText("Let tonight's run go");
  await endOf(page).locator('[data-lp-act="let_next"]').click();
  expect((await cue.called("loop_act", { act: "let_next" })).args.id).toBe(await page.evaluate(() => loopRuns[0].id));
  await expect(endOf(page).locator('[data-lp-act="let_next"]')).toHaveCount(0);
  await askOf(page).locator("[data-lp-answer]").fill("The first one");
  await askOf(page).locator('[data-lp-act="answer"]').click();
  expect((await cue.called("loop_act", { act: "answer" })).args).toMatchObject({ act: "answer", text: "The first one" });
  // Once it's done: nothing waits; it's under Scheduled, next tonight 02:00.
  await page.evaluate(() => { Object.assign(loopRuns[0], { status: "committed", stop: "" }); renderMain(); });
  await expect(page.locator(".lpv-left .dk-gh")).toHaveText(["Scheduled 1"]);
  await expect(row.locator(".dk-s2 > .dk-w")).toHaveText("api · next tonight 02:00");
  await expect(askOf(page)).toHaveCount(0);
  // All 13 runs on its Runs tab, newest first; one picked shows on the page.
  await tab(page, "runs");
  await expect(sideOf(page).locator(".lpv-run")).toHaveCount(13);
  await expect(sideOf(page).locator(".lpv-run.on")).toHaveCount(1);
  const second = await sideOf(page).locator(".lpv-run").nth(1).getAttribute("data-lpv-run");
  await sideOf(page).locator(".lpv-run").nth(1).click();
  await expect(pageOf(page)).toHaveAttribute("data-run", second);
  // Pause schedule, on its Rules.
  await tab(page, "rules");
  await page.locator("[data-lp-sched]").click();
  expect((await cue.called("loop_save")).args.l.schedule).toMatchObject({ every: "daily", paused: true });
});

test("a deleted loop's runs each keep a row of their own, each opening its run", async ({ cue, page }) => {
  // ?runs=sched without ?sched=1: the loop's 13 runs, the loop itself gone.
  await cue.open("board-waiting", { frozen: true, flags: "runs=sched" });
  await toLoops(page);
  const rows = page.locator(".lpv-row");
  await expect(rows).toHaveCount(13);
  const ids = await rows.evaluateAll((cs) => cs.map((c) => c.dataset.lpSel));
  expect(new Set(ids).size).toBe(13);
  const last = ids.at(-1);
  await rowOf(page, last).click();
  await expect(pageOf(page)).toHaveAttribute("data-run", last);
  await expect(nameOf(page)).toHaveText("Keep main green");
  // No loop to edit or delete: its Rules have no buttons; its Runs tab (always there since #952) has only this run.
  await tab(page, "rules");
  await expect(sideOf(page).locator("[data-lp-edit], [data-lp-del]")).toHaveCount(0);
  await expect(sideOf(page).locator('[data-lpv-tab="runs"] .n')).toHaveCount(0);
  await tab(page, "runs");
  await expect(sideOf(page).locator(".lpv-run")).toHaveCount(1);
  await expect(sideOf(page).locator(".lpv-run.on")).toHaveAttribute("data-lpv-run", last);
});

test("a loop whose folder Cue can't find asks for it on its page, and Choose folder… starts it there", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&nofolder=1" });
  await toLoops(page);
  await rowOf(page, "l1").click();
  await sideOf(page).locator(".lpv-rcb [data-lp-start]").click();
  await expect(sideOf(page).locator(".lp-nofolder")).toContainText("Cue couldn't find web's folder on this Mac.");
  await expect(page.locator(".toast")).toHaveCount(0);
  await sideOf(page).locator('[data-lp-choose="l1"]').click();
  await cue.called("loop_start", { id: "l1", cwd: "/Users/me/code/web" });
  await expect(nameOf(page)).toHaveText("Make npm test pass on this…");
  await expect(pageOf(page)).toHaveAttribute("data-run", await page.evaluate(() => loopRuns[0].id));
  await expect(sideOf(page).locator(".lp-nofolder")).toHaveCount(0);
});

test("New loop has the folder as a field: prefilled when known, Choose… fills it", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await expect(page.locator("#lp-cwd")).toHaveValue("/Users/me/code/agent-relay");
  await page.locator("[data-lp-cwd-pick]").click();
  await expect(page.locator("#lp-cwd")).toHaveValue("/Users/me/code/web");
  await page.locator("#lp-goal").fill("g");
  await page.locator("#lp-done").fill("The tests pass");
  await page.locator("#lp-check").fill("npm test");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l.cwd).toBe("/Users/me/code/web");
});

test("Edit rules opens the loop's form filled in; Save changes updates the same loop, Cancel leaves it", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l1").click();
  await tab(page, "rules");
  await sideOf(page).locator("[data-lp-edit]").click();
  await expect(page.locator(".lp-form-t")).toHaveText("Edit loop");
  await expect(page.locator("#lp-name")).toHaveValue("");
  await expect(page.locator("#lp-goal")).toHaveValue("Make npm test pass on this branch; don't change what the tests assert");
  await expect(page.locator("#lp-check")).toHaveValue("npm test");
  await page.locator("#lp-goal").fill("Make the web tests pass");
  await page.locator("#lp-check").fill("npm test -- web");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ id: "l1", goal: "Make the web tests pass", check_cmd: "npm test -- web", max_rounds: 5, on_green: "wait" });
  await expect(page.locator(".lpv-row")).toHaveCount(2);
  await expect(rowOf(page, "l1").locator(".dk-nm")).toHaveText("Make the web tests pass");
  // Still its page, its Rules saying the new check.
  await expect(pageOf(page)).toHaveAttribute("data-loop-page", "l1");
  await tab(page, "rules");
  await expect(sideOf(page).locator(".lpv-body")).toContainText("npm test -- web");
  // Cancel changes nothing.
  await sideOf(page).locator("[data-lp-edit]").click();
  await page.locator("#lp-goal").fill("something else");
  await page.locator(".lp-foot [data-lp-close]").click();
  await expect(rowOf(page, "l1").locator(".dk-nm")).toHaveText("Make the web tests pass");
  expect((await cue.calls("loop_save")).length).toBe(1);
});

test("Edit and save keep a loop's name, summary and plan; a new name is saved", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l2").click();
  await tab(page, "rules");
  await sideOf(page).locator("[data-lp-edit]").click();
  await expect(page.locator("#lp-name")).toHaveValue("Parser tests green");
  await expect(page.locator("#lp-summary")).toHaveValue("Get the parser's tests passing again, without changing what they check.");
  await page.locator("#lp-rounds").fill("4");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ id: "l2", name: "Parser tests green", summary: "Get the parser's tests passing again, without changing what they check.", plan: ["Run the tests; list what fails", "Fix the parser, not the tests", "Run them again until they pass"], max_rounds: 4 });
  await rowOf(page, "l2").click();
  await tab(page, "rules");
  await sideOf(page).locator("[data-lp-edit]").click();
  await page.locator("#lp-name").fill("Parser green again");
  await page.locator("[data-lp-save]").click();
  expect((await cue.calls("loop_save"))[1].args.l).toMatchObject({ id: "l2", name: "Parser green again", plan: ["Run the tests; list what fails", "Fix the parser, not the tests", "Run them again until they pass"] });
  await expect(rowOf(page, "l2").locator(".dk-nm")).toHaveText("Parser green again");
});

test("each loop once, a quiet line on where it is, its name never its goal; the words for where a run stands", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  await toLoops(page);
  // Each loop is one row.
  const keys = await page.locator(".lpv-row").evaluateAll((cs) => cs.map((c) => c.dataset.lpSel));
  expect(new Set(keys).size).toBe(keys.length);
  expect(keys.sort()).toEqual(["l1", "l2", "r4", "r5"]);
  // Running says so on its page, with its round and what it used of its limits; the loop that never ran has Start.
  await rowOf(page, "l1").click();
  await expectNow(page, "Working", "round 2 of 3");
  await rowOf(page, "l2").click();
  await expectNow(page, "Not run yet", "once");
  // The words for where a run stands, each piece as it is drawn (the chat's run line puts them together:
  // loop-draft.spec.mjs), and its time by its own clock.
  const run = (r) => ({ created_ms: 0, ended_ms: null, max_rounds: 5, ...r });
  const doing = (r) => page.evaluate((r) => lpDoing(r), run(r)), asks = (r) => page.evaluate((r) => lpAsks(r), run(r));
  const outcome = (r) => page.evaluate((r) => lpOutcome(r), run(r));
  const mins = (ms) => page.evaluate((ms) => lpMinWords(ms), ms);
  expect([await doing({ status: "working", round: 2 }), await mins(31 * 60000)]).toEqual(["round 2 of 5", "31 min"]);
  expect(await doing({ status: "working", round: 0 })).toBe("setting up");
  expect([await doing({ status: "paused", round: 2 }), await mins(65 * 60000)]).toEqual(["paused", "65 min"]);
  expect(await doing({ status: "held", round: 2 })).toBe("waiting");
  expect(await doing({ status: "limited", round: 2 })).toBe("usage limit");
  expect(await doing({ status: "committing", round: 2 })).toBe("committing");
  expect([await outcome({ status: "committed", round: 2 }), await mins(54 * 60000)]).toEqual(["committed", "54 min"]);
  // A stop with no known reason says just that, once.
  expect(await asks({ status: "stopped", stop: "", round: 2 })).toBe("stopped");
  expect(await asks({ status: "stopped", stop: "spend", round: 2 })).toBe("stopped · out of budget");
  expect(await page.evaluate(() => [lpOutcome({ status: "stopped", stop: "" }), lpOutcome({ status: "stopped", stop: "time" })])).toEqual(["stopped", "stopped: out of time"]);
  const pill = (stop) => page.evaluate((stop) => lpPill({ status: "stopped", stop, round: 2, max_rounds: 3 }), stop);
  expect(await pill("time")).toContain(">stopped · out of time<");
  expect(await pill("")).toContain(">stopped<");
  // A headline: the run's real outcome, from its state and checks; never what its lead last said (that goes under it).
  const head = (r) => page.evaluate((r) => lpBuilt({ max_rounds: 3, rounds: [], decisions: [], ...r }), r);
  expect(await head({ status: "committed", round: 1, check_cmd: "npm test", branch: "crew/rate-limits", rounds: [{ n: 1, said: "Round 1 is finished, and the copy you just approved had already been made." }] })).toBe("npm test passes after 1 round, committed on crew/rate-limits.");
  expect(await head({ status: "green", round: 2, check_cmd: "npm test" })).toBe("npm test passes after 2 rounds. Nothing is committed yet.");
  expect(await head({ status: "stopped", stop: "decide", round: 2, decisions: [{ status: "asking", text: "push the branch" }] })).toBe("It wants to push the branch, and waits for you first.");
  expect(await head({ status: "stopped", stop: "spend", round: 2, why: "It used its $5 before the check passed. More words." })).toBe("It used its $5 before the check passed.");
  // A named loop shows its name, never its goal or its command (they're on its Rules).
  await expect(rowOf(page, "l2").locator(".dk-nm")).toHaveText("Parser tests green");
  await expect(page.locator(".lpv-left")).not.toContainText("Fix the failing parser tests");
  await expect(page.locator(".lpv-left")).not.toContainText("pytest");
  await expect(pageOf(page).locator(".dkh")).not.toContainText("Fix the failing parser tests");
  // Ended runs: a thrown-away one says so; a run whose loop is gone goes by its own goal's start.
  await cue.open("board-waiting", { frozen: true, flags: "runs=more" });
  await toLoops(page);
  await expect(page.locator(".lpv-left .dk-sub")).toHaveText("3 loops · 2 need you");
  await expect(rowOf(page, "r3").locator(".dk-s2 > .dk-w")).toHaveText(/ · discarded$/);
  await expect(rowOf(page, "r1").locator(".dk-nm")).toHaveText("There's a sync plugin that copies…");
  await expect(rowOf(page, "r1").locator(".dk-s2 > .dk-w")).toHaveText("menubar · which check?");
  // The ask card's buttons are the stop's own first choices.
  await rowOf(page, "r2").click();
  await expect(nameOf(page)).toHaveText("Make the sync plugin show its…");
  await expect(askOf(page).locator(".act-head")).toHaveText("Went out of bounds: changed files outside its folder");
  await expect(askOf(page).locator(".row-btns .btn")).toHaveText(["Discard", "Diff", "Ask it to put them back", "They're fine: carry on"]);
  // Every stop goes under one of five headings.
  const heads = await page.evaluate(() => Object.keys(LP_STOP_WORDS).map((k) => [k, LP_STOP_HEAD[k]]));
  expect(heads.filter(([, h]) => !h)).toEqual([]);
  expect([...new Set(heads.map(([, h]) => h))].sort()).toEqual(["Broke", "Needs your answer", "Out of budget", "Stuck", "Went out of bounds"]);
});

test("a loop's page: its name and summary, Start, its rules with the goal and the check; once started, its run", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2" });
  await toLoops(page);
  await rowOf(page, "l2").click();
  await expect(nameOf(page)).toHaveText("Parser tests green");
  await expect(actsOf(page)).toHaveText(["Start"]);
  // This loop's own tabs (#952: what it decided is on Rounds, its notes and crew on Rules, its result at the chat's end).
  await expect(sideOf(page).locator("[data-lpv-tab]")).toHaveText(["Now", "Rounds", "Rules", "Runs"]);
  await tab(page, "rules");
  await expect(sideOf(page).locator(".lpv-body")).toContainText("pytest");
  await expect(sideOf(page).locator(".lpv-acts .btn")).toHaveText(["Edit rules", "Delete"]);
  await tab(page, "now");
  await sideOf(page).locator(".lpv-rcb [data-lp-start]").click();
  await cue.called("loop_start", { id: "l2" });
  // The run's page: the same name, its chat in the middle (its session isn't the window's yet here, as in "Start, then
  // its session reaches the window"), This loop on Now; on the Rounds tab, the round under way.
  await expect(nameOf(page)).toHaveText("Parser tests green");
  await expect(page.locator(".lpv-mid .dk-ended")).toHaveText("Its chat has closed.");
  await expect(sideOf(page).locator('[data-lpv-tab="now"]')).toHaveAttribute("aria-selected", "true");
  await tab(page, "rounds");
  await expect(sideOf(page).locator(".lpv-step", { hasText: /^round 1now/ })).toHaveCount(1);
});

test("Edit is on an ended loop's Rules, never on a running one's", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  await toLoops(page);
  // The running run is of loop l1: no Edit on its Rules while it runs.
  await rowOf(page, "l1").click();
  await tab(page, "rules");
  await expect(page.locator("[data-lp-edit]")).toHaveCount(0);
  await expect(sideOf(page).locator(".lpv-acts")).toContainText("Edit once this run ends.");
  await rowOf(page, "l2").click();
  await tab(page, "rules");
  await expect(page.locator("[data-lp-edit]")).toHaveCount(1);
});

test("an ended run's loop opens its form from Rules", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "sched=1&runs=sched" });
  await toLoops(page);
  await rowOf(page, "lsched").click();
  await tab(page, "runs");
  await sideOf(page).locator(".lpv-run").nth(1).click();
  await tab(page, "rules");
  await sideOf(page).locator("[data-lp-edit]").click();
  await expect(page.locator(".lp-form-t")).toHaveText("Edit loop");
  await expect(page.locator("#lp-goal")).toHaveValue("Keep main green");
  await expect(page.locator('[data-lp-set="every:daily"]')).toHaveAttribute("aria-pressed", "true");
});

test("a reviewer that couldn't run waits with Retry review", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=stops" });
  await toLoops(page);
  await rowOf(page, "r5").click();
  await expect(askOf(page).locator(".act-head")).toHaveText("Broke: the reviewer couldn't run");
  await expect(askOf(page).locator(".qtext")).toHaveText("The reviewer couldn't run: zsh: command not found: claude");
  await expect(askOf(page).locator(".row-btns .btn")).toHaveText(["Discard", "Diff", "Retry review"]);
  await askOf(page).locator('[data-lp-act="rereview"]').click();
  await cue.called("loop_act", { id: "r5", act: "rereview" });
});

test("loops waiting on you aren't among what ← → step through: they wait in Loops (#1113)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  expect(await page.evaluate(() => chipList("waiting").filter((x) => x.loop).length)).toBe(0);
});

/** Every loop icon in `root`: [circles, paths, whether it's stroked and filled in its own text color]. The one Loops
 *  mark (#697) is a thin ring with a filled dot at its upper right, in currentColor: two circles, no arrows. */
const icons = (root) => root.locator("svg.lp-ic").evaluateAll((ss) => ss.map((s) => {
  const [ring, dot] = s.querySelectorAll("circle");
  const ink = getComputedStyle(s).color;
  return [s.querySelectorAll("circle").length, s.querySelectorAll("path").length, ring && dot ? getComputedStyle(ring).stroke === ink && getComputedStyle(dot).fill === ink && +dot.getAttribute("cx") > 8 && +dot.getAttribute("cy") < 8 : false];
}));
const allRingAndDot = async (root, min) => { const got = await icons(root); expect(got.length).toBeGreaterThanOrEqual(min); for (const g of got) expect(g).toEqual([2, 0, true]); };

for (const scheme of ["light", "dark"]) test(`one Loops icon, a ring with a dot at its upper right, in the Loops list, its page and a loop card (${scheme}) (#697)`, async ({ cue, page }) => {
  await page.emulateMedia({ colorScheme: scheme });
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all&chip=1" });
  // A loop card in a lead's chat: the icon before the loop's name (its runs are loop l1's, saved here).
  await openLoopChat(page, "l1", "eng");
  await allRingAndDot(page.locator(".active-pane .lp-rec.lp-rec-top .lp-rec-name"), 1);
  // Loops: the list's head, each loop's row, the picked loop's head.
  await toLoops(page);
  await allRingAndDot(page.locator(".lpv-left .dkn-dn"), 1);
  await allRingAndDot(page.locator(".lpv-left .lpv-row"), 4);
  await rowOf(page, "l1").click();
  await allRingAndDot(page.locator(".lpv-mid .lpv-hk"), 1);
  // No other loop mark anywhere in the window.
  await allRingAndDot(page.locator("body"), 6);
});

test("the lead's chat shows its loop's record card, with the same actions; Open the run › opens it in Loops", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all&chip=1" });
  await openLoopChat(page, "r1", "eng");
  const c = page.locator(".active-pane .lp-rec.lp-rec-top");
  await expect(c.locator(".lp-rec-name")).toHaveText("Make the parser tests pass");
  // The loop icon (turning: the run is under way) before its name, where "loop ·" was on its pill.
  await expect(c.locator(".lp-rec-name .lp-name-ic svg.lp-ic.run")).toHaveCount(1);
  await expect(c.locator(".lp-pill")).toHaveText("running");
  await expect(c.locator(".lp-rec-live")).toContainText("Round 2 of 3");
  await expect(c.locator(".lp-rec-live")).toContainText("14/45 min");
  await expect(c.locator(".lp-rec-live")).toContainText("$1.20/$10");
  // Named for the loop: the chat's own Stop (its turn) is another button.
  await expect(c.locator(".lp-rec-h button")).toHaveText(["Open the run ›", "Pause", "Stop"]);
  await expect(c.getByRole("button", { name: "Pause the loop" })).toHaveCount(1);
  await expect(c.getByRole("button", { name: "Stop the loop" })).toHaveCount(1);
  await c.locator('[data-lp-act="pause"]').click();
  await cue.called("loop_act", { act: "pause" });
  await c.locator(".lp-rec-h [data-lp-goto]").click();
  await expect(page.locator('[data-view="loops"]')).toHaveClass(/\bon\b/);
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "r1");
  await expect(pageOf(page)).toHaveAttribute("data-run", "r1");
  await expect(nameOf(page)).toHaveText("Make the parser tests pass");
});

test("a running loop's decisions are on its Rounds tab, and Undo this waits for the next round", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all&dec=1" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  // Since #952 they're the Decisions part of its Rounds tab.
  await tab(page, "rounds");
  await expect(sideOf(page).locator(".lpv-rh", { hasText: "Decisions" })).toHaveCount(1);
  await expect(sideOf(page).locator(".dk-dec .dk-d")).toHaveText(["Trim only ASCII whitespace", "Quotes are kept in the token, not stripped"]);
  await sideOf(page).locator('[data-dec="d1"] [data-lp-change]').click();
  await page.locator("#lp-change").fill("strip the quotes");
  await page.locator('[data-lp-decide="change"]').click();
  await cue.called("loop_decide", { id: "r1", decision: "d1", act: "change", text: "strip the quotes" });
  await expect(sideOf(page).locator('[data-dec="d1"]')).toContainText("will apply next round");
  await expectNow(page, "Working", "round 2 of 3");
});

test("a green run's decisions are on its Rounds tab, and Undo this there starts a round", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all&dec=1" });
  await toLoops(page);
  await rowOf(page, "r2").click();
  await tab(page, "rounds");
  await expect(sideOf(page).locator('[data-dec="d1"]')).toContainText("Export dates as ISO 8601 in UTC");
  await sideOf(page).locator('[data-dec="d1"] [data-lp-change]').click();
  await page.locator("#lp-change").fill("local dates, as the example shows");
  await page.locator('[data-lp-decide="change"]').click();
  await cue.called("loop_decide", { id: "r2", decision: "d1", act: "change", text: "local dates, as the example shows" });
  await expectNow(page, "Working", "round 3 of 3");
  await tab(page, "rounds");
  await expect(sideOf(page).locator('[data-dec="d1"]')).toContainText("sent with round 3");
});

test("a dictated goal shows whole: the goal box grows with it; its row goes by its start, the whole goal on its Rules", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  const goal = "There's a sync plugin that copies my Mac's notes folder to the build box one way. Make sure they're all working: the menu bar item turns green when a sync ran in the last ten minutes, and the log says why when it doesn't. Don't touch the build box's own settings.";
  await page.locator("#lp-goal").fill(goal);
  const box = await page.locator("#lp-goal").evaluate((el) => ({ tag: el.tagName, hidden: el.scrollHeight - el.clientHeight, lines: Math.round(el.clientHeight / parseFloat(getComputedStyle(el).lineHeight)) }));
  expect(box.tag).toBe("TEXTAREA");
  expect(box.hidden, "no line of it hidden (a line is ~19px)").toBeLessThan(6);
  expect(box.lines).toBeGreaterThanOrEqual(2);
  await page.locator("#lp-done").fill("The sync shows green in the menu bar");
  await page.locator("[data-lp-save]").click();
  await expect(page.locator(".lpv-row .dk-nm")).toHaveText("There's a sync plugin that copies…");
  await expect(page.locator(".lpv-left")).not.toContainText("Make sure they're all working");
  await page.locator(".lpv-row").click();
  await tab(page, "rules");
  await expect(sideOf(page).locator(".lpv-body")).toContainText(goal);
  const wraps = await sideOf(page).locator(".lpv-body").evaluate((el) => el.scrollWidth <= el.clientWidth);
  expect(wraps).toBe(true);
});

test("with no check command Start has its lead propose one first, and the card offers Use this, Edit and Let the reviewer judge", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await page.locator("#lp-goal").fill("Make the sync plugins work");
  await page.locator("#lp-done").fill("The sync shows green in the menu bar");
  await page.locator("#lp-check").fill("");
  await page.locator("[data-lp-save]").click();
  await page.locator(".lpv-row").click();
  await sideOf(page).locator(".lpv-rcb [data-lp-start]").click();
  await expectNow(page, "Working", "before round 1");
  await tab(page, "rounds");
  await expect(sideOf(page).locator(".lpv-step > .lpv-k")).toHaveText(["setupnow", "1 to 5"]);
  await expect(sideOf(page).locator(".lpv-step").first()).toContainText("proposing a check command");
  // A proposal waiting for you (?runs=more): Edit opens it as a box; Use this sends what's in it.
  await cue.open("board-waiting", { frozen: true, flags: "runs=more" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  await expect(askOf(page).locator(".act-head")).toHaveText("Which check proves it's done?");
  await expect(askOf(page).locator(".qtext .lp-mono")).toHaveText("./scripts/sync-status.sh --quiet");
  await expect(askOf(page).locator(".opt")).toHaveText(["1 · Use ./scripts/sync-status.sh --quiet", "2 · Let the reviewer judge"]);
  await expect(askOf(page).locator(".row-btns .btn")).toHaveText(["Edit"]);
  await askOf(page).locator("[data-lp-check-edit]").click();
  await page.locator("#lp-check-use").fill("./scripts/sync-status.sh");
  await askOf(page).locator('[data-lp-act="usecheck"]').click();
  expect((await cue.called("loop_act", { act: "usecheck" })).args).toMatchObject({ id: "r1", text: "./scripts/sync-status.sh" });
  await expect(page.locator(".toast")).toContainText("Started: Cue runs ./scripts/sync-status.sh after each round");
  await expectNow(page, "Working", "round 1 of 3");
  await expect(askOf(page)).toHaveCount(0);
});

test("Let the reviewer judge starts round one with no command", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=more" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  await askOf(page).locator('[data-lp-act="judge"]').click();
  expect((await cue.called("loop_act", { act: "judge" })).args).toMatchObject({ id: "r1" });
  await expectNow(page, "Working", "round 1 of 3");
  await tab(page, "rules");
  await expect(sideOf(page).locator(".lpv-body")).toContainText("reviewer");
});

test("files changed outside the folder: Discard says it leaves them, and the run ends", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=more" });
  await toLoops(page);
  await rowOf(page, "r2").click();
  await expect(askOf(page).locator(".qtext")).toContainText("/Users/me/.config/menubar/plugins/sync-status.sh");
  await askOf(page).locator("[data-lp-disc]").click();
  await expect(askOf(page).locator('[data-lp-act="discard"]')).toHaveText("Nothing to undo — end this run");
  await expect(askOf(page)).toContainText("Leaves the file outside its folder as it is");
  await askOf(page).locator('[data-lp-act="discard"]').click();
  await expect(page.locator(".toast")).toContainText("Ended: nothing in its folder to undo. Not undone, outside its folder: /Users/me/.config/menubar/plugins/sync-status.sh");
});

test("a discarded run's decisions are read only", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=more" });
  await toLoops(page);
  await rowOf(page, "r3").click();
  await expect(askOf(page)).toHaveCount(0);
  await tab(page, "rounds");
  await expect(sideOf(page).locator(".dk-dec .dk-d")).toHaveText(["Times in UTC"]);
  await expect(sideOf(page).locator("[data-lp-decide], [data-lp-change]")).toHaveCount(0);
});

test("a one-way decision waits as the ask card: what it would do, Change / Stop / Approve; Approve carries on in the same round", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=decide" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  await expect(askOf(page).locator(".act-head")).toHaveText("The loop asks before it acts");
  await expect(askOf(page).locator(".qtext")).toHaveText("Push the branch so CI runs on it?");
  await expect(askOf(page).locator(".row-btns .btn")).toHaveText(["Stop", "Change", "Approve"]);
  await expect(askOf(page).locator(".why")).toContainText("git push origin release/2.4");
  // Its reversible call is in the Rounds tab's Decisions with Undo this; the one that asks isn't: it's the card at the chat's end.
  await tab(page, "rounds");
  await expect(sideOf(page).locator('.lpv-body [data-dec="d1"] [data-lp-change]')).toHaveCount(1);
  await expect(sideOf(page).locator('.lpv-body [data-dec="d2"]')).toHaveCount(0);
  await askOf(page).locator('[data-lp-decide="approve"]').click();
  await cue.called("loop_decide", { id: "r1", decision: "d2", act: "approve" });
  await expectNow(page, "Working", "round 2 of 3");
  await expect(askOf(page)).toHaveCount(0);
  // Answered: on its Rounds tab's Decisions, as You approved.
  await tab(page, "rounds");
  await expect(sideOf(page).locator('.lpv-body [data-dec="d2"]')).toContainText("you approved");
});

test("a loop with a long name keeps its mark, name (ending in …) and red dot on one line (#758)", async ({ cue, page }) => {
  // Names show in the full list, a wide window's (#952: under 1500px it's the strip of dots).
  await page.setViewportSize({ width: 1600, height: 900 });
  await cue.open("board-waiting", { frozen: true, flags: "runs=decide" });
  await toLoops(page);
  for (const on of [false, true]) {
    if (on) await rowOf(page, "r2").click();
    const line = rowOf(page, "r2").locator(".dk-s1");
    const name = line.locator(".dk-nm");
    await expect(name).toHaveText("Rename the users table's email column");
    // Cut with "…": wider than the room it has.
    expect(await name.evaluate((el) => el.scrollWidth > el.clientWidth)).toBe(true);
    const mid = async (sel) => { const b = await line.locator(sel).boundingBox(); return b.y + b.height / 2; };
    const y = await mid(".dk-nm");
    expect(Math.abs((await mid(".lpv-ric")) - y), "the mark beside the name").toBeLessThan(3);
    expect(Math.abs((await mid(".lpv-dot > i")) - y), "the red dot beside the name").toBeLessThan(3);
  }
});

test("Change on a decision that waits says what to do instead; Stop ends the run", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=decide" });
  await toLoops(page);
  await rowOf(page, "r2").click();
  await expect(askOf(page).locator(".qtext")).toHaveText("Squash the old migrations into one?");
  await askOf(page).locator("[data-lp-change]").click();
  await expect(askOf(page).locator(".lp-change .lp-hint")).toHaveText("It hasn't done it: your words go to its lead now, and it carries on with round 1.");
  await page.locator("#lp-change").fill("leave the migrations as they are; add a new one");
  await askOf(page).locator('[data-lp-decide="change"]').click();
  await cue.called("loop_decide", { id: "r2", decision: "d1", act: "change", text: "leave the migrations as they are; add a new one" });
  await tab(page, "rounds");
  await expect(sideOf(page).locator('[data-dec="d1"]')).toContainText("you changed it");
  await rowOf(page, "r1").click();
  await askOf(page).locator('[data-lp-decide="stop"]').click();
  await cue.called("loop_decide", { id: "r1", decision: "d2", act: "stop" });
  await expectNow(page, "Set aside");
});

test("New loop and Edit carry the decisions setting; one-way decisions ask by default", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await expect(page.locator('[data-lp-set="decide:oneway"]')).toHaveAttribute("aria-pressed", "true");
  await page.locator('[data-lp-set="decide:none"]').click();
  await expect(page.locator(".lp-form")).toContainText("Cue still stops it before a push, a deploy, deleting data or a file outside its folder.");
  await page.locator("#lp-goal").fill("Tidy the docs");
  await page.locator("#lp-done").fill("The docs build");
  await page.locator("#lp-check").fill("cargo test");
  await page.locator("[data-lp-save]").click();
  expect((await cue.called("loop_save")).args.l).toMatchObject({ goal: "Tidy the docs", decide: "none" });
});

test("Esc with a list open in New loop shuts just the list; the form and what you typed stay (#1493)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await openNewLoop(page);
  await page.locator("#lp-goal").fill("Tidy the docs");
  await page.locator('.csel-b[data-csel*="lp-project"]').click();
  await expect(page.locator(".lp-form .csel.open")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(page.locator(".lp-form .csel.open")).toHaveCount(0);
  await expect(page.locator(".lp-form")).toBeVisible();
  await expect(page.locator("#lp-goal")).toHaveValue("Tidy the docs");
});

test("a green run left for review waited for nothing; one whose commit waits on you counts its wait (src-tauri/src/db/loops.rs note_waits)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  const words = (r) => page.evaluate((r) => [lpWaitedMs(r), lpNeededWords(r)], { books: 1, decisions: [], waits: 0, waited_ms: 0, ...r });
  // Waits for you on green: it ended there; Cue opened no wait, so none grows however long it sits.
  // It waits for your look, so it never says "Didn't need you." (SPEC v5 §8); one that commits on its own does.
  expect(await words({ status: "green", on_green: "wait", ended_ms: 1 })).toEqual([0, ""]);
  expect(await words({ status: "committed", on_green: "commit", ended_ms: 1 })).toEqual([0, "Didn't need you."]);
  // Its commit waits for your approval (on main): an open wait, counted to now.
  const [ms, said] = await words({ status: "green", on_green: "commit", waits: 1, wait_from: (await page.evaluate(() => now())) - 2 * 3600000 });
  expect(ms).toBe(2 * 3600000);
  expect(said).toBe("Asked you once · waited 2h 0m for you.");
});

test("a loop's notification opens its run in Loops, not the Board (#317); one of its lead's cards does too", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "loops=2&runs=all" });
  // "loop:<run>" (Loop done, Loop stopped): that run, its loop picked.
  await cue.emit("select", "loop:r3");
  await expect(page.locator('[data-view="loops"]')).toHaveClass(/\bon\b/);
  expect(await page.evaluate(() => [view, lpPicked])).toEqual(["loops", "l1"]);
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "l1");
  // A card of the session leading a run under way (r3's s-api): that run too; a session leading none: the window's.
  await page.locator('[data-view="board"]').click();
  expect(await page.evaluate(() => [addOn.openNotice("c1", "s-api"), view])).toEqual([true, "loops"]);
  expect(await page.evaluate(() => addOn.openNotice("c2", "no-such-session"))).toBe(false);
  // A run the window doesn't know: left to the window.
  expect(await page.evaluate(() => addOn.openNotice("loop:gone", null))).toBe(false);
});

test("the right column shows only Now, Spend, Done when and Up next while it runs; Pause and Stop under them", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  const side = page.locator(".lpv-right[data-loop-side]");
  await expect(side.locator(".lpv-body .lpv-rh")).toHaveText(["Now", "Spend", "Done when", "Up next"]);
  await expect(side.locator(".lpv-lim")).toHaveCount(3);
  await expect(side.locator("[title]")).toHaveCount(0);
  // "Pause before it" (pause_next) is missing from Up next since 6fe906954c; whether it comes back is still to be decided.
  await expect(actsOf(page)).toHaveText(["Pause", "Stop"]);
  await side.locator('.lpv-rcb [data-lp-act="pause"]').click();
  await cue.called("loop_act", { id: "r1", act: "pause" });
});

test("Cue's own messages in the lead's chat: the first shows only your goal, as yours; each later round is quiet divider lines; one you type stays yours", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  const out = await page.evaluate(() => {
    const r = { goal: "Make npm test pass", max_rounds: 3, check_cmd: "npm test", rounds: [{ n: 1, pass: false, passed: 10, failed: 2, work_ms: 8 * 60000, usd: 0.7 }, { n: 2, notes: "" }, { n: 3 }],
      decisions: [{ text: "single quotes", change: "keep double quotes", applied_round: 3, status: "changed" }] };
    const html = (text) => { const d = document.createElement("div"); d.innerHTML = lpvCueSaid(r, { text, at_ms: 0 }) || ""; return [...d.children].map((c) => `${c.className}|${c.textContent}`); };
    return {
      first: html("Make npm test pass\n\nThis is a loop Cue runs, up to 3 rounds. When you end your turn, Cue runs `npm test`."),
      round: html("Round 2 of 3: `npm test` failed (exit 1, 2 failing, 10 passing). The end of its output:\n\n```\nx\n```\n\nFix it, then end your turn; Cue runs it again."),
      fixes: html("Round 2 of 3, with these notes from me:\n\nkeep the quotes\n\nEnd your turn when they're done and you think `npm test` passes; Cue looks then."),
      change: html("Round 3 of 3: `npm test` passes.\n\nAlso, the user changed a decision:\n\nYou decided single quotes in round 1; the user wants keep double quotes instead. Redo what depended on it, then continue.\n\nEnd your turn when that's done; Cue runs the check again."),
      typed: lpvCueSaid(r, { text: "Round 3 of 3: looks wrong" }),
      typedNoRound: lpvCueSaid(r, { text: "Round 5 of 3: `npm test` failed (exit 1). The end of its output:\n\n```\nx\n```\n\nFix it, then end your turn; Cue runs it again." }),
      typedGoal: lpvCueSaid(r, { text: "This is a loop Cue runs, up to 3 rounds, right?" }),
      other: lpvCueSaid(r, { text: "Please also look at the docs" }),
    };
  });
  expect(out.first).toEqual(["cv-you lpv-you|Make npm test passYou · started the loop"]);
  expect(out.round).toEqual(["lpv-div|Round 1 done · check failed, 10 of 12 pass · 8m · $0.70", "lpv-div|Round 2 started"]);
  expect(out.fixes).toEqual(["lpv-div|Round 1 done · 8m · $0.70", "lpv-div|Round 2 started with your fixes", "cv-you lpv-you|keep the quotesYou"]);
  expect(out.change).toEqual(["lpv-div|Round 2 done", "lpv-div|Round 3 started with your change", "cv-you lpv-you|keep double quotesYou"]);
  expect(out.typed).toBe(null);
  expect(out.typedNoRound).toBe(null);
  expect(out.typedGoal).toBe(null);
  expect(out.other).toBe(null);
});

test("the start message reads as a brief: the first sentence on top, inline steps as a list, commands and paths as code, a long one whole with no Show all (#1467); the goal sent is unchanged", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  const goal = "Fix the flaky login tests in the web app. Steps: 1) run npm test in web/ and note which tests fail 2) read src/auth/login.ts and tests/login.spec.ts to find the race 3) fix the cause, not the test 4) run cargo test --workspace and make sure nothing else broke 5) write what you changed in docs/notes/login-fix.md so the next run can pick it up. Keep each change small, and say in a line why each test was flaky before you change it, so a reviewer can follow the reasoning without reading the whole diff. When a round ends, list the tests that still fail and the ones that now pass, so the next round starts from where this one stopped and doesn't run the same checks again.";
  const sent = `${goal}\n\nThis is a loop Cue runs, up to 3 rounds.`;
  const out = await page.evaluate(([goal, sent]) => {
    const r = { id: "r-brief", goal, max_rounds: 3, rounds: [] };
    const draw = () => { const d = document.createElement("div"); d.innerHTML = lpvCueSaid(r, { text: sent, at_ms: 0 }) || ""; document.body.append(d); return d; };
    const d = draw(), b = d.querySelector(".lpv-brief");
    const got = { head: b.querySelector(".lpv-brief-s").textContent, steps: [...b.querySelectorAll(".lpv-brief-b ol > li")].length,
      code: [...b.querySelectorAll("code")].map((c) => c.textContent), folded: !!b.querySelector(".lpv-brief-b.folded"),
      more: b.querySelector("[data-lpv-brief]")?.textContent, foot: d.querySelector(".mg-st").textContent, title: d.querySelectorAll("[title]").length };
    got.text = b.textContent; got.buttons = [...b.querySelectorAll("button")].map((x) => x.textContent);
    d.remove();
    // A short brief shows whole too.
    const short = { id: "r-short", goal: "Tidy the docs. Steps: 1) read docs/ 2) fix the broken links 3) say what you changed.", max_rounds: 3, rounds: [] };
    const sd = document.createElement("div"); sd.innerHTML = lpvCueSaid(short, { text: `${short.goal}\n\nThis is a loop Cue runs, up to 3 rounds.`, at_ms: 0 }) || ""; document.body.append(sd);
    got.shortFolded = !!sd.querySelector(".lpv-brief-b.folded"); got.shortMore = sd.querySelector("[data-lpv-brief]")?.textContent ?? null; sd.remove();
    got.goal = r.goal;
    return got;
  }, [goal, sent]);
  expect(out.head).toBe("Fix the flaky login tests in the web app.");
  expect(out.steps).toBe(5);
  expect(out.code).toEqual(expect.arrayContaining(["npm test", "web/", "src/auth/login.ts", "tests/login.spec.ts", "cargo test --workspace", "docs/notes/login-fix.md"]));
  // Long, and whole all the same: nothing folded, no Show all (#1467).
  expect(out.folded).toBe(false);
  expect(out.more).toBeUndefined();
  expect(out.buttons).toEqual([]);
  expect(out.text).toContain("doesn't run the same checks again.");
  expect(out.shortFolded).toBe(false);
  expect(out.shortMore).toBe(null);
  expect(out.foot).toBe("You · started the loop");
  expect(out.title).toBe(0);
  expect(out.goal).toBe(goal);
});

test("The Rounds tab: each round's 'Cue sent' opens what Cue sent its lead in place", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  const sent = await page.evaluate(() => {
    const r = { id: "r-t", goal: "Make npm test pass", max_rounds: 3, check_cmd: "npm test",
      rounds: [{ n: 1, pass: false, passed: 10, failed: 2, tail: "✗ quotes test" }, { n: 2, pass: true, review: { findings: [{ severity: "blocking", file: "a.js", text: "drops the header" }, { severity: "minor", text: "a name" }] } }, { n: 3 }],
      decisions: [{ text: "single quotes", change: "keep double quotes", applied_round: 3 }] };
    const text = (n) => { lpvSentOpen.add(`r-t:${n}`); const d = document.createElement("div"); d.innerHTML = lpvSent(r, r.rounds[n - 1]); return [...(d.querySelector(".lpv-sent")?.children || [])].map((c) => c.tagName === "OL" ? [...c.children].map((li) => li.textContent).join(" ") : c.textContent).join(" "); };
    const closed = (() => { lpvSentOpen.clear(); const d = document.createElement("div"); d.innerHTML = lpvSent(r, r.rounds[1]); return [d.querySelector(".lpv-sent-k")?.textContent, !!d.querySelector(".lpv-sent")]; })();
    return { one: text(1), two: text(2), three: text(3), closed };
  });
  expect(sent.closed).toEqual(["Cue sent", false]);
  expect(sent.one).toBe("Make npm test pass With Cue's standing rules (the Rules tab).");
  expect(sent.two).toBe("npm test failed (2 failing, 10 passing). The end of its output: ✗ quotes test");
  expect(sent.three).toBe("The reviewer found 1 blocking: a.js · drops the header You changed a decision: not single quotes; keep double quotes instead.");
});

test("The Rounds tab reads a run top to bottom: setup, each round's change, question, decision, check output and reviewer, then its end", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  const got = await page.evaluate(() => {
    const r = { id: "r-s", status: "stopped", stop: "rounds", why: "Used its 2 rounds before the check passed.", goal: "Fix the lines", max_rounds: 2, round: 2, check_cmd: "npm test", cwd: "/w/line", branch: "line", head: "4f2a9c1e00", base: {}, created_ms: 1.7e12, ended_ms: 1.7e12 + 60 * 60000, clock_ms: 30 * 60000, spent_usd: 1.5, books: 1,
      setup: [{ run: "git worktree add ../wt/line -b line", skipped: "" }, { run: "npm ci", skipped: "its folder has them already" }], ready: "its check runs: 2 failing, 10 of 12 pass.",
      rounds: [
        { n: 1, pass: false, failed: 2, passed: 10, exit: 1, check_ms: 41000, tail: "✕ keeps_quotes", failing: ["keeps_quotes"], said: "Fixed the date reader.", files: ["src/date.js"], diff: "a", work_ms: 8 * 60000, usd: 0.7,
          asked: [{ q: "Which config, a.toml or b.toml?", answer: "Use a.toml" }] },
        { n: 2, pass: true, passed: 12, failed: 0, exit: 0, tail: "all pass", said: "Kept the quotes. The header stays.", files: ["src/date.js", "src/quote.js"], diff: "b", work_ms: 6 * 60000, usd: 0.5,
          review: { findings: [{ severity: "blocking", file: "src/quote.js", text: "drops the header" }, { severity: "should-fix", text: "a name" }], premise_ok: true, risky: [] } },
      ],
      decisions: [{ id: "d1", text: "Keep double quotes", why: "callers rely on it", round: 2, status: "kept", kind: "reversible" }] };
    const d = document.createElement("div");
    d.innerHTML = lpvRounds(r);
    const steps = [...d.querySelectorAll(".lpv-step")].map((s) => ({ k: s.querySelector(".lpv-k").textContent, lines: [...s.querySelectorAll(":scope > .lpv-rb > .lpv-sl")].map((l) => [l.querySelector(".lpv-sk").textContent, l.querySelector(".lpv-sv").textContent]) }));
    return { steps, text: d.textContent, out: [...d.querySelectorAll("pre.lpv-out")].map((p) => p.textContent) };
  });
  expect(got.steps.map((s) => s.k)).toEqual(["setup", "round 1", "round 2", "end"]);
  expect(got.steps[0].lines.slice(1)).toEqual([["ran", "git worktree add ../wt/line -b line"], ["skipped", "npm ci · its folder has them already"], ["ready", "Its check runs: 2 failing, 10 of 12 pass."]]);
  expect(got.steps[1].lines.map(([k]) => k)).toEqual(["change", "asked you", "check", "spent", ""]);
  expect(got.steps[1].lines[1][1]).toBe("Which config, a.toml or b.toml?you answered: Use a.toml");
  expect(got.steps[1].lines[2][1]).toContain("2 failing · 10 of 12 pass · exit 1");
  expect(got.steps[2].lines.map(([k]) => k)).toEqual(["change", "decided", "check", "reviewer", "spent", ""]);
  // Only the file it first touched this round; the rest so far counted.
  // Its first sentence, the rest behind "more".
  expect(got.steps[2].lines[0][1]).toBe("Kept the quotes. morefiles: src/quote.js · 2 files changed so far");
  expect(got.steps[2].lines[1][1]).toContain("you kept it");
  expect(got.steps[2].lines[3][1]).toContain("found 1 blocking");
  expect(got.steps[2].lines[3][1]).toContain("src/quote.js · drops the header");
  // A failed check's output shows as it is; a passing one's waits behind "show output".
  expect(got.out).toEqual(["✕ keeps_quotes"]);
  expect(got.text).toContain("show output");
  expect(got.steps[0].lines[0][0]).toBe("started");
  expect(got.steps[0].lines[0][1]).toMatch(/^Started \d+:\d\d in \/w\/line on line at 4f2a9c1$/);
  expect(got.steps[3].lines.map(([k]) => k)).toEqual(["ended"]);
  expect(got.text).toContain("Stuck: out of rounds");
  expect(got.text).toContain("Used its 2 rounds before the check passed.");
});

test("Loops looks like the new Desk: loops right on the green, Now in This loop's one white card with Up next in it, the round it's at striped (#739)", async ({ cue, page }) => {
  // Names stay at 1500px and up (#952 moved the strip of dots up to under 1500px).
  await page.setViewportSize({ width: 1600, height: 900 });
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  // The left column is the Desk's sessions column, no card: its ground is the window's green; names stay at this width.
  const left = page.locator(".lpv-left");
  await expect(left).toHaveClass(/\bdkn-side\b/);
  expect(await left.evaluate((el) => getComputedStyle(el).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
  await expect(rowOf(page, "r1").locator(".dk-s2")).toBeVisible();
  // Where it stands is said once, at the top of This loop (#952: the chat card has no panel of its own).
  await expect(pageOf(page).locator(".dk-panel")).toHaveCount(0);
  await expectNow(page, "Working", "round 2 of 3");
  // This loop: one white card, Up next in it (#952, option B).
  const side = page.locator(".lpv-right[data-loop-side]");
  await expect(side.locator(".dk-card")).toHaveCount(1);
  await expect(side.locator(".dk-card .lpv-rh", { hasText: "Up next" })).toHaveCount(1);
  // Its rounds as the Desk's strip: done, the one it's at in the waiting stripes (moving: its lead works), one to come.
  const ks = side.locator(".lpv-ks .dkn-kp");
  await expect(ks).toHaveCount(3);
  expect(await ks.evaluateAll((ps) => ps.map((p) => p.className.replace("dkn-kp ", "")))).toEqual(["done", "cur live", "todo"]);
  expect(await ks.nth(1).locator("i").evaluate((el) => getComputedStyle(el).backgroundImage)).toContain("repeating-linear-gradient");
  // No hover text on any of it, and nothing scrolls sideways.
  await expect(page.locator(".lpv [title]")).toHaveCount(0);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("the smallest window: the loops go to the Desk's strip of dots, each still picks its loop; This loop's Now stays in view and every column fits the window (#739)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 900, height: 600 });
  await cue.open("board-waiting", { frozen: true, flags: "runs=all" });
  await toLoops(page);
  const left = page.locator(".lpv-left");
  expect((await left.boundingBox()).width).toBeLessThan(80);
  await expect(rowOf(page, "r1").locator(".dk-s2")).toBeHidden();
  await rowOf(page, "r1").click();
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", "r1");
  // Where it stands, in This loop's Now (#952: the chat card has no panel to fold), still in view.
  await expect(nowOf(page)).toBeVisible();
  await expect(nowOf(page).locator("b")).toHaveText("Working");
  for (const sel of [".lpv-left", ".lpv-mid", ".lpv-right"]) {
    const b = await page.locator(sel).boundingBox();
    expect(b.x + b.width, `${sel} inside the window`).toBeLessThanOrEqual(900);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("a report run's Now counts its FOUND lines as they come in, one short line each with the details folded, and says what it's waiting on, and for how long (#1015, #1061)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=report" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  const now = sideOf(page).locator(".lpv-body.lpv-now .lpv-now");
  // Its lead's background command, by its own words, with its minutes so far.
  await expect(now.locator("[data-lpv-waiting]")).toHaveText("waiting on: cargo test (22 min)");
  // What it found so far, counted and listed, before its turn ends.
  const found = now.locator("[data-lpv-found]");
  await expect(found.locator(".lpv-meta").first()).toHaveText("3 found so far");
  // Worst first, each one short plain line with how bad it is (#1061); where and the fix are folded under it.
  await expect(found.locator("li .lpv-ft")).toHaveText(["The login page breaks when you send it", "Export does nothing on an empty list", "Board's search drops the last letter you type"]);
  await expect(found.locator("li .lpv-sev")).toHaveText(["high", "medium", "low"]);
  const first = found.locator("li details").first();
  await expect(first.locator(".lpv-fm")).toBeHidden();
  await first.locator("summary").click();
  await expect(first.locator(".lpv-fm > div")).toHaveText(["Where: src/login.rs, POST /login returns 500", "Fix: check the form's empty fields before saving"]);
  // Another FOUND line written mid-turn shows at once, as Cue sends the runs again; its command ended: no waiting line.
  const next = await page.evaluate(() => loopRuns.map((r) => ({ ...r, waiting_on: "", waiting_ms: 0, rounds: r.rounds.map((rd) => ({ ...rd, found: [...rd.found, "the Read tab's back arrow goes to Board"] })) })));
  await cue.emit("loop-runs", next);
  await expect(found.locator(".lpv-meta").first()).toHaveText("4 found so far");
  await expect(found.locator("li")).toHaveCount(4);
  // A line in the older free form: all of it the line, nothing to fold, after the rated ones; the opened one stays open.
  await expect(found.locator("li").last().locator(".lpv-ft")).toHaveText("the Read tab's back arrow goes to Board");
  await expect(found.locator("li").last().locator(".lpv-sev")).toHaveText("unrated");
  await expect(found.locator("li").last().locator("details")).toHaveCount(0);
  await expect(first.locator(".lpv-fm")).toBeVisible();
  await expect(now.locator("[data-lpv-waiting]")).toHaveCount(0);
  // Under a minute in: it says so rather than "0 min".
  const at = await page.evaluate(() => Date.now());
  await cue.emit("loop-runs", next.map((r) => ({ ...r, waiting_on: "npm run e2e", waiting_ms: at - 20000 })));
  await expect(now.locator("[data-lpv-waiting]")).toHaveText("waiting on: npm run e2e (under a minute)");
});

test("a finished report's findings in its chat read at the chat's own size, no box of their own, one short line each with the details folded (#1061)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=reported" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  const found = endOf(page).locator("[data-lp-found]");
  await expect(found.locator("li .lpv-ft")).toHaveText(["The login page breaks when you send it", "Export does nothing on an empty list", "Board's search drops the last letter you type"]);
  await expect(found.locator("li .lpv-sev")).toHaveText(["high", "medium", "low"]);
  // The same size as its lead's words in the chat above it, and no box around them inside the card.
  const size = (loc) => loc.evaluate((e) => getComputedStyle(e).fontSize);
  const said = page.locator(".lpv-chat .msg.cv-text").first();
  await expect(said).toBeVisible();
  expect(await size(found.locator("li .lpv-ft").first())).toBe(await size(said));
  expect(await found.evaluate((e) => getComputedStyle(e).borderTopWidth)).toBe("0px");
  expect(await endOf(page).locator(".lp-box").count()).toBe(0);
  // Where and the fix are folded under each line until it's opened.
  const first = found.locator("li details").first();
  await expect(first.locator(".lpv-fm")).toBeHidden();
  await first.locator("summary").click();
  await expect(first.locator(".lpv-fm > div")).toHaveText(["Where: src/login.rs, POST /login returns 500", "Fix: check the form's empty fields before saving"]);
});

test("an older run's findings, written as paragraphs, read the new way: first sentence, how bad, code as code, details folded, a few then N more (#1061)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=reported" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  const para = (n, sev) => `Problem ${n} lets an agent run a command with no prompt. It hides it in a scratch-folder command. Where: \`src/hook/scratch.rs:340-365\` (\`command_ok\`). How to see it: run \`cue-ctl list\`. Severity: ${sev}. Fix: check the whole line, not its first word.`;
  const old = [para(1, "low"), para(2, "low to medium"), para(3, "high"), para(4, "low"), para(5, "medium"), para(6, "low"), para(7, "low")];
  const runs = await page.evaluate(() => loopRuns);
  await cue.emit("loop-runs", runs.map((r) => ({ ...r, rounds: r.rounds.map((rd) => ({ ...rd, found: old })) })));
  for (const sel of ["[data-lp-found]", "[data-lpv-found]"]) {
    const box = page.locator(sel);
    const shown = box.locator(":scope > ul > li");
    // A few, worst first; the rest under "2 more", folded.
    await expect(shown).toHaveCount(5);
    await expect(shown.locator(".lpv-sev")).toHaveText(["high", "medium", "medium", "low", "low"]);
    await expect(shown.first().locator("summary .lpv-ft")).toHaveText("Problem 3 lets an agent run a command with no prompt.");
    await expect(box.locator(".lpv-fmore > summary")).toHaveText("2 more");
    await expect(box.locator(".lpv-fmore > ul > li").first()).toBeHidden();
    // Its details folded: the rest of its opening, then where, how to see it and the fix, with code as code.
    const first = shown.first().locator("details");
    await expect(first.locator(".lpv-fm")).toBeHidden();
    await first.locator("summary").click();
    await expect(first.locator(".lpv-fm > div")).toHaveText(["It hides it in a scratch-folder command.", "Where: src/hook/scratch.rs:340-365 (command_ok).", "How to see it: run cue-ctl list.", "Fix: check the whole line, not its first word."]);
    await expect(first.locator(".lpv-fm code.lpv-code")).toHaveText(["src/hook/scratch.rs:340-365", "command_ok", "cue-ctl list"]);
    expect(await box.innerText()).not.toContain("`");
    expect(await box.innerText()).not.toContain("Severity:");
    await box.locator(".lpv-fmore > summary").click();
    await expect(box.locator(".lpv-fmore > ul > li")).toHaveCount(2);
    await expect(box.locator(".lpv-fmore > ul > li").first()).toBeVisible();
  }
});

test("Now's findings are one text size with Changed and Done when; N more stays folded; every finding is rated; a list's heading and a summary's title aren't findings (#1061)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true, flags: "runs=reported" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  const para = (n) => `Problem ${n} lets an agent run a command. Where: \`src/x${n}.rs\`. Severity: low.`;
  const lines = ["Low-risk hardening notes, one item:", "Security sweep summary for the Desk lead.", "A git hook planted by an agent runs when Cue lands work. Where: `src/safe_git.rs:11`.", "A high-risk hole in the socket. Where: `src/server/mod.rs`.", ...[1, 2, 3, 4, 5].map(para)];
  const runs = await page.evaluate(() => loopRuns);
  await cue.emit("loop-runs", runs.map((r) => ({ ...r, changes: { files: [{ path: "src/a.rs", add: 1, del: 0 }], add: 1, del: 0 }, rounds: r.rounds.map((rd) => ({ ...rd, found: lines })) })));
  const now = sideOf(page).locator("[data-lpv-found]");
  // The heading and the summary's title left out: 7 problems, the 5 worst shown.
  await expect(now.locator(".lpv-meta").first()).toHaveText("7 problems found");
  const shown = now.locator(":scope > ul > li");
  await expect(shown).toHaveCount(5);
  await expect(now).not.toContainText("Low-risk hardening notes");
  await expect(now).not.toContainText("Security sweep summary");
  // No "Severity:": read from its words ("high-risk"), else unrated; never a bare line.
  await expect(shown.locator(".lpv-sev")).toHaveText(["high", "low", "low", "low", "low"]);
  // Every one of the 7 rated, the 2 folded under N more too (they are in the list, only folded: b95b235f50).
  await expect(now.locator("li .lpv-sev")).toHaveCount(7);
  // "2 more" is folded until clicked.
  await expect(now.locator(".lpv-fmore")).not.toHaveAttribute("open", "");
  await expect(now.locator(".lpv-fmore > ul")).toBeHidden();
  await now.locator(".lpv-fmore > summary").click();
  await expect(now.locator(".lpv-fmore > ul > li")).toHaveCount(2);
  await expect(now.locator(".lpv-fmore > ul > li .lpv-sev")).toHaveText(["low", "unrated"]);
  // One text size: a finding, how bad, a file under Changed and Done when.
  const size = (loc) => loc.evaluate((e) => getComputedStyle(e).fontSize);
  const body = await size(sideOf(page).locator(".lpv-sec > .lpv-txt").last());
  expect(await size(sideOf(page).locator(".lpv-file").first())).toBe(body);
  expect(await size(shown.first().locator(".lpv-ft"))).toBe(body);
  expect(await size(shown.first().locator(".lpv-sev"))).toBe(body);
  await shown.first().locator("summary").click();
  expect(await size(shown.first().locator(".lpv-fm > div").first())).toBe(body);
});

test("a report run's findings wrap inside a narrow This loop, long code and paths included (#1061)", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1240, height: 800 });
  await cue.open("board-waiting", { frozen: true, flags: "runs=reported" });
  await toLoops(page);
  await rowOf(page, "r1").click();
  // A line in the older free form, long, with code and a path that has no spaces; and a rated one with long details.
  const long = "An agent can run any command with no permission prompt. Where: `src-tauri/src/hook/scratch.rs:340-365` (`command_ok`) and `:498-532`; How to see it: `cue-ctl list && cue-ctl allow <id>` approves asks. Path: /a/very/long/path/with/no/spaces/at/all/that/goes/on/and/on/and/on/and/on/and/on/and/on.rs";
  const runs = await page.evaluate(() => loopRuns);
  await cue.emit("loop-runs", runs.map((r) => ({ ...r, rounds: r.rounds.map((rd) => ({ ...rd, found: [...rd.found, long, `high | A long one | where: ${"x".repeat(200)} | fix: ${"y".repeat(200)}`] })) })));
  for (const sel of ["[data-lpv-found]", "[data-lp-found]"]) {
    const list = page.locator(sel);
    await expect(list.locator("li")).toHaveCount(5);
    for (const d of await list.locator("details").all()) await d.locator("summary").click();
    const out = await list.evaluate((box) => {
      const panel = box.closest(".lpv-right, .lpv-mid").getBoundingClientRect();
      return [...box.querySelectorAll("li, li *")].filter((e) => e.getClientRects().length).map((e) => ({ e: e.className || e.tagName, r: e.getBoundingClientRect().right, sw: e.scrollWidth, cw: e.clientWidth }))
        .filter((x) => x.r > panel.right + 0.5 || (x.cw && x.sw > x.cw + 1)).map((x) => x.e);
    });
    expect(out, `${sel}: nothing past its panel's edge`).toEqual([]);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("Weekly's Day list opens upward when the form has no room below it, so Fri and Sat show (#1494)", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await page.setViewportSize({ width: 1280, height: 600 });
  await openNewLoop(page);
  await page.locator('[data-lp-set="every:weekly"]').click();
  const box = page.locator('.csel:has(input[data-lp="day"])');
  // The Day box at the form's bottom edge, as a short window leaves it.
  await box.evaluate((e) => e.scrollIntoView({ block: "end" }));
  await box.locator(".csel-b").click();
  const pop = box.locator(".csel-pop");
  await expect(pop.locator(".csel-o")).toHaveCount(7);
  await expect(box).toHaveClass(/\bup\b/);
  const clip = await page.locator(".lp-form-wrap").boundingBox(), p = await pop.boundingBox(), b = await box.locator(".csel-b").boundingBox();
  expect(p.y + p.height).toBeLessThanOrEqual(b.y);
  expect(p.y).toBeGreaterThanOrEqual(clip.y);
  await box.locator('.csel-o[data-csel-val="6"]').click();
  await expect(box.locator("input")).toHaveValue("6");
  // Near the top of a tall window it still opens downward.
  await page.setViewportSize({ width: 1280, height: 1400 });
  await box.locator(".csel-b").click();
  await expect(box).not.toHaveClass(/\bup\b/);
});
