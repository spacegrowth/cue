# Project skills for fresh sessions (#1006)

A Desk item usually goes to a fresh session. Before it changes anything it hunts for things every item
session before it already found: how the UI specs run, where the scenarios are, how to see a screen, where
the earlier item's work is. Four skills in `.claude/skills/` now hold those answers, each under a page.

## What the records showed

Read: every Claude Code session record in this checkout's project folder from 2026-11-22 to 2026-11-29 whose
first message is a "Desk item #" brief, 242 sessions (154 of them edited files; the rest were reviews,
plans and mocks). Counted with `scripts/fresh-session-cost.py`.

Before its first edit, a session that edited files spent (medians) **35 tool calls and 3.5M context tokens**:
over a third of its whole session (72 calls, 9.1M tokens). What those calls went on:

| Re-learned before the first edit | Sessions | Calls |
|---|---|---|
| How the UI specs run: config, port, fixture, `tests/run.sh`, `package.json` | 98 | 895 |
| How to see a screen: throwaway specs, screenshots, `shots/` | 54 | 344 |
| Finding the earlier item's work: `git log --grep`, `git show` | 79 | 242 |
| Where the scenarios and fakes are | 43 | 132 |
| Reading the live app: socket, database | 29 | 134 |
| A worktree of its own, refused by Cue | 29 | 30 |

Failed calls in the same sessions pointed the same way: 75 refusals for leaving the item's copy, 10 test
commands on a Desk with tests off, 13 unquoted zsh globs (`--include=*.js`), 4 screen captures that can't work.

## The skills

| Skill | Covers |
|---|---|
| `cue-ui-tests` | running specs, the fixture and helpers, scenarios, fakes, baselines, a throwaway spec to see a screen |
| `cue-rust-tests` | `tests/run.sh card` / `unit`, named and World tests, the add-on build check, what not to run |
| `cue-desk-item` | where an item works, finding earlier work, a code map, committing only your lines, the private-words check, shell traps |
| `cue-live-state` | the app's state over its socket, its database read-only, replaying state in the harness, logs |

Left out: 67 failed publishes of design pages. Those pages live outside this repo, so a skill here can't
point at them.

## Before and after

| | Before (2026-11-22 to 11-29) | After |
|---|---|---|
| Tool calls before the first edit (median) | 35 | to measure |
| Context tokens before the first edit (median) | 3.5M | to measure |
| Whole session, context tokens (median) | 9.1M | to measure |
| Sessions using a project skill | 0 | to measure |

After a week of items with the skills in place, run
`scripts/fresh-session-cost.py --since <the day they landed>` and fill in the column. The topic counts it
prints show which skill is read and which still gets re-learned; a topic that doesn't drop means its skill's
description doesn't match how sessions ask, so fix the description first.
