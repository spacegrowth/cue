# Trying the merge queue for real (#1545)

Step 6 of `work/github-merge-queue-plan.md`, tried 2026-12-09 on Cue's main as of #1542.

**Open question for you: public repo / free organization: your choice.** The real merge queue wasn't reachable
on this account. GitHub gives the queue only to repositories owned by an organization. A private repository on a free
personal account gets no rules on main at all, so it can't have auto-merge either. Trying the real queue needs a free
organization (made by you on github.com) with a public test repository in it. Until then, everything below the
merge itself is tried for real; the merge was done by hand, standing in for the queue.

## Key takeaways

1. **The real queue wasn't reachable, and neither was auto-merge.** GitHub refuses both on this private repository
   ("Upgrade to GitHub Pro or make this repository public"), and turning auto-merge on silently stays off.
2. **One real bug in Cue: with no queue, an item never moves.** Cue asks GitHub to "merge when ready" without saying
   how to merge. That only works where a queue is on. Anywhere else, gh refuses every minute and the item sits in
   review for good, its row showing gh's whole help text.
3. **The rest works against the real GitHub.** An item that passes is done the moment its pull request merges. One
   whose test fails goes back to its session with the check's name. One that clashes goes back with how to settle
   it, whether the clash shows before its pull request opens or after.
4. **What the session is told needs work.** A clash on GitHub's side names no branch ("merge origin/main into ,").
   The failed part of the test's log is missing, because Cue asks for it before GitHub has finished the run. And the
   reason is said twice.

## What was set up

- **Repository:** `spacegrowth/merge-queue-test-throwaway`. Private, its description says it's a throwaway test. Left
  for you to delete. Auto-merge was asked for; GitHub kept it off. Pull requests #2, #4 and #6 are merged; #1, #3 and #5 are
  closed (#1 was the first try that ran into bug 1).
- **Its test:** `test.sh` checks that every line of `list.txt` is a number. A workflow named `test` runs it on
  `pull_request`, `merge_group` (for the queue) and pushes to main. It takes about 10 seconds.
- **The test Desk:** a headless Cue (the test World, not the running app) with one Desk set to "GitHub's merge
  queue", no check, nothing after landing. It used the real `gh` and the real repository, and every `gh` call and its
  answer was logged. The harness is kept, not built, at
  `work/github-merge-queue-try-harness.rs`. To run it again, copy it into `src-tauri/src/testing/tests/` and add it to
  `mod.rs`; how to run it is at its top. Your sign-in stayed in the
  keychain: git asked `gh` for it, and no token was written anywhere.
- **Nothing real touched:** no change to Cue's code, the running app or any real project.

## The four items

| Item | What it did | What Cue did | Right? |
| --- | --- | --- | --- |
| 1. Passes | Added a number to the list | Pushed `desk/1`, opened pull request #2, tried to join the queue (refused, see bug 1). Merged by hand standing in for the queue. On its next look, about 20 s later, Cue saw the merge and the item went to check, its copy already let go | Yes, apart from bug 1 |
| 2. Test fails | Added "not a number" | Opened #3. GitHub's `test` failed in 10 s. On its next look Cue sent it back to its session ("Its pull request's check "test" failed on GitHub (link): fix it in its copy and say DONE again"). The copy was kept and the pull request left open | Yes; see rough edges |
| 3. Clashes before its pull request | Added "50" at the end while a change adding "40" merged on GitHub | At DONE, Cue fetched GitHub's main and found the clash in `list.txt` before pushing anything. Back to its session: "merge origin/main into desk/1, settle the clash there, and say DONE again" | Yes |
| 4. Clashes after its pull request opened | The same, but main moved (another pull request merged) while its pull request #5 was open | GitHub first said "UNKNOWN" for whether it could merge, then "CONFLICTING" a minute later; Cue waited through "UNKNOWN" and sent it back on "CONFLICTING", about 30 s after the other merge. The copy was kept and the pull request left open | Yes, but its message is missing the branch name (bug 4) |

## Found

### Bug 1: `gh pr merge --auto` without a merge method fails outside a queue

Cue runs `gh pr merge <link> --auto` (`pr_queue.rs` `queue_join`), on the plan's word that "no merge method is
given, the queue sets it". gh lets the method be left out only where the branch really has a merge queue. Anywhere
else, run without a terminal, it answers:

```
--merge, --rebase, or --squash required when not running interactively
```

and prints its whole help text. Cue retries every minute, and the item's row keeps saying "Cue couldn't put it in
GitHub's merge queue (it tries again each minute): --merge, --rebase, or --squash required…" followed by the help.

Who hits it: any Desk set to "GitHub's merge queue" on a repository without one, which on this account means every
repository. That includes a repository where you only turned on auto-merge, which is the fallback the plan itself
suggests.

Fix (small): pass `--squash` when the branch has no queue. Or always
pass it and check what gh does with a method on a queue branch (unknown until there's a real queue). Keep only the
first line of gh's error on the row.

### Rough edge 2: the failed log is asked for too early

Cue saw the failed check and asked `gh run view <run> --log-failed` at once. GitHub answered "run … is still in
progress; logs will be available when it is complete" (the job had failed, the run was still finishing). So the
session got the check's name and link but not the failing lines. Fix: ask for the failed job's log
(`gh run view --job <id> --log-failed`), or ask again on the next look before sending it back.

### Rough edge 3: the reason is said twice

The session's message says "Its pull request's check "test" failed on GitHub (…)" and then repeats it after "Failed
at check:". The clash message does the same after "Failed at commit:". It's harmless, just noise.

### Bug 4: a clash on GitHub names no branch

Item 4's session was told: "Its pull request clashes with main on GitHub (…): fetch main from origin, merge
origin/main into , settle the clash there". The branch (`desk/1`) is missing, so the session has to guess. This is
the clash message in `pr_checks.rs` (`pr_trouble`). Cause: in this mode the item's copy is let go once its pull
request is open, so `desk_pr_look` (`pr.rs` line 130) builds a stand-in copy, and that stand-in only gets a branch
for an item on another machine. A local item's stand-in has no branch and no folder. The existing test
(`desk_pr_trouble.rs`) covers plain "A pull request" Desks, where the copy is kept, so it passes. Fix: give the
stand-in the item's own branch (`desk/<id>`, or the pull request's `headRefName`), and add a merge-queue case to that
test.

### Seen, worth knowing

- **The pull request opens the moment Cue pushes, before GitHub has started its test.** On its first look, checks are
  empty. Cue treats that as nothing wrong yet, which is right.
- **A clash is mostly caught on the Mac, before anything is public** (item 3), because #1540 squashes onto the
  fetched GitHub main. That's good: no clashing pull request ever opens for it.
- **The item's pull request body is "Desk item #N."** with its Done when. #1538 checks it for private words.
- **Item numbers repeat between test Desks**, so a branch name (`desk/1`) can be reused. A real Desk's numbers don't
  repeat, so this is only a trap for tests.

## Not tried (needs the real queue)

- Joining the queue, its place in line on the row ("In the merge queue, 2nd"), and the queue's own test run
  (`merge_group`).
- The queue dropping an entry (its test on top of the others fails) and Cue sending it back.
- Several items at once, grouped merges, and timing.

These need the open question above answered: a free organization with a public test repository. Repeating the try
there means: re-create the harness (sketched above), turn on the ruleset (require a pull request, the `test` check
and the merge queue), and run the same four items plus one dropped by the queue.
