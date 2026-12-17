// A loop a session drafted in its reply (the Loops canvas, row F): the ```cue-loop block is taken out of the text and
// drawn as one record card after the reply: the drafted values, Start loop (or Approve and start), Edit (the form as a
// popup over the chat) and Not now; once started the same card follows its run (ui/loops/form.js lpDraftCard, lpRecRun). And
// the rest of a loop in its chat: Cue's round messages as thin lines, "Its lead" over its replies, its box's words.
import { test, expect } from "./cue.mjs";
import { compareShot } from "./shots.mjs";

import { pillProblems } from "./pills.mjs";

const DRAFT = {
  name: "Chart-line corrections",
  summary: "Fix the top reason the finder misses your chart lines, without losing any it finds now.",
  plan: ["Read last night's corrections; pick the top cause", "Make one small change for it", "Test it: nothing it finds now may be lost", "Show you before and after, and ask to ship"],
  goal: "Take the latest nightly feedback's top cause, make the smallest principled change, keep it only if no count drops; one before/after page for me.",
  done_when: "Top cause has fewer misses, no count dropped, runtime within 20%, a before/after page.",
  project: "order-engine",
  folder: "~/code/order-engine-worktrees/line-tune",
  check: "pytest -q tests/lines/test_regression.py",
  decisions: "one-way",
  rounds: 5, time_min: 90, spend_usd: 15,
  setup: [{ run: "git worktree add ../order-engine-worktrees/line-tune -b line-tune", in: "~/code/order-engine", why: "Makes that working copy" }],
};
const block = (d) => `Here's a loop for it. It works in a fresh worktree, since the checkout is live.\n\n\`\`\`cue-loop\n${typeof d === "string" ? d : JSON.stringify(d, null, 2)}\n\`\`\``;

/** Opens session "names" with `text` as its latest reply. */
async function openWithReply(cue, page, text, flags) {
  await cue.open("board-waiting", { frozen: true, flags });
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "names");
    s.thread.push({ role: "you", text: "Give me a loop for the chart-line corrections", at_ms: s.since_ms + 1000 }, { role: "agent", text, at_ms: s.since_ms + 2000 });
  }, text);
  await page.evaluate(() => setActive(null, "names"));
}

/** The run started from the card, changed as Cue would change it, and drawn again. */
const runBecomes = (page, change) => page.evaluate((c) => { loopRuns = loopRuns.map((r, i) => (i === 0 ? { ...r, ...c } : r)); renderMain(); }, change);

const KEYS = ["Instructions", "Done when", "Where", "May touch", "Gives up at", "Once it passes", "First"];
const card = (page) => page.locator(".active-pane .lp-rec");
const kv = (c, k) => c.locator(".lp-kv-k", { hasText: k }).locator("xpath=following-sibling::span[1]");

test("a reply with a cue-loop block draws one record card: its name, the drafted values, Start loop, Edit, Not now", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  const c = card(page);
  await expect(c).toHaveCount(1);
  await expect(c).toHaveClass(/draft/);
  await expect(c.locator(".lp-rec-h")).toHaveText("draftChart-line correctionsnot started");
  await expect(c.locator(".lp-dsum")).toHaveText(DRAFT.summary);
  await expect(c.locator(".lp-kv-k")).toHaveText(KEYS);
  await expect(kv(c, "Instructions")).toHaveText(DRAFT.goal);
  await expect(kv(c, "Done when")).toHaveText(`${DRAFT.check} passes · ${DRAFT.done_when}`);
  await expect(kv(c, "Where")).toContainText("In a copy of");
  await expect(kv(c, "May touch")).toHaveText("anywhere in its folder");
  await expect(kv(c, "Gives up at")).toHaveText("5 rounds · 90 min · $15 · asks before one-way steps");
  await expect(kv(c, "Once it passes")).toHaveText("waits for you");
  await expect(kv(c, "First")).toContainText("Makes that working copy");
  // A step that can be undone isn't labelled (#1685): only one-way steps are.
  await expect(kv(c, "First")).not.toContainText("can be undone");
  await expect(c.locator(".btn")).toHaveText(["Start loop", "Edit", "Not now"]);
  // The setup step's command only behind show.
  await expect(c).not.toContainText("git worktree");
  await c.locator(".lp-dstep [data-lp-show]").click();
  await expect(c.locator(".lp-dstep .lp-code")).toHaveText(DRAFT.setup[0].run);
  const text = page.locator(".active-pane .cv-agent").last().locator(".cv-text");
  await expect(text).toContainText("Here's a loop for it.");
  await expect(text).not.toContainText("cue-loop");
  await expect(text).not.toContainText("done_when");
  expect((await cue.called("loop_draft_steps")).args.draft).toMatchObject({ name: "Chart-line corrections" });
  // Asked once per draft, however often the chat is drawn.
  await page.evaluate(() => renderMain());
  expect(await cue.calls("loop_draft_steps")).toHaveLength(1);
});

// #1713: Codex reports no cost, so a loop on Codex has no spend limit: it stops on rounds and time. Its card says so by
// the limits; its form says so under Runs on, its Spend field off; and saved, it sends no spend.
test("a draft on Codex has no spend limit: its card says so, and its form's Spend is off with why", async ({ cue, page }) => {
  await openWithReply(cue, page, block({ ...DRAFT, agent: "Codex" }));
  const c = card(page);
  await expect(kv(c, "Gives up at")).toHaveText("5 rounds · 90 min · no spend limit (Codex doesn't report cost) · asks before one-way steps");
  await c.locator(".btn", { hasText: "Edit" }).click();
  const why = "Codex doesn't report cost, so a Codex loop stops on rounds and time, not spend.";
  await expect(page.locator(".lp-codex-spend").first()).toHaveText(why);
  await expect(page.locator("#lp-spend")).toBeDisabled();
  await expect(page.locator("#lp-spend")).toHaveValue("");
  // Picking Claude Code under Runs on turns Spend back on, with its number.
  await page.locator('[data-lp-set="agent:"]').click();
  await expect(page.locator("#lp-spend")).toBeEnabled();
  await expect(page.locator("#lp-spend")).toHaveValue("15");
  await expect(page.locator(".lp-codex-spend")).toHaveCount(0);
  // A draft on Claude Code keeps its limit in dollars.
  await openWithReply(cue, page, block(DRAFT));
  await expect(kv(card(page), "Gives up at")).toHaveText("5 rounds · 90 min · $15 · asks before one-way steps");
});

// #1713: a block naming no agent, written in a Codex chat, runs on Codex (Start loop saves it so): its card and form
// know it, and Save changes sends no spend; moved to Claude Code in the form, it says so and keeps its limit.
test("a draft naming no agent in a Codex chat is on Codex: no spend limit on its card, its form or what it saves", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "names");
    Object.assign(s, { harness: "codex", hosted: true });
    s.thread.push({ role: "you", text: "Give me a loop for the chart-line corrections", at_ms: s.since_ms + 1000 }, { role: "agent", text, at_ms: s.since_ms + 2000 });
  }, block(DRAFT));
  await page.evaluate(() => setActive(null, "names"));
  const c = card(page);
  await expect(kv(c, "Gives up at")).toHaveText("5 rounds · 90 min · no spend limit (Codex doesn't report cost) · asks before one-way steps");
  await c.locator(".btn", { hasText: "Edit" }).click();
  const pop = page.locator(".lp-pop");
  await expect(page.locator("#lp-spend")).toBeDisabled();
  await pop.locator("[data-lp-save]").click();
  await expect(pop).toHaveCount(0);
  await page.locator(".lp-rec [data-lp-dstart]").click();
  expect((await cue.called("loop_start_draft")).args.draft).toMatchObject({ agent: "codex", spend_usd: 0 });
});

test("a Codex chat's draft moved to Claude Code in its form stays on Claude Code, with its spend limit", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "names");
    Object.assign(s, { harness: "codex", hosted: true });
    s.thread.push({ role: "you", text: "Give me a loop", at_ms: s.since_ms + 1000 }, { role: "agent", text, at_ms: s.since_ms + 2000 });
  }, block(DRAFT));
  await page.evaluate(() => setActive(null, "names"));
  await card(page).locator(".btn", { hasText: "Edit" }).click();
  await page.locator('[data-lp-set="agent:"]').click();
  await expect(page.locator("#lp-spend")).toHaveValue("15");
  await page.locator(".lp-pop [data-lp-save]").click();
  await expect(kv(card(page), "Gives up at")).toHaveText("5 rounds · 90 min · $15 · asks before one-way steps");
  await page.locator(".lp-rec [data-lp-dstart]").click();
  expect((await cue.called("loop_start_draft")).args.draft).toMatchObject({ agent: "claude", spend_usd: 15 });
});

// #1713: a run on Codex has no cost to show: its card's live line counts its tokens instead.
test("a run on Codex shows the tokens it used, not dollars", async ({ cue, page }) => {
  await openWithReply(cue, page, block({ ...DRAFT, agent: "codex" }));
  await page.locator(".lp-rec [data-lp-dstart]").click();
  await cue.called("loop_start_draft");
  await page.evaluate(() => { loopsList = (loopsList || []).map((l) => (l.id === loopRuns[0].loop_id ? { ...l, agent: "codex" } : l)); if (!loopsList.some((l) => l.id === loopRuns[0].loop_id)) loopsList = [...(loopsList || []), { id: loopRuns[0].loop_id, agent: "codex" }]; });
  await page.evaluate(() => setActive(null, "names"));
  const c = card(page);
  await runBecomes(page, { status: "working", round: 2, max_rounds: 5, time_min: 45, spend_usd: 0, spent_usd: 0, tokens: 1_200_000, clock_ms: 31 * 60000, rounds: [{ n: 1, pass: false, passed: 10, failed: 2, checked_ms: 1 }] });
  await expect(c.locator(".lp-rec-live")).toHaveText("Round 2 of 5·last check 10 of 12·31/45 min·1.2M tokens");
  await expect(c.locator(".lp-rec-live")).not.toContainText("$");
});

test("with no check, no setup and decisions none: the card says so; an old draft is named by its goal's start", async ({ cue, page }) => {
  const { name, summary, plan, setup, ...old } = DRAFT;
  await openWithReply(cue, page, block({ ...old, check: "", decisions: "none", rounds: 1, scope: ["src/lines/"], on_green: "commit" }));
  const c = card(page);
  await expect(c.locator(".lp-rec-name")).toHaveText("Take the latest nightly feedback's top…");
  await expect(c.locator(".lp-kv-k")).toHaveText(KEYS.slice(0, -1));
  await expect(kv(c, "Done when")).toHaveText(DRAFT.done_when);
  await expect(kv(c, "May touch")).toHaveText("src/lines/");
  await expect(kv(c, "Gives up at")).toHaveText("1 round · 90 min · $15 · never asks");
  await expect(kv(c, "Once it passes")).toHaveText("commits on its branch");
});

test("the name a loop goes by: its name, else its goal's first sentence, first 6 words, … when cut", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  const name = (l) => page.evaluate((l) => lpName(l), l);
  expect(await name({ name: " Chart-line corrections ", goal: "anything" })).toBe("Chart-line corrections");
  expect(await name({ goal: "Fix the failing parser tests" })).toBe("Fix the failing parser tests");
  expect(await name({ goal: "Fix the bug. Then write a test for it and tidy the module." })).toBe("Fix the bug");
  expect(await name({ goal: "Make npm test pass on this branch; don't change what the tests assert" })).toBe("Make npm test pass on this…");
  expect(await name({ goal: "Keep main green\nand tell me when it isn't" })).toBe("Keep main green");
  expect(await name({ goal: "" })).toBe("Untitled loop");
  // A run is named by its loop; with the loop gone, by its own goal's start.
  await page.evaluate(() => { loopsList = [{ id: "lx", name: "Docs check", goal: "Check every doc link and fix the broken ones" }]; });
  expect(await page.evaluate(() => lpRunName({ loop_id: "lx", goal: "whatever" }))).toBe("Docs check");
  expect(await page.evaluate(() => lpRunName({ loop_id: "gone", goal: "Check every doc link and fix the broken ones" }))).toBe("Check every doc link and fix…");
});

test("after Start it's the same card, following the run: state, name, started, Open the run ›, Pause, Stop, the live line", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  const id = await card(page).getAttribute("data-lp-draft-card");
  await page.locator(".lp-rec [data-lp-dstart]").click();
  expect((await cue.called("loop_start_draft")).args).toMatchObject({ sessionId: "names", approve: false, draft: { goal: DRAFT.goal } });
  // Start opens the new loop's page on Loops, picked (#1037); back in the chat, its card follows the run.
  const ids = await page.evaluate(() => ({ run: loopRuns[0].id, loop: loopRuns[0].loop_id }));
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
  await expect(page.locator(`[data-loop-page="${ids.loop}"][data-run="${ids.run}"] .dkh-n`)).toHaveText("Chart-line corrections");
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", ids.loop);
  await page.evaluate(() => setActive(null, "names"));
  const c = card(page);
  await expect(c).toHaveCount(1);
  await expect(c).toHaveClass(/run/);
  await expect(c).toHaveAttribute("data-lp-draft-card", id);
  await expect(c.locator(".lp-rec-name")).toHaveText("Chart-line corrections");
  await expect(c.locator(".lp-rec-h .lp-hint")).toHaveText(/^started \d+:\d\d$/);
  await expect(c.locator(".lp-rec-h button")).toHaveText(["Open the run ›", "Pause", "Stop"]);
  await expect(c.getByRole("button", { name: "Stop the loop" })).toHaveClass(/deny/);
  await expect(c.locator(".lp-kv-k")).toHaveText(KEYS.slice(0, -1));
  await expect(kv(c, "Where")).toHaveText(`its own session · ${DRAFT.folder}`);
  await expect(c.locator("[data-lp-dstart]")).toHaveCount(0);
  await runBecomes(page, { status: "working", round: 2, max_rounds: 5, time_min: 45, spend_usd: 10, clock_ms: 31 * 60000, spent_usd: 3.2, rounds: [{ n: 1, pass: false, passed: 10, failed: 2, checked_ms: 1 }] });
  await expect(c.locator(".lp-rec-live")).toHaveText("Round 2 of 5·last check 10 of 12·31/45 min·$3.20/$10");
  await expect(c.locator(".lp-rec-bar")).toHaveCount(2);
  await expect(c.locator(".lp-rec-edit button")).toHaveText("Edit");
  await runBecomes(page, { status: "paused", why: "You paused it." });
  await expect(c.locator(".lp-rec-h button")).toHaveText(["Open the run ›", "Resume", "Stop"]);
  await expect(c.locator(".lp-rec-why")).toHaveText("You paused it.");
  await runBecomes(page, { status: "stopped", stop: "rounds", why: "Out of rounds." });
  await expect(c.locator(".lp-rec-h button")).toHaveText(["Open the run ›"]);
  await expect(c.locator(".lp-rec-edit")).toHaveCount(0);
  await runBecomes(page, { status: "green", stop: "" });
  await expect(c.locator(".lp-rec-h button")).toHaveText(["Review ›"]);
  await runBecomes(page, { status: "committed", ended_ms: Date.now() });
  await expect(c.locator(".lp-rec-h button")).toHaveText(["Open the run ›"]);
  await c.locator("[data-lp-goto]").click();
  // Open the run › is the Loops tab with its loop picked and this run on its page (no page of its own, #300).
  const rid = await page.evaluate(() => loopRuns[0].id);
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
  await expect(page.locator(`[data-loop-page][data-run="${rid}"] .dkh-n`)).toHaveText("Chart-line corrections");
});

test("a loop the chat leads itself: the card stays in the reply (none on top), and it says this chat", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dstart]").click();
  await expect(page.locator(".lpv-row.on")).toHaveCount(1);
  await page.evaluate(() => setActive(null, "names"));
  await runBecomes(page, { session_id: "names" });
  await expect(card(page)).toHaveCount(1);
  await expect(page.locator(".active-pane .lp-rec.lp-rec-top")).toHaveCount(0);
  await expect(kv(card(page), "Where")).toHaveText(`this chat · ${DRAFT.folder}`);
});

test("Start says Checking… while its setup and check run, and a failed setup step says why under the buttons", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  await cue.override("loop_start_draft", () => new Promise((_, no) => { window.lpFail = () => no("fatal: a branch named 'line-tune' already exists\ngit worktree add stopped: nothing was started"); }));
  await page.locator(".lp-rec [data-lp-dstart]").click();
  await expect(page.locator(".lp-rec [data-lp-dstart]")).toHaveText("Checking…");
  await page.evaluate(() => window.lpFail());
  await expect(page.locator(".lp-rec .lp-derr")).toContainText("Not ready.");
  await expect(page.locator(".lp-rec .lp-derr .lp-out")).toContainText("a branch named 'line-tune' already exists");
  await expect(page.locator(".lp-rec [data-lp-dstart]")).toHaveText("Start loop");
  await expect(page.locator(".lp-rec [data-lp-dstart]")).toBeDisabled();
});

test("a slow check: the card says what Start is running, for how long, and shows its output on demand (#1685)", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  const c = card(page);
  await cue.override("loop_start_draft", () => new Promise(() => {}));
  await cue.override("loop_draft_progress", () => ({ what: "Its check", why: "", cmd: "tests/run.sh unit; tests/run.sh ui", started_ms: now() - (16 * 60 + 5) * 1000, tail: "   Compiling cue v0.1.99\n    Building [=====>    ] 812/1630" }));
  await c.locator("[data-lp-dstart]").click();
  await expect(c.locator("[data-lp-dstart]")).toHaveText("Checking…");
  const prog = c.locator(".lp-dprog");
  await expect(prog.locator(".lp-dprog-h b")).toHaveText("Its check");
  await expect(prog.locator(".lp-code")).toHaveText("tests/run.sh unit; tests/run.sh ui");
  await expect(prog.locator(".lp-dprog-h")).toContainText(/running 16m 0[5-9]s/);
  // Its output only on show output, its newest line there.
  await expect(prog.locator(".lp-out")).toHaveCount(0);
  await prog.getByRole("button", { name: "show output" }).click();
  await expect(prog.locator(".lp-out")).toContainText("Building [=====>    ] 812/1630");
  // A setup step before it says which, and why.
  await cue.override("loop_draft_progress", () => ({ what: "Setup step 1 of 1", why: "Makes that working copy", cmd: "git worktree add ../order-engine-worktrees/line-tune -b line-tune", started_ms: now() - 3000, tail: "" }));
  await expect(prog.locator(".lp-dprog-h b")).toHaveText("Setup step 1 of 1");
  await expect(prog.locator(".lp-dprog-h")).toContainText("Makes that working copy");
  await expect(prog.locator(".lp-out")).toHaveText("Nothing written yet.");
});

test("Start that fails stops asking what it runs: the progress line goes with it", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  const c = card(page);
  await cue.override("loop_start_draft", () => new Promise((_, no) => { window.lpFail = () => no("Not ready: its check didn't finish; nothing was started."); }));
  await cue.override("loop_draft_progress", () => ({ what: "Its check", why: "", cmd: "pytest -q", started_ms: now() - 2000, tail: "" }));
  await c.locator("[data-lp-dstart]").click();
  await expect(c.locator(".lp-dprog")).toHaveCount(1);
  await page.evaluate(() => window.lpFail());
  await expect(c.locator(".lp-derr")).toContainText("Not ready.");
  await expect(c.locator(".lp-dprog")).toHaveCount(0);
});

test("a setup step with a long why: show sits at the end of its text, never on a line alone (#1685)", async ({ cue, page }) => {
  const why = "its own copy of local main, so the sweep never reads half-done edits from other sessions working in the same checkout";
  await openWithReply(cue, page, block({ ...DRAFT, setup: [{ ...DRAFT.setup[0], why }] }));
  const row = card(page).locator(".lp-dstep-why");
  await expect(row).toHaveText(`${why} · show`);
  // The show link starts on the line its words end on (before, the hint and show wrapped to a line of their own).
  const { wordsEnd, showTop } = await row.evaluate((el) => {
    const r = document.createRange();
    r.selectNodeContents(el.firstChild);
    const rects = [...r.getClientRects()];
    return { wordsEnd: Math.max(...rects.map((x) => x.bottom)), showTop: el.querySelector(".lp-show").getBoundingClientRect().top };
  });
  expect(showTop).toBeLessThan(wordsEnd);
});

test("a check that can't run stops Start with what's missing; Start stays off until Check again finds it ready", async ({ cue, page }) => {
  const draft = { ...DRAFT, check: "cd scripts/missing && python3 score.py" };
  await openWithReply(cue, page, block(draft));
  const c = card(page);
  await cue.override("loop_start_draft", ({ draft: d }) => { throw `Not ready: scripts/missing not found (its check: ${d.check}); setup ran: git worktree add; nothing was started.`; });
  await c.locator("[data-lp-dstart]").click();
  await expect(c.locator(".lp-derr")).toContainText("Not ready.");
  await expect(c.locator(".lp-derr .lp-hint")).toContainText("scripts/missing not found");
  // Start is off; Check again is the way on, and still not ready says so again.
  await expect(c.locator(".lp-dacts .btn.primary")).toHaveText("Check again");
  await expect(c.locator("[data-lp-dstart]")).toBeDisabled();
  expect((await cue.calls("loop_start_draft")).length).toBe(1);
  await c.locator("[data-lp-dcheck]").click();
  await expect(c.locator(".lp-derr .lp-hint")).toContainText("scripts/missing not found");
  // Fixed (here: the check changed), Check again finds it ready, and Start goes on.
  await cue.override("loop_ready_draft", () => "its check runs and fails now (exit 1): that's what the loop works on.");
  await c.locator("[data-lp-dcheck]").click();
  await expect(c.locator(".lp-dready")).toContainText("Ready: its check runs and fails now (exit 1)");
  await expect(c.locator(".lp-derr, [data-lp-dcheck]")).toHaveCount(0);
  await expect(c.locator(".lp-dacts .btn.primary")).toHaveText("Start loop");
  await page.evaluate(() => CueBridge.override("loop_start_draft"));
  await c.locator("[data-lp-dstart]").click();
  expect((await cue.calls("loop_start_draft")).length).toBe(2);
  // Start opens the new loop's page on Loops (#1037, 64c33a9242); back in the chat, its card follows the run.
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
  await page.evaluate(() => setActive(null, "names"));
  await expect(c).toHaveClass(/run/);
});

test("a one-way setup step shows its capsule under First, and Start becomes Approve and start, sending approve", async ({ cue, page }) => {
  await openWithReply(cue, page, block(ONE_WAY));
  const c = card(page);
  await expect(c.locator("[data-lp-dstart]")).toHaveText("Approve and start");
  await expect(c.locator(".lp-dstep").nth(1).locator(".lp-kind.ow")).toHaveText("one-way");
  await expect(c.locator(".lp-dstep").nth(1)).toContainText("it pushes: the remote can't be unpushed");
  await c.locator("[data-lp-dstart]").click();
  expect((await cue.called("loop_start_draft")).args.approve).toBe(true);
  // Start opens the new loop's page on Loops (#1037, 64c33a9242); back in the chat, its card follows the run.
  await expect(page.locator(".switch-view button.on")).toHaveText(/^Loops/);
  await page.evaluate(() => setActive(null, "names"));
  await expect(c).toHaveClass(/run/);
});

test("Edit on a draft opens the form as a popup over the chat; Save changes keeps them in the draft, Start sends them; Esc closes", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dedit]").click();
  const pop = page.locator(".lp-pop");
  await expect(pop).toBeVisible();
  await expect(pop.locator(".lp-form-t")).toHaveText("Edit loop");
  await expect(pop.locator(".lp-form-top .lp-hint")).toHaveText("drafted in this chat · used when you start it");
  await expect(page.locator(".switch-view button.on")).not.toHaveText(/^Loops/);
  await expect(page.locator("#lp-name")).toHaveValue(DRAFT.name);
  await expect(page.locator("#lp-goal")).toHaveValue(DRAFT.goal);
  await expect(page.locator("#lp-done")).toHaveValue(DRAFT.done_when);
  await expect(page.locator("#lp-cwd")).toHaveValue(DRAFT.folder);
  await expect(page.locator(".lp-setup-note")).toContainText(`Make its folder first: ${DRAFT.setup[0].run}`);
  await page.keyboard.press("Escape");
  await expect(pop).toHaveCount(0);
  await page.locator(".lp-rec [data-lp-dedit]").click();
  await page.locator("#lp-name").fill("Line tune");
  await pop.locator("[data-lp-save]").click();
  await expect(pop).toHaveCount(0);
  expect(await cue.calls("loop_save")).toEqual([]);
  expect(await cue.calls("loop_save_live")).toEqual([]);
  await expect(card(page).locator(".lp-rec-name")).toHaveText("Line tune");
  await page.locator(".lp-rec [data-lp-dstart]").click();
  expect((await cue.called("loop_start_draft")).args.draft).toMatchObject({ name: "Line tune", goal: DRAFT.goal, folder: DRAFT.folder });
});

test("Esc with a list open in Edit's popup shuts just the list, your edits kept; a second Esc closes the popup (#1493)", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dedit]").click();
  const pop = page.locator(".lp-pop");
  await page.locator("#lp-name").fill("Line tune");
  await pop.locator(".lp-seg button", { hasText: "Weekly" }).click();
  for (const which of ["lp-project", "lp-session", 'data-lp=\\"day\\"']) {
    await pop.locator(`.csel-b[data-csel*="${which}"]`).click();
    await expect(pop.locator(".csel.open")).toHaveCount(1);
    await page.keyboard.press("Escape");
    await expect(pop.locator(".csel.open")).toHaveCount(0);
    await expect(pop).toBeVisible();
    await expect(page.locator("#lp-name")).toHaveValue("Line tune");
  }
  await page.keyboard.press("Escape");
  await expect(pop).toHaveCount(0);
});

test("Not now puts the card away, the reply stays", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dhide]").click();
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  await expect(page.locator(".active-pane .cv-agent").last()).toContainText("Here's a loop for it.");
});

// #978: Not now is kept: the card stays away through a redraw and a reload (a restart draws the window afresh the
// same way); a draft of the same loop written after it shows.
test("Not now is kept through a redraw and a reload; a later draft of that loop shows", async ({ cue, page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dhide]").click();
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  await page.evaluate(() => renderMain());
  await expect(page.locator(".active-pane .cv-agent").last()).toContainText("Here's a loop for it.");
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  await openWithReply(cue, page, block(DRAFT));
  await expect(page.locator(".active-pane .cv-agent").last()).toContainText("Here's a loop for it.");
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  // Written after Not now: offered anew.
  await cue.change((st, text) => {
    const s = st.sessions.find((x) => x.session_id === "names");
    s.thread.push({ role: "you", text: "Let's do that loop after all", at_ms: Date.now() + 1000 }, { role: "agent", text, at_ms: Date.now() + 2000 });
  }, block({ ...DRAFT, rounds: 3 }));
  await expect(card(page)).toHaveCount(1);
  await expect(kv(card(page), "Gives up at")).toContainText("3 rounds");
});

// #1686: two cards of the same loop name in one chat (a later reply offering it again, changed): Not now on the first
// puts away only that card, through a reload too; the second stays and can be started.
test("Not now on one of two same-named loop cards puts away only that card, through a reload too (#1686)", async ({ cue, page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const later = { ...DRAFT, rounds: 3 };
  const two = async () => {
    await openWithReply(cue, page, block(DRAFT));
    await cue.change((st, text) => {
      const s = st.sessions.find((x) => x.session_id === "names");
      s.thread.push({ role: "you", text: "Fewer rounds", at_ms: s.since_ms + 3000 }, { role: "agent", text, at_ms: s.since_ms + 4000 });
    }, block(later));
  };
  await two();
  await expect(card(page)).toHaveCount(2);
  await expect(card(page).locator(".lp-rec-name")).toHaveText([DRAFT.name, DRAFT.name]);
  await card(page).first().locator("[data-lp-dhide]").click();
  await expect(card(page)).toHaveCount(1);
  await expect(kv(card(page), "Gives up at")).toContainText("3 rounds");
  // A restart: the window loaded afresh, the same chat drawn again.
  await two();
  await expect(card(page)).toHaveCount(1);
  await expect(kv(card(page), "Gives up at")).toContainText("3 rounds");
  await expect(card(page).locator("[data-lp-dstart]")).toBeEnabled();
});

// #977: Not now fades the card, then folds it shut before it's put away: its height shrinks over the fold and nothing
// is left behind. Under reduced motion it goes at once.
test("Not now fades the card and folds it shut before putting it away", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  const c = card(page), reply = page.locator(".active-pane .cv-agent").last();
  const h0 = await c.evaluate((e) => e.offsetHeight);
  // Mid-fold: still there, fading and shrinking, its Not now not clickable twice. Clicked and looked at in one step, the
  // fold held at 260ms of its 360 while looked at, then let go: a busy machine can't have ended it first.
  const mid = await c.evaluate((e) => {
    e.querySelector("[data-lp-dhide]").click();
    const fold = e.getAnimations().find((a) => a.effect?.getTiming().duration === 360);
    if (!fold) return { folding: e.dataset.folding, fold: false };
    fold.pause();
    fold.currentTime = 260;
    const r = { h: e.getBoundingClientRect().height, o: +getComputedStyle(e).opacity, folding: e.dataset.folding, fold: true };
    fold.play();
    return r;
  });
  expect(mid.fold).toBe(true);
  expect(mid.folding).toBe("1");
  expect(mid.o).toBeLessThan(0.05);
  expect(mid.h).toBeGreaterThan(0);
  expect(mid.h).toBeLessThan(h0);
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  await expect(reply).toContainText("Here's a loop for it.");
});

test("under reduced motion Not now puts the card away at once", async ({ cue, page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dhide]").click();
  expect(await page.locator(".lp-rec").count()).toBe(0);
});

/** Chat "names" leading a running loop (round 2 of 5) since before its last reply. */
async function openLeading(cue, page, thread = []) {
  await cue.open("board-waiting", { frozen: true });
  await cue.change((st, thread) => {
    const s = st.sessions.find((x) => x.session_id === "names");
    thread.forEach((m, i) => s.thread.push({ ...m, at_ms: s.since_ms + 2000 + i * 1000 }));
    s.thread.push({ role: "agent", text: "Fixed the two date tests; running the suite next.", at_ms: s.since_ms + 9000 });
  }, thread);
  await page.evaluate(async () => {
    const s = state.sessions.find((x) => x.session_id === "names");
    const l = await invoke("loop_save", { l: { name: "Parser green", goal: "Make the parser suite pass", done_when: "npm test passes", check_cmd: "npm test", max_rounds: 5, project: s.project, time_min: 45, spend_usd: 10, scope: ["src/parser/"], decide: "oneway" } });
    loopsList = await invoke("loops_list");
    loopRuns = [{ id: "rl", loop_id: l.id, session_id: "names", project: s.project, cwd: "/Users/me/web", goal: l.goal, done_when: l.done_when, check_cmd: "npm test", status: "working", round: 2, max_rounds: 5, time_min: 45, spend_usd: 10, clock_ms: 31 * 60000, spent_usd: 3.2, step: "fixing the last two tests", on_green: "wait", rounds: [{ n: 1, pass: false, passed: 10, failed: 2, checked_ms: 1 }], created_ms: s.since_ms + 1000, updated_ms: s.since_ms + 9000, ended_ms: null }, ...(loopRuns || [])];
    setActive(null, "names");
  });
}

test("Edit on a running loop's card: the popup says when it applies; Save changes calls loop_save_live and toasts what it said", async ({ cue, page }) => {
  await openLeading(cue, page);
  const card = page.locator(".active-pane .lp-rec.lp-rec-top");
  await expect(card).toHaveCount(1);
  await expect(card.locator(".lp-rec-name")).toHaveText("Parser green");
  // The card stops at its live line (#1698): what it runs with, and Edit, are its chat's Setup tab, after Files.
  await expect(card.locator(".lp-kv, [data-lp-pop]")).toHaveCount(0);
  await expect(page.locator(".active-pane .stabs .stab")).toHaveText(["Chat", "Activity", "Decisions", /^Agents/, "Scripts", "Files", "Setup"]);
  await page.locator('.active-pane [data-bg-tab="setup"]').click();
  const c = page.locator(".active-pane .lp-setup");
  await expect(c.locator(".lp-kv-k")).toHaveText(["Instructions", "Done when", "Where", "May touch", "Gives up at", "Once it passes"]);
  await expect(kv(c, "Where")).toHaveText("this chat · /Users/me/web");
  await expect(kv(c, "May touch")).toHaveText("src/parser/");
  await c.locator("[data-lp-pop]").click();
  const pop = page.locator(".lp-pop");
  await expect(pop.locator(".lp-form-t")).toHaveText("Edit loop");
  await expect(pop.locator(".lp-form-top .lp-hint")).toHaveText("running · round 2 of 5 · changes apply from round 3");
  await expect(pop.locator(".lp-foot .lp-hint")).toHaveText("Round 2 keeps going as it started.");
  await expect(pop.locator(".lp-foot .btn")).toHaveText(["Cancel", "Save changes"]);
  await expect(page.locator("#lp-goal")).toHaveValue("Make the parser suite pass");
  // × and Esc close it, nothing saved.
  await pop.locator('.lp-form-top [data-lp-close]').click();
  await expect(pop).toHaveCount(0);
  await c.locator("[data-lp-pop]").click();
  await page.keyboard.press("Escape");
  await expect(pop).toHaveCount(0);
  expect(await cue.calls("loop_save_live")).toEqual([]);
  // The run "rl" lives only in this window (openLeading injects it), so the fake can't see it as
  // live; answer the way the hub does for a run on round 3.
  await cue.override("loop_save_live", (a) => ({ loop: a.l, said: "Saved: applies from round 3", from_round: 3 }));
  await c.locator("[data-lp-pop]").click();
  await page.locator("#lp-goal").fill("Make the parser suite pass; leave the lexer alone");
  await pop.locator("[data-lp-save]").click();
  const args = (await cue.called("loop_save_live")).args;
  expect(args.l).toMatchObject({ name: "Parser green", goal: "Make the parser suite pass; leave the lexer alone", check_cmd: "npm test", max_rounds: 5 });
  expect(args.l.id).toBeTruthy();
  await expect(pop).toHaveCount(0);
  await expect(page.locator(".toast")).toContainText("Saved: applies from round 3");
});

test("Cue's round messages are thin lines, never your bubbles; Output and What Cue sent unfold; its lead's replies say Its lead; its box goes to its lead", async ({ cue, page }) => {
  const first = "Make the parser suite pass\n\nThis is a loop Cue runs, up to 5 rounds. When you end your turn, Cue runs `npm test` in /Users/me/web itself. If it fails, you get its output as the next round. Work until you think it passes, then end your turn. Don't commit, and don't change what the tests assert to make them pass.";
  const round = "Round 2 of 5: `npm test` failed (exit 1, 2 failing, 10 passing). The end of its output:\n\n```\nFAIL dates.test.js\n  ✕ parses ISO weeks\n```\n\nFix it, then end your turn.";
  await openLeading(cue, page, [{ role: "you", text: first }, { role: "agent", text: "On it." }, { role: "you", text: round }]);
  const lines = page.locator(".active-pane .lp-rline .lp-rl-t");
  await expect(lines).toHaveText(["⟳ Loop started · done when npm test passes · What Cue sent", "Round 2 of 5 started · check failed, 10 of 12 pass · Output · What Cue sent"]);
  await expect(page.locator(".active-pane .cv-you, .active-pane .mg-you").filter({ hasText: "This is a loop Cue runs" })).toHaveCount(0);
  await lines.nth(1).getByRole("button", { name: "Output" }).click();
  await expect(page.locator(".active-pane .lp-rline").nth(1).locator("pre.lp-rl-full")).toHaveText("FAIL dates.test.js\n  ✕ parses ISO weeks");
  await lines.nth(0).getByRole("button", { name: "What Cue sent" }).click();
  await expect(page.locator(".active-pane .lp-rline").nth(0).locator(".lp-rl-full")).toContainText("If it fails, you get its output");
  // The same words in one plain line, where one line shows.
  expect(await page.evaluate((t) => cueMsgPlain(t, "names"), round)).toBe("Told names · Round 2 of 5 started · check failed, 10 of 12 pass");
  // Said once over its turn, on the turn's head line (#1156).
  await expect(page.locator(".active-pane .mg-th .mg-who").last()).toHaveText("Its lead");
  // Its box says what every chat's does (#1099).
  await expect(page.locator(".active-pane textarea").last()).toHaveAttribute("placeholder", "Reply…");
});

test("Edit never picks a check itself: a draft with none keeps none, though its folder suggests one", async ({ cue, page }) => {
  // Project "web" (/Users/me/web): loop_checks finds npm test there, which a New loop form would fill in.
  await openWithReply(cue, page, block({ ...DRAFT, project: "web", check: "", setup: [] }));
  await cue.change((st) => { st.sessions.push({ ...st.sessions.find((x) => x.session_id !== "names" && !x.machine), session_id: "web-1", project: "web", cwd: "/Users/me/web" }); });
  await expect.poll(() => page.evaluate(() => lpCwd("web"))).toBe("/Users/me/web");
  await page.locator(".lp-rec [data-lp-dedit]").click();
  await expect.poll(() => page.evaluate(() => lp?.found?.length || 0)).toBeGreaterThan(0);
  await expect(page.locator("#lp-check")).toHaveValue("");
  await page.locator(".lp-pop [data-lp-save]").click();
  await expect(kv(card(page), "Done when")).toHaveText(DRAFT.done_when);
  await page.locator(".lp-rec [data-lp-dstart]").click();
  expect((await cue.called("loop_start_draft")).args.draft.check).toBe("");
});

test("Edit's popup keeps a New loop form open on Loops; Cancel brings it back and the cursor to Edit", async ({ cue, page }) => {
  await openLeading(cue, page);
  await page.evaluate(() => { lp = lpFields({}, "web"); lp.goal = "half typed"; });
  await page.locator('.active-pane [data-bg-tab="setup"]').click();
  await page.locator(".active-pane .lp-rec-edit [data-lp-pop]").click();
  await expect(page.locator(".lp-pop #lp-goal")).toHaveValue("Make the parser suite pass");
  await page.locator(".lp-pop .lp-foot [data-lp-close]").click();
  await expect(page.locator(".lp-pop")).toHaveCount(0);
  expect(await page.evaluate(() => lp?.goal)).toBe("half typed");
  await expect(page.locator(".active-pane .lp-rec-edit [data-lp-pop]")).toBeFocused();
});

test("a draft whose goal an old, ended run of this chat had keeps Start loop; a live run with it is the draft's", async ({ cue, page }) => {
  await openWithReply(cue, page, block(DRAFT));
  const run = (status, ended) => ({ id: `old-${status}`, session_id: "names", goal: DRAFT.goal, status, round: 3, max_rounds: 5, rounds: [], created_ms: 1, updated_ms: 2, ended_ms: ended ? 2 : null });
  await page.evaluate((r) => { loopRuns = [r]; renderMain(); }, run("committed", true));
  await expect(card(page).locator("[data-lp-dstart]")).toHaveCount(1);
  await expect(page.locator(".active-pane .lp-rec.run")).toHaveCount(0);
  await page.evaluate((r) => { loopRuns = [r]; renderMain(); }, run("working", false));
  await expect(page.locator(".active-pane .lp-rec.run")).toHaveCount(1);
});

test("your own words quoting Cue's loop messages stay your bubbles; Cue's real ones, with a desk block or for a teammate, are lines", async ({ cue, page }) => {
  const quote1 = "Why did it say \"Commit the changes this loop made on main now\"? Don't.";
  const quote2 = "It wrote:\n\nThis is a loop Cue runs, up to 5 rounds. When you end your turn, Cue runs `npm test`\n\nis that right?";
  await openLeading(cue, page, [{ role: "you", text: quote1 }, { role: "agent", text: "On it." }, { role: "you", text: quote2 }]);
  await expect(page.locator(".active-pane .lp-rline")).toHaveCount(0);
  const got = await page.evaluate(() => [
    lpCueOf("`npm test` passes. Commit the changes this loop made on loop/parser now: one commit, its message from the goal (\"g\"). Only the files you changed for it. Don't push."),
    lpCueOf("It's done (the page loads). Commit the changes this loop made on main now: one commit, its message from the goal (\"g\")."),
    lpCueOf("For your teammate Ann: Round 2 of 5: `npm test` passes."),
    lpCueOf('<desk project="web">\nitem 4\n</desk>\n\nRound 3 of 5: it\'s done'),
    lpCueOf("Note: Commit the changes this loop made on main now: one commit, its message from the goal"),
  ].map((c) => c && `${c.head} · ${c.rest}`));
  expect(got).toEqual(["Passed · commit on <code>loop/parser</code>", "Passed · commit on <code>main</code>", "Round 2 of 5 · check passes", "Round 3 of 5 · the reviewer says it's done", null]);
});

test("a loop's chat box keeps every chat's words: nothing rewrites it to talk of its lead (#1099)", async ({ cue, page }) => {
  await openLeading(cue, page);
  const ph = await page.evaluate(() => [box("s:names", "Reply…", "Send", 'data-act="send-to" data-sid="names"'), box("s:names", "Reply…", "Resume & send", 'data-wake-send="names"', false)]
    .map((h) => /placeholder="([^"]*)"/.exec(h)?.[1]));
  expect(ph).toEqual(["Reply…", "Reply…"]);
});

test("a block that doesn't parse leaves the text as it is, with no card", async ({ cue, page }) => {
  await openWithReply(cue, page, block('{ "name": "broken", "goal": '));
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  await expect(page.locator(".active-pane .cv-agent").last()).toContainText('"name": "broken"');
  expect(await cue.calls("loop_draft_steps")).toEqual([]);
});

test("a cue-loop block inside another fenced block is an example: left in the text, no card", async ({ cue, page }) => {
  const inner = "```cue-loop\n" + JSON.stringify({ name: "example", goal: "g", done_when: "d" }) + "\n```";
  await openWithReply(cue, page, `It looks like this:\n\n\`\`\`\`md\n${inner}\n\`\`\`\`\n\nand in a tilde block:\n\n~~~\n${inner}\n~~~`);
  await expect(page.locator(".active-pane .cv-agent").last()).toContainText('"name":"example"');
  await expect(page.locator(".lp-rec")).toHaveCount(0);
  expect(await cue.calls("loop_draft_steps")).toEqual([]);
  // One standing on its own after an example is the draft.
  expect(await page.evaluate((t) => addOn.plain(t), `A:\n\n~~~\n${inner}\n~~~\n\n${inner}\n\nDone.`)).toBe(`A:\n\n~~~\n${inner}\n~~~\n\nDone.`);
});

test("addOn.plain takes the block out and asks nothing; text with no block comes back as it is", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  const said = await page.evaluate((t) => addOn.plain(t), block(DRAFT));
  expect(said).toBe("Here's a loop for it. It works in a fresh worktree, since the checkout is live.");
  expect(await page.evaluate(() => addOn.plain("no block here\n\n```js\nx\n```"))).toBe("no block here\n\n```js\nx\n```");
  expect(await page.evaluate(() => lpDrafts.size)).toBe(0);
  expect(await cue.calls("loop_draft_steps")).toEqual([]);
});

test("Make this a loop asks with sessionId, as Tauri reads it", async ({ cue, page }) => {
  await cue.open("board-waiting", { frozen: true });
  await page.evaluate(() => lpDraft("names"));
  expect((await cue.called("loop_draft")).args).toEqual({ sessionId: "names" });
  await expect(page.locator("#lp-goal")).toHaveValue("Fix the date parser so the suite passes");
});

const ONE_WAY = { ...DRAFT, setup: [...DRAFT.setup, { run: "git push -u origin line-tune", in: "~/code/order-engine", why: "Pushes it so CI runs on it" }] };

/** A screenshot of the chat with the card, compared with its baseline. */
async function shot(page, name, mask = []) {
  // The chat at its bottom, as a fresh reply leaves it: the card's buttons above the reply's own.
  await page.evaluate(() => { const c = document.querySelector(".active-pane [data-chat]"); c.scrollTop = c.scrollHeight; });
  await page.mouse.move(0, 0);
  await page.evaluate(() => document.fonts.ready.then(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))));
  const png = await page.screenshot({ animations: "disabled", caret: "hide", mask: mask.map((m) => page.locator(m)) });
  const r = compareShot(name, png);
  expect(r.baseline, `baseline for ${name}`).not.toBe("missing");
  expect(await pillProblems(page, "body"), "small labels that aren't a full capsule").toEqual([]);
  expect(r.differ, `pixels that differ from baseline/${name}.png`).toBe(0);
}
test("screen: loop-draft-card", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1280, height: 1040 });
  await openWithReply(cue, page, block(ONE_WAY));
  await page.locator(".lp-rec .lp-kind.ow").waitFor();
  await shot(page, "loop-draft-card");
});

test("screen: loop-draft-run", async ({ cue, page }) => {
  await page.setViewportSize({ width: 1280, height: 1040 });
  await openWithReply(cue, page, block(DRAFT));
  await page.locator(".lp-rec [data-lp-dstart]").click();
  // Start opens the loop's page on Loops (#1037); the shot is the chat's card, so back to the chat.
  await expect(page.locator(".lpv-row.on")).toHaveCount(1);
  await page.evaluate(() => setActive(null, "names"));
  await runBecomes(page, { status: "working", round: 2, max_rounds: 5, time_min: 45, spend_usd: 10, clock_ms: 31 * 60000, spent_usd: 3.2, rounds: [{ n: 1, pass: false, passed: 10, failed: 2, checked_ms: 1 }] });
  await page.locator(".lp-rec.run .lp-rec-live").waitFor();
  await shot(page, "loop-draft-run");
});

test("screen: loop-chat-lines", async ({ cue, page }) => {
  const first = "Make the parser suite pass\n\nThis is a loop Cue runs, up to 5 rounds. When you end your turn, Cue runs `npm test` in /Users/me/web itself. If it fails, you get its output as the next round. Work until you think it passes, then end your turn. Don't commit, and don't change what the tests assert to make them pass.";
  const round = "Round 2 of 5: `npm test` failed (exit 1, 2 failing, 10 passing). The end of its output:\n\n```\nFAIL dates.test.js\n```\n\nFix it.";
  await page.setViewportSize({ width: 1280, height: 1100 });
  await openLeading(cue, page, [{ role: "you", text: first }, { role: "agent", text: "On it." }, { role: "you", text: round }]);
  await page.locator(".active-pane .lp-rline").nth(1).waitFor();
  // The board's right column ends at one of two scrolls (Cue's redraw keeps the picked card in view, as under the
  // Edit popup below): masked, so the shot is the chat's.
  await shot(page, "loop-chat-lines", [".board .col-sessions"]);
});

test("screen: loop-edit-popup", async ({ cue, page }) => {
  await openLeading(cue, page);
  await page.locator('.active-pane [data-bg-tab="setup"]').click();
  await page.locator(".active-pane .lp-rec-edit [data-lp-pop]").click();
  await page.locator(".lp-pop #lp-goal").waitFor();
  // The board's right column, under the dim, ends at one of two scrolls once the popup opens (Cue's redraw keeps
  // the picked card in view): masked, so the shot is the popup's.
  await shot(page, "loop-edit-popup", [".board .col-sessions"]);
});
