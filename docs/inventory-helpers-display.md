# Inventory: how scripts, agents, teammates and crew are shown

Date: 2026-11-28. Read-only, on the latest main. Builds on `docs/audit-crew-agents-diff.md`. Nothing there is repeated
unless it changed.

## What you asked

> "I want you to do inventory of how scripts, agents, crew, teammates are shown. I want to bring some consistency and
> get rid of this drawer. I find this open full to be bad, I want to kill it, but not at the cost of getting rid of
> handle it, so need an option for it. Also in open full I see When stuff, what is that for, I never used the loop stuff."

Short answer on "When": it's the add-on's Loops, not the crew. Loops puts a When switch (Once, Every day 02:00, On each
PR) under the crew page's goal. Every day or On each PR asks the lead to turn the crew's task into a loop. If you
don't use Loops, it does nothing for you. Details in part 2.

## The four kinds

- **Script**: a shell command a session runs in the background. Not an agent.
- **Background agent**: Explore, general-purpose, Plan or fork. No chat of its own.
- **Named teammate**: a background agent started with a name. It stays for more work, but it isn't in a Cue crew.
- **Crew member**: a teammate a hosted lead starts. Cue reviews it and commits or sends fixes.

## 1. Where each kind shows

### Board session chat

| Place | Script | Background agent | Named teammate | Crew member |
|---|---|---|---|---|
| List above the box ("AGENTS") | Running ones, plus one that failed since the turn ended (red). "· script · 2m". Click opens it. | Up to 4 that need you or are at work, then "N more · Agents ›". Icon, name, grey raw type ("Explore", "general-purpose", "fork"), live dot, latest step. Allow/Deny when it asks. | Same row. Grey word is **"crew"**, which is wrong. | **Never.** Left out on purpose. |
| Crew drawer on the box | No | No | No | **Only here** in the chat: one line closed, all groups open (part 2). |
| Title line chips | No | "<name> needs you" chip, "N agents ›" | Same | "<name> needs you" chip, from the crew code |
| Agents tab | No | Yes: Needs you / Working / Done, start time, run time, tokens | Yes, still tagged "crew" | **No.** The tab's count also takes crew out, so a lead with only crew has no Agents tab |
| Scripts tab | Yes: running first, then done, with times; "N failed" in red on the tab | No | No | No |
| Files tab | Their changes count as the session's | Same | Same | A member's Diff opens Files filtered to it, with a "<name>'s files ✕" chip |
| Agent opened in full | Its output | Its steps, kind as an uppercase tag ("EXPLORE") | Tag "CREW" | "Its steps" in the member menu opens the same view |
| Chat lines | No | No | No | "Reviewing <name>…" while a review runs; then one review line with Commit or Send fixes; "Review of <name>: fixes sent · <name> is fixing them"; "Review of <name>: committed" |

### Desk

| Place | Script | Background agent | Named teammate | Crew member |
|---|---|---|---|---|
| Sessions column | Counted in "working · N helpers" | Same | Same | A line under its lead: dot, name, state, step. Finished ones folded under "N done" |
| A session's chat | Same list above the box as the Board (it's the same code) | Same | Same, still "crew" | Not in the list |
| Session page tabs | Chat, Files, Activity. **No Agents or Scripts tab**, so finished agents and scripts can't be found | | | |
| Item holder | No | No | No | "web-lead → search-centre" |
| Its own page | No | No | No | "Crew · <name> · <state>", "in <lead>'s crew · on #N", Stop it, ⋯ → Open its session. Tabs Chat (what it was asked, its steps), Files, Activity. Box writes to its lead |

### Duplicates and mismatches

1. A crew member's buttons differ by place. Board drawer: Commit, Send fixes, Review, Diff, Full review, Allow/Deny,
   Stop, Resume. Desk page: Stop it and Open its session only. Commit and Send fixes are only on the Board (drawer, Open
   full, the review line in chat).
2. A crew member is in the drawer and in Open full, and its review is also a chat line. That's three places for one
   Commit button on the Board.
3. A named teammate is labelled "crew" (`ui/agents.js` line 33). It isn't in a crew.
4. Background agents show their raw type ("general-purpose"), not a friendly word.
5. Crew is missing from the Agents tab, so no single list has everything a session started.
6. The Desk has no Agents or Scripts tab.
7. The Agents tab's count can read "0 · 5 working". The total comes from the hub's count minus crew, but the working
   number comes from the live list, so they can disagree.
8. On the Desk, a crew member's ⋯ → Open its session goes to Open full (through `addOn.openCrewPage`). Without the
   add-on it falls back to the lead's chat.

## 2. What the drawer and Open full hold

The drawer (`ui/team.js` crewTray) and Open full (`ui/team_page.js`) show the same data. Open full lays it out across
the window. The lead's chat goes on the left. The member cards go on the right, and a picked member gets tabs Diff so
far, Full review and Full task.

| Part | Where | What it's for | Verdict |
|---|---|---|---|
| Head line "Cue Crew · N · X needs you · 2 ready · 1 working" | Drawer | A count, and a click opens it | Useful as a count |
| Open full › | Drawer | Opens the crew page | The thing to remove |
| Handle it ▾ / Ask me ▾ | Drawer line, Open full status line, **and already in the chat's ⋯ menu** ("Cue Crew: Handle it", `crewMoreItem`) | Opens the crew settings | Keep. It's already reachable without the drawer |
| **The job** | Goal boxes (drawer open; Open full as one line, "All of it ›" opens the four boxes) | The lead's first prompt, or the session's name | Repeats the chat |
| **Done well when** | Goal boxes | Always "Each part reviewed, with nothing blocking" | Fixed text |
| **May do alone** | Goal boxes | Words for the Handle it setting ("Review, send fixes, commit to crew/ branches" or "Nothing: it asks you first") | The setting again, in words |
| **Asks you first** | Goal boxes | Your project's Ask me before list plus "real choices", or "Every review, fix and commit" | The setting again, in words |
| Needs you · N | Drawer group; Open full's bar over the box ("2 of 5 ‹ ›", `ui/team_bar.js`) | A member's ask with Deny/Allow, or a review left to you | **Used.** It's the reason to look |
| "Needs you · nothing now" + "It asks here before … Change" | Drawer, when empty | Says what would ask you | Fixed text, with one link |
| Ready | Drawer, only with Ask me | A review that came back, with Commit or Send fixes ("2 findings · fixes go back, round 1 of 2") | Used with Ask me. The chat's review line has the same button |
| Decisions and steps · N | Drawer; Open full puts these in the lead's chat by time | The crew's log: started, reviewed, committed, set aside, the lead's DECIDED lines. Undo this / Make a revert on commits, set-asides and decisions | Undo is the only part you can act on. The rest is history |
| Waiting on the lead | Drawer group | Review queued or running, or the lead commits it | Status only |
| Working | Drawer group | One line each, with Stop (and Resume when stuck); a reviewed one Cue handles says "Cue commits it to its branch" | Status, plus Stop |
| N done › | Drawer and Open full | Finished in the last hour, each with Diff | Rarely needed |
| Member menu (click its name) | Drawer and Open full | Its steps, Review (done or stopped ones), Commit anyway / Send fixes (the button its row doesn't show), Diff, Full review, What it was asked | Review and Full review matter. The rest is also on the Desk member page or in Files |
| Row buttons | Both | Commit, Send fixes, Allow, Deny, Stop, Resume, Skip (a queued review) | Commit, Send fixes, Allow and Deny are the ones to keep |
| "Waiting on you: docs is ready for review" / "Waiting on X and 1 more · 12m" | Line under the lead's chat (`crewWaitLine`) | Says the lead is held by the crew | Already outside the drawer. Keep |

### The crew settings menu (`ui/team_send.js` crewMenuHtml)

Three switches, the same in the drawer, Open full and the ⋯ menu:

- **Split work into the crew**: Auto (the lead decides) / Always / Never. Cue's /crew command is Always for one message.
- **Review finished work**: Always / Only code in a repo / Never. On main today the choice is just "Never". A
  "Never, just commit" choice wasn't on main when this was read. It may still be on its way from another session.
- **When a review comes back**: Handle it / Ask me. This is what "Handle it" means. Cue sends fixes back once and
  commits clean work to its branch, then asks you. Pushing stays yours.

### What comes from Loops (the add-on), not the crew

Open full has slots that the add-on fills (`addOn.crewPageGoal`, `crewPageRows`, `crewPageHead`, `crewPageBand`,
`crewPageNeeds`, `crewPageDecided`, `crewPageLeft`, `crewPageRecord`):

- **When row**: Once / Every day 02:00 / On each PR. On a plain crew, Once is the task as it is. The other two send the
  lead a message asking it to make the task a loop (a "Start this loop?" card). On a loop's lead, it shows the loop's
  schedule and check command. This is the "When" you saw. It's Loops only.
- On a loop's lead: the loop's name, Pause and Stop in the head, its rules and rounds band, its gates in Needs you, and
  its rounds in the decisions.
- **Shared code:** a Loops run has no page of its own. Loops opens its runs on the crew page, including a finished
  run's record. So removing Open full also removes the page Loops shows its runs on. If you don't use Loops, that's no
  loss, but the add-on needs its run view moved or dropped at the same time.
- The Desk's crew member ⋯ → Open its session also goes through this page (part 1, mismatch 8).

## 3. Options

Rules for every option: no left-edge colour stripes, no hover-text tooltips, the Desk keeps its look, and the Agents
tab labels each kind as Crew, Teammate, Explorer, Planner or Background.

### A. Crew become rows in the agents list; settings in the header (M), recommended

- **Changes:**
  - Remove the drawer and Open full.
  - Crew members join the agents list above the box as ordinary rows. Each has a category word ("Crew", "Teammate",
    "Explorer", "Planner", "Background") in place of the raw type, its state and step, and one button on the row:
    Commit or Send fixes when its review is back, Allow/Deny when it asks, Stop while it works.
  - A crew member's ask uses the existing ask band over the box, like any other ask.
  - A click on a member opens the Desk's member page in the chat's place, with Chat, Files and Activity. The Desk
    already has that page (`ui/desk/c.js` deskCCrewPage). The menu's Review and Full review go in its ⋯.
  - Handle it moves to the session's header as a small "Crew: Handle it ▾" word next to the agents chip. It opens the
    same three-switch menu. The ⋯ menu entry stays.
  - The Agents tab lists crew too, with the same category words. "Teammate" replaces the wrong "crew".
  - Undo this from the decisions log moves into the member page's Activity tab.
- **Stays:** The chat's review lines with Commit and Send fixes. The "Waiting on…" line. The settings, unchanged. The
  Desk as it is.
- **Dropped:** The four goal boxes, "Needs you · nothing now", the Ready and Waiting on the lead groups (their state is
  on the row), the When row.
- **Size:** M. Most parts exist already (agent rows, ask band, Desk member page, settings menu). The work is wiring
  crew into `agentsOf`, a header pill, and moving the add-on's run view off the crew page.

### B. Keep a one-line crew strip, no drawer (S)

- **Changes:**
  - The drawer can't open any more. Its closed line stays as a strip: "Crew · 3 · hub needs you · 1 ready" with Handle
    it ▾.
  - A click on a name in the strip opens the Desk member page. Open full is removed.
  - Category words go in the agents list and the Agents tab.
- **Stays:** Crew stays separate from the agents list, and its buttons only show on the member page and in the chat's
  review lines.
- **Size:** S. It's quick, but crew still look different from agents, which doesn't fix what you asked.

### C. Option A, and the Desk gets the same Agents tab (L)

- **Changes:** Everything in A. The Desk's session page also gets an Agents tab (and Scripts) built from the same list,
  so finished agents and scripts can be found there. Crew members show in it with "Crew". The Desk's crew member page
  gains Commit and Send fixes, so it matches the Board.
- **Stays:** The Desk's look. It's one more tab, using the Desk's own tab style.
- **Size:** L.

**Recommendation: A.** It removes both the drawer and Open full, keeps Handle it one click away in the header (and in
⋯), and makes crew look like every other helper. It's done mostly with parts that exist already. Do C's Desk tab
later if you miss finished agents on the Desk.

Before building any of these: decide what happens to Loops' run view (the add-on), since it lives on the crew page.

## Files

- Crew drawer, goal, groups, log, member menu, review lines: `ui/team.js`
- Settings menu, Handle it, ⋯ entry, /crew, drag a task onto a lead: `ui/team_send.js`
- Open full: `ui/team_page.js`, `ui/team_mate.js` (a member on the page), `ui/team_bar.js` (Needs you bar)
- Agents list, Agents tab rows, kind word: `ui/agents.js`. Tabs: `ui/background.js`. Scripts rows: `ui/chat/helpers.js`
- Where the drawer mounts: `ui/chat/pane.js` (line ~138). Agents list mount and ⋯ item: `ui/chat/render.js`
- Desk: `ui/desk/c.js` (member page), `ui/desk/sessions.js` (crew lines), `ui/desk/list.js` (holder), `ui/desk/act.js`
  (Open its session → crew page)
- Add-on slots on the crew page: `ui/core/addon.js`

## Also: the Desk lands crew work its own way

A Desk lead's crew is never reviewed or committed by Handle it: Cue skips it, and the item's **Looks right** commits the item's files (its crew's included), always waiting for you. A session holding a Desk item that starts its own crew gets the Board's defaults (review code in a repo, then Handle it), though the Desk never shows those settings. Any option here should make these one way.
