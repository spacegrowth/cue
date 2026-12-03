# Every Allow prompt, 30 Nov to 2 Dec 2026 (#1297)

Read from Cue's own records, not from memory: the cards it kept (its database's `items`, 50 permission cards) and
the steps it held while Away was on (its `held_log`, 8). Each was matched to the session's log to see what the
call did next. 58 in three days: 3 answered without a prompt, 4 a session's own experiment, 51 put to you. With
one ask per release and per push of its own, and the deletes project B asks about, it would have been 15.

Two projects asked: A (this one: asks before a push to main and a release) and B (another project: also asks
before deleting files). "This Mac" and "another Mac" are where the session ran.

## What caused them

| Cause | Asks | State |
|---|---|---|
| 1. One push asked twice: Cue's card, then Claude Code's own ask for the same call | 5 extra | fixed 1 Dec (#1219); the 3 after it were answered without a prompt |
| 2. One release asked again and again: each run after a failed one, each push of a fix, the notes edited | 16 extra | #1296 gave the yes an hour, kept in memory; now it lasts the whole release and survives a restart |
| 3. Deleting the session's own scratch files | 6 | fixed here |
| 4. Deleting a file the same command had just written | 3 | fixed here for the plain form (1 of the 3); the two written through a `{ … } > file` group still ask |
| 5. Words in quotes read as commands (a search for the text "git push") | 1 | fixed here |
| 6. A real delete in project B (build caches, a link, a log) | 7 | by design: B asks before deleting |
| 7. A session's own experiment with permission prompts, in a throwaway folder | 4 | not prompts for you: it answered them itself in its terminal |
| The first push and the first release run of each of the 5 releases | 10 | was by design; now one yes covers both, so 5 |
| A push on its own (not part of a release) | 3 | by design, once each |
| The agent's own second ask, answered by your first yes | 3 | no prompt shown |

Never among them: an everyday build, test or read. After #1272 none of those asked in these three days.

### 1. One push, two asks
Cue's Ask me before card stopped the push; after the yes, the project's own `ask` rule for `git push` made Claude
Code ask again about the same call. Five pushes on 30 Nov and 1 Dec showed two cards a few seconds apart. Since
#1219 the second ask is answered by the first yes (History says "allowed (you said yes on Cue's card)").

### 2. One release, many asks
A release is a push, the release script, and a push of what it changed. Each is its own call, and every run again
is a new call:

| Release | Asked | Why so many |
|---|---|---|
| 0.1.87 (30 Nov) | 8: push ×2, release ×4, push ×2 | the run failed three times (temp folder, an unclean copy) and was started again |
| 0.1.88 (1 Dec) | 7: push ×2, release, push ×2, release ×2 | a first run stopped; started again with other options |
| 0.1.89 (1 Dec) | 4: push, release ×2, notes edited | one-a-day rule refused the first run |
| 0.1.90 (1 Dec) | 4: push, release ×3 | two runs stopped at their checks |
| 0.1.91 (2 Dec, Away on) | 7 held: push, release ×3, push, release, push | tests failed only inside the release's own test run (#1294, #1295), each fix was pushed, each run started again |

#1296 (2 Dec, evening) made one yes stand for the release's push and publish for an hour. Two gaps were left:
the yes lived in memory, so installing an update mid-release forgot it; and an hour is shorter than a release that
is fixed and run again (0.1.91 took three). Now the yes is kept with the session and stands while that session
holds its release item (half a day at most). A delete is never covered by it.

A dry run (`release.sh … --dry-run`, `npm publish --dry-run`, `git push --dry-run`) asked too, though it publishes
nothing (held on 20 Nov). It no longer asks.

### 3. Scratch files
Deleting under `/tmp` never asked, but only when the path was written out in full. Sessions write
`S=/private/tmp/…/scratchpad; rm -rf $S/fresh`, or `cd /private/tmp/…/scratchpad && rm -rf old`, and those asked.
Cue now follows a variable the command set to a plain path, and a `cd … &&`, and only then: a variable set inside
a loop, a subshell or after `&&`, a `cd` followed by `;`, or a path that steps up with `..` still asks.

### 4. A file the command wrote itself
`cat > tests/ui/specs/zz-look.spec.mjs <<EOF … ; npx playwright test … ; rm tests/ui/specs/zz-look.spec.mjs`:
the delete loses nothing, the file was written from scratch a line before. Not asked now, when the write is `>`
or `>|` (not `>>`), in the same folder, and sure to have run.

### 5. Words in quotes
`grep -l '"git push origin main' …` was read as a push, and (20 Nov) a search for the word `release.sh` as a
release. A commit message naming `rm` would have asked the same way in project B. Cue now reads a command as a
shell does: text in quotes is text, unless a shell is handed it (`bash -c "…"`, `ssh host "…"`, `"$(…)"`).

## The list

Times are this Mac's. "2nd" marks an ask for a call already allowed.

| When | Where | Project | What asked | Cause |
|---|---|---|---|---|
| 30 Nov 11:54 | this Mac | B | `cd <scratch>/… && rm -rf target-clean337 && cargo check` | 3 |
| 30 Nov 17:43 | this Mac | A | `git push origin main` (in another repository) | a push of its own |
| 30 Nov 17:44 | this Mac | A | the same call | 1 (2nd) |
| 30 Nov 18:55 | this Mac | B | `S=<scratch>; … rm -f $S/b1 $S/b1.t` | 3 |
| 30 Nov 20:58 | this Mac | A | `git push origin main` | first push (0.1.87) |
| 30 Nov 21:03 | this Mac | A | the same call | 1 (2nd) |
| 30 Nov 21:04 | this Mac | A | `scripts/release.sh 0.1.87 … --publish` | first release |
| 30 Nov 21:05 | this Mac | A | the release, run again | 2 |
| 30 Nov 21:18 | this Mac | A | the release, run again | 2 |
| 30 Nov 21:21 | this Mac | A | the release, run again | 2 |
| 30 Nov 21:31 | this Mac | A | `git push origin main` (the version) | 2 |
| 30 Nov 21:32 | this Mac | A | the same call | 1 (2nd) |
| 30 Nov 22:59 | another Mac | throwaway | `touch allowed_by_project.txt` | 7 |
| 30 Nov 22:59 | another Mac | throwaway | `touch other_file.txt` | 7 |
| 30 Nov 23:05 | another Mac | throwaway | `export PATH=…; ls .` | 7 |
| 30 Nov 23:07 | another Mac | throwaway | `cargo --version ; node --version ; ls` | 7 |
| 1 Dec 06:15 | this Mac | A | `git push origin main` | first push (0.1.88) |
| 1 Dec 06:23 | this Mac | A | the same call | 1 (2nd) |
| 1 Dec 06:26 | this Mac | A | `scripts/release.sh 0.1.88 … --publish` | first release |
| 1 Dec 07:37 | another Mac | B | `{ …; cat <<EOF … } > zz-1201.spec.mjs; …; rm zz-1201.spec.mjs` | 4 (still asks) |
| 1 Dec 07:38 | another Mac | B | the same, changed a little | 4 (still asks) |
| 1 Dec 07:41 | another Mac | B | `S=<scratch>/trustexp; rm -rf $S; mkdir …` | 3 |
| 1 Dec 09:09 | this Mac | A | `git push origin main` | 2 (0.1.88) |
| 1 Dec 09:15 | this Mac | A | the same call | 1 (2nd) |
| 1 Dec 09:15 | this Mac | A | the release, run again | 2 |
| 1 Dec 09:17 | this Mac | A | the release, run again | 2 |
| 1 Dec 09:25 | this Mac | A | `grep -l '"git push origin main' …` | 5 |
| 1 Dec 11:18 | this Mac | A | `git push origin main` | first push (0.1.89) |
| 1 Dec 11:20 | this Mac | A | the same call | answered by the first yes, no prompt |
| 1 Dec 11:20 | this Mac | A | `scripts/release.sh 0.1.89 … --publish` | first release |
| 1 Dec 11:26 | this Mac | A | the release, run again | 2 |
| 1 Dec 11:39 | this Mac | A | `gh release edit v0.1.89 …` | 2 |
| 1 Dec 12:21 | this Mac | A | `git push origin main` | first push (0.1.90) |
| 1 Dec 12:25 | this Mac | A | `scripts/release.sh 0.1.90 … --publish` | first release |
| 1 Dec 12:32 | this Mac | A | the release, run again | 2 |
| 1 Dec 12:45 | this Mac | A | the release, run again | 2 |
| 1 Dec 13:24 | this Mac | A | `git push origin main` (the session ended before an answer) | a push of its own |
| 1 Dec 22:07 | another Mac | B | `cat >\| zz-1258.spec.mjs <<EOF …; rm zz-1258.spec.mjs` | 4 |
| 1 Dec 22:14 | another Mac | B | `S=<scratch>/c && rm -rf $S && mkdir -p $S` | 3 |
| 2 Dec 07:58 | another Mac | B | `rm -rf ~/Library/Caches/…` | 6 |
| 2 Dec 07:59 | another Mac | B | `rm -rf` of two build leftovers in the project | 6 |
| 2 Dec 08:03 | another Mac | B | `rm -rf` of installed packages (several) | 6 |
| 2 Dec 08:04 | another Mac | B | `rm -rf` of the installed packages folder | 6 |
| 2 Dec 08:05 | another Mac | B | `rm .npmci.log` | 6 |
| 2 Dec 08:20 | this Mac | B | `S=<scratch>; … rm -rf $S/fresh` | 3 |
| 2 Dec 08:30 | this Mac | B | deletes inside a scratch copy, through a function and `cd ../..` | 3 (still asks: too tangled to be sure) |
| 2 Dec 09:18 | this Mac | B | `rm node_modules` (a link) | 6 |
| 2 Dec 09:21 | this Mac | B | `rm node_modules` again | 6 |
| 2 Dec 15:02 | this Mac | A | held: `git -C … push origin main` | a push of its own |
| 2 Dec 19:38 | this Mac | A | held: `git push origin main` | first push (0.1.91) |
| 2 Dec 19:39 | this Mac | A | the same call | answered by the first yes, no prompt |
| 2 Dec 19:39 | this Mac | A | held: `…/scripts/release.sh 0.1.91 … --publish` | first release |
| 2 Dec 20:00 | this Mac | A | held: the release, run again | 2 |
| 2 Dec 20:16 | this Mac | A | held: the release, run again | 2 |
| 2 Dec 20:49 | this Mac | A | held: `git push origin <fix>:main` | 2 |
| 2 Dec 21:01 | this Mac | A | the same call | answered by the first yes, no prompt |
| 2 Dec 21:01 | this Mac | A | held: the release from a fresh copy | 2 |
| 2 Dec 22:05 | this Mac | A | held: `git push origin <fix>:main` | 2 |

## What still asks, on purpose
- A push to main and a release: once each; within one release item, once for the lot.
- A delete in a project that ticks "Deleting files", unless it is scratch or a file the command just wrote.
- Anything Cue can't read for sure (a delete inside a loop or a function, a path built from an unknown variable).

## Also cleaned up
Steps allowed while away but never run by their session stayed as a pass for that exact command for ever (about
70 of them, weeks old). A pass now lasts a day.

## Tests
`desk::one_way` (the real commands, shortened), `desk::shell_words`, `desk_yes_by_lead::a_whole_release_with_its_reruns_takes_one_allow`
(a release like 0.1.91 replayed, runs again and fix pushes included: one Allow), `a_release_yes_outlives_a_restart`, and in `desk_held`:
`while_away_one_allow_under_waiting_on_you_covers_the_release`, `an_allowed_step_never_run_stops_being_a_pass_after_a_day`.
