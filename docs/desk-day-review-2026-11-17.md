# What went wrong on the Desk, 17 Nov

## The short version
Today about 15 items ran through the Desk. Every hard moment had the same root: many sessions edited the same shared folder at once, mostly the same files, and the Desk's commit step couldn't cleanly separate one item's work from the others'. Three things followed:
- the Desk broke in the installed app three times,
- items got stuck where only you could press a button,
- I, the Desk lead, couldn't do anything about it.

## What happened, in order
1. **One folder, many writers.** About eight sessions (cue-124, cue-180, cue-200, cue-202, cue-203, cue-213, cue-179 and two Codex sessions) all worked uncommitted in the same checkout. `ui/desk.js` and `src-tauri/src/hub/desk*.rs` were edited by almost all of them.
2. **Tests passed in the folder, the app got something else.** Installs build from main only, which is correct. But each session tested in the shared folder, where everyone's uncommitted files exist. So an item could be "done" and its tests green while main lacked a file its code needed.
   - You saw the old look come back (design B was never committed).
   - The Desk wouldn't open three times: 115c83d6, then c370c65c, then 57d72d4e. Each time, committed `desk.js` called functions that lived only in uncommitted files (`desk_approvals.js`, `desk_home.js`).
   - Two commits had to be undone after they took other sessions' half-done edits with them (61040c8f, 1f2d7a35).
3. **The commit step waited on other sessions, in a circle.** When an item finished, Cue waited for any other session touching the same files. After 15 minutes it stopped and showed "Try again".
   - #182 waited on cue-180, while #183 (cue-180) was queued after #182.
   - #184, #200 and #202 waited on #182.
   - Later #213 waited on cue-180 and cue-180 waited on #213.
   - It also blamed the wrong session once: it named cue-180 for a desk/mod.rs edit that a Codex session made.
4. **Nobody but you could break the circle.** An item in that state shows only "Try again", never Looks right, and Cue silently ignores the Desk lead's routes for it. So the only control was your button, and pressing it changed nothing until the other session committed.
5. **Sessions kept ending their turns while waiting.** I got 53 "stopped with no DONE" notices today. Most just said "waiting for the build", "waiting for others to commit" or "waiting on tests". Each one cost a turn and a re-route, and none of them needed you.
6. **My own mistakes added to it.**
   - I told you Looks right would show when it couldn't.
   - I wrote routes in the wrong format once, so none of them went out.
   - I didn't check main myself after each "fixed" until late.
7. **How it got clean.** At 21:45 cue-180 committed everything left uncommitted in one go: 8089ad86, 164 files, including `work/*.html` mocks. Then it merged #183 (394be0db). That cleared the circle, but nobody reviewed that commit. main is 13 commits ahead of GitHub and nothing is pushed.

## About the "Ask me before" box
That box is #183. You said yes to merging it earlier ("Yes, all three"), and the box asking once when a Desk starts is what its done-when describes. If you don't want it, it can come out.

## What would fix the structure (not started; your call)
1. **One clean copy per item.** Each item works in its own worktree off main and lands as one complete commit. No shared uncommitted files, so no waiting on others, no half-commits and no cross-blame. This is the main fix; the rest is guard rails.
2. **Check the commit, not the folder.** Before an item reaches you, load main's window in a clean copy and refuse a commit that calls code main doesn't have. Part of #213 (probably inside 8089ad86, not checked).
3. **Waiting isn't stopping.** "Building", "waiting on a commit" and "tests running" become states the Desk shows, not stops that wake the lead or you.
4. **The lead can act on a stuck finish.** It can see the wait, reorder it or retry it, so "Try again" is never only yours to press.
5. **One writer per hot file.** Until (1) exists: at most one open item touching `ui/desk.js` at a time.

## Open things to know
- 8089ad86 bundles unreviewed work from several sessions, though it builds and is installed. Pushing to GitHub waits for your yes.
- I haven't checked whether #213's work is inside 8089ad86, or whether it catches the "missing function" case.
