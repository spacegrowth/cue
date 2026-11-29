# Cue's chat surfaces: what differs, and one chat built from parts

A read-only audit, 2026-11-28. Nothing in the app changes with this doc. Line numbers are from the working tree on
that day (main at 82d385d941, with some files still being edited by other work, so a line may be a few off).

## Summary

1. The messages are already one: every chat but a crew member's draws them with `chatHtml`, and the box is already one builder, `boxHtml`.
2. What is copied is the frame around them: four headers, four tab rows, three tab states, two "keep the chat in place" systems and two box wrappers.
3. The real differences are few: who the box sends to (session, lead, item note, crew via its lead), the Desk-only item bar and How to check bar, and where the agents list sits.
4. Proposal: one chat surface made of six parts (head, tabs, body, agents strip, box, foot), each surface a small config: which tabs, which head, where Send goes.
5. Today "add Agents and Scripts tabs to every chat" means editing four tab rows and four page builders; after, it is one line in each surface's tab list.

Earlier docs on the messages themselves: docs/chat-compare.md (round 1 done) and docs/chat-rule.md. This doc is about
the frame around the messages.

## The surfaces

| # | Surface | Built by |
|---|---|---|
| 1 | Board session pane | `activePane` → `openPane` (ui/chat/pane.js:160, 120) |
| 2a | Desk session chat | `deskCSessChat` (ui/desk/c.js:735) |
| 2b | Desk item chat | `deskCItemChat` (c.js:627), which calls `deskCSessChat` with the item's bar; `deskCItemBare` (c.js:638) when no session has it |
| 3 | Desk lead chat | `deskRightChat` (ui/desk/view.js:186) → `deskPage` (ui/desk/page.js:517) around `deskChat` (page.js:192) |
| 4a | Desk crew member page | `deskCrewPane` (ui/desk/thread.js:126) → `deskCCrewPage` (c.js:662) |
| 4b | Board crew page | `crewPageView` (ui/team_page.js:299); its left is `activePane` again (team_page.js:274); a member on the left is `crewMateView` (ui/team_mate.js:161) |
| 5 | Agent's own view | `helperPane` / `scriptPane` (ui/chat/helpers.js:390, 424), shown on the Board by `fullView` (pane.js:85) and on the Desk by `deskReader` (page.js:175) |
| 6 | Mini window | `paneHtml` (ui/mini.js:268): `activeChat` + `paneFoot` from pane.js, no head, no tabs |

Also still in the code: the old-layout pages `deskSessChat` (page.js:543) and `deskHolderPane` (thread.js:79). The
Desk still falls back to `deskSessChat` (view.js:171). They use `deskPage` with a side panel.

## Part by part

Key: **Shared** = one function used by both. **Copy** = a second version doing the same job. **Own** = only that
surface has it.

### Header

| Surface | Function | Notes |
|---|---|---|
| Board | `activeHead` (pane.js:93) | dot, badge, name, pill, chips, Commit, ⋯, btw, Stop, Close, esc hint |
| Desk session | `deskHead` (c.js:510) + `deskCSessActs` (c.js:515) | **Copy** of activeHead's buttons (⋯, btw, Stop, Close), then strips `title=` with a regex |
| Desk item | `deskCItemBar` (c.js:539) → `deskHead` | **Own**: item number, state word, Looks right, Send back, Drop, Reopen, mocks link |
| Desk lead | `deskPage` (page.js:517) → `deskHead` | "Dispatcher · name", item and working counts |
| Desk crew | `deskCCrewPage` → `deskHead` | "Crew · name", whose crew, Stop it, its own ⋯ menu |
| Board crew page | `crewPageHead` (team_page.js:287) over `activeHead` | **Two** headers stacked: the page's, then the lead's pane head |
| Agent view | `agentHead` (agents.js:220) | **Shared** by Board and Desk |
| Mini | none | the mini window's own tab strip |

So `deskHead` is already shared by the four Desk pages. The Board's `activeHead` is a second header that does the same
job.

### Tabs

| Surface | Tabs | Drawn by | State kept in |
|---|---|---|---|
| Board | Chat · Activity · Agents · Scripts · Files · extension tabs | `sessTabs` (ui/extensions.js:51), `bgTabBtn` (ui/background.js:18), `diffTabBtn` (ui/diff.js:308) | **three** places: `bgTabOn` (background.js:8) for Activity/Agents/Scripts, `extTabOf` (extensions.js:10) for Files and extensions; Chat is "neither set" |
| Desk session, item | Chat · Files · Activity | inline `t()` in `deskCSessChat` (c.js:753) | `deskCSessTabs` by sid (c.js:654) |
| Desk crew | Chat · Files · Activity | inline `b()` in `deskCCrewPage` (c.js:664) | `deskCSessTabs` by `crew:lead:agent` |
| Desk lead | Chat · Decisions · Activity · Away | inline `tab()` in `deskRightChat` (view.js:188) | the global `deskTab` (ui/desk/desk.js:41) |
| Board crew member | Diff so far · Full review · Full task | `crewMateRead` (team_mate.js:150) | `crewLeft` (team_page.js:217) |
| Agent view, mini | none | | |

Four tab rows, four class names (`.stab`, `.dkn-stab`, `.dk-tab`, `.cpm-tabs button`), four state stores. All are
**copies** of one idea. The order differs too: the Board puts Activity second, the Desk puts it last.

### Chat body (messages, steps, asks)

| Surface | Messages | Wrapper and how it stays in place |
|---|---|---|
| Board, Board crew page, mini | `chatBody` (pane.js:105) → `chatHtml` (ui/chat/render.js:211) with `deskChatPage(sid)` | `chatBox` (ui/chat/patch.js:44), `.ap-chat[data-chat]`, kept by `liftChat` / `settleChat` (patch.js:34) |
| Desk session, item | `deskChatRows` (page.js:113) → `chatHtml` with `deskChatPage` | `.dk-chat[data-desk-chat]`, kept by `drawAround` / `KEPT_IN_PLACE` (patch.js:272) |
| Desk lead | `deskChat` (page.js:192) → `deskChatRows` → `chatHtml`, plus your Sending rows, the earlier-lead band, Desk rows | same `.dk-chat` as above |
| Crew member (both apps), agent view | `agentChatHtml` (helpers.js:345) | **Shared** between `helperPane` and `deskCrewPane`; not `chatHtml` |

Messages: **shared**. `chatHtml` and `deskChatPage` (page.js:127) are used by every session chat, so a session's chat
reads the same on the Board and the Desk (#872). Steps, asks in the thread, held and queued rows (`heldRow`,
`queuedRow`, `outboxRow`, render.js:458-503) are all inside `chatHtml`.

The wrapper: **copy**. Two containers, two keep-in-place systems, two "follow the end" systems (`scrollChat`,
patch.js:197, on the Board; `deskSettle`, view.js:288, with `deskChatEnd` on the Desk).

### Open ask under the chat

`askFoot` (pane.js:48) is **shared** by all: Board (`activeFoot`, pane.js:68), Desk item (`deskItemFootNow`,
view.js:133), Desk session and crew (`deskSessionRequestFoot`, ui/desk/approvals.js:27), Desk lead (view.js:216). The
Desk passes "No" as the deny word; the Board says "Deny".

### Working / status line

| Surface | Function |
|---|---|
| Board | `statusLine(it, s, true)` (render.js:554): hand-off line + `whereNow` (render.js:584), no agent rows |
| Desk session, item | `statusLine(null, s)`: the same, plus `agentTray` (agents.js:134) inside the chat. Hidden on an item not started yet |
| Desk lead | `whereNow(null, s, false)` directly, or the hand-off line `deskHandingLine`; hidden while your message is Sending |
| Desk crew | `deskCCrewStatus` (thread.js:115), a **copy** in the same look |
| Board crew member | its own pill in `crewMateView` |

### The list above the box (agents, crew)

| Surface | What | Where |
|---|---|---|
| Board | `boardAgents` (agents.js:154): asking, to review, working, running scripts | on the box, outside the scroll (`paneFoot`, pane.js:138); hidden while Agents or Scripts is open |
| Desk session, item | `agentTray` (agents.js:134): a **near-copy** with an "AGENTS" head and "N more · Agents ›" | inside the chat's scroll, via `statusLine` |
| Desk lead | only Cue's own update row (`cueInstallTray`, helpers.js:216) | inside the chat |
| Board crew page | its Needs you (`crewBarHtml`, team_bar.js:96) in the strip's place | on the box |
| Desk crew, agent view | none | |

Note: on the Desk, "N more · Agents ›" sets `bgTabOn`, but the Desk has no Agents tab, so the click shows nothing
there. It only changes which tab the Board opens for that session later.

### The box

The markup is **shared**: every box ends in `boxHtml` (ui/box/markup.js:27). The wrappers around it are not.

| Surface | Wrapper | Sends to | Extras |
|---|---|---|---|
| Board | `box_` → `box` (ui/chat/compose.js:128, 507) | `sendTo(sid)` (compose.js:96) → `send_to_session`. Working: Claude and Codex, Cue keeps it till the turn ends; Pi takes it at its next step. Send says Queue | quick phrases, "/" menu, Send at a time, "!" to run, suggestion, ⌘↵ now |
| Desk lead | `box` (view.js:79) | `deskSendLead` (ui/desk/act.js:103) → `desk_send`, with the Desk's summary; "/" and "!" go as `sendTo` | the same as the Board's, plus held while it hands off |
| Desk session | `deskCBox` (view.js:94) → `boxHtml` | `sendTo(sid)`, the same as the Board | quick phrases, suggestion, ⌘↵. **No** "/" menu, Send at, or Queue label |
| Desk item | `deskCBox` | `deskSendItem` (act.js:65): a note the hub keeps on the item (`desk_item_act` note / note_now); ready to check, it is a Send back; no holder, to the lead | "To cue-12 · #12" tag, no quick phrases, How to check bar over it |
| Desk crew | `deskCBox` | `deliver` to its lead with "About <member>: " (act.js:46) | "To lead" tag, no quick phrases |
| Board crew page | `box_` or `crewFoot` (team_bar.js:145) | the lead, or ↪ chip answering an ask | no quick phrases while a member is on the left |
| Agent view | none (read-only) | "Put reply in the box" | Diff, Stop |
| Mini | Board's (`paneFoot`) | as the Board | as the Board |

Which phrases show is already one table: `QUICK_BY_CHAT` (compose.js:429). Enter in every box goes through
`boxEnter` (ui/box/send.js:30), and every send through `boxSend` (send.js:119). The empty text is one function,
`boxPlaceholder` (send.js:39).

### Files tab

| Surface | Function |
|---|---|
| Board | diff.js (`diffTabBtn`, diff.js:308): git scopes, turn, session, uncommitted. Its list borrows the Desk's look (`.dkn-sfiles`) |
| Desk session, item | `deskSessFiles` (ui/desk/files.js:39) + `deskCSessTaskFiles` (c.js:693): this turn, then each item's files |
| Desk crew | `deskCrewFiles` (files.js:52) |
| Board crew member | Diff so far tab in `crewMateRead` |

Three **separate** Files implementations. Same job, different scopes.

### Activity tab

| Surface | Rows | Row drawer |
|---|---|---|
| Board | `bgActPage` (background.js:38) → `deskSessActivity` (page.js:134) | `deskActRowHtml` (page.js:422) |
| Desk session | `deskSessActivity` | `deskActRowHtml`: **shared** with the Board |
| Desk item | `deskItemActivity` (page.js:430) | `deskActRowHtml` |
| Desk lead | `deskMoves` (page.js:455): the whole Desk, searched and filtered | its own |
| Desk crew | `dkActivityOf(lead)` (ui/desk/runs.js:200) | `deskActPanelRow` (page.js:434): a **different** row |

### Keyboard and scroll

| | Board, mini | Desk |
|---|---|---|
| Esc order | `keyEscape` (ui/app/keys.js:146): btw, agent view, reader, then `escSession` (keys.js:123: take back kept message, Esc twice stops) | `deskKey` (act.js:607): progress, Send back box, drop arm, Give to, picker, then `deskEscSession` (act.js:594) → the same `escSession`, then closes the page |
| Mini Esc | `keyHere` (mini.js:600): Desk row box, then closes the chat | |
| Enter | `enterInBox` (keys.js:173) → `enterInSessionBox` → `boxEnter` | `BOX_OWNERS` entry (view.js:99) → `deskSendBox` → `boxEnter` |
| Box focus home | `BOX_HOMES.board` (patch.js:153) | `BOX_HOMES.desk` |
| Scroll keys | `.ap-chat` keeps its own element | `data-scroll-key` names: `sact:`, `files:`, `cfiles:`, `cact:`, `crew:`, `item:` (c.js), restored by `SCROLLERS` (ui/app/render.js:22) |

Esc's last steps (`escSession`) are **shared**. What comes before them is per surface, and that is right: each surface
has different things open over it.

## What really differs (behaviour, not title)

1. **Where Send goes.** Board and Desk session: the session itself. Lead: the Desk (`desk_send`), with its summary. Item: a note the hub keeps on the item and delivers, or a Send back when ready to check. Crew member: its lead, named. That is real and must stay, but it is one choice per surface, not a different box.
2. **What Cue does with a send while it works.** One rule for all (Cue keeps it till the turn ends; Pi reads it next step). The item note is the hub's own queue instead. The Desk boxes just don't say "Queue" on the button.
3. **Desk-only parts.** The item bar (`deskCItemBar`), the How to check / Pick one bar over the box (`deskCHowTo`, c.js:595), your Sending rows for item notes (`deskCItemPending`, c.js:710), the lead's Decisions and Away tabs, the lead's NOW panel or strip.
4. **Where the agents list sits.** On the box (Board) or in the chat's scroll (Desk). This looks like drift, not a choice.
5. **Files scopes.** The Board's tab reads git by scope; the Desk's lists this turn plus each item's files. Both are useful; they could be two sections of one tab.
6. **The crew member chat** is `agentChatHtml`, not `chatHtml`, because a member is not a session (no thread, no box of its own).

Everything else (header buttons, tab rows, tab state, status line, wrapper, Activity rows) is the same job done twice.

## What happens if we make it one

If every surface became literally the same pane, three things break:
- the item page loses its bar and its How to check bar;
- the lead loses Decisions, Away and its "send through the Desk" summary;
- a crew member gets a box that would send to the wrong place.

So not "one pane". One pane **made of parts**, where each surface picks its parts.

## Proposal: one chat surface from six parts

```
chatSurface(cfg) =
  head(cfg.head)            // one header: kind, name, state word, quiet line, buttons
  tabs(cfg.tabs)            // one tab row, from a tab registry
  body(cfg)                 // the open tab's page; for Chat, chatHtml in one kept-in-place wrapper
  strip(cfg.strip)          // the agents list on the box (or the crew's Needs you)
  box(cfg.send)             // one box wrapper over boxHtml; cfg.send says where it goes
  foot(cfg.foot)            // extra bars over the box: How to check, Listen line, ask card
```

**Tab registry**: one list, each tab `{ id, label(sid), badge(sid), page(sid, cfg) }`: Chat, Activity, Agents, Scripts,
Files, Decisions, Away, extensions. One state map, `tabOf(surfaceKey)`. One class, `.stab`.

**A surface is a config**, for example:

| Surface | head | tabs | send | strip | foot extras |
|---|---|---|---|---|---|
| Board | session | chat, activity, agents, scripts, files, ext | session | agents | ask card |
| Desk session | session | the same | session | agents | ask card |
| Desk item | item | the same | item note | agents | How to check, Sending rows |
| Desk lead | dispatcher | chat, decisions, activity, away | desk | none | hand-off hold |
| Crew member | crew | chat, files, activity | lead, "About <name>" | none | none |
| Agent view | agent | none | none | none | Diff, Stop |
| Mini | none | none | session | agents | ask card |

## What "add Agents and Scripts tabs to the Desk" costs

**Today:**
- Desk session and item: add two tabs to the inline row in `deskCSessChat`, a branch for each page, the rule that hides `agentTray` while they're open, CSS for `.dkn-stab` badges.
- Desk lead: the same again in `deskRightChat`, against `deskTab`.
- Desk crew: the same again in `deskCCrewPage`.
- Check the full agent view opens from each (it does, via `deskReader`).
- Fix "N more · Agents ›" so it opens the Desk tab.
- Specs for each.

That is 4 tab rows, 4 page builders and 3 tab states, about 1 to 2 days with tests.

**After:** add `"agents", "scripts"` to each surface's tab list. The pages are the Board's (`bgPage`, background.js:54)
already. About an hour plus a spec.

## Step plan

Each step ships on its own and leaves the app looking the same unless it says so.

| # | Step | Surfaces moved | Risk | Specs to run |
|---|---|---|---|---|
| 1 | One tab row: `chatTabs(key, list)` with the registry, same markup; Desk session/item first, still Chat · Files · Activity | Desk session, item | low: class names change | desk-tabs-one-line, chat-tab-rows, desk-activity, files-tab |
| 2 | One tab state map; Board's three stores and `deskCSessTabs` read through it | Board, Desk session, item, crew | medium: Board's Chat is "nothing set" today; extensions' iframe placement (`placeExt`) reads `extTabOf` | board.spec, chat-tab-rows, files-tab, desk-item-chat |
| 3 | Move the lead and crew tab rows onto it; `deskTab` becomes a key in the map | Desk lead, crew | medium: `deskTab` is set from many places (act.js, away_calls.js) | desk-lead, desk-activity, desk-away, desk-crew-small, desk-tabs-one-line |
| 4 | One header: `activeHead` becomes `deskHead` with a session head variant; drop `deskCSessActs` | Board, Desk session | medium: Board head has pill, chips, Commit, esc hint; check widths | header-chips, ask-head-buttons, header-by-view, layout |
| 5 | One agents strip: Desk uses `boardAgents` on the box, `agentTray` goes | Desk session, item | low, but a visible change: ask first | chat-stays-at-end, desk-item-chat-working, messages-one-family |
| 6 | One box wrapper: `deskCBox` and `box_` become one `chatBox` with `send` and `kind`; Desk boxes gain "/" and Send at | Desk session, item, crew | medium: Enter goes through `BOX_OWNERS` on the Desk | cmd-enter-every-chat, enter-focus, typing, desk-type, desk-spec-esc-send, queued-while-busy |
| 7 | Agents and Scripts tabs on the Desk (a config line per surface) | all Desk | low once 1-3 are in | new spec beside chat-tab-rows |
| 8 | One kept-in-place wrapper (`.ap-chat` and `.dk-chat` become one) | all | **high**: the scroll and in-place updates on both | desk-chat-in-place, chat-stays-at-end, chat-follows-end, chat-earlier-scroll, desk-send-scroll, redraw-keep, desk-redraw-keep |
| 9 | One Files tab with sections (git scopes + per item) | Board, Desk | medium | files-tab, desk-item |

Start with the Desk session page (step 1): it is one function, it already shares the item page, and its specs are
small. Leave step 8 for last, or skip it: it is the most risk for the least seen change.

Per step: run the specs listed (`npx playwright test -c tests/ui/playwright.config.mjs <spec>`), plus chat-same-everywhere and
esc-order, which cover every surface at once.

## Risks to watch

- **Scroll keys.** Desk pages keep their scroll by `data-scroll-key` names (`sact:`, `files:`, `cact:`…). A shared tab row must keep one key per surface and tab, or one page will open at another's scroll.
- **Two keep-in-place systems.** The Board lifts its chat element out and back; the Desk patches by `KEPT_IN_PLACE`. Mixing them in one step will make chats blink or jump. Keep them apart until step 8.
- **Desk specs.** 108 of the 183 files in tests/ui/specs are Desk specs, and many check class names (`.dkn-stab`, `.dk-tab`). Step 1 should keep the old classes beside the new ones until those specs are moved.
- **Mini window.** It loads the main window's scripts and draws `activeChat` + `paneFoot` with no head or tabs. Any new top-level name in a shared file must not clash with mini.js's own block (a clash silently skips the script: a green or blank window). Run mini.spec after each step.
- **Esc order.** The Desk's Esc closes its own things before `escSession`; the Board's closes btw, agent view and reader first. Keep those per surface (a `cfg.esc` list), and keep `escSession` shared.
- **The lead's send.** `desk_send` adds the Desk summary. A shared box must never send a lead message as a plain session message, except "/" and "!" lines, as now.
- **No hover text.** `deskCSessActs` strips `title=` from the Board's buttons with a regex. The shared header should have no `title=` at all (the Board's Stop and × still have them).
