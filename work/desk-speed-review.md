# What would make this Desk faster (#1546)

Measured 2026-12-09 from Cue's own records, read-only: the 56 items on the cue Desk updated in the last two days
(#1478–#1546) in `cue.db`, each item's step times and landing steps, the full-run record, the last install log, and
each item's notes about the other Mac. No code changed.

## The short answer

- **Cue itself is not what's slow.** When a session says DONE, the item is ready for you a median **34 minutes**
  later: 2 minutes to check and land it, about 32 to build and install the app.
- **Where the hours go:**
  - **Waiting for you to check:** median **8.6 hours** between "ready" and your Looks right. 12 items wait there
    now.
  - **Stalls:** the Mac sleeping, clashes with main, a test run that grew to the whole suite.
  - **Only one Mac working:** the other Mac has taken no work since yesterday morning, because its disk is too full.
- **Steps 1–6 of the GitHub plan don't make this Desk faster.** They give flexibility and safety. Step 4 makes each
  change slower to reach your app. Details below.
- **The fixes that would help most are small:**
  - free about 3 GB on the other Mac;
  - stop clashes on files Cue rebuilds itself;
  - stop a new test file from running the whole suite;
  - keep the Mac awake during test runs;
  - install sooner after an item lands.

## Where the time went (minutes, last two days)

| Stage | Items | Median | Mean | Total | What it is |
| --- | --- | --- | --- | --- | --- |
| Waiting to be picked up | 54 | 0 | 26 | 1,391 | Held back by "3 at a time" or by `after:` chains |
| Working (picked up → DONE) | 46 | 37 | 139 | 6,388 | The session's work, plus every stall and round |
| Check and land (DONE → on main) | 43 | 2 | 4 | 169 | The landing line, its checks, the commit, the push |
| Build, install, restart | 34 | 32 | 46 | 1,576 | The 30-minute batch timer plus the build |
| DONE → ready for you | 45 | 34 | 39 | 1,748 | The two rows above together |
| Ready → your Looks right | 34 | 516 | 441 | 15,003 | Your checking |

These cover what the item asked about, with these limits:

- **Waiting for a copy:** never a separate wait. No item waited for a free copy; every pickup wait was the
  "3 at a time" cap or an `after:` chain.
- **The landing line:** 2 minutes median. The one long one was #1504, 40 minutes behind other landings.
- **Checks:** the three landing checks take 1–4 minutes together.
- **The full run:** 2 h 40 min for the one run of every test whose times are kept (08:40–11:20 UTC today). It
  happens after landing, so it doesn't hold an item up directly. Indirectly it does:
  - it uses this Mac's processor while sessions work;
  - a red run closed main once (#1499).
- **Build, install, restart:** the one install log kept shows the build alone taking **23 minutes** (21:37 to 22:00
  last night). Cue waits up to 30 minutes after the first item lands before it installs (`INSTALL_EVERY_MS`).
- **The other Mac:**
  - nothing waited on it answering;
  - it has refused all work since about 08:30 yesterday. It has 6.9–7.7 GB free, and a new session needs 10 GB;
  - every one of the last 12 items said so and ran on this Mac instead;
  - before that it carried 11 of the items above.

### The stalls, by cause

Most of the working time above isn't working:

- **Clashes with main on files Cue rebuilds itself:** 7 rounds on 5 items (#1480, #1495, #1501, #1513, #1516).
  The files were `docs/dev/inventory.md`, `src-tauri/src/startup/mod.rs` and the screenshot baselines under
  `tests/ui/baseline/`.
  - #1516 clashed three times in one evening (about 1 hour lost).
  - #1513 clashed at 20:01 and sat until 06:45.
  - The inventory is regenerated at every landing anyway, so its clashes are pure waste.
- **The test run grew to the whole suite:**
  - #1540's card run fell back to every test because it added a new test file. It timed out, then the Mac slept
    mid-run, so 5½ hours passed before it said DONE.
  - #1541 waited all that time behind it (`after:`).
  - #1540's session avoided a second fall-back only by putting new tests in an old file.
- **The Mac slept or the night passed:**
  - #1491 stopped on a server error at night: 6 hours;
  - #1527 was picked up at 00:36 and landed at 06:05;
  - #1524 and #1526 were installed 4½ and 5½ hours after landing, overnight.
  - No one was checking overnight, so these cost little in practice. #1540's didn't: it started a chain.
- **The app build failed at install:** once (#1521: a name missing from the code). A round of about 1½ hours.
- **Waiting on you mid-item:** #1514 and #1485 (release go-ahead). That's your choice, not a delay.

## Do steps 1–6 of the GitHub plan help speed?

| Step | Faster? | Why |
| --- | --- | --- |
| 1. Check the merge queue is available | No | A ten-minute check. |
| 2. Make landing by pull request safe | No | Safety only. It adds GitHub calls. |
| 3. Start each item from GitHub's main | No | One more fetch per start and per DONE. It changes what an item starts from, not when. |
| 4. Land through GitHub's merge queue | **No: slower** | Today an item is on main 2 minutes after DONE. Through the queue it waits for a full test run on GitHub first. Cue's tests don't build on Linux yet, and on a Mac they take hours. The app is still built and installed on this Mac afterwards. |
| 5. Pull requests from items on another Mac | No, for speed | Landing here takes 2 minutes. What stops the other Mac is its disk, not landing. It does free that Mac from depending on this one. |
| 6. Try it on a throwaway repository | No | A test of the plan. |

One part of the plan does help speed, and it doesn't need the merge queue. **Moving the full test run off this Mac**
(#1544: Cue's tests on GitHub) frees this Mac's processor for 2 h 40 min after each round of landings. A setting
can do much the same today without GitHub: the full run can be sent to the other Mac (Desk settings, full run on),
once its disk has room.

So the GitHub steps are worth doing for flexibility (several Desks and machines, one main) and safety. They will not
make your changes reach you sooner, and step 4 makes each one later.

## What would help most, ranked by time saved

1. **Free about 3 GB on the other Mac** (or lower the 10 GB a new session needs).
   - That Mac has taken nothing since yesterday morning, so everything has run on one Mac: up to 3 sessions, their
     builds, the card runs, a 2 h 40 min full run and a 23-minute install build.
   - Two Macs means items wait less to be picked up (1,391 minutes total in two days) and each run is faster.
   - Expected saving: the largest of the five, and it costs minutes. Something only you can do on that Mac.
2. **No clashes on files Cue rebuilds itself.**
   - At landing, a clash only in `docs/dev/inventory.md` (rebuilt then anyway) or in screenshot baselines should be
     settled by Cue, not sent back.
   - Expected saving: about 1 hour per clash, 5 to 7 hours of item time in two days, and the overnight stalls they
     start.
3. **A new test file doesn't turn the quick test run into every test.** The card run should map a new file under
   `src-tauri/src/testing/tests/` to itself.
   - Expected saving: hours on each item that adds one (#1540 lost most of 5½ hours).
4. **Keep the Mac awake while a test run, full run or install is going.**
   - Expected saving: the overnight stalls, which hit chained items hardest (#1540, then #1541).
5. **Install sooner.**
   - The batch waits up to 30 minutes after the first item lands. When nothing else is about to land, wait 5
     minutes instead. Also look at why the install build takes 23 minutes on a warm build folder.
   - Expected saving: about 10–25 minutes on every item that changes the app. That is most of the 34 minutes from
     DONE to ready.

### What I would not do for speed

- **Raise "3 at a time" on this Mac alone.** It's already the busiest machine. Raise it only once the other Mac
  takes work again: per machine, not in total.
- **Drop the landing checks.** They take 2 minutes.
- **Anything in the GitHub plan**, for speed. See above.

### The part only you can speed up

The median time from "ready" to your Looks right is 8.6 hours, and you check in big batches: 18:32 on the 7th and
07:07 on the 8th. That is more calendar time than every other stage together. Cue can't change it. What would help:
- let plans and mock items close without a check;
- check a few at a time when the "to check" count passes five.

## How this was measured

- **Pickup:** the item's creation to when its holder got it.
- **Working:** pickup to the step where it reached landing.
- **Check and land:** that step to its commit.
- **Install:** the commit to the install step.
- **Ready:** landing to the review step, the moment it reaches "to check".
- **Your check:** review to done.
- **The other Mac:** each item's note on why it couldn't go there.
- **Full run:** the full-run record. **Build:** the install log.
- **Not available:** the Desk's change feed keeps only a day, and older install logs aren't kept, so the 23-minute
  build is one sample.
