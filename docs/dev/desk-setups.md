# The ways developers set up a Desk, and whether each works

Each row is a kind of Desk, taken from New Desk to its last item closed by a test that runs from now on (#2100). The
tests are `src-tauri/src/testing/tests/desk_setups/`; the names below leave off `desk_setups::`. Run one kind with
`cd src-tauri && cargo test --lib -- desk_setups::folders::`, or one row by its name.

**Works** means its test passes. **Broke** names the bug (none today); its failing test is in
docs/reviews/desk-setups-bugs.md until the fix takes it into the suite. **Couldn't test** says why.

## The day each Desk goes through (`day.rs`)

Made in New Desk; three items added and routed, two of them on the same file and one waiting on another; a question
asked and answered; a check that fails and is fixed; the first lands; Cue restarts; the second clashes and takes the
first one's work in; the first is sent back, lands again and looks right; the one that waited starts by itself; its
session dies and is started again, stops without a word, then hands off; a step after landing fails and is run again;
the lead asks you something; a setting changes midday; Away on and off; the disk fills and gets room; everything is
closed and no copy is left behind (on another machine the copies go later, when the next item there is made: not checked
here).

After every step `Day::look` reads the Desk as the window is given it, and fails when an item sits anywhere without a
reason you can read, a question is open twice, a session is sent the same words twice, work is gone from where it was
made before it's on the line, something that landed is undone by a later one, or the line holds anything but what
landed. "Whole day" below is this day; the other rows follow what is special to that kind.

## How finished work gets in

| Desk | Result | Test |
| --- | --- | --- |
| Alone, straight onto main, no checks, no steps after | works, whole day | `alone::alone_on_main_with_no_pull_requests` |
| Alone, with a check and a deploy after landing | works, whole day | `alone::with_a_check_and_a_deploy_after_landing` |
| Alone, its check and its deploy set by telling the lead | works, whole day | `alone::with_a_check_and_a_deploy_set_by_telling_the_lead` |
| Alone on one Mac whose disk is full | works, in every whole day (new sessions started anyway until #2117) | `day::low_disk`, in each |
| A team by pull request, a person merges | works, whole day | `pull_requests::a_team_by_pull_request_a_person_merges` |
| Pull requests merged when their checks pass, with a check and a deploy here | works, whole day | `pull_requests::merged_when_checks_pass_with_a_check_and_a_deploy_here` |
| The same, turned on by chat while a pull request is in review | works: the one in review merges too (it stayed unmerged until #2110) | `pull_requests::merging_green_ones_asked_by_chat_while_one_is_in_review` |
| GitHub's merge queue | works, whole day (a restart lost an item's folder: fixed with this) | `pull_requests::through_githubs_merge_queue`, `cue_restarted_while_in_the_merge_queue`, `dropped_from_the_queue_…` |
| Onto another branch, by pull request | works, whole day, both ways of merging | `pull_requests::onto_a_branch_by_pull_request`, `onto_a_branch_merged_when_checks_pass` |
| Onto another branch, landed by Cue | works, whole day, with and without a remote | `pull_requests::cue_lands_onto_a_branch_with_no_remote`, `cue_lands_onto_a_branch_and_pushes_right_after` |
| On main, sent to GitHub right after | works, whole day | `pull_requests::cue_lands_on_main_and_pushes_right_after` |
| A pull request closed without merging; a check that fails on GitHub; a clash there; a push that's refused; someone else's commits in between; a restart while in review | works | the other tests of `pull_requests` |
| Steps after landing one by one, and together in a batch | works, one failing and run again | `projects::steps_after_landing_one_by_one`, `steps_after_landing_together_in_a_batch` |

## Where the project is, and where items work

| Desk | Result | Test |
| --- | --- | --- |
| No remote at all, set to send to GitHub | works, whole day | `folders::no_remote_and_sending_to_github_right_away` |
| A new empty folder that becomes a repository | works | `folders::a_new_empty_folder_that_becomes_a_repository` |
| A repository with no commit yet | works | `folders::a_repository_with_no_commit_yet` |
| A folder that isn't a repository | works, whole day | `folders::a_folder_that_isnt_a_repository` |
| A folder inside a repository; a main line called master | works, whole day | `folders::a_desk_on_a_folder_inside_a_repository`, `a_main_line_called_master` |
| A Desk made for the wrong folder, moved by telling the lead | works | `folders::a_desk_moved_to_the_right_folder_by_telling_the_lead` |
| You commit it yourself | works, whole day | `folders::a_repository_where_you_commit` |
| Everyone in the shared folder, Cue commits | works, whole day | `folders::everyone_in_the_shared_folder_and_cue_commits` |
| The same with a check and a deploy | works, whole day (its check never ran until #2114) | `folders::everyone_in_the_shared_folder_with_a_check_and_a_deploy` |
| Each item on a branch in the project's folder | works, whole day | `folders::each_item_on_a_branch_in_the_projects_folder`, `an_item_sent_back_while_another_has_the_folder_waits_its_turn` |
| Your own changes there, not committed | works: kept, and an item on the same lines waits and names the file | `folders::your_own_changes_…` |
| The next item improves a line a finished one changed (any Desk) | works: the finished one stays where you check it (it was opened again until #2111) | `folders::a_line_changed_again_by_the_next_item_isnt_taken_out`, and every whole day |
| Two Desks on one repository | works, a day of its own | `two_desks::two_desks_on_one_repository_a_whole_day` |

## What the project is made of

| Desk | Result | Test |
| --- | --- | --- |
| Python, Rust, Go, Swift or Xcode | works, whole day | `projects::a_python_project`, `a_rust_project`, `a_go_project`, `a_swift_project` |
| Web | works, whole day; a check that needs its packages finds them (nothing landed until #2113) | `projects::a_web_project`, `a_web_projects_check_finds_its_node_modules` |
| Several projects in one repository | works | `projects::several_projects_in_one_repository`, `two_packages_at_once_and_the_check_of_one` |
| A very large repository (20,000 files) | works, whole day | `projects::a_very_large_repository` |
| Slow checks, and one that hangs | works: the others wait saying so, or land past it | `projects::two_items_behind_a_check_that_takes_long`, `a_check_past_its_limit_with_two_items_behind_it`, `the_step_limits_you_set_are_kept_and_shown` |

## Who runs it, and where

| Desk | Result | Test |
| --- | --- | --- |
| Claude Code, Codex or Pi all round | works, whole day each | `agents::claude_lead_and_claude_sessions_a_whole_day` and the same for `codex`, `pi` |
| A Claude Code lead with sessions on all three | works, whole day | `agents::a_claude_lead_with_an_item_each_on_claude_codex_and_pi_a_whole_day` |
| The other six mixes of lead and sessions | works, a shorter day | `agents::a_codex_lead_with_pi_sessions` and so on |
| Sessions on another machine | works, whole day, and a day with the machine going away, coming back and filling up. **Real machine:** whole day | `machines::sessions_on_box_…`; real: `a_whole_day_with_the_sessions_there`, `whole_day::a_whole_day_with_a_session_on_the_machine` |
| The lead on another machine | works, both days. **Real machine:** whole day | `machines::the_lead_on_box_…`; real: `a_whole_day_with_the_lead_there` |
| The lead and the sessions on another machine | works, both days. **Real machine:** the day it goes away and fills up | `machines::the_lead_and_sessions_on_box_…`; real: `the_lead_and_sessions_there_and_it_goes_away_and_fills_up` |
| This Mac and another machine both ticked | works, both days. **Real machine:** the day it goes away and fills up | `machines::this_mac_and_box_both_ticked_…`; real: `this_mac_and_it_both_ticked_and_it_goes_away_and_fills_up` |
| The folder itself on another machine | works, both days (nothing started there until #2116). **Real machine:** both days | `machines::a_folder_on_box_…`, `start_there::…`; real: `a_whole_day_with_the_folder_there`, `the_folder_there_and_it_goes_away_and_fills_up` |
| The machine goes the moment a session there says DONE, and Cue restarts before it's back | works: it waits saying so, and lands by itself. **Real machine** | real: `it_goes_away_right_after_a_done` |
| Cue restarts while the machine is away, once or twice, a session there still at work | works: its item says the machine doesn't answer, and what the session said meanwhile is heard once it's back, hours later too (never, until #2122). **Real machine** | `machines::cue_restarted_twice_while_box_is_away_…`, `cue_restarted_while_box_is_away_with_the_folder_and_its_lead_there`, and every day box goes away; real: `cue_restarted_while_it_is_away`, and the three days it goes away. Sessions on no Desk: `machine_away_at_start` |
| The lead moved by telling it, on a Desk begun with its lead on the other machine | works, both ways. **Real machine** | `machines::the_lead_moved_here_and_back_to_box_by_telling_it`; real: `the_lead_moved_here_and_back_there` |
| The lead moved by telling it to a machine it never ran on | works : you're asked once to trust the folder there, for Cue and Claude Code both, before it moves (it stayed here and was told it's done, and was asked twice, until #2106). **Real machine** | `machines::the_lead_moved_by_telling_it_to_a_machine_never_used_before`; real: `the_lead_moved_there_for_the_first_time` |
| Where work lands moved to another machine and back by telling the lead | works. **Real machine** | `machines::work_lands_on_box_by_telling_the_lead_and_back_here`; real: `work_lands_there_by_telling_the_lead_and_back_here` |
| An item filed just as the only machine goes away | works: it waits, and starts by itself once it's back (it never did until #2118). Stand-in only: what it turns on is how long Cue takes to notice, which the real days go through as they file an item while it's away | `machines::an_item_filed_just_after_the_only_machine_went_away_starts_once_its_back` |

**Real machine** means the same day on a separate Linux machine too (#2121): a container reached over real ssh, its
sessions started there by Cue's own cue-host, the project on a small disk that really fills, and the network to it cut
while its sessions work on. `desk_setups/real.rs` makes it, `desk_e2e/second_machine.rs` holds the tests ("real:" above,
without `desk_e2e::second_machine::`), and `scripts/test-desk-e2e.sh` runs them, in every full run and release
(docs/dev/desk-e2e.md). The agents there are stand-ins too.

## Every setting with every other (`pairs.rs`)

Each choice of 23 settings is together with each choice of every other in at least one Desk, which takes an item from
New Desk to closed. The Desks are worked out from the settings table in the code, not written by hand: as few as hold
every pair, run in twelve shares, `pairs::pairs_01` to `pairs_12`. A pair counts only on a Desk where nothing else
switches one of the two off.

The settings: where an item works, how it lands, its check, steps after landing, when those run, when you check, sending
to GitHub, tests, what the next one waits for, the three crew settings, the line it lands on, a remote or none, items at
once, a second way to land, Ask me before, Away, the lead handing work off, the thirteen limits (as they come, at their
lowest, at their highest), crew numbers, and which agent leads.

Left out, because they can't go together (Settings refuses each, which `pairs::what_cant_go_together_settings_refuses`
checks where it has a say):

| Choice | Can't go with | Why |
| --- | --- | --- |
| I commit it | its own copy, a branch, another line than main, before it lands | it works only in the shared folder |
| A pull request, or GitHub's merge queue | the shared folder, no remote | it needs a branch to send and somewhere to send it |
| Merge | the shared folder | it needs a copy or a branch |
| Another line than main | a branch, the shared folder | each item needs its own copy |
| Before it lands | a branch, the shared folder | each item needs its own copy (#2109) |

"I commit it" with a check is among the pairs, and the check doesn't run: nothing lands, so there is nothing to check
before it does. Steps after landing don't run there either.

Tested elsewhere instead: installing only what passed the full run (Cue's own source alone, `desk_install_passed.rs`);
which machine, in the rows above; the model a session starts on and the words never committed, each with tests of its
own.

**A setting, or a choice of one, added later fails `pairs::every_setting_and_choice_has_a_column` until it has a column
and its story there.** So does a new rule of Away or a new kind in Ask me before.

## What was covered already, and isn't written again

- One item from DONE to closed on each way to land, Cue's own source too: `desk_combos.rs` (docs/dev/desk-settings.md).
- What Cue asks GitHub and how it reads each answer: `desk_pr*.rs`. What you check before it lands: `desk_check_first.rs`,
  `desk_try_where.rs`.
- Routing, the queue, copies, sending back, questions, hand-offs and the lead's lines, each rule by itself:
  `desk_spec_*.rs` (docs/desk-test-gaps.md). What each state lets you do: docs/desk-state-limits.md.
- Settings changed by telling the lead, each by itself: `desk_lands.rs`, `desk_lead.rs`, `desk_place_said.rs`.
- A machine's disk, health and link: `desk_disk.rs`, `desk_health.rs`, `desk_remote*.rs`, and the Docker cases in
  `desk_e2e/`.

## What a stand-in can't show

- **The agents.** Every session is a stand-in told what to say; a hand-off's note is said to be written, not written.
  Whether Claude Code, Codex and Pi write the lead's lines as asked, and settle a clash as told, only a real run shows.
- **GitHub.** Clashes and merges are real git on a local repository; the wording of GitHub's refusals, its delay after a
  push and the groups its queue tests are not.
- **The project's tools.** No real npm, pytest, cargo, go or xcodebuild runs: checks are small shell steps, and what a
  build leaves behind is written by the rig.
- **The other machine**, in `machines.rs`, runs on this Mac behind a stand-in connection; away, its sessions aren't
  handed back until it answers (#2122). The rows marked **Real machine** run on one too.
- **The window.** What you see is read from what the window is given, not from the drawn page; `tests/ui/specs/desk-*`
  draw it, from scenarios of their own.

## Not covered

Another machine that restarts, its sessions ended with it, in the middle of a whole day; one whose disk has no room left
at all. Forks; GitHub's sign-in lost or its limits reached; repositories that take only merge commits or rebases; git LFS and
submodules; two people's Cues on one repository; a Windows or Linux Cue.

## When it runs

The days take about ten seconds each on a quiet Mac, so a card runs only the three in `alone` and the checks of the pairs'
list, with every landing change (`tests/card-tests.map`, set `land`). The rest are ordinary Rust tests in the full run
on main, dealt out over several programs at once (`scripts/rust-tests.sh`).

These days each go one way, planned. A longer one, everything mixed by chance and held to rules that must always be true,
is [long-day.md](long-day.md) (#2128); its short run is in `desk_setups` too.
