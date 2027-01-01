# Desk settings: the combinations table

Desk settings broke one combination at a time: a new setting worked in the steps its builder remembered and was
silently ignored in the rest (docs/reviews/desk-settings-review.md). The guard is one test that follows a single item
from its holder's DONE to closed, run once per supported combination of settings:

`src-tauri/src/testing/tests/desk_combos.rs` (`cargo test --lib -- desk_combos::`)

Each row is its own test, named after it. The story: DONE in its own copy, its check, its landing as one commit on its
line, its steps after landing, to check, Looks right, closed. On an ordinary project it also checks that nothing of
Cue's own install starts, falls due or shows.

## Columns today

| Column | Values |
| --- | --- |
| Whose source | an ordinary project, Cue's own |
| Where it works | own copy (the only choice in use) |
| How it lands | one commit per item; GitHub's merge queue (#1541: its own rows in `desk_pr_queue.rs`, the `queue_*` tests: an ordinary project on main and on another branch, Cue's own on main, each with a check and steps after landing saved) |
| The line it lands on | main, another branch |
| Check | none, a step of its own |
| Steps after landing | none, each as it lands, a batch, the app's build/install/restart (Cue's own only) |
| Holder commits its work itself | no, yes |
| Sent to GitHub | ask first (no remote: nothing sent), right away, once its steps pass (#1457), against a bare remote |
| When you check | once it's finished, before it lands (#1483: the rows ending `_tried_first`, on main with a check and steps after, on main with none after, on another branch, sent to GitHub once its steps pass, and Cue's own with the app's install) |

**Before it lands (#1483).** An item on a way that checks first is checked in the landing line as any item, then
waits on its own copy for your Looks right instead of landing (finish step "try", `desk/hub/landing/try_first.rs`):
main untouched, no step after run, its copy held but not counted against items at once. Looks right puts it back in
the line approved: brought up to main as it is then, checked again unless that same tree passed, landed, its steps
after run, and done with no second check. Send back takes it to its session on the same copy. A clash with main after
your yes sends it back, and its next wait says "changed since you looked". It's the same wait a pull request item does
in review; on a Desk that lands by pull request it waits first and its pull request opens after your yes, and a push or
pull request that fails then keeps your yes on Run again (its work didn't change). The lead's LOOKS RIGHT on it needs
your word, as on an item to check (#957). `desk_check_first.rs` follows each path.

On another branch its steps after landing run on that branch, and Cue is built from its tip (#1746; #1190 ran none):
the rows say so, and `desk_line.rs` follows a step that fails, the full run and its take-back, and a Desk landing on
another machine. Every row also
checks the words: Settings' "When an item is done" answer and the settings card promise steps or an install only
where they run (#1340). A row that pushes checks its line reached the remote, and on another branch that main never did; on another
branch that branch is what's pushed, never forced (`desk_push_passed.rs` holds the rest: the order against the steps,
a failed step sending nothing, asking first, a remote that moved).

## One answer per item (#1333)

How an item lands is worked out once, as it says DONE (and again on Run again), and saved on it as `landing`
(`src-tauri/src/desk/model/landing.rs`): whose settings, the app's own source or not, where it works, how it lands,
the line it lands on, the machine, its way, its check and steps after landing and when they run, and sending to
GitHub, with the plain words its page shows under "How it lands". `desk/hub/answer.rs` works it out
(`work_out`, safe under the store's lock) and reads it back (`Hub::item_landing`, `item_check`, `item_updates_app`,
`item_onto`, `item_machine`, `item_landing_place`; under the lock `lands_in`, `onto_in`, `machine_in`). A change to the
Desk's settings applies to items that finish afterwards, but for who merges an open pull request (#2110, below). An
item with no answer (it said DONE before answers were kept)
reads the Desk's setting now, as before.

**Every landing step reads it (#1334).** `desk/hub/answer.rs` is the one door from landing to the settings: no file
under `desk/hub/landing/` looks a setting up itself (`lands::lands_of`, `check_of_way`, `onto_of`, `tests_of`,
`config::load`, `machine_pref::of`…) or names the main line (`"main"`, `"master"`); `xtask check` fails the build if one
does, with no exceptions listed (`xtask/src/check/landing.rs`). A step for an item that said DONE reads its answer; a
step before any item has one (making its copy, picking its machine, items at once) or for a whole Desk at once (a
push after an install, the full test run) reads the Desk's setting now through `desk_*` there. The main line's names
live in `lands::MAIN_NAMES`; landing asks the repository which it has (`main_line::main_ref`). The shared "has it
landed?" check (#1329, `unlanded::item_lines`) and the lead's CLOSE (`stall/unstick.rs desk_lines`) look on the
answer's line.

Every row of the table checks the answer (`answer_says`), and `steps_changed_while_it_waits_in_its_batch_…` changes
the setting mid-landing.

## The rule

**A new setting isn't done until it has a column in this table, and each of its choices a row.** A bug of the kind
"works on Cue's Desk, not on others" (or "on main, not on another branch") gets its row here with its fix.

**It needs a column in the pairs too:** `desk_setups/pairs.rs` has every setting's choices together with every other's in
some Desk, and fails until a new one is there. Whole Desks as developers have them, a day each, and which of them work:
docs/dev/desk-setups.md.

The table runs with the related tests: `tests/card-tests.map` puts `desk_combos` in the `land` and `install` sets.

## One set of words (#1335)

Each setting's name, its question in Settings, and each choice's label and help live once, in `PARTS` in
`desk/lands_words.rs` (with `CREW_COMMIT` and `DEPLOY`, the two rows Settings draws from other choices). Settings (`ui/lands.js`
`ldfPart`) keeps no words of its own: it draws every row from the `parts` `desk_view` sends. The lead's `<desk>` block,
its proposed changes ("once it's on main → run my steps: make docs") and the Desk's header use the same labels
(`lands::said`, `choice_said`). The UI harness's fake keeps a copy of the table between markers in
`tests/ui/fakes/settings.js`; `the_ui_harness_fake_names_every_choice_as_the_table_does` fails when it differs (its
message prints the copy to paste), `settings_the_lead_and_the_header_name_every_choice_the_same` when the lead says a
choice differently, and `desk-setting-words.spec.mjs` when the window does. A new setting or choice gets its words
there and nowhere else.

## One runner for what runs after landing (#1337)

Cue's own build, install and restart are after-steps like any (`lands::APP_STEPS`), only the app's own source may have
(`refused_app_steps`, `lands_kept`). They run in the same batch runner every Desk uses,
`desk/hub/landing/steps_queue.rs`:

- **One timer.** `steps_due`: a Desk's batch runs half an hour after its first item waited in it, whether it waits for
  the Desk's own steps (`Finish::steps_wait`) or the app's (`queued` without it). The window's `install_due` and
  `install_at` are read from it.
- **One Install now.** `Hub::desk_batch_now` (the Desk's group, the lead's INSTALL: main, and Install now on one item
  through `desk_install_now`) runs the Desk's batch now: its own steps, then the app's.
- **One tick.** `Hub::steps_tick`, at the end of the finishing tick, starts each Desk's batch that's due. An install
  under way, or (unless you said Install now) a session that ends with Cue mid-turn, holds the app's steps; the tick
  tries again.
- **In order.** With "Together, in a batch" on Cue's own Desk too, its own steps run in the batch first; each item whose
  work isn't in the running app then goes on to the app's steps in the same batch (`batch_own_passed`), the rest to
  check.

The installer (`desk/hub/landing/install.rs`, `install/self_install.rs`, `scripts/self-install.sh`) keeps only what is
special to replacing the running app: build the commit picked (`install_pick.rs`) from a clean copy, put it in place of
the running app, start it, and put the old one back when the new one doesn't start; the tick follows it and sends a
stopped install back. It starts nothing by itself.

## When a saved choice can't run (#1336)

Reading a Desk's setting (`lands::of_in`) puts the default in place of a saved choice that can't run there: one the
folder rules out (an own copy where there's no git repository), a pair that can't go together (Merge in the shared
folder, a pull request in the shared folder, "I commit it" anywhere but the shared folder), your own steps picked with none
saved, or Cue's build, install and restart on a Desk that isn't Cue's own source. `lands::kept_off`
(`desk/lands_kept.rs`) says each in one line: what was saved, what runs instead, and why. Settings shows the lines
over every question (`desk_view`'s `kept`, ui/lands.js `landsKeptHtml`), and the lead's `<desk>` block
reads them as "Not as saved: …". A new quiet replacement in `of_in` gets its reason in `why_not` there. The
combinations table's row `other_main_cues_install_saved_says_it_cant_run_and_lands_without_it` follows such a Desk to
closed; `desk-setting-kept.spec.mjs` checks the window.

## Landing by pull request: what it needs (#1538)

Any Desk on any repository can land by pull request; nothing in it knows which project it is. What it needs, and
doesn't check for you:

- The repository's remote is on GitHub and GitHub's `gh` tool is installed and signed in on the Mac that lands. Other
  hosts aren't supported: the pull request is opened and read through `gh`.
- Before anything is pushed, the pull request's branch name, title and text (the item's "Done when") are checked for
  that project's words never committed and your own names, as its commits are (`landing/pr_checks.rs`).
- While it's in review, a check that failed on GitHub or a clash with the branch it goes into sends the item back to its
  holder; its next DONE pushes the fix to the same open pull request.
- Each item starts from the remote's main (or the Desk's branch for finished work) as the remote has it, fetched as its
  copy is made, and at DONE its work is squashed onto that line fetched again (`landing/pr_line.rs`, #1540): a pull
  request never carries a commit only this Mac has. When the fetch at DONE fails, or the remote hasn't the line, the
  item waits in the landing line saying why. The Mac's own main isn't touched until the pull request is merged.
- A pull request can go onto the Desk's branch for finished work (its base is that branch), and an item can work on a
  branch in the project's own folder ("A branch"): that folder stays on the item's branch while it's in review, and goes
  back to main once the pull request is merged. Only the shared folder rules a pull request out.
- GitHub's merge queue may be offered only to repositories an organization owns, not a personal account's. Only the
  choice below depends on it.

## A pull request merged when its checks pass (#1893)

"How does it get onto main?" → "Pull request, merged when checks pass" (`how` = `pr_auto`; `lands::by_pr` is true for
it, so everything above for a pull request holds: checked here, opened onto the Desk's branch for finished work or
main, landed here once merged, never sent twice). `landing/pr_auto.rs`:

- As it opens, GitHub's auto-merge is turned on (`gh pr merge <link> --auto --squash`, else `--merge`, else
  `--rebase`). Where the repository won't (auto-merge off, or the pull request ready already), Cue merges it at a look
  once gh says `mergeStateStatus` is clean and no check is still running (`--match-head-commit` the commit it pushed);
  with no checks at all it waits two minutes for some to show first.
- A failed check keeps it In review, its row naming the check; nothing merges. A re-run that passes merges it. A clash
  goes back to its holder as for "A pull request".
- Switching between "A pull request" and this one covers pull requests already in review (#2110): who merges an open
  one follows the Desk's setting now (`Hub::pr_how_now` in `desk/hub/answer.rs`; the rest of its saved answer, its way,
  check and steps after landing, stays). Switched on, a green one in review merges at the next look; switched off, Cue
  stops merging them and turns off GitHub's auto-merge it turned on as each opened (`auto_left`, once: `Finish::auto_off`;
  one a person turns on again stays on). A Desk switched to land another way leaves open pull requests as they were
  saved. Each choice's help says it covers those in review, the same words in Settings and the lead's <desk> block; the
  change itself is named as Settings names the choice.
- Tests: `testing/tests/desk_pr_auto.rs` (green, red, already merged onto the Desk's branch),
  `testing/tests/desk_pr_switch.rs` (switched on and off with pull requests in review, after a restart).

## Landing through GitHub's merge queue (#1541)

"How does it get onto main?" → "GitHub's merge queue" (`how` = `merge_queue`; `lands::by_pr` is true for it and for "A
pull request", so everything above holds for it too). For any Desk and any GitHub repository whose line has a merge
queue (`landing/pr_queue.rs`):

- Its pull request joins the queue as it opens (`gh pr merge <link> --auto`, no merge method: the queue sets it). One
  that can't join says why on its row ("Not in GitHub's merge queue · …") and is tried again each minute.
- Its row says where it is: "Testing on GitHub" (it joins once its checks pass), "In GitHub's merge queue · 2nd in line",
  read with `gh api graphql` (`isInMergeQueue`, `mergeQueueEntry.position`, `autoMergeRequest`) at each look.
- Its own copy is let go once the pull request is open (not while its session works in it or its files went on past what
  was sent): it holds none of the Desk's copies while GitHub tests it. Its branch here is moved to the commit it sent; sent
  back, its next copy is cut from that. An item on "A branch" keeps the project's folder as by pull request.
- No check runs in the landing line (GitHub tests it before it merges), and on an ordinary Desk the Desk's check doesn't
  run here at all; Cue's own source keeps its check at DONE (`code_first.rs`). Steps after landing never run here: GitHub
  merges it. Their steps stay saved, and Settings says in a line why they don't run (`lands_kept.rs`); an item's answer
  has none.
- Merged, it's done at once: to check, nothing run or installed here, this Mac's main folder never waited on (brought up
  to the merge when it can be).
- Taken out of the queue while still open (its tests on top of main failed there, or someone took it out): back to its
  holder; its next DONE pushes the fix to the same pull request, which joins again.
- Not built yet: a try on a real repository with a merge queue (the plan's step 6): the fake `gh` can't show how GitHub
  really answers when an entry is dropped.
- The tests use a fake `gh` and a local bare repository (`testing/tests/desk_pr*.rs`). Any try against real GitHub
  uses a throwaway test repository, never a real project's.

## Items on another machine, by pull request or the merge queue (#1542)

An item whose session works on another machine, in a Desk that lands by pull request or through the merge queue
(`landing/remote_pr.rs`):

- Its holder there makes `desk/<id>` from the remote's main, fetched there. Nothing is sent to that machine from this
  Mac first (no `refs/cue/landed/…`), whichever machine the Desk lands on.
- At DONE the steps of any remote item run first (`remote_item.rs`: the machine answers, everything is committed on its
  branch, its own commits are word-checked there). Then its pull request's branch name, title and text are checked;
  its branch is pushed from that machine to the remote it was made from; and its pull request is opened from this Mac
  with `gh … --repo <host>/<owner>/<name>`. That name is read from the address the remote has there, as written
  (`remote.<name>.url`), so this Mac needs no copy of the project. A remote that names no repository (a folder) stops
  the item and says why.
- Nothing is fetched, copied or landed here. Then it's in review like any pull-request item, and through the merge
  queue it joins the queue. A failed check, a clash or the queue dropping it goes back to the session on the machine.
  Its next DONE pushes the fix to the same pull request.
- Merged: with the project's folder on this Mac, as by pull request (brought up to the merge, steps after landing for
  "A pull request"; done at once for the merge queue). With no folder here, done at once.
- While its pull request is open, a quiet machine isn't asked about: the item doesn't need it until it comes back.

## The screen: questions down the side (#1354)

Settings (`ui/lands.js`) is one sheet: six plain questions down the side (Where does work run?, How is it checked?,
How does it land?, What happens after?, When does it stop for you?, Crew), each with its answer in a few words, and the
picked one's choices on the right; Old working folders at the foot of the side. On a phone-wide window the questions
are a list and each opens on its own with ‹ Settings to go back. There are no tabs and no Save: each change saves at once
(`landsAuto`), with Undo; one that sends work off this Mac asks Yes first. A box at the foot tells the lead what to
change; a change saved elsewhere while the sheet is open (`landsOutside`: the lead's, or a yes on its card) opens its
question with what changed lit and Undo (the lead's through `desk_lands_undo`, so the lead is told).
