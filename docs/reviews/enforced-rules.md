# Every rule Cue enforces, and why (#1843)

This lists each thing Cue makes you, the Desk lead or a session do one fixed way. Sources: the Desk code
(`src-tauri/src/desk/`), the landing code (`desk/hub/landing/`), the guard and hook (`hub/guard.rs`, `hook/`),
the lead's skill text (`desk/lead_skills/*.md`) and the item brief (`desk/mod.rs` `handed_words`). Read on
2026-12-20 at 90b8da35287. Nothing in the app was changed for this doc.

Each rule gives:
- **Does:** what it does
- **Why:** the item or commit that added it
- **Without it:** what goes wrong. "(guess)" means no item or comment says so.
- **Now:** whether a setting changes it (named) or it is fixed
- **Suggest:** **Rule** (keep it fixed), **Setting** (let you change it), **Remove**, or **Fix** (the text and the code disagree)

Paths are relative to `src-tauri/src/`.

## What stands out

1. **Text and code disagree in five places.**
   - The brief tells every session that Cue runs `html_escape` at DONE (`desk/copies.rs:84`). No code runs it. It runs
     only when it is one of the Desk's saved check steps.
   - The "warm, up to 340k" routing limit is only words in `core.md:6`. No code knows it.
   - "Start at most 3 new sessions while away" is only words in the Away prompt (`desk/hub/away/away.rs`).
   - "At most two open items a session", "wake cold under 150k" and "ask after a 30-minute wait" are still in
     `docs/desk-routing-rules.md` and `docs/desk-routing-merged.md`. The live rules are one item a session and 200k.
   - The lead "only dispatches" (`core.md:2`), but nothing stops it from running work.
2. **About 15 fixed timers could be Limits settings, next to the ones #1551 already made.** Examples: the lead's 10
   minutes on a cleanup question, 5 minutes on a stuck permission prompt, 15 minutes / 1 hour before a question between
   Desks reaches you, the 5 and 30 minute timers between sessions, the 5-minute "you're here" window, a day before an
   idle session leaves the Desk, 3 days / 1 day before a session closes, and the install pick's 2 h / 45 min / 4 h.
   Compaction marks (`desk.handoff_k`, `desk.lead_handoff_k`) are in config.json but not on the Limits screen.
3. **Most rules came from a real break and should stay.** Keeping work in its copy, the private-words checks, Ask me
   before, the stale-index refusal, splitting other sessions' edits hunk by hunk, and a whole-Desk pause each trace
   back to a named incident (#455, #456, #595, #650, #796, e7361cace).
4. **Few rules are worth removing outright.** Candidates: the cap of 3 "tell me when #N lands" notices per item (no
   reason found), and the routing docs' old numbers (point 1).
5. **One gap, not a rule.** If a session can't reach Cue at all, the hook lets the call through to the agent's own
   permission prompt (fail-open, `hook/mod.rs:414`). Ask me before is only as strong as Cue being up.

## Count

183 rules across 18 areas:

| Area | Rules |
|---|---|
| A. Where work lands | 22 |
| B. Commits | 6 |
| C. Copy guard and the hook | 9 |
| D. Push, pull requests, branches | 8 |
| E. Install and after landing | 9 |
| F. Full runs, checks, disk | 5 |
| G. Other machines | 8 |
| H. Ask me before and your yeses | 9 |
| I. Routing, queue, cold sessions | 21 |
| J. Lead lines, DONE, CHECK, picks | 16 |
| K. Away, pause, park | 11 |
| L. Stalls and stuck sessions | 5 |
| M. Other sessions' edits | 3 |
| N. Closing, hand-off, compaction | 8 |
| O. Between Desks and sessions | 5 |
| P. Lead skill text | 22 |
| Q. Item brief text | 10 |
| R. Crew lead text | 6 |

Suggested changes in short:
- **Make a setting:** A11, E1 (times), I8, I21, K3, L2, L4, N1 (days), N3, O2, O4 (timers)
- **Remove:** I20 (old doc numbers), J14 (cap of 3 landing notices); I21 is a remove candidate too
- **Fix (text and code disagree):** A15 / Q5 (`html_escape`), P5 / I8 (340k), K3 (3 new sessions while away)
- **Everything else:** keep as a rule, or as the setting it already is

---

## A. Where work lands

**A1. Each item works in its own copy.** Does: a worktree at `.claude/worktrees/desk-<n>` on `desk/<id>`. The holder
is told to change files only there and never merge or push. Why: #251; defaults #252. Without it: sessions land each
other's half-done edits (#455, #456). Now: Setting, How work lands "where" (copy / branch / shared). A folder that
isn't git is forced to shared. Suggest: **Rule**, keep copy as the default. (`desk/hub/landing/trees.rs:52`, `desk/lands.rs:299`)

**A2. Items at once per repo.** Does: past N copies (default 3), an item queues for a free slot. 0 means nothing new
starts on this Mac. Start now can go one over but never into the main folder. Why: #252, #798, #1667, #653. Without
it: too many builds at once; work done without the wait was left behind (#598, #624, #625). Now: Setting "Items at
once". Suggest: **Setting** (as is). (`desk/lands.rs:44`, `trees.rs:385`)

**A3. One item lands at a time, oldest DONE first, as one commit, main moved by fast-forward only.** Why: #251.
Without it: interleaved or forced history on main (guess). Now: Setting "how" (squash / merge / pr / merge queue /
you commit). Fast-forward-only is fixed. Suggest: **Rule**. (`trees.rs:7`, `trees.rs:641`)

**A4. No landing while the session is mid-turn in its copy.** Why: #1369. Without it: a half-edited copy lands and
the session's next edits are wiped. Now: fixed. Suggest: **Rule**. (`trees.rs:514`)

**A5. Main moved during the check: rebase and recheck, 3 tries, then wait ("The main line kept moving").** Why: #251.
Without it: work lands that was never checked against the real main (guess). Now: fixed (3). Suggest: **Rule**. (`trees.rs:604`)

**A6. No landing while the main checkout is detached or can't be read.** Why: #251. Without it: there is no branch to
move (guess). Now: fixed. Suggest: **Rule**. (`trees.rs:524`)

**A7. Never-commit words in the squash title or any added line stop the landing.** Why: #251, #650. Words come from
the landing repo's project (#1576). Without it: private words reach main and then the remote. Now: the word list is a
setting; the check is fixed and the lead can't turn it off. Suggest: **Rule**. (`trees.rs:573`, `trees.rs:615`)

**A8. An item waits while another Desk holds a file it changed.** Why: #540. Without it: two Desks overwrite each
other (guess). Now: fixed. Suggest: **Rule**. (`trees.rs:553`, `desk/hold_check.rs:189`)

**A9. Edits the holder left in the main folder block its landing and are named.** Why: #653; #481 (work outside the
copy still lands). Without it: leftovers in the main folder (#598, #624, #625) or work that never reaches main (#455).
Now: fixed. Suggest: **Rule**. (`desk/hub/landing/own_work.rs:285`)

**A10. Already on the remote: main moves to the remote's main and no second commit is made.** Why: #1581. Without it:
the same work lands twice and history splits. Now: fixed. Suggest: **Rule**. (`landing/catch_up.rs:65`)

**A11. Main shut while red.** Does: once main's latest full run fails, only the item it was traced to, or one the lead
moves up with LAND FIRST, may land. Flaky, documents-only and taken-back failures shut nothing. Pull requests never
wait. Why: #1380. Without it: broken commits pile up on a red main. Now: fixed. Suggest: **Setting** ("Keep landing
while main is red: no / yes"). On a project without a full run, or one that installs right away and takes back (E2),
shutting main mostly slows things down. (`landing/main_closed.rs:74`)

**A12. A step whose script the landing commit lacks blocks the landing before main moves.** Why: #1128. Without it:
the land succeeds and the after-steps fail (guess). Now: fixed. Suggest: **Rule**. (`desk/lands_plan.rs:224`)

**A13. The landing check runs on main plus the item, once per state of main. A failure sends the item back.** Why:
#251, #1127. Without it: unchecked code on main. Now: Setting "check" / check steps. Suggest: **Setting** (as is).
(`landing/land_check.rs:23`)

**A14. Cue's own repo always gets a build check, the code check (`xtask check`) and the window check at landing,
whatever the Desk set.** Why: #1380; APP_CHECK as a step #902. Without it: main left unbuilt or failing the size and
inventory limits. Now: fixed for Cue's repo. Suggest: **Rule**. (`landing/install.rs:15`, `install.rs:54`)

**A15. Check at DONE, before the line.** Does: on Cue's source in its own copy, the Desk's check steps plus the code
check run on the holder's copy. A failure goes straight back and the item never joins the line. Why: #1427, #1434.
Without it: a broken item blocks the line and somebody else is asked. Now: steps from "check steps"; that it runs is
fixed. Suggest: **Rule**, plus **Fix**: the brief says "Cue runs the same" (`desk/copies.rs:84`), which promises
`html_escape`, but it runs only when it is a saved step. Either add it to Cue's default steps or drop it from the brief.
(`landing/code_first.rs:23`)

**A16. A commit that leaves some of the item's files out is built in a clean copy first.** Why: #1254 (#1251's commit
left main unbuildable). Now: fixed; skipped with no known build step. Suggest: **Rule**. (`landing/partial_build.rs:34`)

**A17. Cue's code inventory is regenerated from exactly what lands, in the same commit.** Why: #1281. Without it: a
stale inventory on main, or one that picks up other sessions' uncommitted code. Now: fixed. Suggest: **Rule**.
(`trees.rs:610`)

**A18. Clashes are settled automatically only in files main's `.gitattributes` marks `cue-settle`. The item's own
`.gitattributes` is never read.** Why: #1548. Without it: items sat for hours on clashes nobody needed to think about,
or an item could excuse its own clash. Now: per repo, in `.gitattributes`. Suggest: **Setting** (as is). (`landing/settle.rs:27`)

**A19. Moving main's checkout keeps other sessions' unsaved edits. A real clash, staged, binary, deleted or linked file
waits.** Why: #350. Without it: fast-forward refuses, or unsaved edits are lost. Now: fixed. Suggest: **Rule**.
(`landing/land_keep.rs:22`)

**A20. A way with "check first" waits for your Looks right on its copy before landing, and is rechecked after.** Why:
#1483. Without it: nothing can be tried before it reaches main (guess). Now: Setting per way, "When you check".
Suggest: **Setting** (as is). (`landing/try_first.rs:68`)

**A21. How an item lands is fixed when it says DONE. Later settings changes apply only to later items.** Why: #1333.
Without it: a settings change mid-finish changed an item's landing. Now: fixed. Suggest: **Rule**. (`desk/hub/answer.rs:1`)

**A22. An item's way to land can't change once it is on main or landing.** Why: #954. Now: fixed. Suggest: **Rule**.
(`desk/hub/turn/way.rs:20`)

## B. Commits

**B1. Commit only the item's own files (`git commit --only`). Wait while another working session edits one of them.
Leave out what can't be told apart.** Why: d584f68c764, 7948f37649c. Without it: the Desk committed other sessions'
unfinished changes. Now: fixed. Suggest: **Rule**. (`landing/commit.rs:35`)

**B2. Never-commit words in a commit message or added line stop the commit.** Why: d584f68c764, #650. Now: word list is
a setting. Suggest: **Rule**. (`commit.rs:401`)

**B3. No commit in the main checkout while it is on another item's `desk/` branch.** Why: #601. Without it: one item's
commit lands on another's branch (guess). Now: fixed. Suggest: **Rule**. (`commit.rs:612`)

**B4. Hand-off notes (`HANDOFF*.md`) are never committed.** Why: #1138. Now: fixed. Suggest: **Rule**. (`commit.rs:577`)

**B5. An item goes to check only once its work is on main and none of its files are left uncommitted. A done-when that
rules out code is exempt.** Why: #830 (items came to check with nothing on main). Now: fixed. Suggest: **Rule**.
(`landing/committed.rs:105`, `landing/unlanded.rs:192`)

**B6. Done only when every commit on `desk/<id>` (and `-again`) is on main. Looks right is refused until then.**
Why: #448 (#417's rounds 2 and 3 stayed on its branch). Now: fixed. Suggest: **Rule**. (`unlanded.rs:333`, `desk/hub/turn/act.rs:870`)

## C. Copy guard and the hook

**C1. An item's session can't edit, or run git's writing commands, outside its copy.** Codex patches are checked file
by file. Why: #483; Codex/Pi/hosted #1679. Without it: holders edited the main checkout and stopped #456's merge.
Now: fixed, holders on this Mac. Suggest: **Rule**. (`landing/copy_guard.rs:283`, `hub/guard.rs:36`)

**C2. No worktree or switched-to branch of its own (`worktree add`, `checkout -b`, `switch -c`). A plain `git branch`
is fine.** Why: #483 (#455 landed from the wrong place); `git branch` allowed #1224. Now: fixed. Suggest: **Rule**.
(`copy_guard.rs:136`)

**C3. An item on a branch in the shared folder can't switch away or touch `.claude/worktrees`.** Why: #601. Now: only
when "where" is branch. Suggest: **Rule**. (`copy_guard.rs:148`)

**C4. An item waiting for a free copy can't change its repo; reading and planning are fine.** Why: #1510, #567.
Without it: a waiting session changed the main folder. Now: fixed. Suggest: **Rule**. (`copy_guard.rs:204`)

**C5. No `git commit` / `write-tree` from an index older than HEAD, for any session.** Why: #807 (#796's commit
reverted #791). Now: fixed. Suggest: **Rule**. (`landing/stale_index.rs:179`)

**C6. `mkdir -p`, `git branch` and `cd` inside its own copy or scratch folder run with no prompt.** Why: #1224
(overnight work stopped on harmless prompts). Loosens a rule. Now: fixed. Suggest: **Rule**. (`hook/own_copy.rs`)

**C7. Commands that only write in the session's scratch folder run with no prompt; anything that could run someone
else's code still asks.** Why: #720; tightened #1040. Now: fixed. Suggest: **Rule**. (`hook/scratch.rs`)

**C8. Test runs follow the Desk's Tests setting: "None" stops all, "Only what changed" stops a whole-suite run.**
Why: #942 (sessions ran every test despite their brief). Now: Setting "Tests". Suggest: **Setting** (as is).
(`desk/test_runs.rs:368`, `hub/guard.rs:52`)

**C9. A refused test run goes through once on your own yes, passed on by the lead.** Why: #1568 ("allow the soak" did
nothing). Now: fixed. Suggest: **Rule**. (`desk/hub/away/tests_yes.rs`)

## D. Push, pull requests, branches

**D1. Push to main: "ask" by default (a card after an install); "after" / "passed" push without asking; "never". Never
forced.** Why: #599 (other machines started from a stale main); wording #675. Now: Setting "push". Suggest:
**Setting** (as is). (`landing/push_main.rs:188`)

**D2. Only you can turn on push without asking. The lead can't change Ask me before, the private-words check or Looks
right / Send back.** Why: #1457, #1747. Without it: the lead could switch off your guards. Now: fixed. Suggest:
**Rule**. (`desk/lands_lead.rs:57`)

**D3. No saved step may contain `git push`.** Why: #381. Without it: steps push without asking. Now: fixed. Suggest:
**Rule**. (`desk/lands.rs:392`)

**D4. Before any push, every commit the remote lacks is checked for never-commit words and your names (message, author,
lines, file names).** Why: #595. Without it: private words or names go public. Now: lists only. Suggest: **Rule**.
(`landing/push_check.rs:37`)

**D5. Pull requests push only the item's branch. Title, body and branch are word-checked. Closed unmerged, a failed
check or a clash sends it back.** Why: #253, #1538. Now: "how" = pr / merge queue. Suggest: **Rule**. (`landing/pr.rs:57`)

**D6. Pull-request Desks cut copies from, and land on, the freshly fetched remote line. A failed fetch waits.** Why:
#1540. Without it: a PR carries commits the remote lacks. Now: follows "how". Suggest: **Rule**. (`landing/pr_line.rs:47`)

**D7. "Branch for finished work" can't be main, master, `desk/…` or `held/…`, and needs own copies with Cue
committing.** Why: #1190, #1457, #1746. Now: setting "onto". Suggest: **Rule** for the limits. (`desk/lands.rs:620`)

**D8. COPY on a named branch commits there, never lands on a main line, and never deletes the branch.** Why: #557
(add-on work landing on Cue's main); #1687. Now: the lead's COPY line. Suggest: **Rule**. (`landing/named_copy.rs:243`)

## E. Install and after landing

**E1. Install pick.** Does: Right away (default) takes main's tip. "Passed" takes the newest commit that passed a full
run; it falls back to the tip after 2 h with no run, ignores a run past 45 min, and stops holding a traced failure
after 4 h. Why: #678, #1215, #1731. Now: Setting "install"; the 2 h / 45 min / 4 h are fixed. Suggest: **Setting**,
and **make a setting** of the three times under Limits. (`landing/install_pick.rs:31`)

**E2. Take-back: a full-run failure traced to an item reverts its change on main, reopens it, and puts the app back
on the last commit that passed.** Why: #1731 (main closed for hours). Now: with Install right away. Suggest:
**Setting** (as is). (`landing/take_back.rs`)

**E3. After-landing steps and the build/install/restart wait for a batch (default 5 min), one install at a time.**
Why: #1550, #1337. Now: Setting "Install after". Suggest: **Setting** (as is). (`desk/lands_wait.rs:9`)

**E4. Build, install and restart must be the last after-steps, together, in order, and only for Cue's own source.**
Why: #796. Without it: installing an app that wasn't built (guess). Now: fixed. Suggest: **Rule**. (`desk/lands.rs:95`)

**E5. At most 10 steps; a step may run 15 min, all steps 30 min.** Why: #381, #1580, #1551. Now: the times are Limits;
10 is fixed. Suggest: **Rule** (10). (`desk/lands.rs:49`, `desk/lands_limits.rs:38`)

**E6. A finishing stop that isn't the item's fault is retried once after 30 s; failed checks, clashes and word hits
never are.** Why: #1731. Now: only with Install right away. Suggest: **Rule**. (`landing/retry.rs:19`)

**E7. Documents-only landings skip the full run and after-steps.** Why: #1395. Now: fixed. Suggest: **Rule**.
(`landing/documents.rs:15`)

**E8. An item to check whose newer commit isn't in the running app goes back to waiting for the install.** Why: #1160.
Without it: you check an app without the fix. Now: fixed. Suggest: **Rule**. (`landing/follow_up.rs`)

**E9. Send back after the install started waits for it to finish.** Why: #1420. Now: fixed. Suggest: **Rule**.
(`landing/install_back.rs:10`)

## F. Full runs, checks, disk

**F1. A full run the Mac slept through counts as not run: no blame, main not shut.** Why: #1652. Now: fixed. Suggest:
**Rule**. (`landing/full_run_sleep.rs:55`)

**F2. A full run on another machine pushes only to `refs/cue/full-run` in that clone, never GitHub; no answer in time
and it runs here.** Why: #678, #1551. Now: "full run on", Limits 90 / 30 min. Suggest: **Setting** (as is).
(`landing/full_run_script.rs:15`)

**F3. One check per project at a time, in a shared warm folder.** Why: #1585 (a fresh build each time ran past the step
limit). Now: fixed. Suggest: **Rule**. (`landing/warm_check.rs:38`)

**F4. Build output is never cleared in a copy with uncommitted work; shared caches are trimmed only when idle and over
size; nothing is deleted to make room for a session.** Why: #1426. Now: Limits 30 GB / 20 GB, "build" clear/trim.
Suggest: **Setting** (as is). (`landing/disk.rs:129`)

**F5. Old copies whose work is on main are offered for removal once per repo, ever.** Why: #376, #397. Now: fixed.
Suggest: **Rule**. (`landing/copies.rs:45`)

## G. Other machines

**G1. A holder on another machine commits on `desk/<id>` and doesn't push. Cue word-checks, pushes only that branch
and verifies it. After 3 failed tries it asks you; 30 min quiet and the lead asks.** Why: #500, #1038. Now: fixed.
Suggest: **Rule**. (`landing/remote_item.rs:27`)

**G2. Machines are kept level with main over Cue's own link (`refs/cue/landed/…`), never through GitHub.** Why: #1020.
Now: "Lands on". Suggest: **Rule**. (`landing/lands_on.rs:188`)

**G3. New items skip machines that lack git, the clone, step programs, Pi or Codex, free disk (10 GB), or didn't
answer.** Why: #1021, #1398, #1700, #1713. Now: disk is a Limit; the rest is fixed. Suggest: **Rule**. (`landing/fit.rs:109`)

**G4. A Desk's first item on a machine needs your yes. Your own machine pick wins. Unknown machines are refused;
`in:` must be a full path.** Why: #597, #664. Without it: the lead downloads repos onto machines unasked. Now: fixed.
Suggest: **Rule**. (`landing/remote_place.rs:248`)

**G5. Branch-in-folder mode is one item at a time per folder.** Why: #601. Now: "where" = branch. Suggest: **Rule**.
(`landing/in_place.rs:52`)

**G6. Impossible setting combinations are refused (PR needs a copy or branch; "You commit" only in the shared folder;
a non-git folder can't use copy, branch, squash or PR).** Why: #252, #253, #693. Suggest: **Rule**. (`desk/lands.rs:465`)

**G7. Your allow rules go to sessions on other machines, minus ones naming a private path or a secret.** Why: #1246.
Now: your `permissions.allow`. Suggest: **Setting** (as is). (`hub/machine_rules.rs`)

**G8. Folder trust on another machine is asked once per folder; inside the trusted root, no card.** Why: #1196, #1714.
Now: trusted root, "not now". Suggest: **Rule**. (`hub/machine_trust.rs`)

## H. Ask me before and your yeses

**H1. Ask me before holds a ticked step on a yes/no card: push to main/master, any push, a release, deleting files or
data. A project never set asks only before a push to main.** Why: #183. Now: Setting "Ask me before". Suggest:
**Setting** (as is). (`hub/guard.rs:16`, `desk/one_way.rs:26`)

**H2. On another machine a push to main always asks.** Why: #595 (only Cue runs the private-words check before its own
push). Now: fixed. Suggest: **Rule**. (`hub/guard.rs:87`)

**H3. Commands are read the way a shell reads them: quoted text, here-documents, dry runs and scratch deletes never hold;
nested scripts are read 4 deep.** Why: #1297 (a release asked 7 times), #398. Suggest: **Rule**. (`desk/one_way.rs:104`)

**H4. The setting that applies is the Desk the session leads, or the one its item belongs to, even in another repo.**
Why: #1270. Suggest: **Rule**. (`hub/guard.rs:107`)

**H5. A card closed without a click denies the call.** Why: #183. Suggest: **Rule**. Gap: a Cue that can't be reached
lets the call fall to the agent's own prompt (`hook/mod.rs:414`). (`hook/mod.rs:493`)

**H6. Your yes on Cue's card also answers the agent's own repeat ask, once, within 2 minutes.** Why: #1219 (every push
asked twice). Suggest: **Rule**. (`hub/said_yes.rs:121`)

**H7. One yes to a release covers that session's later push and release steps (never a delete) for 1 h, or 12 h while
it holds a release item.** Why: #1296, #1297, #1305 (0.1.91 took 3 hours and 7 asks). Suggest: **Rule**. (`hub/said_yes.rs:45`)

**H8. A yes passed on by the lead counts only if it is your own words, really in your message, with no "don't" or
"wait" before it, and covers only the kinds you named.** Why: #1293, #1552, #1582. Without it: the lead could approve
steps itself. Suggest: **Rule**. (`desk/hub/away/yes_by_lead.rs`)

**H9. A changed Ask me before is sent to every live session on the Desk; a second Desk never overwrites your
answer.** Why: #1311; resting sessions not woken (c322c31fe2d). Suggest: **Rule**. (`hub/guard.rs:134`)

## I. Routing, queue, cold sessions

**I1. One item per session. A route to a busy session queues the item "next for" it. Your Give overrides.** Why:
#576. Without it: two items' replies mix in one chat. Now: fixed. Suggest: **Rule**. (`desk/hub/turn/route.rs:287`)

**I2. A queued item waits 20 min for its session, then a fresh session takes it with a hand-off.** Why: #576, #1551.
Now: Limits "A queued item waits". Suggest: **Setting** (as is). (`desk/hub/turn/queue.rs:13`)

**I3. If the target's only work is waiting for your check, the item goes to a fresh session at once.** Why: #1243.
Suggest: **Rule**. (`queue.rs:34`)

**I4. Items at work per machine (default 3). Past it, items wait for a free slot and start in order.** Why: #711, #798,
#1667. Now: Setting "Items at once" per machine. Suggest: **Setting** (as is). (`desk/hub/turn/slots.rs:45`)

**I5. Start now never goes past the cap without your yes to raise it by one.** Why: #712. Suggest: **Rule**. (`act.rs:543`)

**I6. A queued item never starts on a machine that takes no work, or a Pi item on a machine without Pi.** Why: #1398,
#1700. Suggest: **Rule**. (`queue.rs:248`)

**I7. A cold session of 200k or more takes no new work; the lead's list marks it.** Why: #283, #1291 (waking it costs
more than a fresh session). Now: Limits "Too big for new work". Not refused in code, only shown. Suggest: **Setting**
(as is). (`desk/hub/lead/run.rs:570`)

**I8. A warm session takes new work up to 340k.** Why: #1291. Now: words in `core.md:6` only. Suggest: **Make a
setting** next to I7 and show it in the block, or drop the number.

**I9. `after:` is refused for another Desk's item, itself, a circle, unknown or done items.** Why: 461c99fd85d, #540.
Suggest: **Rule**. (`route.rs:158`)

**I10. What waits on an item starts once it has landed or been checked; nothing starts while paused.** Why: #808,
#1215, #1256. Now: Setting "waiting items start". Suggest: **Setting** (as is). (`route.rs:9`)

**I11. A review of a repeat must go to a session that built none of the original.** Why: #1405. Suggest: **Rule**.
(`route.rs:257`)

**I12. No route to a holder waiting on your answer to its own question.** Why: #1397 (the route was taken and lost).
Suggest: **Rule**. (`route.rs:478`)

**I13. No route of an item mid-commit or mid-install; a route back with a why becomes a note.** Why: 80bd2fdd825, #338,
#779, #1420. Suggest: **Rule**. (`route.rs:380`)

**I14. No route of an item that's done, parked, on another Desk or not open here.** Why: 80bd2fdd825, #248. Suggest:
**Rule**. (`route.rs:652`)

**I15. An item waiting for your check reopens only by a route back to its holder with a new why, or to new when you
asked for one or the holder left.** Why: f724658f3bc, #784, #957. Suggest: **Rule**. (`route.rs:851`)

**I16. No second fresh session for an item within 10 minutes of Cue starting one.** Why: #656 (#655 ran in two
sessions). Now: fixed 10 min. Suggest: **Rule**. (`route.rs:695`)

**I17. The lead never holds work; a route to "me" starts a new session.** Why: not found in history. Suggest:
**Rule**. (`route.rs:200`)

**I18. A route to a session not on the Desk adds it there itself, with Undo.** Why: #1747. Suggest: **Rule**. (`route.rs:214`)

**I19. Notes go only to a held item; a note to an unheld one waits for its taker; the same words aren't sent twice in
one turn.** Why: #1415 (an old turn re-read restarted finished work), #1225, #1147. Suggest: **Rule**. (`route.rs:518`)

**I20. "At most two open items a session", "wake cold under 150k", "ask after 30 min" in the routing docs.** None is in
code or in the lead's text. Suggest: **Remove** from `docs/desk-routing-rules.md` and `docs/desk-routing-merged.md`,
or mark them replaced.

**I21. Idle sessions with no item leave the Desk after a day.** Why: #363. Now: fixed. Suggest: **Make a setting**
(Limits), or **Remove** now that the idle cap (N2) closes sessions. (`desk/hub/core/members.rs:182`)

## J. Lead lines, DONE, CHECK, picks

**J1. The lead's DONE closes only items finishing or to check; anything else is refused with one line.** Why:
b80683507e6, #337, #1244. Suggest: **Rule**. (`desk/hub/turn/said.rs:762`)

**J2. A holder's DONE while its crew or agents still work is held until they finish.** Why: #393. Suggest: **Rule**.
(`desk/hub/turn/heard.rs:301`)

**J3. A DONE needs a plain CHECK line (Where / Do / Expect, or "Nothing to try"), with no Desk or code words. A
missing or unplain one is sent back once; the DONE is not blocked.** Why: #668, #526. Suggest: **Rule**. (`heard.rs:384`,
`desk/mod.rs:179`)

**J4. A CHECK counts only from the holder and only once the item is finishing or to check.** Why: #526. Suggest:
**Rule**. (`heard.rs:394`)

**J5. IF PICKED counts only from the holder or lead, before a pick. PICKED is refused if not yours, already picked,
dropped, or naming no option. Your pick closes the options item itself.** Why: #543, #864, #667. Suggest: **Rule**.
(`heard.rs:78`, `desk/hub/turn/pick.rs:249`)

**J6. A session on an item can't file an ITEM without `why:`; a session in several Desks can't file at all.** Why:
5167a8b500f, 385de0dbcdc. Suggest: **Rule**. (`heard.rs:17`)

**J7. One cause, one item: a check an open item already holds goes onto it ("failed again").** Why: #1404. Suggest:
**Rule**. (`desk/one_cause.rs:48`)

**J8. MERGE only for an item not begun; SPLIT only new and unheld; TITLE not on a done item.** Why: a1e3ffc65b0, #1397.
Suggest: **Rule**. (`said.rs:603`)

**J9. Lead lines in a code block or quote are skipped; every line is done or answered with why not.** Why: #1597,
#1397. Suggest: **Rule**. (`said.rs:321`)

**J10. A lead's change to a set done-when is logged as a decision with Undo.** Why: #1401, #1747. Suggest: **Rule**.
(`desk/hub/turn/done_when.rs:18`)

**J11. Each push or delete run on your yes is logged as your decision; high-risk lead calls go to your Inbox.** Why:
#1563, #1610. Suggest: **Rule**. (`desk/hub/lead/risk_inbox.rs:17`)

**J12. Lead fix-it lines are refused in unsafe states: CLOSE mid-install, LOOKS RIGHT without your words, TAKE COPY
while in use, DROP with no why, START on paused or unqueued items, LAND FIRST when not in a line.** Why: #347, #544,
#957, #1483, #1552. Suggest: **Rule**. (`desk/hub/stall/unstick.rs:33`)

**J13. Clear on Ready to check is yours only.** Why: #1785. Suggest: **Rule**. (`desk/hub/core/clear.rs:4`)

**J14. At most 3 "tell me when #N lands" notices per item.** Why: #1523; no reason given. Suggest: **Remove**, or explain
it: nothing says what a fourth notice would break. (`desk/hub/lead/inbox.rs:15`)

**J15. A new lead's first message is fixed words that never name settings.** Why: #1258. Suggest: **Rule**.
(`desk/hub/lead/mod.rs:87`)

**J16. The Desk block goes whole every 20 messages (or after a hand-off, compaction or restart); only the 5 newest
older idle sessions are named.** Why: #818, #1378 (blocks hundreds of lines long). Suggest: **Rule**; tuning it is a token-cost
choice inside Cue, not one you'd want to make. (`desk/hub/lead/block.rs:153`)

## K. Away, pause, park

**K1. Away lets the lead decide some things alone under rules you switch: routing, "how" questions, send-backs,
ordering on; "what" questions and pulling in outside sessions off. Each call is a DECIDED line you can undo.** Why:
#361. Now: Setting "Away rules". Suggest: **Setting** (as is). (`desk/hub/away/away.rs:11`)

**K2. Ask me before steps, picking a mock and Looks right / Send back always wait for you.** Why: #361. Suggest:
**Rule**. (`away.rs:21`)

**K3. "Start at most 3 new sessions while away."** Words in the Away prompt; no code. Suggest: **Make a setting**
(Away rules) and enforce it, or drop the words. (`away.rs:228`)

**K4. While away, the lead's ASKs go back to it; within 5 minutes of your last message you count as here.** Why:
#471, #1401, #1624. Now: 5 min fixed. Suggest: **Rule**. (`away.rs:264`, `desk/hub/turn/for_you.rs:9`)

**K5. Away pauses once its budget is spent; $0 means none. No end time.** Why: #361, #790. Now: Setting "Away budget".
Suggest: **Setting** (as is). (`away.rs:431`)

**K6. On an Away Desk, Ask me before steps are held in "Waiting on you", not carded; your answer is sent back in
order; an allowed command may run once within 24 h.** Why: #406, #1297. Suggest: **Rule**. (`desk/hub/away/away_holds.rs`)

**K7. Away keeps the Mac awake while an item is at work, landing or installing.** Why: #1547. Suggest: **Rule**.
(`desk/hub/away/awake.rs`)

**K8. The lead never grants a permission or tells a session to get round one.** Why: #368. Text in the Away prompt;
the own-words check (H8) enforces most of it. Suggest: **Rule**. (`away.rs:256`)

**K9. Pause stops a whole Desk at a safe point; everything Cue would send is held; landings not begun wait; it
survives a restart.** Why: #366, #969. Now: Pause button / PAUSE:. Suggest: **Rule**. (`desk/hub/away/pause.rs`)

**K10. Park waits for the next safe point if a landing is under way; refused on done or parked items.** Why: #385,
#1727. Suggest: **Rule**. (`desk/hub/stall/park.rs:96`)

**K11. Only you unpark: the lead's START is refused; UNPARK needs your own words or your yes to "Unpark #N?". Only
you start a parked item.** Why: #385, #499, #853, #1552. Suggest: **Rule**. (`unstick.rs:335`, `desk/unpark_said.rs`,
`route.rs:946`)

## L. Stalls and stuck sessions

**L1. A holder that stops with no DONE is asked "Done?" once, unless it said what it waits on, has work running or
asked you; a second stop goes to the lead.** Why: fc892640267, #182, #249, #435. Suggest: **Rule**. (`desk/hub/stall/stall.rs:349`)

**L2. The lead has 10 minutes on a cleanup question before it reaches you.** Why: #182, #349. Now: fixed. Suggest:
**Make a setting** (Limits). (`stall.rs:248`)

**L3. A working holder silent 20 minutes is reported to the lead once.** Why: #502, #1551. Now: Limits "Stuck after".
Suggest: **Setting** (as is). (`desk/hub/stall/stuck.rs:55`)

**L4. A holder on an unanswered permission prompt for 5 minutes is reported to the lead.** Why: #502. Now: fixed.
Suggest: **Make a setting** beside L3.

**L5. Stops while finishing go to a live lead, not you.** Why: #483 (you got git's raw text). Suggest: **Rule**.
(`desk/hub/lead/stop_lead.rs`)

## M. Other sessions' edits

**M1. Other sessions' edits in the same file stay out of an item's commit; if they can't be told apart, the commit
waits.** Why: 7948f37649c, #248, #250, #336. Suggest: **Rule**. (`desk/hub/theirs/theirs.rs`)

**M2. Shared files are split hunk by hunk by whose sent text holds each hunk; unclear ones are left out.** Why: #658,
#1253, #1271 (e7361cace swept other items' edits in and main stopped building). Suggest: **Rule**. (`desk/hub/theirs/by_hunk.rs:165`)

**M3. Ended sessions' logs count for 3 days, at most 100, reread at most every 60 s.** Why: #336, #284 (CPU). Suggest:
**Rule**. (`theirs.rs:94`)

## N. Closing, hand-off, compaction

**N1. A hosted session idle 3 days closes, 1 day at the cold size, never starred, pinned, leading, asking, holding
work or running; nothing closes until your one yes; 20 per tick.** Why: #1604. Now: the yes and cold mark are
settings; 3 days / 1 day fixed. Suggest: **Make a setting** of the days. (`hub/close_cold.rs`)

**N2. A Desk keeps at most 12 idle sessions; the longest idle close, never one changed in 10 minutes or holding an
open item.** Why: #1715, #1738. Now: Limits "Idle sessions kept open". Suggest: **Setting** (as is). (`hub/idle_cap.rs`)

**N3. A holder or lead at 200k+ is compacted in place as its cache runs out; a worker at 400k whatever its cache; a
hand-off note only if compacting failed.** Why: #1291. Now: `desk.handoff_k` / `desk.lead_handoff_k` in config.json
only. Suggest: **Make a setting** on the Limits screen. (`hub/cache_tick.rs:51`, `desk/hub/lead/handoff.rs`)

**N4. Hand-off or compaction waits while you might be typing (busy, a queued message, a draft in 10 minutes, text in
the terminal).** Why: 24a7f69c29f, #1362 (a stale draft held the lead to 467k). Suggest: **Rule**. (`hub/hand_off.rs:6`)

**N5. Every way to a fresh session closes the old one, unless its agents still run.** Why: 9079a2129af, #1290.
Suggest: **Rule**. (`hub/hand_off_note.rs:243`)

**N6. Cue's notices don't wake a resting session; at most 3 start at once for messages.** Why: #1344. Suggest:
**Rule**. (`hub/quiet.rs`)

**N7. Close Desk closes each session at a safe point, retrying every 15 s for up to 6 hours.** Why: #1144. Suggest:
**Rule**. (`desk/hub/core/close.rs:13`)

**N8. Hosted Pi and Codex command asks are answered from your allow rules; redirects, `$`, `&` and sandbox exits always
ask.** Why: #1683, #1713. Now: your allow / deny. Suggest: **Setting** (as is). (`hub/hosted_allow.rs`)

## O. Between Desks and between sessions

**O1. HOLD is refused for unknown, other-Desk, done or parked items, or no area; a Desk's own holds never stop its
items.** Why: #540. Suggest: **Rule**. (`desk/holds.rs:118`)

**O2. Questions between Desk leads unanswered for 15 minutes, a hold an hour past its end, or a DISAGREE reach you.**
Why: #540, #1833. Now: fixed. Suggest: **Make a setting** of 15 min / 1 h. (`desk/escalate.rs:25`)

**O3. TELL DESK, MOVE and FINDING are refused for your own Desk, a Desk with no lead, done or other-Desk items.** Why:
#540, #639. Suggest: **Rule**. (`desk/tell.rs:188`)

**O4. ASK ITEM only between related items, facts only (no push, run, delete, install or handing out work), 3 rounds,
to the lead after 5 minutes unanswered (30 if away or busy), closed after 30 minutes quiet.** Why: #1824. Suggest:
**Rule** for the limits on what may be asked; **Make a setting** of the timers.
(`desk/hub/turn/peer.rs:21`, `peer_hub.rs:16`)

**O5. A session leads one Desk only; a closed Desk's lead isn't woken by your messages.** Why: 03e9be60624, #1144.
Suggest: **Rule**. (`desk/hub/lead/run.rs:126`)

## P. Lead skill text (words only unless said)

These are in `desk/lead_skills/core.md` and its siblings. Code backs some of them (named).

- **P1. Only dispatch: no item work, teammates, subagents or background runs.** Why: c204a1b713b, #1031. Without it: a
  busy lead can't answer you. Text only. Suggest: **Rule**; nothing enforces it, so watch for drift. (core:2)
- **P2. Route to a project session or new, with a one-line why.** Why: c204a1b713b. Unknown names refused. **Rule**. (core:4)
- **P3. Route by the record: idle sessions near the files while warm; justify new with numbers.** Why: b1b185c45d5,
  #995 (9 in 10 routes went new). **Rule**. (`desk/mod.rs:147`)
- **P4. Read the latest Desk block before routing to new; never from memory.** Why: #981. **Rule**. (core:10)
- **P5. Under 200k is never too big; warm takes work to 340k.** Why: #1291. **Fix**: see I8. (core:6)
- **P6. A closed session: route to new, except an item to check, which resumes it.** Why: #1715, #1604. Code-backed. **Rule**. (core:7)
- **P7. A change to something waiting for your check is MERGEd into it and routed back, not a new item.** Why: #981.
  **Rule**. (core:9)
- **P8. A follow-on goes to its session only if it holds nothing and isn't cold; never queue behind an item to check.**
  Why: #1031. **Rule**. (core:10)
- **P9. Sent back twice for the same thing: a new session on a stronger model.** Why: #1002, #1713. **Rule**. (core:12)
- **P10. Every item has "You'll see" (plain, screen words) and "Done when" (technical).** Why: #382. **Rule**. (core:15)
- **P11. Say item, never card.** Why: #679. **Rule**; it costs one line. (core:16)
- **P12. A no-repo item says "nothing in the repo changes" and takes no copy.** Why: #543; code acts on it. **Rule**. (core:17)
- **P13. DECIDED for undoable product calls, DECIDED (minor) for housekeeping; push/release/delete DECIDED go to the
  Inbox by code.** Why: #362, #420 (86 Decisions), #1610. **Rule**. (core:35)
- **P14. ASK only when needed, each choice with a consequence and one "(Recommended)".** Why: #450. **Rule**. (core:33)
- **P15. INBOX only for what waits on you; one per thing.** Why: #1674, #1761. **Rule**. (core:43)
- **P16. LOOKS RIGHT / DONE / CLOSE on a to-check item only on your words in this message; never DONE to get rid of
  something, use DROP.** Why: #1032, #544, #1785. Code-backed. **Rule**. (core:42, core:56)
- **P17. Answers follow "How you write"; nothing to a notice that needs nothing; Cue-only turns go to Activity.** Why:
  #1626, #1741, #1389, #1439, #1625. **Setting** (How you write). (core:67)
- **P18. Settings talk in plain words; the lead sets Desk settings itself except your three.** Why: 5f4ab42ff3d,
  #1747, #1770. Code-backed. **Rule**. (`landing.md:14`)
- **P19. Never run install scripts, after-steps, or move, push or reset main yourself.** Why: #1264, #1581. **Rule**. (`landing.md:11`)
- **P20. Never pick a lighter way to land unless you said so or its "when" fits.** Why: 939193fd49a. **Rule**. (`landing.md:22`)
- **P21. HOLD before refactoring shared code; heads-ups have no "?"; MOVE only when you ask.** Why: #540, #534, #639.
  **Rule**. (`other_desks.md:10`)
- **P22. Loops: draft only when asked; report items are "Find why…"; flaky isn't a failure; fixed only after "Passes
  again".** Why: #1403–#1406. Largely code-backed. **Rule**. (`loops.md:4`)

Text that sits in the lead's words and nowhere else, with nothing in code behind it: P1, P5 (340k), K3, the "follow-on
within the hour" timing in P8. Suggest **Fix** for P5 and K3 (make them real or drop them). P1 and P8 stay as guidance.

## Q. Item brief text (`desk/mod.rs` `handed_words`)

- **Q1. Fixes stay in #N; a separate ITEM needs `why:`.** Why: 5167a8b500f, #174. Code-backed (J6). **Rule**.
- **Q2. DECIDED for product choices, DECIDED (minor) for how you worked.** Why: #420. **Rule**.
- **Q3. One plain command at a time, the project's scripts, no chains, variables, heredocs or `>`; Edit, not `sed -i`.**
  Why: #1272 (each chain part is checked alone, so one unlisted part asks you). Backed only by Claude Code's allow list
  (`.claude/settings.json`). **Rule** while the allow list works part by part.
- **Q4. Tests by the Desk setting; with a copy, `tests/run.sh card`.** Why: #778, #780, #942. Code-backed (C8).
  **Setting** (as is).
- **Q5. Before DONE run the landing check; never raise a size limit.** Why: #1427, #1434. **Fix**: see A15
  (`html_escape`).
- **Q6. DONE with a plain CHECK line.** Why: #668. Code-backed (J3). **Rule**.
- **Q7. Questions to you go last, ending "?"; picks give IF PICKED; worded picks become PICKED.** Why: #475, #864. **Rule**.
- **Q8. Work only in the item's copy and branch; no merge or push.** Why: #483, #1224, #679. Code-backed (C1, C2). **Rule**.
- **Q9. Ask before the Ask me before kinds and end the turn.** Why: #183. Code-backed (H1). **Rule**.
- **Q10. PREVIEW on a free port, TO LEAD, NOT DONE, hand-off on MOVE, hand-off notes under ~60 lines.** Why: #1484,
  #474, #627, #639, #509. **Rule**.

## R. Crew lead text (`hub/team/out.rs`)

- **R1. Split independent parts, one background teammate each, never two on the same files, teammates don't commit.**
  Why: 030cdb1680f. **Rule**.
- **R2. Teammates work in big steps and end past ~80k.** Why: #283 (each turn rereads the whole context). **Rule**.
- **R3. No model override.** Why: 030cdb1680f. **Rule**.
- **R4. Reviews at most twice, by a fresh agent, read only.** Why: 2c6842a8891. **Rule**.
- **R5. Long parts and step lists go one per fresh teammate.** Why: 5254f17560e. **Rule**.
- **R6. At most N teammates at once (default 3); "Crew off" means none.** Why: #943. Enforced for Pi and Codex CREW
  lines (`desk/hub/core/members.rs:206`); words only for Claude's teammates. Now: Desk crew "at once". **Setting** (as is).

---

## Suggested follow-ups (not done here; #1843 changes no behaviour)

1. Make `html_escape` a default check step for Cue's Desk, or change the brief's "Cue runs the same" (A15, Q5).
2. Put the fixed timers from L2, L4, N1, O2, O4 and E1 on the Limits screen, with N3's compaction marks.
3. Make the 340k warm limit and "3 new sessions while away" real limits, or delete the words (I8, K3).
4. Drop the cap of 3 landing notices per item (J14).
5. Mark the old numbers in `docs/desk-routing-rules.md` and `docs/desk-routing-merged.md` as replaced (I20).
6. Decide whether a red main should keep shutting landings on Desks that take back failures (A11).
