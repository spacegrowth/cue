# Is a bug-finding loop the right way to get Cue's bugs fixed?

Written 5 December 2026 on item #1392. Builds on [why-fixes-repeat.md](why-fixes-repeat.md), the three send reviews
and [testing-loop-to-desk.md](../testing-loop-to-desk.md). A second, fresh review checked the plan below against the
code; its corrections are in. Nothing in the repo changed except this file.

The idea: after the next release, one of Cue's own loops (Loops, set to **When something fails: Tell the Desk
lead**) runs test cases, the Desk gets what it finds fixed, and it goes round again. You set its rules.

## In plain words

**Yes, it makes sense, and Cue's own loops are the right tool for it.** The Desk is simple to describe, so what it
must do can be written as short checks ("a message you send is read within a few seconds", "the lead's answer shows
once"). A loop that tries those checks again and again is a better way to work together than you finding each bug by
hand.

Most of it is already built. A loop that tells the Desk lead tests, changes nothing, writes one line per problem, and
sends the lead one message a run. The lead files the items. What is missing is what stops it repeating the habits of
why-fixes-repeat: today each run words its problems afresh, and only the lead's memory ties them to open items, so
the same bug can come back as a new item, a guessed fix, or a third fix. The plan below adds that, in a way any
project's loops get, with Cue's own setup on top.

## Does it address the five habits?

| Habit | Today's report loop | With the plan |
|---|---|---|
| 1. Fix before cause is proven | Worse: each problem carries a suggested fix | Helps: a loop's item starts as "find the cause" (A2) from a fault the loop can make happen again |
| 2. Fix the one spot seen | No help | Helps: a check states the behaviour, so a spot fix leaves its neighbours failing |
| 3. Landing without quick checks | No effect (#1380 handles it) | No effect |
| 4. Full run blames wrong commit | No effect (#1381 handles it) | No effect |
| 5. One problem, many items | Depends on the lead's memory | Helps: one item per cause, checks tied to it by Cue (A3), repeats stop the line (A4) |

## What it would and wouldn't find

- **Wrong things on screen** (an answer shown twice or hidden, a wrong label, a stale count): finds them well, by the
  words on screen rather than screenshot comparison.
- **Message flow** (stuck sends, lost messages, restarts): only with real Claude and Cue's real host program in the
  run. The stand-in Claude in Cue's test rigs reads a message of any size, which is why the 8 KB send bug got through.
- **Landing** (main broken, wrong commit blamed): the wrong tool; that is the landing gate's job.
- **Won't find:** anything with no check written for it, faults that only show under a full day's load, slow creep in
  cost or speed, and whether something feels right. Those stay with you.

## What to test against

1. **Cue's fast tests (headless hub, window on a stand-in):** Desk rules, routing, what shows in the chat. Every run.
2. **Cue's real-Claude tests** (already there, opt-in, private Cue, sessions under the real host program): sending,
   compaction, installs, restarts. Slow and paid, so nightly or after each release.
3. **Your real Cue, read only:** a watcher over its logs. It never sends, clicks or changes anything. The cheapest way
   to find the bugs you actually hit.

## The plan

To build after the release, one step at a time. Part A is loop features any project gets. Part B is Cue's own setup.

### Part A: loop features for any project

**A1. A checks page, and problems tied to checks** (feature, medium). A report loop can point at a page in its
project listing what must work: one plain sentence per check, a short name, whether it is tested against the real
thing or a stand-in, and whether a command can test it or it needs a session. Each problem the loop reports carries
`check: <name>`; Cue checks the name against the page, and an unknown name becomes "new". Cue gives a short template
for the page.
*You'll see:* on the New loop form, a place to pick the checks page; in the lead's chat, each problem under its
check's name. *Done when:* a loop with a page reports each problem under a check's name, and the existing report-loop
tests still pass for a loop with none.

**A2. A loop's item starts as "find the cause"** (feature, small). An item filed from a loop's problem is "find why …"
until the fault is reproduced on purpose; only then does it become a fix. The problem's "fix:" part is renamed
"guess", so a tester's guess never becomes a fix brief.
*You'll see:* loop items titled "Find why …". *Done when:* a test of a loop's problem being filed gives a "find the
cause" item, and the lead's rules say so.

**A3. One cause, one item; a check is never filed twice** (feature, medium). Items keep a list of the checks they
cover, and Cue does the matching, not the lead. A check that fails again goes onto the open item holding it, however
the run words it. The lead still groups by cause: one cause behind five checks is one item with one holder. Today the
only link is a run number the lead copies by hand, lost when items are merged.
*You'll see:* one item per cause, listing its checks, with "failed again on <date>" lines. *Done when:* tests show
two differently worded runs of one failure end on one item, and two checks with one cause can share an item.

**A4. A repeat stops the line** (feature, medium; right after A3). When a check fails again after its item's fix
landed, the lead is told "repeated after its fix", and the rule is a review of the whole problem by a session that
built none of it, not another fix.
*You'll see:* a "Repeated" mark on the item, and the lead asking you before anything is fixed again. *Done when:* a
test where a check fails, its fix lands and it fails again gets "Repeated", not a new item.

**A5. Fail twice, pass twice** (feature, small). A failing check is run once more before it is reported; one that
passes the second time is reported as flaky. An item counts as fixed only after its checks pass on two runs in a row.
Without this, a flaky check files and closes items at random.
*You'll see:* "flaky" on such problems, and "passes again" only after two good runs. *Done when:* tests for both.

**A6. A log watcher** (feature, medium). A kind of check that reads a log since the loop's last run (Cue keeps the
place) and flags lines by rules you give: a pattern, and optionally a number in the line and a limit ("over 10000
ms"). It groups: one problem per rule per run, with a count and first and last time, never one per line (5 December's
send log had 59 slow sends). Each new kind it flags is a candidate check for the page.
*You'll see:* on the New loop form, a log and its rules; the next morning, at most one problem per rule from the day
before. *Done when:* a test over a sample log flags exactly what the rules match, grouped, and a second run doesn't
flag the same lines again.

**A7. Free days when nothing fails** (feature, medium). Checks a command can run (tests, the watcher) run first, by
Cue, with no session. A session starts only when one fails, or for checks on the page that need a session to try.
*You'll see:* on a green day the run ends "Nothing failed" within minutes, with no session started. *Done when:* a test
where every command check passes and none needs a session starts no session.
*Done (#1408):* `hub/loops/loop_free.rs`. Only for a loop that starts a new session each run, with a checks page whose
every check says `command`; with no page Cue can't tell whether the goal needs a session, so one starts as before.
Flaky, or only the watcher flagged lines: the Desk lead is told with no session, since Cue's own lines are whole.

**Left out: a cap on what a loop files.** The Desk's three-at-work rule, one message a run and A3's grouping should be
enough. Add one only if Cue's first days (B4) show a flood.

### Part B: Cue's own setup

**B1. Cue's checks page** (task, no code; first of all). 20 to 40 checks covering sending, the lead's chat, routing
and landing, each marked real thing or stand-in, command or session. For example `send-long`: "a message over 8,000
characters to an idle session is read within a few seconds". Written before A1 is built, so the page's form is proven
on a real list. *Done when:* you have read it and said it covers what you use.

**B2. Send scenarios in the real-Claude tests** (task). Added to the existing real-Claude tests, not a new rig: a
message during a compaction, one during an install (the host program replaced while it is on its way), two messages
close together, a restart with a message not yet read, and one very long message. The 8 KB case already has a host
test, so most of the value is in the other four.
*Done when:* each has its own pass or fail line, and: a message during a compaction is read, or shown not read with
Send again, never marked read while it isn't; a message during an install reaches the session's next process or shows
Send again; two quick messages are both read, in order; a restart's unread message goes in once; the long message
fails against the host program as it was before #1372, rebuilt from then, and passes on main.

**B3. Cue's watcher rules** (task). A6 pointed at Cue's send log: a message never taken, one not taken within 10 s,
one shown twice, a session Cue restarted by itself, a send left "Sending…". Plus one rule over the host's own record:
a large message written to a session with nothing back. The send log alone can't see that case, because Cue had
marked such a message read (16:45 on 5 December shows as read in 663 ms).
*Done when:* run over 5 December, it flags 18:06 and 18:30 from the send log and 16:45 from the host's record, at most
one problem per rule, and each other thing it flags is real when checked by hand.
*Done (#1411):* six rules on docs/checks.md, run by a test over 5 December's send log
(`hub/loops/loop_watch_cue.rs`). The host's record can't be watched as it is: it has no times, and it goes with its
host at each install (16:45's went at 18:33). So Cue now writes each host note into the send log with its time
(`send_timing::host_note`), and the rule reads that; 16:45 is tested from its note as Cue now writes it. "Shown twice"
had no honest signal (a line with two "delivered" was the log's own bookkeeping each time it was checked), so the log
now says "read again" when a session's own stream reads the same words twice. Each problem lists the times it
flagged. Checked by hand: all real but one never-taken (22:22:44, read in 7 s; the log missed a take by a session
already shown working, now fixed).

**B4. The loops themselves** (setup, no code). Two report loops on the cue project's Desk, because a loop's check
command is cut off at 20 minutes:
- **Daily:** checks page B1; check command the fast tests plus the watcher (B3).
- **Nightly or after each release:** the real-Claude tests (B2), with its own spend limit.

Cost: free on a green day once A7 is built; about $1 on a red day, plus 60 to 80 cents when the lead has gone cold.
*Done when:* it has run three days including one where a check failed again, and that failure went onto its open item,
not a new one.
*Set up (#1412):* both check commands are `scripts/loop-checks.sh` (daily or nightly), each in a detached worktree it
moves to local main first; the loops themselves are drafted in #1412's chat for you to Start. How they run is on
docs/checks.md, "The two loops". A7 isn't built, so a green day still starts the loop's session.

### Order

1. **B1**, Cue's checks page: no code, and it proves the page's form.
2. **A1, A2, A3, A4**: problems tied to checks, cause first, one item per cause, repeats stop the line.
3. **A6 with B3**: the watcher, so bugs from real use come in.
4. **A5, A7**: flaky checks, free green days.
5. **B2**, then **B4**.

## What this did not check

- What a nightly run of the real-Claude send scenarios would cost in practice.
- Whether the real-Claude tests can replace the host program mid-message today, for B2's install case.
