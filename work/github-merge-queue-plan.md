# Plan: items land through GitHub pull requests and the merge queue

Written 2026-12-08 for #1537. A plan only: no code changed. Written after reading how landing works today
(`src-tauri/src/desk/hub/landing/`, mainly `trees.rs`, `tree_files.rs`, `pr.rs`, `push_check.rs`, `push_main.rs`,
`remote_item.rs`, `finish.rs`; the settings in `desk/lands.rs`; `docs/dev/desk-settings.md`,
`docs/flexible-landing.md`, `docs/reviews/ubuntu-runner-check.md`) and looking at the repository on GitHub.

## Key takeaways

1. **Do it, but not as one switch.** About half exists already (a Desk can land by pull request). The rest is four
   separate pieces of Cue work, then the GitHub settings.
2. **First check GitHub will give this repository a merge queue.** It's offered to organizations; the account is a
   personal one. Ten minutes on GitHub settles it, and the answer may mean moving the repository.
3. **Everything becomes public the moment an item finishes.** Today a private word can still be removed before a
   push. After this it can't. The private-words check is the only guard, and today it doesn't read a pull
   request's text.
4. **Each item gets slower, the whole gets safer.** Minutes today; at least one full test run after. With about 40
   items a day the queue must test several at once and the tests must be short and steady.
5. **The admin rule goes on last.** The minute it's on, every direct push to main is refused: a Desk not yet
   switched, the release script, and any rewrite of history.
6. **It frees Desks on other machines.** No landing machine, no second copy here, no one-at-a-time line, no
   reconciling two mains. Most of today's landing rules only guard one folder on this Mac.
7. **The Mac is still where Cue runs.** What stops needing it is testing and deploying.
8. **Cue's own Desk goes last.** It has no test run on GitHub and its tests don't build on Linux yet. Start with
   an ordinary project.

## The ask

- Each item starts from GitHub's main (or a branch there), not this Mac's.
- A finished item's branch is pushed, a pull request opened, and it joins GitHub's merge queue, instead of landing
  on the Mac.
- The item is done when its pull request merges.
- The VM deploys whenever GitHub's main moves, so the Mac isn't needed for that.
- One main, every change tested before it lands, and the items that reconcile two mains go away.

## Verdict: change first

The direction is right, and about half of it is already built: a Desk can already land by pull request
(`how = "pr"`, `pr.rs`). But it can't be switched on as asked. Six things have to change first, in this order of
weight. Each is explained further down.

1. **The merge queue may not be available for this repository.** GitHub offers it for repositories owned by an
   organization. `spacegrowth` is a personal account (GitHub's API says `type: User`). Check this before anything
   else is built: Settings → Rules → New ruleset → "Require merge queue" either is there or isn't. If it isn't,
   the choices are: move the repository to an organization, or use "auto-merge + require branches to be up to
   date" (works, but each change waits for a fresh test run after every other merge, so it is slow past a few
   items an hour). My knowledge of GitHub's rule here could be out of date; the settings screen is the truth.
2. **Cue should push and open the pull request, not the session.** The ask says "have the session push its
   branch". Today Cue does it, and that should stay (see "Who pushes").
3. **A pull request's body isn't checked for private words today.** It carries the item's "Done when" text, which
   nothing reads before it goes public (`pr.rs` line 74). On a public repository this is a leak waiting to happen.
4. **Nothing handles a pull request the queue throws out.** Cue reads only "merged" or "closed" (`pr.rs`
   `desk_pr_look`). A pull request whose tests fail stays open, so the item would sit "In review" for ever.
5. **Pull-request landing doesn't work for items on another machine.** `remote_item.rs` `remote_branch_by` returns
   nothing for a pull-request Desk, so an item on the VM gets no branch and its DONE lands nothing. "The Mac isn't
   needed" fails here first.
6. **Cue's own repository can't go first.** It has no test run on GitHub at all (its only workflow publishes the
   website), main has no protection rule, and its tests don't build on Linux yet. Start with an ordinary project;
   Cue's own Desk is a later, separate step.

None of these is a reason not to do it. They are the order to do it in.

## What I found on GitHub today (Cue's own repository)

- Workflows: one, "Deploy the website to GitHub Pages". No test workflow. Nothing deploys to a VM.
- Main: no branch protection, no rulesets.
- This Mac's main and GitHub's main are the same commit right now (the Desk pushes after landings).
- About 280 landings on main in the last 7 days: roughly 40 a day.

So for this repository all four GitHub-side settings are new work, not small switches. If the four settings are
meant for another project that already has a test run and a deploy, the Cue changes below are the same; only the
"Cue's own Desk" section doesn't apply.

## How landing works today, in short

- **Own copy.** As an item starts, Cue makes a git worktree for it, cut from the tip of this Mac's main
  (`tree_files.rs` `prepare`: `rev(repo, main)`, the local branch). Three copies per repository at most.
- **Landing line.** At DONE the item waits its turn. One at a time: its work is squashed into one commit on top of
  this Mac's main, checked for private words, checked (the Desk's steps, run on main plus the item), and the
  Mac's main is moved to it. Other sessions' unsaved edits in the main folder are kept (`land_keep.rs`).
- **After-steps.** Once on main, the Desk's steps run on the Mac (each landing or in a batch), then a push to
  GitHub if the Desk says so. A full run of every test follows; a failure shuts main until it is mended
  (`main_closed.rs`).
- **Installs on this Mac.** For Cue's own source, the after-steps are build, install and restart of the running
  app, from the newest commit a full run passed (`install_pick.rs`).
- **By pull request (exists, little used).** The item still goes through the landing line and its check. Then, in
  place of moving main, Cue force-pushes the squash as `desk/<id>` and runs `gh pr create`. It looks at the pull
  request once a minute. Merged: Cue fetches, fast-forwards the Mac's main folder, then runs the after-steps on the
  Mac. Closed: back to its session. Nobody merges it for you; there is no queue step.

## The four Cue changes

I'd add this as a new choice under "How does it get onto main?": **"GitHub's merge queue"**, next to "A pull
request". "A pull request" keeps meaning "someone reviews and merges it". The new choice needs its own column in
the combinations table (`docs/dev/desk-settings.md`: a setting isn't done until it has one).

### 1. Start from GitHub's main

- `prepare` fetches the remote's main first and cuts the copy from `refs/remotes/<remote>/main`, not the local
  branch. The code for "as its remote has it" already exists for a Desk that lands on another branch
  (`item_branch.rs` `line_start`, #1222); main gets the same treatment.
- "Or a branch": the Desk's existing "Which branch does finished work go on?" setting (#1190) already cuts from a
  branch. Today that setting refuses to combine with pull requests (`lands.rs` line 734). That refusal goes, so a
  Desk can open its pull requests against a branch other than main.
- The landing squash (`trees.rs` `land_tries`) must also sit on the fetched remote main, not the local one, or a
  pull request would carry whatever the Mac's main has that GitHub doesn't.
- If the fetch fails (offline, GitHub down), the item waits and says why. It must not quietly start from stale
  work.
- Items on another machine: the older instruction (`remote_item.rs` `remote_line`: "fetch main from the remote and
  make your branch from it") is already there and is the right one for this mode.

### 2. Push, pull request, join the queue

**Who pushes.** Keep it Cue, not the session. Reasons, all from the code:

- The private-words check (`push_check.rs`) runs in one place, before anything leaves. A session pushing by itself
  goes around it. On a public repository nothing pushed can be truly taken back: GitHub keeps a pull request's
  commits even after a force-push or a close.
- Sessions are told "don't merge or push" and the guard stops them; `gh pr merge` from a session counts as a push
  to main and asks you every time (`one_way.rs` line 406). Cue doing it needs no ask per item.
- Cue squashes to one commit and writes the title from the item. Sessions would each do it their own way.

What changes in `desk_open_pr`:

- After `gh pr create`, run `gh pr merge <link> --auto`. On a branch with a merge queue this means "join the queue
  as soon as the pull request's own checks pass"; no merge method is given, the queue sets it.
- Check the title, the body and the branch name for private words and your own names before `gh pr create`
  (today only commits are read). Simplest: the body is just "Desk item #N", with no "Done when".
- Skip the landing line's serial check for this mode. GitHub tests each change on top of main; running the Desk's
  check locally first, one item at a time, doubles the wait. Keep the cheap local ones: the private-words check
  always, and the quick code check before the line (`code_first.rs`) so obvious failures never reach GitHub.
- A way that checks first (#1483, your Looks right before it lands) fits as it is: the pull request opens after
  your yes.

### 3. Done when it merges

- `desk_pr_look` asks for more than `state`: the checks' results, whether it's in the queue and where, whether it
  clashes with main. The item's row says which: "Testing on GitHub", "In the merge queue, 2nd", "Merged".
  (The queue position needs `gh api graphql`; check which fields `gh pr view --json` offers when building.)
- **Tests failed, or the queue dropped it:** back to its session with the failing check's name and the failed
  part of its log (`gh run view --log-failed`). It fixes in its copy, says DONE, Cue force-pushes the same branch
  and it rejoins. This path is the most important new code: without it items hang.
- **Clashes with main:** back to its session, as a landing clash is today.
- **Merged:** the item is landed at once. Today it also waits until the Mac's main folder could be fast-forwarded
  (`bring_onto_main`), and asks you after 30 minutes if it couldn't. In this mode updating the Mac's folder is a
  courtesy, tried in the background, never a wait.
- **The copy.** Today a copy is held until landing, and landing takes minutes. In a queue it could be an hour, and
  three copies per repository would choke the Desk. Let the copy go once the pull request is queued (the work is
  on the pushed branch); make it again from that branch if the item comes back (`prepare` already starts from a
  branch that has unlanded work, #448).
- "To check" stays: after the merge the item goes to you to check, as now.

### 4. Deploy when GitHub's main moves

- For a Desk in this mode, Cue runs no after-steps on the Mac. Today a merged pull request still runs them
  (`finish_after`). Settings must say so plainly ("After it merges, GitHub deploys it; nothing runs on this Mac"),
  the same way `lands_kept.rs` already says when a saved choice can't run.
- Worth having: the item says when the deploy for its merge finished (`gh run list --commit <sha>`), and goes to
  check then, not at the merge. Otherwise you'd check a VM that doesn't have the change yet. Can come after the
  first version.

## The four GitHub-side settings

1. **The test run starts for the merge queue.** The workflow needs `on: merge_group` as well as `pull_request`.
   Both, not one: a required check must report on the pull request before it can enter the queue, and again on
   the queue's own trial commit. Two traps:
   - A required check behind a `paths:` filter never reports when the filter skips it, and the pull request waits
     for ever. Filter inside the job (a step that exits early), so the check always reports.
   - Docs-only changes (plans like this one) go through the same queue. Give them a fast path inside the job.
2. **The merge queue turned on.** A ruleset on main: require a pull request, require the test check, require the
   merge queue. See verdict point 1: confirm the account can have one. Set the queue to build several entries at
   once and to merge in groups, or 40 items a day won't fit (see "Speed").
3. **Admin gets past the test rule only by pull request.** In the ruleset's bypass list: Repository admin, "For
   pull requests only". Effects to know:
   - Every direct push to main is refused from then on. Any Desk still set to "push after landing" for that
     repository breaks the same minute. So this is switched on last, after the Desk is on the new mode.
   - `scripts/release-next.sh` commits the version bump and runs `git push` on main. It needs to go by pull
     request too, or the release stops there.
   - Rewriting main's history (done several times to remove private words) is no longer possible without turning
     the rule off. The check before the push becomes the only guard.
4. **The deploy takes GitHub's main.** A workflow on `push` to main, or the VM asking GitHub itself. Two ways:
   - A runner on the VM. Careful on a public repository: anyone can open a pull request from a fork, and a
     workflow there could run on your VM. The deploy job must be the only thing that runs on that runner, only on
     `push` to main, and Actions set to need approval for every outside contributor.
   - Safer: the VM asks GitHub every minute whether main moved and deploys when it did. Nothing on GitHub can
     reach the VM, and no secret sits on GitHub.
   Logs of a public repository's workflows are public. A runner on your own machine prints its paths and host
   name in them.

## Desk features this replaces

For a Desk in the new mode:

| Today | After |
| --- | --- |
| Own copy, cut from the Mac's main | Own copy stays, cut from GitHub's main, let go once queued |
| Landing line: one at a time, squash, check, move the Mac's main | Squash and private-words check only; GitHub's queue does the ordering and the testing |
| Main kept shut while it's red (`main_closed.rs`) | Not needed: a change that fails never reaches main |
| Full run of every test after landing (`full_run.rs`) | GitHub's run before landing |
| After-steps on the Mac, each landing or in a batch (`steps_queue.rs`) | None on the Mac; GitHub deploys |
| Push main to GitHub, "Update from GitHub, then upload N landings?" (`push_main.rs`) | Gone: nothing is ever on the Mac's main first. The merge items go with it |
| Keeping others' unsaved edits while main moves (`land_keep.rs`, `clear_land.rs`) | Not needed for landing; the Mac's main folder is only a mirror |
| Installs on this Mac (Cue's own Desk only) | Unchanged until Cue's own Desk moves; see below |

All of that code stays for Desks that land on the Mac. Nothing is deleted in this plan.

## What breaks, and what gets worse

- **No GitHub, no landing.** Today landing works offline. In this mode a GitHub outage or an expired `gh` sign-in
  stops every item. They wait and say why; nothing is lost.
- **Slower per item.** Today: minutes. With a queue: one full test run at least. Chains of items (`after:`) slow
  down the most, since the next can't start from the first's work until it merges.
- **Everything pushed is public at once.** Today work sits on the Mac until a push, and a private word found late
  can still be removed. With a pull request per item, the moment of DONE is the moment it's public.
- **Items with no code** (plans, notes) work in the session's own folder today with no copy
  (`unlanded.rs` `rules_out_code`). With a protected main they need a copy and a pull request like any other, or
  their files can never land.
- **Undo.** Today Undo takes back the last landing. After a merge it has to be a new pull request that reverts.
- **The Mac is still needed for Cue itself.** Cue routes the items, pushes and watches the pull requests. What no
  longer needs the Mac is testing and deploying: a queued item merges and deploys with the Mac asleep, and Cue
  marks it done when it wakes.

## Does this free up Desks on other machines? Yes. Why is it rigid today?

Short answer: yes, a lot. Most of today's landing rules don't protect the code. They protect **one folder on one
Mac**: the main checkout, which is at once the truth, the place every item lands, the folder sessions edit, and the
source the running app is built from. Once the truth is GitHub's main, that folder is nothing special, and most of
the rules around it have nothing left to guard.

### What it frees for a Desk on another machine

- **No landing machine.** Today every Desk has exactly one ("Lands on", `lands_on.rs`). An item worked on another
  machine is pushed from there, fetched to the landing machine, put in a second copy there, and landed again from
  that copy (`remote_item.rs`, steps 4 and 5). Before it even starts, Cue sends the landing machine's main to the
  other machine over its own link. Through GitHub, each machine fetches main itself and its branch goes straight
  to a pull request. No machine waits on another, and none has to be awake for another's item to land.
- **Several Desks on one repository.** Two Desks on two machines today mean two mains that drift until someone
  reconciles them (the merge items). Through GitHub any number of Desks, on any machines, land on the same main
  and never talk to each other. The queue is the only meeting point.
- **Copies.** A copy is still how two items share a machine without sharing a folder. What goes is the second copy
  on the landing machine for every item worked elsewhere, and the copy held for the whole landing.
- **The landing line.** One item at a time, because one folder's main is being moved. GitHub's queue orders and
  tests the changes; pushes from different machines can go at the same moment.
- **Installs.** Only Cue's own Desk installs, and only on the Mac that runs the app. No other Desk ever needed it.
  A deploy that follows GitHub's main works the same wherever the item was done.
- **"Push main first?"** Today an item about to start on another machine may stop to ask you to push main, since
  that machine starts from what was last pushed (`push_main.rs`). Gone: nothing is ever ahead of GitHub.

### Rules that only exist because everything lands on this Mac

Each of these was added after a real failure (its item number is in the file), so none was careless. But every one
is a patch on the same choice, and none is needed by a Desk that lands through GitHub:

| Rule | Why it exists | Through GitHub |
| --- | --- | --- |
| One landing at a time (`trees.rs`, the landing claim) | One folder's main is moved | Not needed |
| Keep others' unsaved edits while main moves (`land_keep.rs`, #350), clear leftover edits (`clear_land.rs`, #659) | Sessions edit the folder main lives in | Not needed |
| A commit from an old index is stopped (`stale_index.rs`, #807) | Many sessions share one git index | Not needed |
| A partial commit is built first (`partial_build.rs`, #1254) | Work in the shared folder can't be told apart | Not needed |
| Main shut while red (`main_closed.rs`, #1380), the full run after landing, install only what passed (`install_pick.rs`) | Tests run after landing, not before | Not needed: tested before it lands |
| One landing machine, main sent to the others (`lands_on.rs`, #1020) | The truth is a folder on one machine | Not needed |
| Work from another machine landed again from a copy here (`remote_item.rs`) | Same | Not needed |
| Push offers and rebases (`push_main.rs`), the merge items | Two mains | Not needed |

### Rules still needed, and why

- **The private-words check before anything is pushed.** More important than now: a pull request is public the
  moment it opens. It has to run on whichever machine pushes.
- **One item, one folder; sessions stay in theirs** (`copy_guard.rs`). Two sessions in one folder mix their work
  whatever main is. This is about the machine, not about landing.
- **How many items at once, per machine.** Disk and processor, nothing to do with git.
- **Ask me before** a delete or a release, and a session never merging its own pull request.
- **A clash or a failed test goes back to the session that made it.** Same rule, GitHub finds it instead of the Mac.
- **You check it** (to check, Looks right). Tests passing isn't you saying it's right.
- **A quick local check before DONE.** Not required any more, but cheap, and it keeps obvious failures out of the
  queue.

### Rigid for no good reason

These aren't guarding anything. They're just how the pull-request path happened to be built:

1. **A pull request can't come from another machine** (`remote_item.rs` `remote_branch_by` returns nothing for
   it). Never built. This is the one that makes a Desk elsewhere depend on the Mac.
2. **A pull request can only target main.** A Desk that lands on another branch is refused pull requests
   (`lands.rs` line 734, "Another branch needs Cue to commit the work"). A pull request against another branch is
   ordinary.
3. **A pull request needs "own copy".** "A branch in the project's own folder" has a branch too, and is refused
   (`lands.rs` line 518).
4. **A pull-request item still queues in the serial landing line** and runs the Desk's check there, though it
   never touches the Mac's main.
5. **A merged pull request isn't done until the Mac's main folder has caught up** (`pr.rs` `bring_onto_main`). If
   that folder is on another branch or busy, a finished, merged item waits, then asks you after 30 minutes.
6. **After-steps always run on the landing machine**, even for work that merged on GitHub.

Fixing 1, 4, 5 and 6 is already in the order below (steps 4 and 5). 2 and 3 are small and belong with step 3.

### What stays rigid on purpose

Cue itself still runs in one place and drives the sessions. This plan doesn't change that. It removes the Mac as
the place where code lands, not as the place where the Desk is run.

## Speed

About 40 landings a day here. A queue that tests one entry at a time with a 30-minute run lands 2 an hour: not
enough. The queue's own settings fix it (several entries tested at once, each on top of the ones before it; merged
in groups), but only if the test run is short and steady. A test that fails now and then (there are known ones)
throws out a whole group each time. So: measure the test run on GitHub's machines before turning the rule on, and
mark the flaky tests to run again once before failing.

## Cue's own Desk (later, separately)

- No test workflow exists. The Rust tests don't build on Linux: the database library is still Mac-only in
  `src-tauri/Cargo.toml`, plus the other fixes listed in `docs/reviews/ubuntu-runner-check.md` (6 build fixes, 5
  test fixes). GitHub's Mac machines can run them as they are but are small; the run would be long.
- The add-on can't be built on GitHub (its code isn't in this repository). The "build with the add-on" check
  stays on the Mac, so an item can pass GitHub and still break the local build.
- Installs on this Mac would follow GitHub's main (the tip is tested, so `install_pick.rs`'s "newest commit a full
  run passed" becomes "the tip"). The batch and Install now stay as they are.

## Order

1. **Check the merge queue is available** for the repository's account (ten minutes, on GitHub). Decides whether
   to go on as written.
2. **Make today's pull-request landing safe and complete** (useful by itself, changes nothing for other Desks):
   title, body and branch name checked for private words; failed checks and clashes sent back to the session.
3. **Start from GitHub's main** for pull-request Desks: fetch, cut the copy from the remote's main, squash onto it.
4. **The new choice "GitHub's merge queue"**: join the queue, the row's words, done at merge without waiting on
   the Mac's folder, no after-steps on the Mac, copy let go while queued. Its column and rows in the combinations
   table; tests with the fake `gh` that `testing/tests/desk_pr.rs` already uses.
5. **Items on another machine** in this mode: pushed from there (that code exists), pull request opened from the
   Mac by repository name.
6. **Try it for real** on a throwaway repository with a real merge queue. The fake `gh` can't show how GitHub
   really behaves when the queue drops an entry.
7. **The four GitHub-side settings** on the real project, the admin rule last, and the Desk switched over the
   same hour.
8. Later: the deploy's result shown on the item; then Cue's own Desk.

Steps 2 to 5 are four separate pieces of work, each landable alone and each leaving every other Desk as it is.
