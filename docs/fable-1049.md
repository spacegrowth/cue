# Fable's view on the scratch-folder permission fix (#1049, with #1040 on top)

Written 2026-11-29. Not committed on purpose: it describes gaps that are still open, and this repo is public.
Delete it or keep it local once the gaps are closed.

## Short answer

The fix is a real improvement and the builds decision is right: builds should ask. But the check is still not
safe to rely on. I found three ways past it that work on this Mac today, and one way it lets an agent read more
than it should. I would not keep patching the list one command at a time. I would shrink it hard now, and move
overnight work to Claude Code's own sandbox as the lasting answer.

## What I read

- #1049's commit and #1040's commit on top of it (the file on main is the two merged).
- `src-tauri/src/hook/scratch.rs`, the tests beside it, and the auto-allow in `src-tauri/src/hook/mod.rs`.
- The security sweep's original finding, and what both holders reported.

## Keep

- **Builds ask.** An agent writes its own scratch folder, so a build there runs whatever it put there. Nothing
  else in the fix matters while builds pass.
- **Known-safe lists, not known-bad lists.** #1040 turned `tar`'s options and the settings before a command
  into "only these are fine". That is the right shape everywhere.
- **Link checks on every place named**, and "nothing writes after a copy or unpack in the same command".
- **Anything not read word for word asks** (`$`, backquotes, `~`, `..`, `||`, `&`, here-documents).
- **Deletes, pushes and releases are never in the list.**

## Still open (tried in my own scratch folder, on this Mac)

1. **A copy can make a second name for a file outside the scratch folder.** `cp` has an option that, instead
   of copying, gives an existing file another name inside the scratch folder (a hard link). It is not a
   shortcut, so the link checks don't see it. Writing to the new name then changes the real file. I pointed it
   at a file outside the pad and the write landed there. `cp`'s options are not checked at all today.
2. **A wildcard in the middle of a word is let through.** The check refuses `*`, `?` and `[` only at the start
   of a word. In the middle, the check looks for a file with a literal star in its name, finds nothing, and
   says yes; the shell then fills the star in, and it can match a shortcut. A write through it lands outside.
   This worked in both zsh and bash. It needs a shortcut in the scratch folder first, and an unpack of an
   archive the agent wrote itself (with `printf`, no prompt) gives it one.
3. **`git archive` runs a program the repository names.** git applies a repository's "filter" setting while it
   packs files. A repository inside the scratch folder is the agent's own, settings included, and the check
   lets git be pointed anywhere. A filter I set there ran during a plain `git archive` to a `.tar`.
4. **Reading is allowed anywhere, not only in the scratch folder or the project.** `cat`, `grep`, `head`, `cp`
   from, and the rest pass whatever they name: sign-in keys, other projects, anything you can read. Nothing is
   written outside, so the file's own promise holds, but Claude Code on its own would ask before reading
   outside the project. Cue's yes is wider than that.

Not tried, worth a look:

- **Timing.** The check looks at the folder before the command runs. A command sent to run in the background
  (the tool's own option, which the check doesn't look at) can make a shortcut after a second command was
  checked. `sleep` being on the list makes this easy.
- **`rsync` is still allowed** on main, though #1040's report says it was dropped. It has too many options for
  what it adds over `cp`.
- **Whether Claude Code lets a hook's yes override your own "deny" and "ask" rules.** If it does, Cue's yes
  also skips rules you set yourself.
- `tar` did not write through an existing shortcut in my try (it replaced it). `unzip` failed for another
  reason, so I can't say either way.

## What I would change

**Now, small (an hour or two, same file):**

- Refuse `*`, `?` and `[` anywhere in a word, not just at its start.
- `cp`, `mv`, `mkdir`, `touch`: allow only a short list of options (`-R -r -p -a -f -n -v`). Everything else asks.
- Before writing to a file that is already there (a redirect, `touch`, a copy over it), ask if it has more than
  one name.
- `git archive` only from the session's own project folder, with no option that points git somewhere else.
- Readers and copy sources: a place outside the project and the scratch folder asks.
- Drop `rsync`, `ditto`, `sed`, `sleep` and `file` from the list. `sed` alone is 170 lines of the check, for
  something agents rarely need unattended. A command sent to the background asks.

That leaves: make folders, copy in, move within, unpack, pack, `git archive` from the project, and plain reads
of the project and the pad. That is all #720 was for.

**Then, the lasting answer:**

Reading a shell command and guessing what it will do can be tightened but never finished; three holders have
now each found things the one before missed, me included. The dependable way is for the system to enforce the
limit while the command runs. Claude Code has this built in: its sandbox setting runs shell commands so they
can only write in the project and temp folders, and can run sandboxed commands without asking. If that works
for the sessions Cue leaves running overnight, the whole scratch check can go, and builds run unattended again
safely. It needs a short trial first: that it works for hosted sessions, what it does to network access, and
which commands fall outside it.

I would not build Cue's own sandbox wrapper (the earlier option C) before trying the built-in one.

## What it costs

- The small changes make a few more things ask overnight (reads outside the project, odd `cp` options). I
  expect that to be rare.
- Until the sandbox trial, an overnight build in the scratch folder waits for you. That is the price of the
  right decision on builds.
