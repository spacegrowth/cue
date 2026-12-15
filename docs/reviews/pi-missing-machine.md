# A machine without Pi took no Claude work (#1700)

## What happened

A Pi item (#1699) was routed to a new session on a machine where Pi isn't installed. The start failed with
"pi: command not found", and from then on that machine took no new session at all: Claude items skipped it too.

## Cause

Every failed start of a Desk item's new session went to the machine's health (`desk/hub/lead/new_start.rs`
`new_start_given` → `desk/hub/landing/health.rs` `started`). Health has one switch per machine: a failed start
marks the whole machine "isn't taking work" until a start there works or Cue asks it again. That rule was written
(#1398) for failures that say something about the machine (ssh down, no room). "Pi isn't installed" says nothing
about the machine, only about Pi items, yet it was treated the same, so one Pi route took the machine off for
every item.

## Fix

- A failed start whose error says Pi isn't there (`no_pi::says_missing`), for an item whose session is Pi (its
  route's `agent: pi`, or a Pi lead's), no longer touches the machine's health. The machine is marked as without Pi
  (`DeskRun::no_pi`), the item waits to start on another place its Desk allows (or for Pi there), and the lead is told
  Pi isn't installed there and to install it from the Machines window. An item sent there by name fails its start
  with the same words instead.
- Where an item may start (`fit::able`, the queue's room check, the item's waiting row) asks per item
  (`no_pi::off_for`): only Pi items skip a machine without Pi. Claude items start there as before.
- The mark goes when a Pi session starts there, when the Machines window's check finds Pi there, or after
  ten minutes, when the next Pi item may try it again.
- World test: `desk_health::a_machine_without_pi_is_skipped_only_for_pi_items_and_still_takes_claude_ones`.
