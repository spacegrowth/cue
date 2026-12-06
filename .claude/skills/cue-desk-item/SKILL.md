---
name: cue-desk-item
description: How a session given a Desk item works in this repo - where its files are, finding the earlier work an item builds on, the shared checkout, committing only your own lines, the private-words check, and the Desk's guard rules. Use at the start of any Desk item.
---

# Working a Desk item

## Where you work
- Stay where the item put you (the project folder, or `.claude/worktrees/desk-<n>`). Cue refuses a worktree or branch of
  your own ("works where you are…"); at DONE it lands your work itself. Don't `cd` into another item's copy.
- Many sessions edit the same checkout. `git status` shows their files too: touch only yours, anchored edits, never rewrite
  a whole file, never revert or `git stash` (the stash list is shared; sessions pop each other's).
- Need HEAD as it was to compare against? `git show HEAD:<path> > <scratchpad>/<file>` or
  `git archive HEAD <paths> | tar -x -C <scratchpad>/base`, not a worktree.

## Find what the item builds on
- `git log --oneline -5 --grep="#<n>"` for each item number named in the brief; `git show --stat <hash>` for its files.
- `docs/` holds plans and reviews per topic (`ls docs`), `docs/dev/` how things are built and tested.
- Code map: window `ui/` (Desk `ui/desk/`, chat `ui/chat/`, Board `ui/board/`, styles `ui/styles/`); Rust `src-tauri/src/`
  (Desk `desk/`, `desk/hub/{turn,lead,landing,core,away}`, hub `hub/`, socket `server/`, window calls `ipc/`, store `db/`).
- One `grep -rn "<visible words>" ui src-tauri/src` from text the item quotes usually lands on the right file.

## Committing (only when the item says to)
- Stage files by name, never `git add <dir>`. Check `git diff --cached --stat` is only your list.
- Another session's hunks in your file: commit your version with a private index (`GIT_INDEX_FILE=<scratch>/i git read-tree HEAD`,
  `git update-index --add --cacheinfo 100644,<blob>,<path>`, `write-tree`, `commit-tree -p HEAD`, `update-ref`).
- Cue stops a commit from an index older than HEAD: `git read-tree HEAD` the index you use first.
- Before any commit: `scripts/check-private-words.sh`, and no names of people, machines or private projects in code,
  comments, tests or messages. The repo is public.
- Never push, tag or release without the owner's go-ahead; Cue holds those for them.

## Before you say DONE
- Run `tests/run.sh card` (the tests for what you changed) and the Desk's landing check, here or on another machine:
  `node scripts/check-window.mjs .`, `node tests/html_escape.test.js` and `cd src-tauri && cargo run -q -p xtask -- check`
  (file and function size limits, the code inventory). Cue runs the same on your copy when you say DONE, and any
  failure comes straight back to you. Card runs the code check too when you changed Rust or the window.
- Over a limit: split the file or function along its seams, behaviour unchanged; never raise the limit. Inventory out
  of date: `scripts/inventory.sh <the files you changed>`.

## Reply lines Cue reads
The brief lists them (DONE:, CHECK:, DECIDED:, ITEM:, TO LEAD:). Follow its wording exactly; one question to the owner goes
last, ending in "?". Write for someone who sees the app, not the code.

## Shell
- One plain command per call, no chains (`&&`, `;`), `NAME=…` variables, heredocs or `>` into files: each part is checked
  against `.claude/settings.json` on its own, so one unlisted part pops an Allow prompt the owner has to answer. Use the
  project's scripts (`tests/run.sh`, `scripts/check-private-words.sh`), the Edit tool instead of `sed -i`, the Write tool
  for scratch files, and a separate call for an `rm` (deletes are meant to ask). A pipe into `tail`/`grep`/`head` is fine.
- zsh: quote globs (`--include='*.rs'`), no `mapfile`. No foreground `sleep`; use Monitor or a background run.
- Scratch files go in your scratchpad, not `/tmp` and never in the repo.
