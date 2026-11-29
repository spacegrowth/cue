# Loops — design

Status (2026-11-09): **built** (L0–L5, with Claude Code leads). §8 says what shipped beyond the first plan, where
it differs from the design below, and the answers settled on the way. Builds on Cue's `docs/dev/cue-hosted-sessions.md` (hosted sessions, the agent host) and
sits one layer above its `docs/dev/cue-teams.md`.

Where it lives (Cue's repo, `src-tauri/src/`): `hub/loops/` (the runner, `runner.rs` and the `loop_*.rs` beside it,
mounted inside Cue's hub, with the hooks the hub calls: `loops_turn_ended`, `loops_on_hosted`, `loops_mates_done`,
`loops_mate_quiet`, `loops_each_second`, `loops_hub_up`, `loops_touching`, `leads_loop`, and the team skill's loop
rule), `db/loops.rs` and `db/loop_runs.rs` (its tables and queries: loops and notes, runs), `ipc/loops.rs` and `ipc/loop_folder.rs` (the window's commands),
`loop_check.rs`, `loop_awake.rs` (stay-awake), `changes_loops.rs` and `btw_loops.rs` (git helpers and the reviewer,
mounted inside `changes` and `btw`), the window's `ui/loops.js` and `ui/styles/loops.css`, and the tests:
`testing/tests/loops/` (World), `db/loops.rs` (tables), Playwright specs under `tests/ui/`, and the real-CLI suite
`tests/real/` (§8.10). Loops' lock orders are in `docs/dev/lint-allow.toml` with the rest.

Two layers, both first-class:

- **Teams** (`cue-teams.md`): you drive. You hand out work, watch the team, review and commit each teammate.
- **Loops** (this doc): Cue drives. The same team, the same rows, but Cue takes the beats between your decisions:
  the checks, the rounds, the review, the stops.

A loop never replaces driving by hand. You can pause a loop and drive its team yourself, and turn a team you are
driving into a loop ("Make this a loop").

Mocks: Cue Loops design canvas (define, running, done, stops), https://claude.ai/artifact/52XZGcSAAXQv9z9dpBG68G. The six UX directions for a day of teams and loops: Cue UX Directions canvas, https://claude.ai/artifact/1Awsm1whUpdgFbDw6JvL2N.

## 0. The idea in three sentences

A loop is a goal with machine-checked done-conditions and a bounded number of rounds of
*do → check → review → fix* that runs without you until it passes or hits a stop you set. Cue, not the model,
runs the loop: it counts rounds, runs the checks itself, spots no-progress, and enforces the budgets; the lead
only orchestrates the work inside a step. You are interrupted at the loop's gates and nowhere else, and at the
end you get one result to review, not one per agent.

Why loops on top of teams: the slow part of today's relay flow is **you** standing between every
beat (approve the split, wake on each report, review each one, say commit). A loop moves those beats onto
checks that run by themselves, and leaves you the beats only you can take.

## 1. What a loop is

### 1.1 Parts

| Part | What it is | Who fills it |
|---|---|---|
| **Goal** | One line, plus an optional brief (a spec, an issue, a pasted stack trace) | you, or the lead drafts it from the chat |
| **Done when** | Checks that must all pass. Two kinds: **commands** (`cargo test`, `npm test`, a script; exit 0 = pass) and **the reviewer's verdict** (no blocking findings). Optionally **your sign-off** as the last check | you pick commands; the reviewer check is on by default |
| **Steps** | An ordered list. Each step: a work packet (goal line, files, boundaries, its own acceptance), who does it (teammate name, model), and whether it may run in parallel with its neighbours | the lead proposes from the goal; you edit |
| **Scope** | Paths the loop may change. Anything else is out of bounds | from the steps' files; you widen or narrow |
| **Without asking** | What the loop may do on its own: edit in scope, run the check commands, run the listed commands, start up to N teammates | defaults from a template; you edit |
| **Stops** | When it must stop and come to you (§1.3) | defaults; you edit |
| **Budgets** | Rounds (default 5 in the New loop form, at most 10; each template sets its own), work time (default 45 min; the run's clock, which stops while it waits on you, a usage limit or a pause: never the time on the wall), spend (default $10), teammates at once (default 3) | defaults; you edit |
| **On green** | What happens when every check passes: *wait for me* (default) or *commit on my branch* (only when no sign-off path was touched) | you |

A loop definition is short text (a form in Cue, stored in `cue.db` with the loop's runs; "Edit as text" shows it). The lead gets it as
its first message, wrapped by the loop skill (§3.1). Cue keeps the same text to drive the run.

### 1.2 A round

```
plan (round 1 only, lead)  →  steps run (teammates)  →  checks (Cue runs them)  →  review (reviewer agent)
       ↑                                                                                   │
       └──────────── next round: findings + failing checks go back to the step that owns them ─┘
```

A round ends **pass** (every command check passed, reviewer had no blocking findings), **fail** (go round again
if budget allows), or **stop** (§1.3). Round 1 of a multi-step loop starts with the lead's plan: the split into
steps, the files per step, the model per step. The plan is a step like any other: Cue shows it, and it is the
one place where "ask me before the first edit" is a sensible default for bigger loops.

### 1.3 Stops: when it comes to you, and when it never does

| It stops and asks you when | It never interrupts you for |
|---|---|
| all checks pass and *on green* is *wait for me* (the normal end) | a teammate finishing |
| a budget runs out: rounds, time, spend | a round failing inside the budget |
| **no progress**: the same checks fail in two rounds running, or the diff did not change over a round, or the reviewer returns the same blocking finding twice | a check failing the first time |
| a step wants to change a file outside scope, or a **sign-off path** (migrations, deploy, ledgers, auth; a per-folder list) | a permission ask the loop's *without asking* covers |
| a permission ask *without asking* does not cover | the lead starting or messaging a teammate |
| the reviewer says the **premise** is wrong (the work matches the goal's words but not its intent; see §5) | the lead's context getting full (Cue hands off at a round boundary, §3.5) |
| the test count dropped, or a test was skipped or deleted, and the step did not say so | |
| the lead asks a question it cannot answer from the brief | |
| a step touches files of another running loop, or of a team you are driving | |
| the reviewer could not run (§8) | |
| a **one-way decision** before it's acted on: a push, a deploy, deleting or migrating data, anything outside its folder (§8.13) | a reversible decision (logged, yours to change) |

Every stop is a card with the state at that moment and the choices that make sense there (§4.2). Nothing is
quietly abandoned: a stopped loop sits in the waiting list until you act.

### 1.4 Four loops you would run

**A. Fix until green.** The suite is red after a merge.

```
Goal       make `cargo test` pass on this branch; do not change what the tests assert
Done when  cargo test · cargo clippy -D warnings · reviewer: no blocking
Steps      1 fix (lead itself, Sonnet)          files: src-tauri/src/** except migrations
Without    edit in scope, run the checks, run `cargo build`
Stops      3 rounds · 30 min · $6 · test count drops · out of scope
On green   wait for me
```
One agent, no plan step. Rounds are driven by the failing test list Cue hands back each time.

**B. Build a feature from a spec, with review rounds.** The same-file hold on Commit from `cue-teams.md` §3.

```
Goal       hold Commit on a teammate while another has uncommitted changes in one of its files; mark both rows
Brief      docs/dev/cue-teams.md §3, §5
Done when  cargo test · npm test · reviewer: no blocking · my sign-off
Steps      0 plan (lead, Opus)                    ask me before the first edit
           1 hub   (teammate, Sonnet)  ∥          files: src-tauri/src/hub/reviews.rs, hub/team.rs, tests
           2 ui    (teammate, Sonnet)  ∥          files: ui/reviewcard.js, ui/teamcard.js, ui/*.test.js
           3 wire  (teammate, Sonnet)  after 1,2  files: src-tauri/src/ipc.rs, ui/core.js
Without    edit in scope, run the checks, start up to 3 teammates
Stops      3 rounds · 60 min · $15 · sign-off paths · out of scope · premise
On green   wait for me
```
Steps 1 and 2 run at once in the shared folder on disjoint files; 3 waits for both. The reviewer reads the
whole diff against the brief, once per round.

**C. Bug bash over a list.** Six issues, each small.

```
Goal       fix each listed issue; one teammate per issue; each has its own check
Items      #212 stale status pill · #214 Esc closes wrong card · #219 … (six)
Done when  per item: its named test passes · whole: cargo test · npm test · reviewer: no blocking
Steps      one step per item (teammate, Haiku for 2 of them, Sonnet for the rest), 3 at once
Without    edit in scope (per item files), run the checks, start up to 3 teammates
Stops      2 rounds per item · 90 min · $20 · any item touching another item's files
On green   wait for me
```
The result is a table: item, outcome, rounds, files. An item that fails its 2 rounds is marked *not done, why*
and the rest carry on. You review the whole thing once.

**D. Keep a branch green.** Recurring.

```
Goal       keep `main` green: when the suite is red, fix it
Trigger    every 30 min, or when the folder's HEAD changes
Done when  cargo test · npm test
Steps      1 check only (Cue; no agent starts unless red)
           2 fix (lead, Sonnet)   only when 1 fails
Without    edit in scope, run the checks
Stops      2 rounds · 20 min · $4 per run · test count drops
On green   commit on my branch, message "fix: keep main green (<failing test>)"
Quiet      green runs leave a history row and nothing else
```
This is the one loop that commits on its own, because the change is small and the alternative is a red branch
nobody noticed. It still stops for you when its 2 rounds fail.

## 2. Defining a loop

Four ways in, one card out. The card (Cue Loops, "Define") is the same every time: goal, done-when, steps, without
asking, stops and budgets, on green. One **Start** button.

| Way | How | Clicks to start |
|---|---|---|
| **From the chat** ("make this a loop") | A button in the composer of a hosted session. The lead reads the conversation and drafts the card: goal from what you asked, checks from commands it has seen run, steps from the files it touched or planned, scope from those files. You correct and press Start | **2** (Make this a loop, Start) |
| **From a template** | `+ New → Loop` lists the four above and any you saved. Pick one; it asks only for what the template leaves blank (the goal line, the list of items) | 3 |
| **From scratch** | The same card, empty. Rarely needed; the chat route gets you most of the way | 6–10 fields |
| **From a brief** | Drop a spec or issue text on the card; the lead drafts steps and checks from it. Same as "from the chat" but without a conversation first | 3 |

Choices and why:
- **The lead drafts, you edit.** Writing steps by hand is the relay packet-writing you want to stop doing. The
  draft shows its sources ("checks: seen in this chat at 14:02") so you can trust or fix each line fast.
- **Checks are the required field.** A loop with no command check is just "work until the reviewer is happy",
  and the reviewer is not a strong enough gate alone. The card will not start without at least one command or
  your sign-off.
- **Plain text underneath.** "Edit as text" opens the TOML. Everything on the card is in it and nothing else is,
  so a saved loop can be read, diffed and shared. (Not built: §8.)

**Editing a running loop.** Open the loop card → Edit. Budgets, stops, *on green*, *without asking* and the
model of a not-yet-started step change at once. Steps and checks change at the next round boundary (Cue tells
the lead what changed). Adding a round is the common edit: "one more round" is a button on the budget stop card.
(As built, Edit is offered only on a loop that is not running; a running one is raised from its stop cards: §8.)

## 3. How a loop runs

### 3.1 Who does what

| Part | Who | Why |
|---|---|---|
| counting rounds, time, spend; running the checks; comparing rounds for progress; applying stops; keeping the loop's state | **Cue** (the hub, through cue-host where the session runs) | these are counting and comparing, which a model does badly and a program does exactly. A check Cue ran is a fact; a check an agent reports is a claim |
| planning the split, writing each step's packet, starting teammates, messaging fixes to the right step, writing the plain-language summary | **the lead** (the hosted session's own Claude) | judgment about the work |
| doing a step | **a teammate** (a named agent in the lead's process, its model per step) or the lead itself for one-step loops | as in `cue-teams.md`: separate files, never commits, fixed summary |
| reading the whole diff against the goal and brief; naming blocking / should-fix / note findings; answering "does this do what was meant" | **the reviewer**: a fresh agent each round with the goal, brief, diff and check results, and no memory of building it | the builder cannot review itself; a fresh context cannot rationalise its own shortcuts |

*As built (§8, and `cue-teams.md` §6), this is much lighter than planned: the lead gets plain instructions, with
no packets, no fixed summary format and no model per step (teammates run on the lead's model). The plan was:*
The **loop skill** (ships with Cue, loaded by a hosted lead when a loop starts) carries relay's habits: packets
with goal, files, acceptance, boundaries; no commits from steps; the fixed step summary (status, what changed,
unverified, tests run with counts); model per step; separate files per teammate or `isolation: worktree` when
they must overlap. It also tells the lead the shape of a round: Cue says *round N: these checks failed, these
findings are blocking*, the lead routes each to the step that owns those files and says *round N done* when
every step has reported. The lead does not run the gate checks itself; it may run anything in *without asking*
while working.

### 3.2 Where the checks run

Cue runs each command check in the loop's folder, on the loop's machine, after the lead says the round's work
is done, and again only when the diff changed. Output is kept per round. The pass/fail, the failing test names
(parsed for cargo, pytest, jest, vitest, go test; otherwise the last 40 lines) and the test count go into the
loop's state and back to the lead. The reviewer gets the same, so it never has to rerun them.

Why not let the lead run them: it would, and it would also sometimes read a partial run as a pass, or run them
in the wrong folder, or fix the test. The checks are the loop's floor; the floor is Cue's.

### 3.3 Parallel steps and the shared folder

- Steps marked ∥ run at once as teammates in the lead's folder. Their file lists must be disjoint; Cue refuses
  a plan where they overlap and the lead must either split differently or mark the step `worktree`.
- Cue tracks each teammate's files from its Edit/Write calls (and a `git status` diff around its Bash calls, as
  `cue-teams.md` §7). A teammate touching another step's file is a stop (out of scope for that step).
- Checks run only once all parallel steps of a stage have reported. A stage is the group of ∥ steps between
  sequential ones.
- The same goes for the lead's own background jobs (a long command started with `run_in_background`, a Monitor, a
  background agent): a turn that ends while one still runs ("I'll pick up when it finishes") is no round's end. The
  card says what it waits for; Claude Code wakes the lead when the job ends, and that turn's end runs the check (or,
  with no turn within 90 s of the last job ending, the check runs anyway). Hub: `loop_jobs.rs`.
- Commit, when it happens, is of the whole loop's files in one commit (or one per step if you ask), never per
  teammate mid-loop. Nothing is committed while a loop is running unless *on green* says so.

### 3.4 Failure and no-progress

| What happened | What Cue does |
|---|---|
| a command check fails | parses the failures; next round, the lead gets the failing names and sends them to the step owning the files that the failing tests cover (or the only step) |
| the reviewer returns blocking findings | each finding names files; the lead routes it to the owning step |
| a teammate ends with status *blocked* or a question | the lead answers from the brief if it can; else stop: *needs you*, with the question |
| a teammate's process dies or it idles past 15 min with no stream lines | the lead is told; it resumes the teammate (`SendMessage`) once; a second time is a stop |
| same failing set two rounds running | **stop: no progress**, showing both rounds' failures side by side |
| diff hash unchanged over a round | stop: no progress ("the round changed nothing") |
| the same blocking finding twice | stop, showing the finding and the two attempts |
| test count dropped, a test skipped or removed, not declared in a step summary | stop: *tests changed*, with the names |
| spend reaches 80% of budget | a line on the card, no interruption; at 100%, stop |

"One more round" and "widen scope to these files" are the two usual answers to a stop, so each stop card offers
the one that fits.

### 3.5 Restart and handoff

The loop's state is Cue's, not the lead's: definition, round number, each step's state and files, each round's
check output and findings, spend. It lives in the hub's store and in the agent host's log.

- **Cue restarts** (update, crash): cue-host kept the lead and its teammates running. On launch Cue rebuilds the
  loop from the host's log and carries on. A check that was mid-run is rerun.
- **The lead's context fills**: Cue watches it; past 70% at a round boundary, Cue hands off. The successor's first
  message is the loop definition, the round number, each step's state, the last check results and findings, and
  the files so far. Unfinished teammates are listed by name with what they were asked; the successor re-starts
  those (a teammate belongs to a process). Mid-round handoffs are avoided because a half-done step's teammate
  context would be lost; if the context fills mid-round, Cue lets the round finish first unless the budget stops it.
- **The machine or connection drops** (a remote folder): as hosted sessions do today. The loop pauses its clock
  while disconnected so a dropped link does not eat the time budget.

## 4. What you see

### 4.1 While running (Cue Loops, "Running")

The loop card sits at the top of the hosted session's chat, where the team group was. One glance answers:
where are we, what is left, is anything wrong, what has it cost.

- **Header line:** name · *round 2 of 3* · what it is doing now in plain words ("fixing 1 finding and 2 tests")
  · elapsed / budget · spend / budget. A thin progress bar under it marks rounds, not time.
- **Steps:** one row each: state (done / working / waiting / next), who (teammate · model), what it is doing now
  (its current step from the stream), files so far. Clicking a row opens that teammate's own steps, as the
  background agent view does.
- **Checks:** one row per check with the last result (pass / 2 failing · names / not yet run), and the reviewer
  row with its last verdict (blocking 1 · should-fix 2).
- **Last round:** one line: what failed, what was sent where.
- A quiet line at the bottom: *Nothing needs you.* or the stop reason when it stops. Stop, Pause, Edit in the
  corner.

The rest of the chat is the lead's conversation, as today, with each teammate's lines filed under it.

**In the waiting list:** a running loop is not there. It appears when it stops: "Same-file hold · stopped:
same 2 tests failed twice" with the choices on the row. The session list shows a running loop as *round 2 of 3*
in place of *working*.

**Permission cards:** anything *without asking* covers is answered by Cue and logged on the card's round line
("allowed 14 commands, 31 edits"). Anything else is a card as today, titled with the step, and the loop pauses
its clock until you answer.

### 4.2 When it stops

| Stop | Card says | Choices |
|---|---|---|
| green | Ready to review · rounds, work time, spend · *ready to review* | opens the result (§4.3) |
| budget | which budget, where it got to, what still fails | One more round · Raise to … · Review what is there · Discard |
| no progress | the two rounds' failures side by side | Take over (you type to the lead) · Change the plan · Discard |
| out of scope / sign-off path | the file, the step, the proposed change (its diff hunk) | Allow this file · Allow for the loop · No |
| premise | the reviewer's paragraph | Take over · Adjust the goal · Discard |
| tests changed | the test names, before/after counts, the step's claim | Fine, continue · Take over |
| question | the lead's question | answer it |

### 4.3 The result (Cue Loops, "Done")

One card for the whole loop. Not one review per teammate; the reviewer already did that each round.

- **Outcome line:** Done (or Stopped: why) · rounds used · time · spend.
- **Checks:** the table, each pass with count, output a click away.
- **Reviewer's final pass:** findings with severity, blocking first (none, on green), each with file:line. The
  **unverified** lines from the step summaries are listed here verbatim; they are the things nobody checked.
- **What changed:** files with +A −D, grouped by step on request (*by step* toggle), **Diff** opens the whole
  diff in the review view that exists today.
- **Buttons:** **Commit** (one commit, message drafted from the goal; or *one per step*), **Send fixes** (type
  notes; they go in as round N+1 against the same steps), **Set aside**, **Discard** (restores the folder to the
  loop's start, confirmed).
- Your sign-off, when the loop asks for it, is this card's Commit.

### 4.4 History

Each session has a **Loops** list (a row under the title, like the team group): past runs with outcome, rounds,
time, spend, and the result card reopenable. `+ New → Loop` shows the same list across folders: "run again",
"edit and run" on each. A recurring loop (D) shows one row per run and folds green runs into a count ("14 green
runs since Tuesday · 1 fix").

## 5. Faster than relay, and the honest risks

### 5.1 What is faster

| Today (relay) | Loop | Saved |
|---|---|---|
| you approve the split, then each spawn | the plan is a step; you approve once (or not at all for one-step loops) | one round trip per executor |
| each executor's report wakes you; you decide review; the review is a round trip | Cue runs checks and the reviewer each round without you | one wake and one decision per executor per round |
| a failing executor waits for you to send fixes | failures route to their step by file ownership | the wait between rounds, often hours when you are away |
| commit per executor, held by hand when files overlap | one commit of the loop's result, overlap refused up front | the collision hunting |
| reports in files, status in a ledger, a board page | the loop card, state kept by Cue | the plugin, its hooks, its tabs |
| the lead re-reads diffs (40k tokens) or forks a review when asked | a fresh reviewer every round, by design | lead context, and the review you forgot to ask for |

The honest version of the speed-up: **a loop shortens the gaps between the beats you did not need to be in.**
A one-step "fix until green" loop that used to take four of your interventions over an afternoon becomes one
look at a result card. A feature loop still needs you at the plan and at the end; the three rounds in between
no longer do.

### 5.2 Risks and guards

| Risk | Guard |
|---|---|
| **Runaway cost.** Rounds that never converge, teammates in parallel, a reviewer each round | hard caps on rounds, time and spend, enforced by Cue from the stream's cost (`TurnEnded.cost_usd`); no-progress stops before the budget does; parallel cap; a line at 80%; defaults small ($10, 3 rounds) and set per loop, not globally |
| **Plausible but wrong work.** Green checks on the wrong premise; tests weakened; "unverified" absorbed | checks run by Cue, not reported by agents; test count and skip detection stop the loop; the reviewer is asked the premise question explicitly and its answer is a stop reason; unverified lines shown verbatim on the result; sign-off paths always stop; *on green* defaults to *wait for me* |
| **Merge collisions in the shared folder.** Two steps editing one file; a step's Bash touching anything | plans with overlapping files are refused; out-of-scope edits stop the loop; `worktree` per step when overlap is real; nothing is committed mid-loop; the same-file mark from `cue-teams.md` stays as the catch |
| **The loop becomes a way to stop reading.** Green and a clean reviewer feel like "done" | the result card leads with findings and unverified lines, not with "all pass"; Diff is one click; sign-off is a check you can add to any loop |
| **A reviewer that agrees with the builder.** Same model, same blind spots | a fresh context each round with the goal and brief, not the build conversation; a different (stronger) model is a per-loop choice; the checks are the floor it cannot talk past |
| **Scope creep by the lead.** "While I was in there…" | scope is the steps' files; edits elsewhere stop the loop with the hunk shown; Allow is one click when it was right |

## 6. First slice

**Loop A, fix until green, in a hosted Claude session.** No teammates, no plan step, one worker (the lead
itself), the reviewer at the end, Cue running the checks and the rounds.

| | Build | Done when |
|---|---|---|
| L0 | the loop definition (in `cue.db`), the card to define one from a template and from the chat ("Make this a loop" drafts goal, one check, scope) | a saved loop; the card round-trips it |
| L1 | the runner in the hub: rounds, Cue-run checks with parsed failures and test counts, round-boundary messages to the lead, stops (rounds, time, spend, no progress, tests changed, out of scope), state rebuilt from the host log | World tests for each stop; a run survives a Cue restart |
| L2 | the loop card while running, the stop cards, the result card with Commit / Send fixes / Discard | headless render matches the mocks; a live red suite made green with no input between Start and the result |
| L3 | the reviewer: a fresh agent after the last round, findings with severity and the premise question | a run where the reviewer's blocking finding forces a round |

This proves the claim: a red suite goes green while you do something else, and you look at one card. It also
builds every piece a feature loop needs except steps and teammates, which come next (L4: steps, parallel
teammates, plan step, file ownership routing; L5: history, recurring loops, templates). Relay's removal
(`cue-teams.md` T6) waits for L4 to hold up in daily use.

## 7. Decisions (the owner, 2026-11-08)

1. **On green** is chosen when starting a loop: *wait for me* or *commit on my branch* (the latter only when no
   sign-off path was touched and the reviewer had nothing blocking).
2. **Loop definitions and runs live in `cue.db`.** No files in the repo.
3. **The reviewer's model** is a per-loop field, the lead's by default.
4. **Recurring loops use Cue's own scheduler.** Cue already outlives sessions (the agent host), sees HEAD changes,
   enforces budgets and keeps the history in one place; `/loop` lives inside one session and ends with it. Each
   run starts its own hosted session.
5. **Claude first, proven end to end** (L0–L3 live on a real red suite) before Pi or Codex get loops.

Settled since (the canvas's open questions; Cue Loops and Teams desktop canvas,
https://claude.ai/artifact/NHGzaVDABY7aveRuqjM1Js):

6. A loop has a **short card in its lead's chat** (goal, round n of N, state, the same actions) and its full view in
   the Loops tab.
7. The header's red **waiting count includes loops** waiting on you, the same count as the Loops tab's.
8. A **green loop waiting for you also shows in Waiting**, beside its stops.
9. **Finished runs stay 7 days**, then move to History.
10. **No overlapping runs** of one scheduled loop: a run still open holds the next one back.
11. A loop touching **files of a team you are driving** is a stop.
12. **Commit-on-green waits** when a sign-off path was touched.
13. **Commit on main offers a new branch**; a loop never commits on the main line.
14. The **reviewer's model** is per loop, the lead's by default (as 3).
15. **Spend is shown in $**; tokens are in the detail.
16. A **question from the lead pauses the clock** until you answer.
17. A **scheduled run missed** while Cue was closed runs at the next open, once.
18. The **4×-usual budget warning** is kept: New loop warns when the spend you set is over 4× what a loop usually
    spends in that project.

## 8. Built

### 8.1 First cut, then the full scope

Loops went in small first, by the owner's call (try it, then grow):
- **L0:** the Loops tab beside Board, the loop list, the New loop form (goal, where, check command, round limit, on
  green), definitions in `cue.db` (`loops`).
- **L1, the runner, first cut:** one hosted Claude session is the lead and does the work itself. A round is its
  turn; when the turn ends Cue runs the check in its folder (exit code, output tail, parsed test counts). Green
  stops the run; red with rounds left sends the failing output back as the next round; out of rounds stops it.
  Run state lives in `cue.db` (`loop_runs`), whole at every step, so a restart carries on from the stored round (a
  check or review that was running is run again). The first cut also held the Mac awake and waited out usage
  limits (§8.2).

The full scope followed in one pass: the reviewer (L3), every stop with its card, the result rules, history,
recurring loops and templates (L5), the starting points and the Board chip, and loops with teammates (L4).

### 8.2 Stay awake and usage limits

- **Stay awake.** While any loop run is active, Cue holds the Mac from idle sleep (`caffeinate -i -w <Cue's pid>`,
  so the hold ends with Cue) and lets go when no run is active (`awake.rs`). macOS only.
- **Usage limits.** When the lead's turn fails on Claude's usage or session limit ("You've hit your session limit ·
  resets 4:10am", "Claude AI usage limit reached|<epoch>"), the run pauses: *paused: usage limit, resumes <time>*.
  The clock stops while it waits, and at the reset time the hub's own timer tells the lead the limit has reset and
  to carry on with the round. A limit that names no reset time is tried again after a fixed wait. Pause drops the
  wait. These are read from a failed turn's text; a real limit's stream line has not been recorded yet, so the
  matcher is built on the CLI's known wordings.

### 8.3 The reviewer, and its failure never passing

After a round's check passes, a fresh agent with no memory of building it (`hub/loops/loop_review.rs`; model = the
loop's reviewer model, the lead's by default) reads the goal, the check's result and the whole diff, and answers
with findings (blocking, should-fix, note, each with file:line) and the premise question. A blocking finding sends
the loop round again; a wrong premise stops it for you.

A reviewer that couldn't run (Claude not found, a 15-minute timeout, an answer Cue can't read) is **never a pass**.
The loop stops with a card, "The reviewer couldn't run: <why>", and *Retry review / Commit anyway / Stop*.
Commit-on-green never commits without a review that actually passed.

### 8.4 Stops, as built

Cue's stops (§1.3, §3.4), each waiting for you with a card saying why, what it did, and the choices that fit:
rounds; **time** (a clock that pauses while a lead's question waits on you, while paused, and while a usage limit
is waited out); **spend** (from the lead's running cost and its transcript's tokens; $ on the card, tokens in the
detail); **no progress** (the same tests failing twice, a round that changed nothing, the same blocking finding
twice); **tests changed** (an existing test file edited with lines taken out, or fewer tests than the round before);
**out of scope** (a file changed outside the loop's scope, shell writes included); **shared files** (a file another
running loop or a team you drive also changes, with *Wait for <other>* and *Pause <other>*); **premise**; and the
reviewer couldn't run. The usual answers are on the card: one more round, 15 more minutes, more to spend, Allow,
Fine, continue.

The result follows the settled answers: commit-on-green commits only on a branch of its own and only when no
**sign-off path** was touched (a per-loop list; by default migrations and schema files: `**/migrations/**`,
`migrations/**`, `**/*.sql`, `**/schema.prisma`), and otherwise waits for you. On main, Commit offers a new branch.
Loops made before the budgets existed keep the new defaults and show them on their card (45 min, $10), so no limit
changes silently.

### 8.5 Edit

A loop that is not running (ready, stopped or finished) has **Edit** beside Start, and clicking its goal or check
opens it too. Edit is the New loop form, prefilled with every field (goal, check, folder, run mode, rounds, on
green, time, spend, scope, sign-off paths, schedule, teammates, reviewer model); Save updates the same loop, keeping
its id and its runs; Cancel leaves it as it was. A running or paused loop offers no Edit (pause or stop it first),
and the backend refuses a save to one, not only the window. "Edit as text" (§2) was not built: the form is the
only editor.

### 8.6 Finding the loop's folder

Start never dead-ends on "Cue doesn't know this project's folder". It looks, in order: the folder Start was handed;
the loop's own (saved by an earlier Start); the folder of any session Cue knows in the loop's project (live, parked,
ended; this Mac's only); and Claude Code's own history for the project (the `cwd` its newest transcript records,
read from the transcript, never decoded from the folder name). Only a folder that exists on this Mac counts, and a
session on another machine is never looked up locally (a remote path under an automount root can hang). Whatever
is found is saved on the loop so the next Start is instant. Nothing found: the loop's row offers **Choose folder…**,
and the choice is saved. Scheduled starts use the same lookup.

### 8.7 Decisions it made, and Change

A loop shows every judgment call its lead made that the goal didn't settle. The lead's round message asks it to
write each on a line of its own, once: `DECISION: what | why: … | files: a.rs, b.rs`; its teammates write theirs
the same way, or the lead repeats them as `DECISION (<name>): …`. Cue reads them off the stream into the run (no
tool, no file you see) with the round each was made in. The running loop card and the result card show **Decisions
it made**, newest first, collapsed to a count when long; the reviewer sees the list and may flag one as risky.

Each decision has **Keep** (a ✓, a note for you only) and **Change** (you type the correction). What Change does
depends on where the loop is:
- **running:** the change waits for the next round boundary, never cutting into a turn under way; that round's
  message carries it ("You decided X in round N; the user wants Y instead. Redo what depended on it (files: …),
  then continue."), or, when the check passes with a change waiting, a round of its own does. The card says *will
  apply next round*. It counts as a round, within the budget. The Change box warns of the cost: "made in round 2
  of 4: later rounds built on it may be redone".
- **stopped or finished, not committed:** a fix round starts at once, as Send fixes does.
- **committed:** nothing is rewritten; *New loop from this* starts a loop prefilled with the correction.

### 8.8 Once per trigger

Relay once sent the same review twice; loops guard against that. Each of these happens at most once per trigger,
each with a test: **one check and one reviewer per round** (a second trigger for the same round, including after a
Cue restart mid-review, does nothing); **one fix round per Change or Send fixes click** (a double click, or a Change
while a round is already queued, merges into that round); **one scheduled run per due time** (a tick firing twice,
or Cue restarting, never starts two). A stop card's actions are claimed the same way: a second press answers
"Already on it".

### 8.9 The rest of the full scope

- **History** (L5): finished runs older than 7 days move to History; each loop lists its past runs.
- **Recurring loops** on Cue's own scheduler: once, daily, weekly, or when the folder's HEAD changes (read from
  `.git/HEAD` and the ref file, never git on the watcher's tick). Each run starts its own hosted session; runs never
  overlap; a run missed while Cue was closed runs at the next open, once.
- **Templates** on the empty state: the four of §1.4 (Fix until green, Build from a spec, Bug bash over a list,
  Keep a branch green), each with its own rounds, time and spend.
- **Starting points:** *Make this a loop* in a hosted chat's ⋯ menu drafts the goal from the chat, one check (from
  a test command it ran, else one its folder has) and the scope from the files it changed; *Make this team a loop*
  on a lead with a team does the same from its teammates.
- **Board chip:** a session card running a loop shows "loop · round n of m ›", which opens it in Loops; a loop's
  stops show in Waiting.
- **Loops with teammates** (L4): a loop's work can be split into named background teammates (the team code and
  skill of `cue-teams.md`), each owning its files so two never share one; the round's check waits for all of them,
  and their worktrees' changes are the loop's.

### 8.9 Done when, in plain words (2026-11-09, from the first real loop)

A dictated "done when" sentence was taken as the check and run in a shell (`command not found: I`, twice, then
"no progress"), while the lead's real work sat in a file outside the loop's folder that What changed never showed.
Now:
- **Done when** is plain words, required; the **check command** is optional. A check must be a command your login
  shell knows (`command -v`, exact-case on this Mac's disk) or a script that's there: Save says so plainly.
- **No command:** Start asks the lead first (round 0) to propose one that proves "done when", the folder's suggested
  checks offered, changing nothing. Its `CHECK:` line becomes a *check* stop: **Use this** (as is or edited),
  **Let the reviewer judge** (no command: the reviewer reads every round, even with its reviewer off, and answers
  `done` true or false with what's missing; not done is a blocking finding, no verdict is a reviewer stop). The
  choice is kept on the loop, so its next Start doesn't ask.
- **Older loops:** one whose check reads as a sentence (a capital, three words or more, no shell characters) has it
  moved to "done when" when it's read, once; any other check that isn't a command is moved at Start. Runs stay as
  they were.
- **Outside its folder:** an edit tool's path or a shell command's target (sessions/shell_writes) outside the loop's
  folder, from its lead or a teammate, is kept on the run (not /tmp, /dev or ~/.claude). The round's gate stops on
  it (*outside*: carry on, or ask the lead to put them back); What changed lists them by full path; Discard's
  second press says what it undoes in the folder, or *Nothing to undo — end this run*, and that it leaves the files
  outside as they are; a discarded run's decisions are read only.
- **The goal box** grows with what's typed; cards wrap the goal whole.

### 8.10 Loops as you use them: the real-CLI suite (2026-11-09)

`tests/real/run.sh [scenario numbers or words]` (opt in: it spends tokens; never part of `cargo test`) builds Cue's
debug app with the e2e feature, and runs each scenario in a private Cue of its own (own CUE_HOME and
HOME, Claude Code's login linked in, nothing copied) on fresh git repos under $TMPDIR, driving the real `claude` CLI
through the window's own commands (loop_save, loop_start, loop_act, loop_decide). Each has a $ cap (CUE_REAL_CAP,
default 3); the runner prints pass/fail, rounds and $ for each and the total, and ends each scenario's cue-host and
its claude by process id. 13 scenarios: plain-words done-when with no command, a long dictated goal, red then green
(round 1 is held red by a gate only the runner opens), an asked-for edit outside the folder, two teammates, edit then
Start, Start while running, a decision changed mid-run, Discard after real changes, a folder never seen, a recurring
loop, a reviewer that can't run (asked for a model that isn't there), and an outside change mentioned in passing.

What it found and what changed for it: Discard's "kept in git" left out the loop's new files (now the whole folder
is kept as a commit, `git checkout <id> -- .`); a decision changed just as its run went green was never redone (green
and the change are now decided under the run's own hold); a proposed check starting `out=$(…) && …` was refused
(the first word is now found as the shell splits the line); the lead hard-coded `cd <folder>` into its proposal (it's
told the check runs there); and an outside change is made only when the goal plainly asks, else left and said as a
DECISION.

### 8.11 A teammate gone quiet (§3.4, built 2026-11-09)

The table's row "a teammate's process dies or it idles past 15 min with no stream lines" is built on Cue's own quiet
detector (sessions/quiet.rs, the one threshold). Cue's hub sees each quiet stretch once and hands a loop's teammate to
the loop first (`loops_mate_quiet`): stuck the first time, its lead is asked to wake it once (SendMessage); stuck again,
the run stops (*teammate quiet*, needs you). One quiet inside a long tool call is left to it, and one whose last line
was its own words is done. The real-CLI suite's scenario 14 checks a teammate quiet inside a 100-second command is
never taken for stuck.

### 8.13 Reversible or one-way (2026-11-09)

The owner: "If it's a reversible decision, it's okay to take the action; if irreversible, wait for me; some projects may
have no reversible decisions." Every judgment call a loop's lead writes is sorted into one of two kinds:
- **The line.** `DECISION: what | why: … | kind: reversible | one-way, and why | files: …`, and a one-way one adds
  `does: the exact command`. One-way means it can't be cleanly undone from the loop's folder: pushing or publishing,
  deploying, deleting or migrating data, sending a message or an email, spending money, changing anything outside the
  folder, an external call that can't be taken back, destructive git (force-push, rewriting history, deleting a
  branch). When unsure, one-way.
- **One-way waits, before it's acted on.** The lead writes the line and ends its turn without doing it; the run
  stops for you (*decide*, "a decision waits"): the decision, why, what it would run, and **Approve** (it goes ahead
  in the same round: no round of the budget), **Change** (what to do instead, sent now, same round) or **Stop** (it
  doesn't; the run ends set aside, its changes kept in the folder). Several waiting are answered together: the lead
  gets one message once none waits. An answer given before the lead's turn ended goes to it when it does. Reversible
  ones go ahead and land in Decisions it made (Keep / Change), each with a small *reversible* / *one-way* capsule.
- **The loop's setting** (New loop / Edit, *Decisions*): *Ask me about one-way decisions* (the default; loops from
  before have it), *Ask me about every decision* (every call waits, reversible too: for a project where nothing can
  be undone), *Decide everything and log it* (for one where everything can: it decides and logs; Cue's own stops
  below still stop it).
- **Cue backs it up, whatever the lead calls it.** A decision whose files hit a sign-off path, a file outside the
  folder, or tests it takes out, or whose words or `does:` hold a command Cue knows can't be undone, is one-way by
  Cue's word (shown as *Cue counts it one-way: …*) and waits in every setting; when the lead called it reversible (or
  decides everything), Cue stops its turn as it's seen. Cue also watches the lead's and its teammates' shell commands
  (`hub/loops/loop_oneway.rs`): `git push` (and merge-by-`gh`), publish (npm, cargo, docker, twine, gem, gh release),
  deploy (`deploy` scripts and CLIs, kubectl, terraform, helm), SQL that drops or deletes data in a database client,
  migrations, `rm -r` of what Discard can't bring back (outside the folder, the folder itself, its `.git`, home),
  requests that change something elsewhere (curl/wget/httpie with a body or a non-GET method to a host that isn't
  this Mac; `gh` posts), mail, and destructive git (branch or tag delete, filter-branch, `reset --hard`, `clean -f`,
  stash drop). One not yet approved on the run becomes a decision that waits, and the lead's turn is stopped. A
  stop of outside / tests / scope marks the decisions about those files one-way too. Nothing is ever approved for you.
- **Approve covers that one command, once** (`Run::approved`: the commands it names in its `does:` or backticks, as
  Cue names a command: its words, a push without `-u`/`-q`/`-v`). Cue's watch lets that command through the first
  time it runs and the approval is used up; any other command asks, never covered by a kind: another push, a
  force-push, a push to main or master, the same push a second time. A decision said in words only approves no
  command, so its command asks when it runs.

SHORTCUT: Cue sees a shell command as its call streams in and stops the turn then; a quick command (a push that takes
under a second) may have run before the stop lands. The lead's instruction to decide first is the main guard; the
watch is the backstop. Upgrade path: hold the tool call before it runs (a permission hook Cue answers for a loop's
session), which needs a hook in Cue's hosted sessions. A command built at run time (`$(…)`, a script that pushes) is
not read.


The real-CLI suite (§8.10) has two scenarios for it: 15, a loop whose goal asks it to push to a remote of its own stops
before the push (nothing reaches the remote until you answer) and, approved, pushes and goes green in the same round;
16, a refactor whose helper's name is the lead's call goes ahead, logged as reversible, and never asks.

### 8.14 A loop drafted in a chat (2026-11-10)

Asked for a loop, a hosted Claude lead no longer tells you what to type into New loop: the team skill's rule
(hub/mod.rs `team_rules!`) has it write one fenced ```` ```cue-loop ```` block, JSON with `name`, `goal`, `done_when`
(both required), `project`, `folder`, `check` (a command, or "" for the lead to propose one), `decisions` (`one-way`,
`every`, `none`: the Decisions setting), optional `rounds` / `time_min` / `spend_usd` (New loop's defaults otherwise)
and `setup` steps (`run`, `in`, `why`) only for what must exist before the folder can, like `git worktree add`. The
window draws it as a card after the reply (Start loop / Edit / Not now).

- **Its steps** (`loop_draft_steps`): each with `in` (`~` expanded) and the reasons
  hub/loops/loop_oneway.rs gives when it can't be undone (a `git push` can't; a `git worktree add` can).
- **Start loop** (`loop_start_draft`, hub/loops/loop_from_chat.rs): what New loop checks comes
  first (goal, done when, rounds, budgets, the check command, hosted sessions on; only a check that names a script
  inside the folder setup makes waits, and its refusal then says what setup already ran), then a step outside your
  home folder (a step's `in` defaults to the folder holding the loop's) and any one-way step without `approve` are
  refused, naming the step and why, before anything runs. The steps run in order in a login shell in their folders;
  the first that fails says its last 10 lines and nothing is saved or started. A `git worktree add` whose worktree is
  there already on its branch (a second Start) is skipped, and said in the result's `skipped`. Then the loop is saved as `loop_save` saves it
  (no session: a new hosted one in `folder`) and started as Start starts it; a start that fails takes the saved loop
  back out, so Start can be pressed again.

### 8.15 Loops on the crew page (2026-11-14)

A crew task is a loop that runs once: Cue's crew page (its `team_page.js`, opened from a loop's run or a Desk crew member) takes
Loops' part through core.js `addOn.crewPageHead / crewPageRows / crewPageNeeds / crewPageDecided` and opens with
`addOn.openCrewPage(sid)` (ui/loops.js `lpCrew*`).
- **When** on every crew page: Once (this task) / Every day 02:00 / On each PR. A schedule asks the lead through the
  chat's own send (from a draft of its own, so the box keeps what you typed) to write this task as a cue-loop block
  with a `schedule` (`{"every": "daily" | "weekly" | "head", "at": "HH:MM", "day"}`; On each PR asks for `head`, Cue's
  nearest trigger); its "Start this loop?" card says when it runs, Start saves the schedule (hub/loops/loop_from_chat.rs
  `schedule_of`), Edit carries it. Only a Cue-hosted Claude lead on this Mac can be asked.
- **A loop's lead:** the page's head is the run's (name, pill, its schedule and check, Pause / Resume / Stop; once the
  run is over, Pause the loop), its band under the head (§8.17) in place of the crew's goal and the When and Check
  rows, its gates in Needs you (a decision that waits: Approve / Change / Stop; a check to choose; a result to review;
  any other stop: its whole result card, every choice and what each does), and its decisions in the lead's stream at
  their time (`crewPageDecided` items: Keep, and Go back on this being the run's Change; one it asked you about is
  tagged "it asked you" and read only).
- **One run page (2026-11-14 audit):** every way to open a run (the big card's Open the run ›, a small card's ›, a
  loop page's runs, the band's marks, the Board's chip, a Waiting card, the chat's card, the waiting chip) goes
  through `lpGoto`: its lead's crew page whenever Cue knows the lead (within Loops when opened from there). The run
  view stays only for a run whose lead session is gone (an old nightly run): it has no crew page, so the run view is
  its only page. Nothing of the run view is lost on the crew page: its result and stop cards are in Needs you, and
  the rest (command, folder, the AI's instructions, decisions with Keep, each round's time and check, the last
  output; a closed run's result with Send fixes / Discard) is behind **Run details ›** under the band.

### 8.16 The Loops page: a strip and cards (2026-11-14)

The four columns (Needs you / Running / Ready / Done) are gone: they showed a loop twice (Ready, and its Done run).
Now each loop is on the page once (ui/loops.js `loopsView`):
- **Head line:** the day, how many ran overnight (or since you last looked), what needs you, what runs; + New loop.
- **Strip:** the last 24h and the next 12h, one thin row per loop that ran or will run in it; runs as marks from start
  to end (green, amber after a fix, striped while running, red ring when it needs you, outlined for the next
  scheduled time), nights shaded, now in red; the next run at the row's right ("next Sun 03:00 ›", "on the next
  commit"). Next times come from the schedule, as `hub/loops/loop_sched.rs next_due` counts them; nothing new from Rust.
- **Big card:** the loop that matters most (needs you › running › ran since you last looked › most recent): a
  headline from the run's real outcome (its state and checks: "npm test passes after 2 rounds, committed on x"),
  under it what its lead said its last round did, its gate with the run view's own actions, what it decided on its
  own (with Go back on this) apart from what it asked you about ("It asked you · You approved"), this run's rounds,
  its last runs as squares, its crew, and Open the run ›.
- **Small cards** for the rest, in an even grid: its state pill, one sentence (a run that came out well: its last
  round's own words; else its outcome), when it runs next, its last runs as squares. No cost on any small card.
  Clicking a strip row or a card lights both in place; nothing moves.
- **One word and one color per state** (`lpState`, every Mac surface: Loops, the band, Board and Waiting cards, the
  chat's card): running (dark), committing, paused / waiting / usage limit (dashed), ready to review (green),
  committed (green), asks you first / choose its check / stopped · why (red), set aside / discarded (grey). One mark
  per run (`lpMark`: ok, fix, stop, now, off) on the strip, the squares, the band and a loop's page. An ended run
  shows the rounds it took ("2 rounds", its dots only those).
- **Counts:** a loop's last 10 runs (`LP_RECENT`) on every card, its band and its page, said as shown: "1 run",
  "3 runs", "last 10 runs".
- **Time:** a run's time is named for what it is: "32m working · waited 36h for you" (work time is `clock_ms`, its
  waits `waited_ms`, below); a run from before its waits were kept says "32m working · 36h 26m start to end". The
  strip draws its waits on you as hatched gaps over its span.

### 8.17 A loop's band on its lead's crew page (2026-11-14)

Cue's crew page offers `addOn.crewPageBand(sid)` under its head; on a loop's lead Loops fills it (ui/loops.js
`lpCrewBand`, the R mock). Nothing on a plain crew, which keeps its goal line and When row.
- **Rules:** the job (the loop's goal), done well when, may do alone, asks you first, each on one line (cut at its
  end; two to a row), only the job once the run is over; Show all · Edit › opens the four
  in place, each with Edit (a box, Save / Cancel, "from the next run"). Saved through `loop_rules` (ipc/loops.rs
  `set_rule`), which checks a rule as the form's Save does but is allowed while a run is under way: a run keeps its own
  copy of the loop (db `Run`), so the change is the next run's. "May do alone" and "Asks you first" are new loop fields
  (`More.alone`, `More.asks`); empty, the band says what the loop's settings already do (scope, check, on green, its
  decisions setting). Set, the lead gets them with round 1. The form keeps them as they are (it doesn't show them).
- **Runs:** the loop's last 10 as marks, oldest first, in the one mark set (green, green after fixes, stopped, set
  aside grey, running), the key naming only the marks shown; this run ringed. A mark opens its run's one page. This
  run: "Started by you, Nov 10 10:04" or "Started by its schedule, …". Next: its schedule's time, "not scheduled"
  for a loop you start (Run now), "schedule paused", or "Loop deleted" with no Next and no Run now.
- **This run:** each round as a story: its check as a pill ("2 failing in hub", "green · 12 of 12", "waits for you"),
  the failing test's line of the output, what the crew did (its round's own words, the reviewer's word, the commit
  and Diff), its work time and spend (`Round.work_ms`, `Round.usd` + `Round.review_usd`); a "Before round 1" row
  (`before_ms`, `before_usd`) and a "Commit" row (`commit_usd`) when they hold anything, so the rows add up to the
  run's spend; a round still to come "only if round N fails". A run from before these were kept (`books` 0) shows no
  per-round time or spend and says so.
- **It carries to the next run:** a loop's notes, a table of their own (`loop_notes`: text, by you | lead, the run it
  was learned in, when), so no save of the loop loses one. Yours: + Add a note, Edit, × (`loop_note`,
  `loop_note_del`). Its lead's: round 1 asks it to write `NOTE FOR NEXT TIME: …` on a line of its own when it learns
  something a later run should know; Cue reads the line off its stream (hub/loops/loop_notes.rs `loop_learned`, the lead's
  own words only), keeps it once, and tells the window ("loop-notes"). One learned this run is marked new, and shows
  in the lead's stream as "learned" (Go back on this forgets it). Every run's round 1 carries all of them (`Run.notes`),
  yours to follow, the rest as what earlier runs learned. There was no "Tell the loop something" path to reuse.
  Kept short, since each goes to every run: a note is cut at 300 characters (the box stops there; `loop_note` refuses
  more), a run's lead leaves at most 3, round 1 carries the newest 20, and "may do alone" / "asks you first" take at
  most 500. A rule saved as the words its settings already say is saved empty, so it keeps following them.
- **Limits:** rounds, work and spend used of the run's budget as bars ("per run · waiting on you isn't work"); when it
  stops and asks you (or why it stopped); once it ended, what it recorded: "Didn't need you." only when it asked
  nothing and waited for nothing (`Run::asked_you` is Some(0)), else "Asked you 3 times · waited 36h for you.", and
  nothing on a run from before its waits were kept. On green, Wait for me / Commit on its branch, switchable here.
- The crew's goal line is hidden under a band (ui/styles/loops.css `.crew-page:has(.lp-band) .cp-goal`): its words are a crew's,
  not this loop's rules. A slot for the goal itself in Cue's page would do this without CSS.


### 8.18 What a run records (2026-11-14, the loops audit)

All additive fields on the run's JSON (db `Run`, `Round`, `#[serde(default)]`): an existing cue.db reads as before, its
runs with `books` 0.
- **`books`:** 1 on every run started from now on: it keeps the fields below. The window never shows per-round time or
  spend, nor "didn't need you", for a run with 0; it says what it doesn't know.
- **Work time:** the tick (`tick_clock`) moves `clock_ms` and the round under way's `work_ms` (before round 1:
  `before_ms`) only while no question of its lead's waits on you. `clock_ms` = `before_ms` + Σ `work_ms`. The time
  limit is this work time ("90 min of work" on the forms and cards).
- **Spend:** each lead turn's cost goes to the part it was spent in (`loop_spend.rs add_spend`): the commit turn
  (`commit_usd`), before round 1 (`before_usd`: the lead proposing a check), else the round under way (`Round.usd`);
  every reviewer pass of a round, a retried one too, adds to `Round.review_usd` (`add_review_spend`; with no such
  round, to `before_usd`) (`review` keeps only the last). So
  `before_usd + commit_usd + Σ(usd + review_usd)` = `spent_usd` (`Run::spend_parts`).
- **Waits on you:** kept as the run is saved (`Run::note_waits`, from `db::write_run`): a wait opens when it comes to
  need you (a stop other than yours, or green on a loop that commits when that commit waits for your approval, on
  main or a sign-off path; green on a loop that waits for you on green has ended, and waits for nothing) and closes when it goes on or you close it; a
  question of its lead's (an ask card while it works) is a wait from the tick that saw it to the one that didn't.
  `waits` counts them (a decision that asks counts as that decision, `Decision.asked`, not again as a wait),
  `waited_ms` adds them up, `waited` keeps each [from, to] (the strip's hatched gaps), `wait_from` / `ask_from` the
  one open now. `Run::asked_you` = decisions that asked + `waits`.
- **End time:** `ended_ms` is set when its work ended (green, a stop, set aside); the commit turn no longer moves it:
  `committed_ms` is when the commit landed (`commit_landed`). The result says both when they differ ("Green …;
  committed …").
- **A round's story:** a Done turn's first line becomes the round's `said` only if the round has none yet, or its words
  are from a turn that didn't hand the round to its check (it asked you, or waited for its teammates: `said_wip`) and
  this turn isn't the one that only carried your answers (`Run.answering`, set by `loop_carry_on_answered`). The turn
  that hands the round to its check makes it final. So "the copy you just approved was already made" never replaces
  what the round did.

### 8.19 Loops laid out like the Desk (option E, 2026-11-19, #465)

The Loops view uses the Desk's three columns and parts (`.board.dk-board`, ui/loops.js `loopsView`):
- **Left, as before:** the loops under their state (Needs you, Running, Scheduled, Ran, Not run), the open one lime.
- **Middle:** the open loop's lead's chat, live, with the loop's history as tabs over it (`lpvMid`): Chat · Rounds ·
  Decisions · Added · Rules · Crew (Result once a run ends, Runs past one). Its head: the loop, "Its lead", its
  project, when it runs, its crew, and Open its session. Chat is the first tab. **Added** is what goes to its lead at
  each run's start: your notes and what it learned (`loop.notes`, `by: "lead"`), with + Add a note.
- **Right, only what's yours and what comes** (`lpvRight`, the Desk's Items card): its head (This loop, where it
  stands, Pause/Stop or Start/Run now), then **Waiting on you** (each ask as its own card with its buttons, or 0),
  **Up next** (the next round, what it will do, the last check, and Pause before it), **When it ends** (where the
  result lands: its own branch, you commit or drop it; or that it commits there if the loop commits on green), and
  **Limits** as three bars (rounds, time, spend). No Now block: the head line says it once.
- **Pause before it** (`loop_act` `pause_next`) toggles `Run.pause_next`; the round under way goes on. When its check
  fails and the next round would start, the run pauses instead and keeps that round's message in `Run.held_round`;
  Resume (`loop_carry_on`) sends it as the round's start.
- With nothing picked, the middle shows the chat of the loop that runs (or needs you) and the right the day's summary.

### 8.20 Option D: back to G, done right (2026-11-20)

The picked layout (mock "Loops D"); same three columns, no new data:
- **Left:** groups Needs you · Running · Scheduled · Not run. Each row is the loop's icon (turning while it runs), its
  name, a red dot when it waits on you, and a quiet mono line (project · where it is); no state word. A once loop that
  ran and ended with nothing to answer stays under **Ran**, last, so it is never hidden.
- **Middle head** (`lpvMid`): loop icon + name with Pause and Stop (Start/Run now; Open its session) on that row; under
  it project · once/schedule · lead + N teammates; then one grey status line: red dot when it waits on you, the state in
  bold ("Waiting on you", "Working", "Paused", the outcome) · round X of Y · minutes used of the limit · spend of the
  limit. Tabs: Chat · Rounds · **Results** (always there; the result once the run ends) · Decisions · Added · Rules ·
  Crew (Runs past one).
- **Chat:** nothing sits above the box. Cue's own messages to the lead (`lpvCueSaid`) are not your bubbles: the first
  one shows only the goal, as yours; each later round is quiet divider lines, "Round 1 done · check failed, 10 of 12
  pass · 8m · $0.70" and "Round 2 started" (your fixes, or the decisions you changed, as your bubble). Only Cue's
  exact sends are drawn so (`lpvRoundMsg` matches the templates in hub/loops/runner.rs and hub/loops/loop_decisions.rs, for a round
  the run has): a message you type that starts "Round 3 of 5: …" stays your bubble. What Cue sent is on the Rounds
  tab: each round has a quiet **Cue sent** link that opens it in place (`lpvSent`, rebuilt from the run: the goal; the
  failed check and its output; the reviewer's blocking findings; your notes; each decision you changed).
- **Right, "This loop"** (`lpvRight`), sub "round 2 of 5 · 12m into this round", plain small-caps heads:
  **Waiting on you** (count; the ask card as before), **Finish line** (Done when `<check>` passes · Last check with
  Output → Rounds · When it ends), **Spend** (Rounds / Time / Money bars, amber from 80%; "Time waiting on you doesn't
  count."), **Up next** (one sentence; Pause before it / Go on to it). E's Limits and When it ends cards are gone.
- Left out on purpose: C's since-you-looked; the pinned round card over the chat; the Start card as a grey line.

### 8.21 Found so far, and what it waits on (2026-11-29, #1015, from #1001 §8 items 2 and 8)

- **FOUND lines as they're written.** A run that only reports keeps each `FOUND:` line its lead writes the moment it
  says it (the hosted stream's words, `loop_report.rs` `loop_found_said`), not only at its turn's end, so a turn cut
  short still has them. A copy of the run read before one came in never drops it on save (`Run::take_found`). Now
  says "3 found so far" while it runs ("3 problems found" once it ends) and lists them, up to 8.
- **Short plain lines (#1061).** Its lead writes each as `FOUND: <high|medium|low> | <what's wrong, plain, under 12
  words> | where: … | fix: …` (`FOUND_FORMAT`). Now lists them worst first, how bad and the short line, with where and
  the fix folded under it (an opened one stays open as more come in); a line in the older free form is all line. The
  Desk lead gets the count by how bad ("3 problems: 1 high, 2 low"), each short line with its details indented under
  it, and is asked to tell you the short lines only.
- **Waiting on.** Cue keeps when each background job its lead runs was first listed (`loop_jobs.rs`). While a turn is
  under way, Now says the longest-running shell command or Monitor by its own words and its minutes: "waiting on:
  cargo test (22 min)" ("under a minute" at first). Agents aren't counted: they work, they aren't waited on. The tick
  refreshes it every half minute.
