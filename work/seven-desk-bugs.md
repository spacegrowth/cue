# Seven Desk bugs another Desk's lead reported: which are still broken (#1578)

Checked against main at 7fa4296e5de (Cue 0.1.97). Every finding comes from reading the code, and the key lines were
checked a second time by hand. Nothing was run against live data. None of the seven could be reproduced by an existing
test: the tests that exist cover the parts that work. Each fix below says the test it should come with.

| # | Problem | Verdict |
|---|---------|---------|
| 1 | Item stuck finishing, its after-landing steps never ran; reroute and install refused | **Broken** |
| 2 | Landing squashes, so local main and GitHub's main split | **Broken** |
| 3 | Session at a permission prompt can't get notes or answers | **Partly fixed** (you can answer it from the Inbox; the lead still can't) |
| 4 | Question item's answer not readable from the Desk, only "ready for check" | **Broken** for the lead, partly for you |
| 5 | ITEM line vanished with no refusal | **Partly fixed** (some forms are refused; the likeliest cause is still silent) |
| 6 | Stuck alert fires on healthy 10-minute deploys | **Broken** |
| 7 | Landing check shares the build folder with working sessions | **Partly**: the cause given is wrong, but the timeout is real |

---

## 1. Item stuck finishing, no way to rerun its steps or clear it: BROKEN

**Why**
- There is no lead line that reruns one item's after-landing steps.
  - `INSTALL:` takes only `main` or nothing (`desk/parse/work.rs:45-48`). `INSTALL: #225` isn't read as a line.
  - `unread_lines` skips INSTALL on purpose (`desk/parse.rs:229-231`), so Cue says nothing back and the line is
    silently ignored.
  - `INSTALL: main` only runs a Desk's whole batch of items in step `queued` (`landing/steps_queue.rs:112-121`).
    Anything else falls to the Cue-app install, which a non-Cue Desk refuses with "This Desk's folder isn't Cue's
    repository" (`landing/install_shown.rs:243-246`).
  - The real rerun, `desk_rerun_landing` (`landing/install.rs:96-121`), is reached only by your "Run again" button
    (`desk/hub/turn/act.rs:893`), and only when the item is stopped on a question.
- "Reroute" is ROUTE. ROUTE refuses any finishing item that isn't stopped on a question. Its words are "is committed and
  waiting for the next install" or "is being installed now" (`landing/finish.rs:86-104`, `desk/hub/turn/route.rs:378-398`).
  That is the wrong wording for a deploy.
- There are two ways an item can get stuck where every line refuses it:
  - **A restart while at `installing`.** `desk_steps_now` sets the step to `installing` (`steps_queue.rs:126-133`)
    before the run starts on a timer. If Cue restarts in between, the item stays `installing` for `RUN_LOST_MS`, 60
    minutes (`steps_queue.rs:35, 148-153`). Meanwhile:
    - INSTALL says the steps are running;
    - ROUTE says it's being installed;
    - CLOSE says it's "being committed or installed right now" (`desk/hub/turn/unstick.rs:107-117`).
  - **A lost retry.** When the folder is busy, `steps_later` sets `f.wait` and keeps a 60 s retry in memory only
    (`steps_queue.rs:230-236`). But the tick counts any batch item with a non-empty `wait` as busy and never starts that
    Desk's steps (`steps_queue.rs:156-162`). After a restart drops the retry, the item waits in `queued` until someone
    presses Install now or says `INSTALL: main`. The lead isn't told that this is what it needs.
- What does clear it today: `CLOSE: #id` once its commit is on main and its step isn't building, installing or starting
  (`unstick.rs:104-121`). This came with #1223.
- What the earlier fixes cover:
  - #1491 fixes only a stuck "checking" step.
  - #1457 decides only when the push happens.
  - #1264 is the Desk-wide Install now, not a per-item one.

**Fix it needs**
- A per-item lead line, `RUN AGAIN: #id` (or `INSTALL: #id`):
  - an item in `queued` goes to `desk_install_now(id)`;
  - an item stopped on a question goes to `desk_rerun_landing(id)`;
  - an item at `installing` with no live steps run goes back to `queued` and runs.
- In `steps_tick`, stop counting a non-empty `f.wait` as busy, so a retry lost in a restart is picked up again.
- Let CLOSE through for an item at `installing` with no live run.
- ROUTE's refusal should say "its steps after landing" rather than "install".
- Teach the new line in `lead_skills/landing.md`.
- Test: a store with an item at `installing`/`queued` plus a non-empty `wait` and no timer; one tick should run it.

## 2. Landing squashes, local main splits from GitHub's: BROKEN

**Why**
- **Landing straight to main.** `land_line` uses *local* main and fetches nothing (`landing/trees.rs:576-578`).
  - `land_commit` makes a new one-parent squash on it (`landing/merge_land.rs:19, 47-52`; a merge only when How it
    lands is "merge").
  - Nothing checks whether the work is already on origin/main, for example when the session merged a PR itself, or its
    branch holds a merge of origin. GitHub then has merge M while local main has squash S of the same work: split.
  - A later push rebases main onto origin (`landing/push_main.rs:70-95, 112-131`). That happens only when pushing is
    set to "after" or "passed", or you say Yes; with "ask" or "never" the split stays.
- **Landing by PR.** After GitHub merges, `bring_onto_main` fast-forwards local main (`landing/pr.rs:217-257`,
  `land_keep.rs:33/67`, `merge --ff-only`).
  - If local main holds any commit origin lacks, the fast-forward fails.
  - The item then sits "In review" with "Merged; waiting to bring it onto main", retried every minute and never raised
    to anyone (`pr.rs:188-194`; only the "unseen" case is raised, after 30 minutes, `pr.rs:198-207`). Hence "moved
    main forward by hand".
  - The merge-queue path ignores `pr_bring_up`'s result and sends the item to check while main stays behind
    (`landing/pr_queue.rs:165, 194`).

**Fix it needs**
- Before landing to main, fetch origin/main. If the item's tip or tree is already there, fast-forward local main to
  origin and count the item as landed instead of squashing.
- In `bring_onto_main`: when every commit local main has beyond origin is already on origin (`git cherry` all `-`),
  move main to the merge commit. Otherwise ask the lead after a few tries instead of waiting forever.
- Use the result of `pr_bring_up` in `pr_queue.rs`.
- Test: a repo whose origin already has the item merged; landing it should leave main equal to origin/main.

## 3. Session at a tool permission prompt can't get notes or answers: PARTLY FIXED

**What's fixed:** "only its tab can answer it" is fixed for you. #1523 and #1561 put a Desk session's permission ask in
the Inbox as a card you can answer (`hub/inbox.rs`, `ui/inbox/questions.js`).

**Still broken**
- **The lead's messages are refused, not held.**
  - NOTE, ANSWER and a route back all go through `note()` (`desk/hub/turn/route.rs:519`) to `send_state`.
  - For a session in "deciding" with a pending card that isn't a Desk card, `send_state` returns
    `Err("it's asking you something first…")` (`hub/send.rs:587-588`).
  - A "working" session's message is kept for later (`send.rs:544`). This one isn't: the step is marked failed, and
    only a manual Retry resends it.
- **The same note can't be sent again.** `notes_sent` is recorded even when the send failed (`route.rs:559`), so
  repeating the NOTE is refused as "already sent" until the holder's turn ends.
- **Asks are cleared too early.** `route.rs:567` clears the item's asks although the note never arrived.
- **The stuck notice advises a line that can't work.** It names the tool and command, but tells the lead to send
  `NOTE: #id | …` (`desk/hub/stall/stuck.rs:186-191`), which can't get through while the prompt is up.
- **The lead can't answer the prompt with your yes.** It can allow a step on your quoted yes only for
  push/main/release/data commands and held test runs (`desk/hub/away/yes_by_lead.rs:74-84`, `away/tests_yes.rs`).
  Every other tool prompt falls through to the refused `note()`.

**Fix it needs**
- In `send_state`, treat a session that has only a permission prompt like a busy one, so `keep()` holds the message
  until the prompt clears. Keep the error for question cards.
- Record `notes_sent` only once the send went through.
- Change the stuck notice to suggest `ASK: … Allow / Deny`. When your answer says Allow, let the lead's ANSWER answer
  that permission card too, not only push/release/data/test ones.
- Test: `send_state` for a session that is deciding on a permission card returns busy.

## 4. A question item's answer isn't readable from the Desk: BROKEN (lead), PARTLY (you)

**Why**
- The holder's DONE reply is kept on the item (`it.said`, up to 20,000 characters; `desk/hub/turn/heard.rs:223-252`).
- The lead is told only "#id (title) finished: it's ready for the owner's check" (`desk/hub/lead/feed.rs:63-67`).
  Neither the Desk block nor `SHOW: #id` includes `it.said` (`desk/hub/lead/item_lines.rs:10-58, 135`).
- The "its last reply" line appears only for items still at work (`desk/hub/stall/stall.rs:78`), never for a to-check
  item.
- In the window, the Activity card shows only "READY TO CHECK", the title and "Check it ›" (`ui/desk/commit.js:153-154`).
  You can read the answer only by opening the item's chat.
- #543 fixed the item getting stuck waiting for code; it never showed the answer.

**Fix it needs**
- Put the holder's last reply, cut to a few lines, into the lead's finished notice (`feed.rs:67`) and into `SHOW: #id`
  for a to-check item.
- Show the first lines of it on the Ready-to-check card (`commit.js:154`).
- Test: the feed line for a finished task item carries its reply.

## 5. An ITEM line vanished with no refusal: PARTLY FIXED

**Refused today:** a Desk-word line that doesn't parse (`unread_lines`, `desk/parse.rs:229`), a bad `#new`, `way:`,
`loop:` or `from:`, and a check already held by another item (`desk/hub/turn/said.rs:111-237`,
`one_cause_said.rs:59`).

**Still silent**, likeliest first:
1. **Same-title reuse.** `item_said` returns the open item with the same kind and title (any state but done) and files
   nothing (`desk/hub/turn/said.rs:33-36`). The lead gets no word, so a second "Fix the deploy" lands on an old one
   sitting in another column.
2. **A terminal lead's earlier message in the same turn.** Only `last_assistant_message` is read
   (`hook/mod.rs:102`, `hub/events.rs:27-30`); hosted leads read the whole turn (`hub/hosted.rs:558`).
3. **Written in a form the reader skips.** A line inside a code fence or `>` quote (`parse.rs:287-296`), in inline
   backticks, as a `##` heading, as lower-case `Item:`, or a body starting with `<` (`parse.rs:308`). The chat also
   hides a backticked line (`ui/core/md.js:284`, `ui/desk/lead_lines.js:25`), so the lead sees nothing either.
4. A lead turn that ended on an API error is never read (`hub/hosted.rs:543-548`).

There is no cap on open items in the code ("cap 2 open" is only in the routing docs), and no words check on ITEM.

**Fix it needs**
- When `item_said` reuses an item, answer "ITEM: <title> is #<id> already (<state>); nothing new filed".
- Have `unread_lines` strip backticks and `#` and match the word in any case, and refuse rather than hide.
- For terminal leads, read every message of the turn.
- Test: the same ITEM said twice gets the "already" answer.

## 6. Stuck alert fires on healthy 10-minute deploys: BROKEN

**Why**
- `LANDING_STUCK_MS = 15 * 60_000` is a constant (`desk/feed.rs:71`), not one of #1551's limits (`lands_limits.rs`
  holds `STUCK` for sessions only).
- `landing_stuck` looks only at elapsed time (`desk/hub/lead/feed.rs:106-119`), never at whether the step is still
  running, though `now_line` already knows it is.
- The clock starts too early:
  - On the direct path, the after-landing steps run under step "checking", timed from when the item entered the line
    (`landing/land_check.rs:37`, `landing/trees.rs:537, 823-845`). That is line wait + check + land + deploy.
  - On the batch path, one `at` covers all the steps (`steps_queue.rs:132`).
  - So a 10-minute deploy easily passes 15.
- Each step is also killed at a fixed 15 minutes (`STEP_CAP`, `desk/lands.rs:311`; `TOTAL_CAP` 30, `:315`). Neither is
  a setting.

**Fix it needs**
- In `landing_stuck`, say nothing while the item has a live step.
- Reset `f.at` when checking starts, when the item lands, and when each step starts.
- Move `LANDING_STUCK_MS`, `STEP_CAP` and `TOTAL_CAP` into the Desk limits you can change (`lands_limits::ALL`).
- Test: an item with a live step, 20 minutes on, gives no stuck line.

## 7. Landing check shares the build folder with working sessions: PARTLY (cause given is wrong, timeout real)

**Why**
- The check runs in a fresh detached copy, `<cue>/checks/<pid>-<n>` (`landing/tree_files.rs:197-223`), removed after.
- **For another project (like that Desk's):** a shared build folder is linked only when the project is Cue itself
  (`builds_this_cue`, `tree_files.rs:210`), and Cue never sets `CARGO_TARGET_DIR`. So the check does *not* share the
  sessions' folder. Instead it builds cold every time, which can run into the 15-minute step cap (`lands.rs:311`).
  That is the likely cause of #227 timing out twice.
  - The one exception: steps run under `$SHELL -lc` (`lands.rs:410-411`), so a `CARGO_TARGET_DIR` (or similar)
    exported in the shell profile would make every build share one folder.
- **For Cue's own repo:** sessions have their own `desk-targets/<name>` since #1352 (`tree_files.rs:258-266`). Checks
  share `desk-target` only with other checks, the installer build and the inventory (`install.rs:47-49`,
  `inventory.rs:28, 72`).

**Fix it needs**
- Keep one warm check folder per project and reuse it, instead of a fresh copy each time. For Cargo projects, point
  `CARGO_TARGET_DIR` at a check-only folder.
- Make `STEP_CAP`/`TOTAL_CAP` settings (same change as #6).
- Ask that Desk's lead whether its shell profile sets a shared build folder.

**Done in #1585:** each project keeps one check folder that Cue reuses (`landing/warm_check.rs`), and Cargo projects
build into a check-only CARGO_TARGET_DIR. Both limits are now settings. The shared-folder question is **closed**: that
Desk's lead checked, and no shell profile on its Macs sets CARGO_TARGET_DIR or any other build folder. The timeouts
came from cold builds, not a shared folder.

---

## Order to fix
1. **#1 + #6 together.** They touch the same code: the after-landing step clock, its caps and the per-item rerun line.
   This is what left that Desk's item stuck.
2. **#2.** Main splitting from GitHub needs hand repair every time.
3. **#3 and #5.** Silent refusals and drops toward the lead.
4. **#4.** The answer on the Ready-to-check card and in the lead's notice.
5. **#7.** A warm check folder, after the caps are settings.

---

## Verified (#1595, 2026-12-10, main at 9c46f7ac50d)

Each bug was tried again the way it first failed, in Cue's headless test World (a private hub, temp folders, a bare
temp repo standing in for GitHub). No live data and no real origin were touched. 97 Desk tests passed, 0 failed
(`cargo test --lib -- desk_run_again:: desk_feed:: desk_main_same:: desk_pr:: desk_note_at_prompt:: desk_item_lines::
desk_answer_shown:: desk_lands:: desk_steps_queue:: lands_tests`), plus the card's screen test
(`tests/ui/specs/desk-check-line.spec.mjs`, 7 of 7).

| # | Verdict | How it was tried |
|---|---------|------------------|
| 1 | **Fixed** (#1580) | Item landed, its steps waiting in a batch. Tried with a lost retry, then with a run marked going and none going: one tick runs it. `RUN AGAIN: #id` and `INSTALL: #id` run it now (from where it stopped, if a step failed), and say so when a run is already going. ROUTE's refusal names "its steps after landing". `CLOSE` clears an item whose run was lost. (`desk_run_again.rs`, 6 tests) |
| 2 | **Fixed** (#1581) | The bare origin already has the item's work as a merge commit. Landing leaves main here equal to origin's main, with no squash beside it. A merged PR also comes onto main when main's own commits are already on origin. When it can't, the lead is told once after a few tries and the Desk block says so. (`desk_main_same.rs`, 3 tests; `desk_pr.rs`) |
| 3 | **Fixed** (#1582) | A holder waits on a Bash permission prompt. The lead's NOTE is held, not failed, and arrives once, after the prompt is answered and its turn ends. A note that didn't go can be sent again. The holder's open ask stays open until the note arrives. The lead's ANSWER allows the prompt only when it quotes your yes. The stuck notice now suggests `ASK … Allow / Deny`. (`desk_note_at_prompt.rs`, 6 tests) |
| 4 | **Fixed** (#1584) | A task item's holder says DONE with a six-line reply. The lead's finished notice and `SHOW: #id` both carry its first lines. The Ready to check card in Activity shows them under the title. A bug item with code to land doesn't repeat its reply. (`desk_answer_shown.rs`, 2 tests; screen test above) |
| 5 | **Fixed for what was asked**, two old cases left (#1583) | The same ITEM said twice, in a later reply or in the same one, is answered "ITEM: <title> is #<id> already (<state>); nothing new filed". ITEM in backticks, under `##`, or as lower-case `Item:` is refused with "Couldn't read this line". Plain prose like "Note: …" is not refused. A terminal lead's ITEM in an earlier message of its turn is filed. (`desk_item_lines.rs`, 5 tests) |
| 6 | **Fixed** (#1580) | An item at "checking" with a step running 20 minutes: no stuck alert. After the last step ends, 14 minutes: still none. At 16 minutes it is raised once. The stuck time and both step caps are now Desk limits in Settings (`lands_limits.rs`: Finishing stuck after, One step may run, All its steps may run). (`desk_feed.rs`) |
| 7 | **Fixed** (#1585) | After a landing check, one check copy is kept per project, the warm one, and it is reused by the next check. The lead's block says where checks build. (`desk_lands.rs` `a_check_of_your_own_sees_main_moved_since_the_item_started`) |

**Gaps still open** (none blocks the seven as reported):
- #5: an ITEM line inside a code block or a `>` quote is still passed over without a word, on purpose
  (`src-tauri/src/desk/parse.rs:315-324`). A lead quoting a line as an example shouldn't file it.
- #5: a hosted lead turn that ends on an API error is still never read (`hub/hosted.rs`, as in the report). Not
  re-tried here.
- #7: the warm folder's reuse across *two* checks is shown only by the one copy kept after the first. No test runs a
  second check and times it.
