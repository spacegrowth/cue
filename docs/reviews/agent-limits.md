# Every limit on what Desk leads and sessions may do or say (#2184)

Read on 2027-01-01 at 08216b303. Nothing in the app was changed for this doc. Paths are under `src-tauri/src/` unless
they start with `ui/`, `docs/` or `.claude/`. It builds on docs/reviews/enforced-rules.md (#1843, read 2026-12-20),
checked again against the code as it is now. A second reviewer on another model challenged every line; section 13 says
what it changed and where the two still disagree.

**How to read it:**
- Sections 3 to 10 hold the limits that protect or cost the most, one row each.
- The appendix lists every other refusal text in the code, one line each, by file.
- A limit in neither place wasn't found.

## The short list

**Decide these first.** The first two can let an irreversible step through. The next three are faults you have already
hit.

1. **A hook that can't start lets anything through (F1).**
   - What happened: 42 times in 5 weeks this Mac ran out of processes, the hook couldn't start, and the call went on
     unchecked. That includes a push or a delete.
   - Suggest: a fallback that asks, in the agent's own settings, for the kinds Ask me before covers.
2. **With "Lead hands work off" switched off, the lead may edit Cue's settings, its database and Claude Code's settings
   (T12).**
   - Those settings hold every other switch.
   - Suggest: guard those three files whatever the switch says.
3. **Two different items refused as one request (L4).** Since #2127 (2026-12-31), the lead's second ITEM from one message
   of yours is taken as the first when the titles share most words, or when every word of the shorter title is in the
   longer one.
   - At that strength nothing is filed. The rest of the line (checks, the way it lands, what it follows, a release yes)
     goes onto the *first* item.
   - Cue's answer tells the lead to say `why: not #N` to get it filed, but the code never reads that at that strength.
   - On a turn Cue started, "one message" means the last message the Desk filed from in the past 24 hours.
   - Suggest:
     - Fix the answer and the applying now.
     - Hold and ask at every strength instead of taking the line.
     - Use the 24-hour stand-in only on the first turn after a compaction, hand-off or restart.
     - A word-for-word identical title stays one item.
4. **A pull request waiting on you: no link where it waits, and the wrong list named (Case A).**
   - Where it is: Needs you and the item page, never the Inbox. Its link is two clicks away (Open, then Open the PR).
   - What goes wrong: the lead is told "tell them if they ask", in a turn whose words go to Activity, and isn't told
     which list it's in.
   - Suggest: put Open the PR on the Needs you row. Say "Needs you", never "Inbox", in the lead's and the session's
     text.
5. **"I'll let you know when it lands" ends up in Activity (Case B).**
   - Why: only your words set a notice.
   - Suggest, in two steps: first Cue answers a promise it won't keep with "nothing will tell them; say where it will
     show". Then, if that fires often, a promise in a reply to you sets the notice for the items it names, shown to you
     with Undo.

**Then, one at a time:**
- Say what the Inbox caps dropped (I5, I6).
- The plain-words filter on check lines (D8).
- What counts as a delete (T3).
- Sessions on one Desk asking each other (P4, P5).
- Raise the cap of 3 "tell me when it lands" per item (I7).
- Six places where two instruction texts disagree (W-C1 to W-C6).
- Three smaller faults (F2 to F4).

**Keep as they are:**
- Ask me before, with `gh pr merge` counting as a push to main, and its Away hold.
- A yes counts only in your words.
- Private words stop a push or landing.
- Each item stays in its own copy.
- The stale-index check.
- The lead and its crew only read and hand off.
- Cue merges a PR only when the Desk says so.

**What the second reviewer changed:**
- It found the two holes at the top of the list (F1 was filed as "whenever convenient", and T12 was thought to have no
  switch).
- It found that L4 applies the refused line to the other item, and that its way out is broken.
- It corrected 18 other facts.
- It added about 20 missed limits and the appendix.
- It turned four suggestions (Case B, T3, D1, I7) into safer ones.

See section 13.

### The starting view, tested

The view was: hard stops only where a mistake can't be undone or leaks something (push to main, release, delete,
private words), and judgment for the rest. Tested line by line, it needs two additions and has one deliberate
exception:

- **Add "or wipes other sessions' work unseen".** The copy guard (T5), the stale index (T9) and putting back shared
  files (T7) guard things that are undoable in principle. But they silently lose *other* sessions' uncommitted work,
  and nobody sees it in time to undo.
- **Add "or burns the Mac or your attention".** Tests off (T8), the lead's 2 crew (P1), sessions starting 3 at a time
  (C1) and the Inbox caps (I5) are hard for cost, not for harm. They stay hard because the thing they cost is shared.
- **The lead's "your yes only in your words" rules (Y1 to Y6) are hard though nothing in them is irreversible.** They
  are what keeps the lead from approving its own sessions' pushes and deletes, so they guard the irreversible stops.
- **The exception:** Case B's second step lets the lead's words (its promise) put something in your Inbox. That runs
  against Y2 and Y4. It is acceptable only if the promise is in a reply to your message, names the items, and shows
  to you with Undo when made.

## 1. How this was read, and what the counts can and can't show

- **Code:** the hook and guard (`hook/`, `hub/guard.rs`, `desk/hub/lead/lead_guard.rs`, `lead_shell.rs`), the copy
  and test guards, every parser that refuses, skips or holds a line, the landing gates, and the named caps and timers
  in `hub/`, `desk/` and `hook/`.
- **Instructions:**
  - the lead's skill text (`desk/lead_skills/*.md`)
  - the item brief every session gets (`desk/mod.rs` `handed_words`)
  - the crew-lead text every session gets (`hub/team/out.rs`)
  - the Away and pause prompts
  - the repo's skills (`.claude/skills/`)
- **Settings:** the repo's `.claude/settings.json` has an allow list only: no deny list and no hooks. All refusals come
  from Cue's own hook and parsers.
- **Logs (read only, nothing copied out or sent):**
  - This Mac's session transcripts from 2026-12-03 to 2027-01-01: 256 transcripts, 117 with at least one limit
    firing. Older ones are deleted after 30 days.
  - The hook's log: only 2.4 days, event names only, never the decision.
  - Counts are lower bounds.
- **What this Mac can't show:**
  - The Desk lead and Cue's database run on another Mac. So every lead-facing limit (INBOX refused, ITEM repeat, a lead
    line refused) reads **"not seen here"**. That doesn't mean it never fired.
  - The three named cases are traced to code. Their events of 2027-01-01 aren't in this Mac's logs.
- **"Stopped helpful"** is a judgment from 3 to 10 samples per kind (every sample for the hook), not a measurement.
- **The order in section 12 rests on the code reading and on the faults you hit, not on counts.** Only D2 (44) and D8
  (40) are rows where the count itself argues for a change.
- Examples are made up.

**Columns:**
- *Kind*:
  - **Hard**: code refuses; the call is denied or the line does nothing.
  - **Soft**: it warns or asks again and goes on.
  - **Silent**: capped or dropped with no notice.
  - **Words**: only an instruction.
- *Setting*: what turns it off or tunes it, or "none".
- *Seen here*: times it fired in this Mac's logs over the 5 weeks, and the share that stopped something helpful.
- *Suggest*:
  - **Keep**
  - **Loosen**, with what replaces it
  - **Remove**
  - **Fix**: a fault, not a choice

## 2. The three cases the item names

### Case A: a pull request waiting on you, with no link or the wrong list named

- **Where it shows:** a PR on a Desk that merges by hand is marked waiting on you when it's green. It's marked the same
  when it's behind, needs a review, is a draft, or has commits Cue didn't push (`desk/hub/landing/pr_stand.rs:119-134`,
  `pr.rs:232`).
  - The window puts it in **Needs you** and marks it "you" on the Items list (`ui/desk/desk.js:289`).
  - The Needs you row has **Open**, which opens the item (`ui/desk/needs_you.js:54-56`). The PR's link is the **Open
    the PR** button on the item page (`ui/desk/page.js:770`).
  - It is never an Inbox message.
- **What the lead is told:** once, with the link, ending "It shows as waiting on them; tell them if they ask"
  (`pr_stand.rs:200-212`, #2013).
  - It comes as Cue's message, so anything the lead writes back goes to Activity.
  - `lead_skills/landing.md:40` says "its row says it's ready", not which row.
- **What the session is told:** "Once it's open nothing about it waits on you" (`pr_stand.rs:141`).
- **Nothing strips links.** `hub/inbox.rs:347` only splits and cuts. An `INBOX: … | needs: merge the PR` line with the
  link would pass. But "tell them if they ask" steers the lead away from sending one, and "never news" (I1) makes a
  green PR look like news.
- **Result:** the lead, guessing from "waits on you", can say "see your Inbox" when the PR sits in Needs you.
- **Kind:** an instruction and routing gap, not a hard stop.
- **Who may merge:**
  - Cue merges only when the Desk is set to merge when checks pass (D9).
  - A session or helper running `gh pr merge` is stopped by Ask me before, which counts it as a push to main
    (`desk/one_way.rs:455`).
- **Suggest:**
  - Put **Open the PR** on the Needs you row, for every waiting state, not only green.
  - The lead's notice and `landing.md:40` say "it's in Needs you and on the item page", never "the Inbox".
  - The lead may answer with the link in chat when you ask.
- **If the fault came back:** a lead or session reply naming "Inbox" for an item waiting on a PR. A test on the
  notice's text can catch the wording.

### Case B: the lead's "I'll let you know" that goes to Activity

- **Only your words set a notice.** `desk/notify_ask.rs:97`, `desk/hub/lead/notify.rs` (#1761).
  - The lead's own promise is read only to pick which items, once you asked (`notify_ask.rs:153`, used at
    `notify.rs:124`).
  - A "tell me" of yours that names no item waits 1 hour for the lead's reply to settle which, then lapses
    (`notify.rs:18`).
- **The later news comes in a turn Cue started,** so by design every word of it goes to Activity (#1439,
  `core.md:72,81`).
- **If the lead tries to keep its promise with INBOX,** `inbox_rule.rs:41` refuses it (#2007):
  - "it's news"
  - or, quoting its own promise, "isn't the user asking to be told"
- **A promise about something that isn't an item** ("when the other Mac is back") has no way to be kept at all.
- **Kind:** hard stop plus routing.
- **Suggest, in two steps:**
  1. When a lead's reply to you promises a later message and no notice is set, Cue answers the lead "nothing will tell
     them; say where it will show instead", and counts it.
  2. If that fires often: the promise, in a reply to your message, sets the notice for the items it names, shown to you
     with Undo when made. See the exception in "The starting view, tested".
- **If the fault came back:** step 1's count.

### Case C: two different items refused as repeats of one message (2027-01-01)

- **The check:** `desk/hub/turn/said.rs:219` runs `same_message::same_work` (`same_message.rs:72`, #2127, landed
  2026-12-31). It runs on every ITEM line the lead writes, except one filed from a loop run. It compares the new title
  only with items filed from the same message of yours.
  - **Same work:** the same title, or every meaningful word of the shorter title in the longer one, 2 words or more
    (`:83`). "Inbox links" and "Inbox links for pull requests" are one item to it.
  - **Same work too:** word overlap of 0.75 or more (`SAME`, `:13`).
  - **What then:** nothing is filed, and the rest of the line is applied to the earlier item (`said.rs:219-252`): its
    check lines, the way it lands, what it follows, a release yes. A `#new` ROUTE later in the same reply then acts on
    that item too.
  - **The way out that doesn't work:** Cue's answer ends "If it's different work, say the line again with | why: not
    #N" (`said/item_said.rs:61`). `same_message.rs:86-91` returns before reading it, so the lead gets the same result.
  - **The middle band, 0.25 to 0.75:** the line is held, and `why: not #N` does work there.
- **The stand-in:** when the turn answers no message of yours, the last message the Desk filed from in the past 24 hours
  stands in (`the_message :48`, `last_filed :53`, `LATELY_MS :17`).
  - The code's comment means this for compactions, hand-offs and restarts. The code applies it to every turn Cue
    started: a session's TO LEAD, a Cue notice.
  - Done and dropped items count.
  - A turn that carries on your request by a direct chain counts as yours (`desk/hub/stall/unstick.rs:398`, #1534).
  - An item filed on a stand-in turn gets no "filed from" at all, so it's never compared later.
- **Kind:** hard stop.
- **Seen here:** not seen; the lead runs on the other Mac.
- **Suggest:** see L4.
- **If the fault came back:** two items with overlapping titles from one message, open at once. The Desk block already
  lists what one message filed. A test can pin "two titles, one message".

## 3. Refused tool calls (the hook and the guard)

Order of checks (`hub/guard.rs:37`): the lead and crew guard, then the copy guard, then the tests guard, then Ask me
before. The first three refuse at once.

| # | Limit (where) | Came from | Kind · setting | Seen here | Without it | Suggest |
|---|---|---|---|---|---|---|
| T1 | **Ask me before** (`desk/one_way.rs:35-48`, `hub/guard.rs:87-124`, `hook/mod.rs:503-522`). Kinds: push to main, push any branch, release, delete. A project never set asks only before a push to main; the first-time question ticks main, release and delete. Release means a release script, `gh release`, a package publish or a tag (`--dry-run` passes). `gh pr merge` counts as a push to main (`:455`) | #183 | Hard · "Ask me before" per project | 0 direct refusals | Irreversible steps run without you | **Keep** |
| T1a | **Deploying and Files outside the project**: told to sessions as things to ask about, never checked (`one_way.rs:38,41`, `offered: false`) | #183 | **Words** · none | — | — | **Keep as words**; Cue says plainly it can't tell one apart |
| T2 | **Held while Away**: Ask me before steps are held until you allow them, then must run within 24 h (`desk/hub/away/away_holds.rs:14,38`). "Don't get round it or try another way" is words only | #406: overnight sessions stopped dead or ran the step | Hard · Away on/off | 23, ~60% helpful | A delete runs while you're away | **Keep the hold; narrow what counts as a delete** (T3) |
| T3 | **What counts as a delete** (`one_way.rs:325,355,417-442,520-524`): `rm`, `rmdir`, `unlink`, `shred`, `trash`, `find -delete`, `git rm`, `git clean -f`, `git branch -D`; the SQL words for deleting rows, dropping a table, database or schema, or truncating, matched in each command part's own text. Heredoc text and Edit/Write file text are not matched. Deletes in temp folders, or of a file the same command wrote, pass | #183, #398; build folders let through by #2097 | Hard · "Deleting files, except what can be rebuilt" | Of T2's 23: 4 were a grep or a shell text edit whose words only *contained* the SQL words, ~11 were files inside the item's own copy. Writing this doc, a read-only search for those words was held too | — | **Loosen**: don't match the SQL words when the command part's program only reads (grep, rg, cat, sed -n, head, git log/show/grep). For files, treat git-**ignored** paths inside the item's copy as rebuildable; a session's new, untracked source still asks |
| T4 | **Push to main from another Mac always asks** (`hub/guard.rs:103-109`) | #595 | Hard · none | 0 | Unchecked commits reach the remote | **Keep** |
| T5 | **An item stays in its copy**: no edits or git outside it, no `git worktree add`, no switching branch (`desk/hub/landing/copy_guard.rs:356`) | #483, after #455/#456 | Hard · "Where an item works" | 0 | Work mixes and is lost unseen | **Keep** |
| T6 | **Copy not ready**: no edits before its copy exists (`copy_guard.rs:334,341`) | #567; #2016 | Hard · "Items at once" | 0 | Edits are left behind in the shared folder | **Keep** |
| T7 | **Putting back shared-folder files** needs your yes naming them (`copy_guard.rs:227-233`) | #2016 | Hard · none | 0 | A session wipes others' uncommitted work | **Keep** |
| T8 | **Tests off / only changed tests** (`desk/test_runs.rs:374,382`, `hub/guard.rs:61-64`): hard only for a session holding an item at work **on this Mac**; words elsewhere | #942 | Hard here, words elsewhere · "Tests" per Desk | 0 | The Mac crawls | **Keep** (your yes passed on lets one run through once) |
| T9 | **Stale git index**: no commit from an index older than HEAD (`desk/hub/landing/stale_index.rs:215`) | #807, after #796 | Hard · none | 0 | A commit undoes others' commits | **Keep** |
| T10 | **The lead and its crew only read and hand off**: no edits in project folders, git writes, tests, installs, builds or database writes (`lead_guard.rs:131,206`, `lead_shell.rs:432-488`). Runs for a lead on another Mac too | #1864 | Hard · "Lead hands work off" (the lead may turn it off only on your words) | not seen here | The lead is busy when you write, and its changes skip the check | **Keep** |
| T11 | **The lead can't start its own subagent** (`lead_guard.rs:212`) | #1864 | Hard · same switch | not seen here | The lead's turn blocks while it waits | **Keep** |
| T12 | **Cue's settings, its database and Claude Code's settings are yours** (`lead_guard.rs:143,153`, `lead_shell.rs:472`). Only while "Lead hands work off" is on (`lead_guard.rs:177`); on another Mac the Cue-settings check is skipped (`:150-152`) | #1864 | Hard · **same switch** | not seen here | A lead edits the settings that hold every other switch | **Fix**: guard those three whatever the switch says |
| T13 | **An agent's own screens aren't sent** (`/name` commands only its terminal shows; `hub/terminal_only.rs:114`, `hub/pi_commands.rs`, `hub/codex_commands.rs`) | 22bd6f31b | Hard · none | 0 | The message looks sent and goes nowhere | **Keep** |
| T14 | **Cue's git never runs a repo's programs**, with a 20 s and 4 MB cap (`safe_git.rs`) | 79e453db3, c3bca45e9 | Hard · none | 7 "couldn't read its commits: it took too long", all to one session | A cloned repo runs code on your Mac | **Keep; fix the repeat** (F2) |
| T15 | **If Cue can't be reached**: never reached, the local hook passes the call on to the agent's own prompt; reached then gone 15 min, it denies. The remote hook denies after 10 min of silence (`hook/mod.rs:34,498-505,565`; `~/.cue/cue-hook`, #2079) | 950baa8ba; #2079 | Fail-open only when never reached · none | see F1, F4 | — | **Keep**; F1 is the real gap |
| T16 | **Cue allows without asking**: a new folder or branch in the item's own copy, a write in the session's scratch folder (`hub/guard.rs:21-26`, `hook/mod.rs:445-455,475`) | #720 | allow · none | — | Overnight work waits on harmless prompts | **Keep** |
| — | Claude Code's own auto-mode classifier (not Cue's) | — | Hard · Claude Code's setting | 10, ~40% helpful | — | Out of scope; noted only |

## 4. Your yes, and what only you decide

| # | Limit (where) | Came from | Kind · setting | Seen here | Without it | Suggest |
|---|---|---|---|---|---|---|
| Y1 | **Only a clear yes counts**: "ok", "go" or "fine" inside a sentence is no yes (`desk/hub/away/yes_words.rs`) | #2080 | Hard · none | not seen here | A held delete goes on an aside | **Keep** |
| Y2 | **A yes through the lead** only from your message saying yes to that kind; never the lead's judgment or a session's request (`yes_by_lead.rs`) | #1293, #1982, #2009 | Hard · none | not seen here | The lead approves its own sessions' pushes | **Keep** |
| Y3 | **How long a yes stands**: given early, 2 h; the agent's own second ask, 2 min; a release, 1 h (12 h for its item); a yes to "ask less", 2 h (`yes_by_lead.rs:165`, `hub/said_yes.rs`, `desk/settings_less.rs:185`) | #2009, #1219, #1297, #2097 | timers · none | — | You're asked twice | **Keep** |
| Y4 | **Asking less needs your own words**: turning off an Ask me before kind, letting deletes through, turning off hands-off (`desk/asks_less.rs:225`) | #2097, #2106 | Hard · none | not seen here | A lead asks itself out of your approval | **Keep** |
| Y5 | **Only you switch the private-words check and Looks right / Send back** (`desk/lands_lead.rs:63-76`) | #1747 | Hard · none | not seen here | The lead turns off the leak check or passes its own work | **Keep** |
| Y6 | **Trusting a folder on another Mac waits on your press** (`lead_trust.rs:72`) | #2106 | Hard · none | not seen here | A lead trusts a folder for you | **Keep** |
| Y7 | **Your words, quoted, must be yours**: UNPARK, a yes passed on by NOTE, an ANSWER to a permission prompt are refused if the quote isn't in your message (`desk/unpark_said/quote.rs`; `core.md:66,68,69`). LOOKS RIGHT, CLOSE, DROP and UNPARK only on your words | #1032, #1296, #1785 | Hard · none | not seen here | The lead acts for you on its own reading | **Keep** |
| Y8 | **Away: what always waits for you**: Ask me before steps, picking a mock, Looks right; "what" questions and routing to a session not on the Desk are refused by default (`desk/hub/away/away.rs:12-22`, `desk/hub/core/members.rs:60`) | #361, #1851 | Hard · Away rules per Desk | not seen here | Taste or approval decided while you're gone | **Keep** |
| Y9 | **A settings line out of range or unknown is refused** (`desk/hub/lead/lands.rs:66`) | #381, #1551 | Hard · — | not seen here | Bad values saved | **Keep** |

## 5. What may reach your Inbox, chat and Activity

| # | Limit (where) | Came from | Kind · setting | Seen here | Without it | Suggest |
|---|---|---|---|---|---|---|
| I1 | **News is refused** (`desk/hub/lead/inbox_rule.rs:41-80`). A lead's INBOX must ask you something ("?"), say `needs:`, or be something you asked to be told, found in your words within 30 days. A "when #N lands" line is news however it's worded | #2007: a week of "disk has room", "installed", "release out" (docs/inbox-review.md) | Hard · none | not seen here | The Inbox floods again | **Keep**; Case B's steps |
| I2 | **Told once** (`inbox_rule.rs:59` for a quote, `hub/inbox.rs:195` for a title), unless your words say every, each, whenever, always or anytime | #2007 | Hard · none | not seen here | Repeat pings | **Keep** |
| I3 | **A bare pick is refused**: "B or C?" with no meaning for each, no item number or link (`inbox_rule.rs:66`, `desk/hub/turn/pick_explain.rs:213`) | #2149 | Hard · none | not seen here | Unreadable picks | **Keep** |
| I4 | **One message per thing**: the same title or item replaces the last (`db` `inbox_put_folding`, `hub/inbox.rs:171`); the same words another session already has in the Inbox count as one (`:162`) | #1674 | Hard · none | — | Reminders pile up | **Keep** |
| I5 | **3 INBOX lines a turn, 5 a loop run** (`hub/inbox.rs:15-16`) | #1513: a loop flooded the Inbox | **Silent** · none | — | A loop floods | **Loosen**: keep the caps, tell the sender what was dropped |
| I6 | **Title 120 characters, message 2000, 6 files, 25 MB a file** (`hub/inbox.rs:18-21`, `hub/inbox_files.rs:10`) | #1513 | **Silent** (cut or left out) · none | — | — | **Loosen**: same, say what was cut |
| I7 | **At most 3 "tell me when #N lands" waiting per item** (`desk/hub/lead/inbox.rs:15`) | #1523; neither its commit nor the code gives a reason | Hard · none | not seen here | A runaway lead piles them up | **Loosen**: raise to 10, keep a bound |
| I8 | **A session's or helper's INBOX: "never write one unasked"** (`hub/team/out.rs:24`) | #1513 | **Words**: the #2007 check runs only on lead lines (`hub/inbox.rs:184`) | — | A session sends news the lead would be refused | See W-C2 |
| I9 | **A PR waiting on you shows in Needs you, not the Inbox** (Case A) | #2013 | routing · none | — | — | **Fix** (Case A) |
| I10 | **A turn Cue started goes to Activity**; once the lead answers a question of yours, later news on it is Activity's (`core.md:72,81`; `ui/chat/who.js:144`) | #1439, #2027 | routing · none | not seen here | Your chat fills with the lead talking to Cue | **Keep**, with Case B's steps |
| I11 | **The lead's own machine warnings never go to the Inbox**; a low disk is told to the lead once a day (`desk/hub/landing/disk_low.rs`, `machines.md:13`) | #1996, #2117 | routing · "Clear them when free is under" | — | Two warnings for one disk | **Keep** |
| I12 | **A DECIDED on a push, release or delete goes to Decisions**, and to the Inbox only if it asks (`risk_inbox.rs`) | #1610, #2007 | routing · none | — | — | **Keep** |
| I13 | **What the lead is shown is cut**: a notice at 300 characters, an answer line at 200, your talk with a session at 160, a hand-off note at 4000 (`desk/feed.rs`, `desk/hub/lead/item_lines.rs`, `desk/hub/turn/talk.rs:15`, `desk/hub/lead/lead_place.rs`) | various | Silent · none | — | The lead's context fills | **Keep** |
| I14 | **The whole-Desk done list**: 60 items kept, 4 in full, 12 by number (`desk/hub/lead/desk_done.rs:40`) | #2084 | Silent · none | — | — | **Keep** |

## 6. Lead lines refused, skipped or held

| # | Limit (where) | Came from | Kind · setting | Seen here | Without it | Suggest |
|---|---|---|---|---|---|---|
| L1 | **A line in a code block or quote is skipped** (`desk/hub/turn/said.rs:360`) | #1597: examples in a reply were carried out | Hard · none | not seen here | Examples run | **Keep** |
| L2 | **A line not in its fixed form is refused** (`said.rs:352,356`) | #248, #1397 | Hard · none | not seen here | Lines dropped unseen | **Keep** |
| L3 | **Each line is carried out once**, also after a wake or restart; the last 32 turns a session are remembered (`desk/hub/turn/once.rs:16`) | #1172, #2073 | Silent · none | — | A restart re-runs old routes | **Keep** |
| L4 | **One message files one item** (Case C; `same_message.rs`, `said.rs:219-252`). 50 dropped items kept for it, not across a restart (`same_message.rs:19`) | #2127 | Hard · none | not seen here | The same request filed twice | **Fix now:** apply nothing from a matched line to the other item, and don't make it the reply's new item; read `why: not #N` at every strength except a word-for-word identical title. **Loosen:** hold and ask instead of taking the line; use the stand-in only on the first turn after a compaction, hand-off or restart (`desk/hub/lead/run.rs:434` knows that turn) |
| L5 | **One cause, one item; a repeat after its fix is marked Repeated** (`said/one_cause_said.rs:59,82`) | #1404, #1405 | Hard · none | not seen here | One failure filed many times | **Keep** |
| L6 | **A failed fix isn't reviewed by the session that built it** (`route.rs:260`) | #1405 | Hard · none | — | The author reviews itself | **Keep** |
| L7 | **The lead's DONE only on an item that's finishing**; the lead never closes items itself, Clear included (`said.rs:790-810`, `core.md:47,66`) | #337, #544 | Hard · none | not seen here | The lead closes items to be rid of them | **Keep** |
| L8 | **Routing checks**: unknown agent, model or machine; two items in one folder; routing to a closed, parked or checking item; `repo:` on the wrong machine (`said/routing.rs`, `route.rs:655-818`, `landing/remote_place.rs`, `landing/other_repo.rs`) | #336, #597, #1832 | Hard · none | not seen here | Work starts in the wrong place | **Keep** |
| L9 | **About 100 smaller refusals**, one per wrong use of a lead line (appendix) | see appendix | Hard · none | not seen here | Each guards one specific break | **Keep**; each already says what to write instead |
| L10 | **The Desk paused**: sessions stop at a safe point; routes, notes and new sessions are held. "Don't commit, push, undo or say DONE" is words only (`desk/hub/away/pause.rs:20,82`) | #366, #2175 | Hard and words · Pause | — | — | **Keep** |
| L11 | **Never answer a notice; never write "Nothing to do." or "Noted."; never LAND FIRST anything but the fix; never guess an unpark** (`core.md:72,80`, `landing.md:13`, `pause_park.md:8`) | #1866, #1389, #366 | Words (the unpark is also checked, Y7) · none | not seen here | Noise in Activity; the wrong item jumps the line | **Keep** |

## 7. Crew, helpers, and sessions asking each other

| # | Limit (where) | Came from | Kind · setting | Seen here | Without it | Suggest |
|---|---|---|---|---|---|---|
| P1 | **The lead has at most 2 crew at work, each stopped after 10 min, always on a light model** (`hub/team/members.rs:23,26,32`; `crew.md`) | #1864 | Hard · none | not seen here | The lead spends its turns and money running crews | **Keep** |
| P2 | **A session has at most N crew**: 4 when its Desk doesn't say, the Desk setting defaults to 3; Crew off means none; a name at most 40 characters (`members.rs:20,35,329,335`; `desk/lands_crew.rs:9`) | #1711 | Hard for Pi and Codex CREW lines, words for Claude's own helpers · "Crew members at once", Crew switch | — | — | **Keep** |
| P3 | **Rounds of fixes Cue sends a helper by itself** before the next review waits for you: 0 to 5, default 1 (`desk/lands_crew.rs:11-13`, `hub/team/review.rs`) | #1711 era | Hard · "Rounds of fixes" | — | A helper loops on its own | **Keep** |
| P4 | **Sessions swap facts only**: no asking another to run, push, delete, release or install, or handing out work (`desk/hub/turn/peer.rs:182`) | #1824 | Hard · none | 0 | Sessions get round the lead and Ask me before | **Keep** |
| P5 | **3 rounds a thread, one reply a round**; the thread closes after 30 min quiet; 5 min unanswered goes to the lead (`peer.rs:21,28,145`, `peer_hub.rs:16`) | #1824 | Hard · none | 2 "answered already this round" (~50% helpful), 3 "no open question" (~65%) | Two sessions talk in circles | **Loosen**: let a correction to one's own answer through; allow one unasked heads-up per pair per hour, shown in the thread's Activity line |
| P6 | **Only related items**: linked by a wait or filed from one another (`peer.rs:113-130`) | #1824 | Hard · none | 5, ~100% helpful (sibling items building against each other's interfaces) | — | **Loosen**: any open item on the same Desk and project, without waking an idle holder; an ask to an idle one goes through the lead |
| P7 | **TO LEAD only from a session holding an item; PICKED only on your own item** (`desk/hub/turn/heard.rs:112-203`) | #474, #864 | Hard · none | 2 "#N isn't an item", both naming the item the session held | — | **Keep; fix the lookup** (F3) |
| P8 | **Two Desks on one code**: a band unanswered 15 min, or a hold past 1 h, goes to you once (`desk/escalate.rs:25,27`) | #540 | timers · none | — | Two leads stall | **Keep** |

## 8. DONE, landing, merge and release

| # | Limit (where) | Came from | Kind · setting | Seen here | Without it | Suggest |
|---|---|---|---|---|---|---|
| D1 | **Private words stop a push or landing**: commit text, author or added lines with never-commit words, your names, or found names (`desk/hub/landing/push_check.rs`, `pr_checks.rs:78`, `trees.rs:573,615`, `desk/found_words.rs`) | #595, #650, #1038, #2035 | Hard · word lists in Settings; the lead can't turn the check off | 23: 9 in the public app repo, all right to stop; 14 in other projects, likely over-strict if those are private | A name leaks to a public repo for good | **Keep for public remotes. Loosen by the remote:** at push time Cue asks the host whether the remote is private; if so, your own names pass and never-commit words still stop it; if it can't tell, it stops as now |
| D2 | **A clash with main sends the item back** (`desk/hub/landing/trees.rs`) | #251 | Hard · none | 44, ~10% helpful (8 only in the append-only decisions log) | Broken merges on main | **Keep; loosen for files the project names as append-only**: join both sides' added lines, then run the item's check on the result |
| D3 | **Main shut while red**: after a failed full run only the traced item or LAND FIRST lands (`landing/main_closed.rs:74`) | #1380 | Hard · none | 19 reopened after main's run failed, ~15% helpful | Broken commits pile up | **Keep** |
| D4 | **Uncommitted work blocks the landing** (`landing/own_work.rs:381`, `remote_item.rs:463`) | #653, #481 | Hard · none | 9, ~40% helpful (a stray scratch file or junk folder) | Work left behind | **Loosen**: name junk-looking files apart and offer to leave them out |
| D5 | **The check fails at DONE** (check steps) | #251 | Hard · Check steps | 9, ~35% helpful (3 failed in the setup step, not the code) | Unchecked code lands | **Keep; fix the setup step** (packages missing in a fresh copy) |
| D6 | **DONE from another Mac must name its last commit** (`landing/remote_item.rs:681`) | #596 | Hard · none | 4, ~25% helpful | An older commit lands | **Keep** |
| D7 | **Helpers' uncommitted files send DONE back once** (`landing/helper_files.rs:143`) | #2037 | Hard (once) · none | — | Throwaway tests merge | **Keep** |
| D8 | **A check line in plain words** (`desk/mod.rs:183-230`): DONE is taken, but Cue asks again if the check line uses "copy", "landing", "landed", "holder", "spec", "branch", "worktree", "commit", "hook", "the owner", or names code | #668 | Soft · none | 40 (24 words, 11 code, 5 missing), ~55% helpful | You get jargon steps | **Loosen**: skip it on "Nothing to try" lines; allow a word inside quotes (the app's own on-screen text); take "landing" off since the app shows it |
| D9 | **Cue merges a PR only when the Desk is set to merge when checks pass** (`landing/pr_stand.rs:122`, `pr_auto.rs`) | #1893, #2013, #2110 | Hard · "How it lands" | — | A merge you didn't choose | **Keep** |
| D10 | **Push rules**: a project set to never push isn't pushed; no remote, a main that moved, a rebase that failed (`landing/push_main.rs:75-277`) | #1457, #1581 | Hard · when to push, per project (after each landing, ask first, never) | — | A forced or wrong push | **Keep** |
| D11 | **"Check before it lands" needs items in their own copies** (`desk/lands_try.rs:63`) | #2109 | Hard · "Where an item works" | — | A setting saved that never runs | **Keep** |
| D12 | **No-code items land nothing** (`landing/no_code.rs`) | #2037 | Hard · — | — | — | **Keep** |
| D13 | **Step and way caps**: 10 check steps, 5 ways, a way's name 24 characters, its "when" 300 (`desk/lands.rs:52`, `desk/ways.rs:15-19`) | #1483 | Hard · none | — | — | **Keep** |
| D14 | **A review reads a cut diff**: 200 000 characters, 200 untracked folders; a loop's review 150 000 (`hub/team/mod.rs`, `hub/loops/loop_review.rs`) | — | Silent · none | — | — | **Keep; say when it's cut** |

## 9. Caps, timers, and faults that look like limits

**On the Limits screen already** (`desk/lands_limits.rs:32-49`): free disk for a new session, queue wait, fresh-session
size, compaction size, idle sessions kept, stuck after, step and all-steps time, full-run waits, build-file sizes.
All **keep**.

**Fixed in code.** These limit what an agent may do or say. Of the roughly 170 named caps and timers, the rest are
plumbing (how often Cue looks, how long it waits on git).

| # | Cap (where) | Value | Came from | Suggest |
|---|---|---|---|---|
| C1 | Sessions starting at once (`hub/quiet.rs:11`) | 3 | #1344 | Keep |
| C2 | A loop's notes to the lead per run; carried notes (`hub/loops/loop_notes.rs:13,15`) | 3; 20 | c53d2d2b4 | Keep, say when capped |
| C3 | A stuck permission prompt (`desk/hub/stall/stuck.rs:18`) | 5 min | #502 | Keep |
| C4 | The lead's time to settle a cleanup question before it goes to you (`desk/hub/stall/stall.rs:304`) | 10 min | #182 | Keep |
| C5 | A whole Desk block every N messages (`desk/hub/lead/block.rs:153`) | 20 | #818 | Keep |
| C6 | How far back Cue looks for your talk with a session (`desk/hub/turn/talk.rs:12`) | 30 min | #2069 | Keep |
| C7 | A session not answering what the lead asked it for you (`desk/hub/turn/for_you.rs:259`) | a day | #2027 | Keep |
| C8 | A held step must run within (`away_holds.rs:38`) | 24 h | #406 | Keep |
| C9 | An idle session with no open item is closed (`hub/close_cold.rs:21,23`) | 3 days; 1 day if big | — | Keep |
| C10 | A loop retries after a usage limit (`hub/loops/runner.rs`) | 30 min | — | Keep |
| C11 | Names: a session 32 characters (`desk/session_name.rs`) | 32 | — | Keep |

**Faults, not limits.** They fire like limits and cost the same, but nobody meant them.

- **F1. The hook couldn't start 42 times** ("fork: resource temporarily unavailable"), and each call went on unchecked,
  a push or delete included.
  - Claude Code treats a hook that fails to launch as having no opinion.
  - *Fix:* for the kinds Ask me before covers, the agent's own settings ask too, as a fallback Cue writes. Then a hook
    that can't start falls back to a prompt, not a pass.
  - *If it came back:* the hook's log count drops while transcripts show tool calls.
- **F2. "Cue couldn't read its commits: it took too long"** went to one session 7 times, and it could do nothing about it.
  *Fix:* say it once, retry by itself, tell the lead, not the session.
- **F3. "TO LEAD: #N isn't an item"** came back twice, for the item the session itself held. Likely a lookup that
  misses another Mac's Desk. *Fix:* find it.
- **F4. The 20 "Cue went away while this waited on the user" refusals in early December** were a full-disk fault
  (#1716, fixed 2026-12-17), every one on a read-only command. Not seen since. Listed so nobody loosens Ask me before
  for it.

## 10. Words only: the instructions

**Fixed line formats** (words define them, code reads them): DONE, CHECK, PLAN, ABOUT, IF PICKED, PICKED, ITEM,
DECIDED, TO LEAD, ASK ITEM / REPLY ITEM / CHOICE, NOT DONE, PREVIEW, DESIGNS, INBOX, `Done with <name>`, and "one
question on the last line" (`desk/mod.rs`, `desk/summary.rs`, `desk/preview.rs`, `lead_skills/core.md`, `picks.md`,
`hub/team/out.rs`).
- **Keep all.** Each is how a reply turns into something you see.
- A wrong one is refused or asked again, never guessed at. The cost is length, not lost work.

**Instruction-only limits that cost the most:**

| # | Limit (where) | Came from | Costs | Suggest |
|---|---|---|---|---|
| W1 | **The lead's short answers**: first line and at most 3 more, no lists or tables (`core.md:79`) | #1626 | A table that would be clearer becomes lines | **Keep** ("How you write" picks it); add "a table is fine when you asked for one" |
| W2 | **Look over a helper's work at most twice, read-only, no runs** (`hub/team/out.rs:19`) | 2c6842a88 | A fix still wrong after round two goes on unreviewed | **Keep**; the landing check and full run are the backstop |
| W3 | **Helpers end a step past ~80k context; don't set their model** (`out.rs:16-17`) | #283, 030cdb168 | A job needing 100k is split; no lighter model for simple parts | **Keep the 80k as guidance. Loosen the model rule on its own step**: a lighter model for read-only searches (the lead's crew already runs on one, P1) |
| W4 | **Tests "changed": never the full suite** (`desk/mod.rs:251`) | #778, #780 | A session that suspects wider breakage can't check | **Keep** (the full run after landing covers it) |
| W5 | **The lead never runs anything in the background** (`core.md:3`); the rest of that line is enforced by T10 and T11 | #1031 | — | **Keep** |
| W6 | **Don't write to a session you're talking to; one answer per question, later news is Activity's** (`core.md:70,81`) | #2069, #2027 | A useful late correction from the lead is held | **Keep** (your words winning matters more) |
| W7 | **Never make up a finish time** (`core.md:78`) | #2084 | — | **Keep** |
| W8 | **No connection: don't stop, move, route or nudge** (`landing.md:12`) | #2126 | — | **Keep** |
| W9 | **Split real parts to helpers; never two on the same files; helpers don't commit; a list of steps goes one step per helper** (`out.rs:14-21`) | 030cdb168, 5254f17560e | A small two-part job pays for two helpers | **Keep** |
| W10 | **About 40 smaller "never / only" lines** in `core.md`, `landing.md`, `machines.md`, `other_desks.md`, `pause_park.md`, `loops.md`, `crew.md`, `picks.md`, the brief and the repo skills | various | Little each | **Keep**; fold duplicates when the texts are next edited |

**Where two texts disagree** (each sends a model one way, then another; fixing these changes wording only):

- **W-C1. Untested work.** The brief says tests go as `DECIDED (minor)` (`desk/mod.rs:334`). The crew-lead text, in the
  same session, says "not testing something" is a full `DECIDED:` (`out.rs:23`). *Fix:* skipped tests are minor, unless
  they'd have covered what you'll see.
- **W-C2. A session's Inbox.** The crew-lead text lets any session write `INBOX:` when asked (`out.rs:24`). The brief
  says reach you with a last-line question. The lead's rule says the Inbox holds only what's stuck. *Fix:* a session
  holding a Desk item tells the lead or asks on the last line; `INBOX:` stays for sessions with no Desk.
- **W-C3. No `NAME=` variables vs the commit recipe.** The brief forbids `NAME=…` (`desk/mod.rs:261`). The cue-desk-item
  skill (`.claude/skills/cue-desk-item/SKILL.md:25`) and Cue's own stale-index refusal (`stale_index.rs:211`) both say
  to use `GIT_INDEX_FILE=…`. *Fix:* both name a script instead.
- **W-C4. Worktrees.** The brief says "make no worktree of your own" (`desk/hub/landing/trees.rs:47,54`). The crew-lead
  text starts helpers with `isolation: "worktree"` (`out.rs:14`). *Fix:* the brief says "except your helpers'".
- **W-C5. Resuming a paused Desk.** `pause_park.md:9` limits PAUSE to when you ask and says nothing on resuming. The
  pause prompt allows resuming when you "would want it" (`desk/hub/away/pause.rs:82`). *Fix:* resume only when you
  ask, both places.
- **W-C6. Tests before DONE.** The cue-desk-item skill says always run the card tests; the Tests "None" setting says run
  none. *Fix:* the skill says "unless Tests is None".

## 11. What each change risks

| Change | What could come back |
|---|---|
| F1 fallback | A prompt on every push even when Cue is up, if the fallback isn't scoped to "hook failed" |
| T12 guard always | A lead with hands-off off can't fix a broken Cue setting for you: it asks you instead |
| L4 ask instead | #2127's duplicates, if the lead adds `why: not #N` by reflex; the identical-title rule is the guard |
| Case B promise | The lead putting news in your Inbox on its own words; Undo and the count watch it |
| T3 read-only programs | A write dressed as a read (`sed -i` is not `sed -n`); the list must be exact |
| D1 by the remote | A private repo made public later; the check runs at each push, not once |
| P5, P6 | Two sessions talking in circles; the round cap stays |

## 12. Order to change, one at a time

Each step is its own item, landed and watched for a few days before the next. Nothing here changes anything yet.

| Step | Change | If the old fault came back |
|---|---|---|
| 1 | **F1**: a fallback that asks when the hook can't start | The hook's log shows fewer events than the transcripts show calls |
| 2 | **T12**: Cue's settings, database and Claude Code's settings guarded whatever the switch | A lead edit to one of them in a transcript |
| 3 | **L4 fixes**: a matched line applies nothing to the other item; `why: not #N` read at every strength but identical titles | A test: two titles, one message, the second's checks stay off the first |
| 4 | **L4 loosen**: ask instead of taking; the stand-in only after a compaction, hand-off or restart | Two items with near-identical titles from one message, open at once |
| 5 | **Case A**: Open the PR on the Needs you row; the notice and landing text say where it shows | A reply naming "Inbox" for an item waiting on a PR |
| 6 | **I5, I6**: say what the Inbox caps dropped or cut | A loop run with more than 5 messages |
| 7 | **Case B step 1**: "nothing will tell them", counted | The count itself |
| 8 | **D8**: no check on "Nothing to try", quoted on-screen words allowed | The ask-again count per week |
| 9 | **T3**: SQL words ignored in read-only programs; git-ignored files in the item's copy rebuildable | A delete that went through unasked: `rm` in a transcript with no card |
| 10 | **I7**: raise the cap to 10 | An item with more than 10 waiting |
| 11 | **P5, P6**: peers on one Desk; one heads-up per pair per hour | A thread past 3 rounds |
| 12 | **W-C1 to W-C6**: make the texts agree | A reviewer finds two answers again |
| 13 | **W3**: a lighter model for helpers' read-only searches | A helper's wrong answer traced to its model |
| 14 | **D1, D2, D4**: private words by the remote; append-only joins; junk files | A name in a public repo's history; a lost line in the decisions log |
| 15 | **Case B step 2**, only if step 7's count warrants it | The lead's Inbox messages per week |
| — | **F2, F3**: whenever convenient | As in section 9 |

## 13. Review by a second reviewer

A reviewer on another model read the code and the first draft. It wasn't told which answers were wanted. It checked
the cited lines and ran `git log -S` on 23 origin strings. It couldn't check the log counts, and it stopped at its
context budget before a full sweep for missed limits, so the appendix was built after it from a search of every
refusal text.

**Taken as it said** (each checked in the code):

- *Two holes belong at the top:* F1 (filed as "whenever convenient") and T12, which the draft said had no setting but
  which only runs while "Lead hands work off" is on.
- *L4 is worse than the draft said:* a matched line is applied to the other item, and Cue's answer names a way out the
  code never reads. Both are now fixes, ahead of the loosening.
- *Other corrections:*
  - Loop findings skip the check (Case C).
  - What T3 really matches.
  - T1's default is a push to main only, and `gh pr merge` counts as one.
  - T8 is hard only on this Mac.
  - T15 fails open only when Cue was never reached.
  - P2's code default is 4.
  - W5 is enforced beyond this Mac.
  - W-C5 misquoted the skill.
  - C4 and C7 were mislabelled.
  - Case A's row has an Open button and covers more states than green.
  - I4's citation.
  - The origins of C2 to C4.
- *Missed limits added:*
  - the lead's crew stopped at 10 minutes
  - rounds of fixes (P3)
  - the quote check on your words (Y7)
  - the Away refusal of outside sessions (Y8)
  - the 25 MB file cap
  - the 1-hour lapse on a "tell me" naming no item
  - idle sessions closed after 1 or 3 days
  - Deploying and Files outside the project as words only (T1a)
  - what the lead is shown being cut (I13)
  - a review's cut diff (D14)
  - the lead's "never" lines (L11)
  - the crew-lead rules (W9)
  - the pause's words-only part (L10)
  - Cue's own allows (T16)
  - `crew.md` and `picks.md`
- *Suggestions changed:*
  - **T3:** exempt read-only programs rather than allow-listing database tools; only git-ignored files.
  - **Case B:** the "nothing will tell them" answer first, and the promise path named as an exception.
  - **D1:** by the remote at push time, not a saved switch.
  - **I7:** raise rather than remove, since no reason was found.
  - **W2:** keep at two.
  - **W3:** its own step.
  - **P5, P6:** a bounded heads-up, no waking an idle holder.
  - **D2:** only files the project names, then run the check.
  - **W-C3:** Cue's own refusal text is a second source.
- *Framing:*
  - The view gained "or wipes other sessions' work unseen" and "or burns the Mac or your attention".
  - Section 12 says it rests on the code, not the counts.
  - Steps that bundled a behaviour change with wording were split.
  - The "every limit" claim is now backed by the appendix.

**Where the two still differ:**

- **Case B's second step.**
  - *The reviewer:* do it only if step 7's count warrants it, since any promise path lets the lead grant itself an
    Inbox message.
  - *This doc:* you hit this fault, so the count will likely warrant it, and the step is worth deciding now with its
    three conditions.
  - Section 12 follows the reviewer's order and leaves the choice to you.
- **L4's identical-title rule.**
  - *The reviewer:* a word-for-word identical title should stay one item with no way out.
  - *This doc:* that's right for the lead's reflex, but a real second item can share a short title ("Fix the header" in
    two projects of one Desk). The answer should say "give it a different title", which the reviewer also suggests.
    So the two agree on the rule and differ only on whether it can ever bite wrongly.

## Appendix: every other refusal in the code, by file

Each line is a text Cue sends back when a lead or session line or call is refused. The rows above cover what each
guards. Unless a row above says otherwise, the suggestion is **keep**: each names what to write instead. `{}` marks a
filled-in part. Test files are left out.

- **desk/escalate.rs** (between Desks): a band line with no lead on the other Desk; "the user is asked already".
- **desk/holds.rs**: HOLD that names no code; UNHOLD of a code nobody holds; UNHOLD of another Desk's hold.
- **desk/lands_plan.rs:228**: "Not landed: the step …" when the landing commit lacks a step's script.
- **desk/move_desk.rs:28,47,75,80**: MOVE with no Desk, a wrong item, or an item at work.
- **desk/tell.rs:183-348**: TELL DESK with no other Desk on the repo, a wrong form, or a FINDING to its own project.
- **desk/test_runs.rs:374,382**: tests off; only changed tests (T8).
- **desk/hub/core/lead_told.rs:39**: the lead's PAUSE when the Desk is paused already, or RESUME when it isn't.
- **desk/hub/core/members.rs:60,141**: routing outside the Desk while Away (Y8); a line for a done or gone item.
- **desk/hub/landing/copy_guard.rs:334,341,356**: T5, T6.
- **desk/hub/landing/helper_files.rs:143**: D7.
- **desk/hub/landing/merge_land.rs:28**: D1 for a Desk that lands by merge: a private word anywhere in the item's own
  commit history.
- **desk/hub/landing/no_link.rs:17**: "Not pushed yet: no connection", pushed once it's back.
- **desk/hub/landing/other_repo.rs:95-114**: `repo:` refused: the wrong machine, your chosen start elsewhere, a COPY
  branch already named, a copy with work in it.
- **desk/hub/landing/own_work.rs:381**: D4 (files left in the main folder).
- **desk/hub/landing/pr_checks.rs:78**: D1 for a pull request.
- **desk/hub/landing/push_check.rs:41,57,58**: D1; "couldn't read the commits".
- **desk/hub/landing/push_main.rs:75-277**: D10 (13 texts: no remote, main moved, rebase failed, set to never push).
- **desk/hub/landing/put_back.rs:73,184**: PUT BACK that would drop lines (T7).
- **desk/hub/landing/remote_item.rs:463,471,504,567,681**: work on another Mac: uncommitted, can't compare, a commit
  email that isn't allowed, no shared history, DONE without the last commit (D6).
- **desk/hub/landing/remote_place.rs:251-321**: L8 (8 texts: folder in use, machine unknown or unused, `on:` without
  `-> new`, a path that isn't full).
- **desk/hub/landing/stale_index.rs:215**: T9.
- **desk/hub/landing/trees.rs:510,581,629**: a copy off its set branch; private words (D1); a clash (D2).
- **desk/hub/lead/desk_done.rs:277**: a "tell me when these are all done" line Cue couldn't set; the refusal
  carries why.
- **desk/hub/lead/inbox.rs:42,46**: I7; a "when #N" for an item not on the Desk.
- **desk/hub/lead/inbox_rule.rs:56-80**: I1, I2, I3.
- **desk/hub/lead/lead_guard.rs:64,65**: T10 to T12.
- **desk/hub/stall/lead_land.rs:127**: LAND refused; route it back to its session.
- **desk/hub/turn/features.rs:43-98**: FEATURE with no pieces, a piece already, or no such item.
- **desk/hub/turn/heard.rs:112-203**: P7.
- **desk/hub/turn/peer.rs:113-368**: P4 to P6 (8 texts).
- **desk/hub/turn/pick_explain.rs:213**: I3 for ASK.
- **desk/hub/turn/route.rs:184-818**: L6, L8. 17 texts: with you to check, parked, done, another Desk's, a new session
  already starting, reopen refused, waiting on your answer.
- **desk/hub/turn/said.rs:53-660**: an item following itself, a missing or other-Desk follow; CONTEXT other than keep;
  LAND FIRST on an unfit item; TITLE and SEE on no such item.
- **desk/hub/turn/said/**: ABOUT, SHOW, LOOP (needs goal and done when), STOP (no turn), `#new` with no ITEM before it,
  a duplicate session name, CONTEXT keep on no such session, and the routing texts in `routing.rs` (L8).
- **hub/inbox.rs:196**: I2.
- **hub/team/members.rs:285-373**: P1, P2 (at work already, no such crew member, too many at work, Crew off, couldn't
  start).
