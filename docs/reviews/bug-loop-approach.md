# Is a bug-finding loop the right way to get Cue's bugs fixed?

Written 5 December 2026 on item #1392. Builds on [why-fixes-repeat.md](why-fixes-repeat.md) and the three send
reviews. Nothing in the repo changed except this file.

The plan: once #1337 lands and a release is out, a loop runs test cases, files the bugs it finds to the Desk, they
get fixed, and it goes round again. You set its rules.

## In plain words

**Yes, with one change to what the loop puts out.** Your reasoning holds: the Desk is simple to describe, so what it
should do can be written down as short cases ("a message you send is read within a few seconds", "the lead's answer
shows once"). A loop that checks those cases again and again is a better way to work together than you finding each
bug by hand.

But a loop that **files items** makes the repeats worse. It adds more items, more landings and more spot fixes,
which are habits 2, 3 and 5 of why-fixes-repeat. A loop that **keeps a list of failing cases** fixes them instead:

- The loop's output is a failing case, not a new item. Each case is one plain sentence of what should happen, plus
  the steps that show it failing. That failing run is the reproduction that change 1 asks for, so the cause search
  starts from a fault that can be made to happen on purpose.
- **One case, one item, for good.** The same case failing again reopens its item with its holder. It never files a
  new one. A case that fails again after its fix landed has repeated, so it gets a review, not a third fix.
- **The loop runs on what has landed, in batches, not after every fix.** Otherwise it just adds to main's churn.

## Does it address the five habits?

| Habit | A loop that files items | A loop that keeps failing cases |
|---|---|---|
| 1. Fix before cause is proven | Helps a little: a symptom is seen, the cause still isn't | Helps: every item starts from a fault that can be made to happen on purpose |
| 2. Fix the one spot seen | Worse: each spot becomes its own item | Helps: the case states the behaviour, so a spot fix leaves its neighbours failing |
| 3. Landing without quick checks | No effect (#1380 now handles this) | No effect (#1380 now handles this) |
| 4. Full run blames wrong commit | No effect (#1381 now handles this) | No effect (#1381 now handles this) |
| 5. One problem, many items | Worse: floods the Desk | Helps: one case, one holder |

Since why-fixes-repeat, changes 4 to 6 and the send-read fix have landed: #1380, #1381, #1382 and #1384. The loop
sits on top of those. It doesn't replace them.

## What it would and wouldn't find

- **Noise on screen** (an answer shown twice, an answer hidden, a wrong label, a stale count): **finds it well**,
  checked by the words on screen rather than by screenshot comparison, which flags every pixel change.
- **Message flow** (stuck sends, lost messages, restarts): **finds it only if real Claude and Cue's real host program
  are in the run.** The send bug of 1 to 5 December would never have shown in the test harness: its stand-in Claude
  reads a message of any size. It needed real Claude Code, Cue's own host program on this Mac, and a message over
  8 KB. Write these as named cases: a very long message, a message during a compaction, a message during an install,
  two messages close together, a restart with an unread message.
- **Landing** (main broken, wrong commit blamed): **the wrong tool.** That is the landing gate's job (#1380, #1381).
  The loop should only tell when a batch broke one of its cases.
- **Won't find:** anything nobody wrote a case for; faults that show once a day under real load; slow creep in cost
  or speed; and whether something feels right. That last one stays yours.

## What to test against

Use three levels, each for what it is good at:

1. **The test harness (headless hub and the window on a stand-in bridge):** fast and free. Desk rules, routing,
   what shows in the chat. Every round.
2. **The e2e rigs (the real app over WebDriver; the Desk on a Linux machine, #1247), with a real, cheap Claude:**
   sends, compaction, installs, restarts. Slow and costs tokens, so once per batch or nightly.
3. **Your real Cue, read only:** a watcher over the send log and the host's records that flags any message not read
   within 10 s, any message shown twice, any session restarted. Never drive the real app or change live data. This is
   the cheapest way to find the bugs you actually hit, and each one it flags becomes a new case for levels 1 and 2.

## Keeping it from flooding the Desk

- Dedupe by case: a failing case already open adds a line to its item, never a new item.
- Cap it: at most 3 loop items at work (as for the Desk), the rest wait in the list. The loop stops filing while the
  cap is full and keeps testing.
- Stop the line on a repeat: a case that fails again after its fix landed pauses that area's cases until a review is
  done.
- One holder per area (sends, Desk chat, routing, landing), so the pattern stays in one head.
- A daily page for you: cases passing, failing, newly found, repeated. You add cases and judge taste. You no longer
  report each bug.

## Better or alongside

- **Start with the watcher (level 3), not the full loop.** It costs almost nothing, needs no test cases written
  first, and finds what you hit. The loop's case list grows from it.
- **Write the case list before the first run.** Twenty to forty sentences covering the Desk and sending is enough to
  start. A loop with no written cases ends up testing whatever is easy to test.
- **Keep the fixes out of the loop's turn.** The loop finds and confirms. Fixes go through the Desk at the Desk's
  pace. A loop that also fixes is the 50-landings-a-day pace again.

## What this did not check

- Whether the e2e rigs can drive a compaction or an install mid-message today. They may need a step added.
- What a nightly run with real Claude would cost.
