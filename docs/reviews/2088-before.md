# #2088 before: what the top of an item's chat shows today

Recorded in the UI test world (`tests/ui/specs/survey-2088-before.spec.mjs`, a throwaway spec). Item #d5 got a full
brief built the way `handed_words` builds it: You'll see, Done when, Filed from, Why you, every standing line, its copy,
one Ask me before rule and your name. Screenshots are in `docs/reviews/2088-before/<state>-<place>-<light|dark>.png`.
Light and dark show the same content. The "20763d" in the status line comes from the fake clock, not from the app.

## What the top shows, by state and place

| State | Place | Header | First rows of Chat |
|---|---|---|---|
| New (#d6, no session) | Item page (`deskCItemNoSess`) | "Task #d6 · Tidy the Settings copy · Up next", "Nobody has it yet", Give to… | Your bubble: the words you added it with, then "You'll see" points, then "Added it · 16:58" (`deskCItemAdded`). No session, so no brief. |
| New | Session chat | none (no session) | — |
| At work | Item page (`deskCItemChat` → `deskCSessChat`) | "Bug #d5 · title", "with host-lead · working", Stop | "You asked" bubble (your filed-from words, "You asked · 16:54 · filed as Bug #d5", time only, no date). Then "Start of the conversation". Then the agent's first reply. The lead's NOTE shows as a "From web-lead → host-lead" band. **No hand-off card, no You'll see, no Done when, no plan.** |
| At work | Session chat (left rail) | "Session · host-lead #d5 Working" | Same rows as the item page, with "You asked" first. |
| At work | Activity tab | — | The hand-off card ("web-lead HAND-OFF Bug #d5": title, You'll see, Why) and the NOTE again, as a "Lead's note" card. |
| Sent back | Item page | "with host-lead · working". Nothing says it was sent back. | You asked, Start of the conversation, then the agent's "Fixed: …" (its DONE/CHECK lines taken out), then "Looking at why the second open is blank." **Your send-back words aren't in Chat.** |
| Sent back | Session chat | same | same as the item page |
| Sent back | Activity tab | — | "Cue → host-lead · Not done · #d5" card: “It opens now, but it opens blank the second time” with More. Then "Bug #d5 is done", then the hand-off card. |
| Moved (host-lead → cue-d5-2) | Item page | "with cue-d5-2 · working" | You asked, then host-lead's earlier work (from its log), then a band: "Handed off from host-lead to cue-d5-2 · 16:35 · the item passed to a fresh session". Then cue-d5-2's reply. The hand-off text Cue added to the brief (what the last holder said, "check git status") isn't shown. |
| Moved | Old session's chat (host-lead) | "Session · host-lead Working" | "Start of the conversation", then a band: "Bug #d5 · … moved to cue-d5-2 · 16:35 · what you write on its page goes there now" (`deskMovedOff`). No You asked row. The new session cue-d5-2 isn't on the left rail. |
| Done | Item page | "Done", "with host-lead · idle", "Looked right · Undo · back to check" | You asked, Start of the conversation, "Fixed: …" (CHECK steps taken out). Foot: "Closed · done · Reopen". |
| Done | Session chat | "Session · host-lead" | "Start of the conversation", then the reply. **No You asked**: `deskSessItems` no longer returns the item once it's done, so `deskCItemFirstHtml(on)` has nothing to draw. |

## Every part of the opening message (`handed_words`, src-tauri/src/desk/mod.rs:293)

Where it can be seen. Shown = in Chat. Activity only = only on the hand-off card in Activity (`deskHandHtml`, ui/desk/lead.js:770, sent there by `chatPlace`/`dkMark` because the message has `kind: "brief"`). Hidden = shown nowhere, but the session gets it. Cut = the parser reads it but doesn't draw it.

| # | Part | Source | Today |
|---|---|---|---|
| 1 | `[For your teammate X: ]` prefix | `handed_words` (holder kind crew) | Activity only, as the card's "→ X" |
| 2 | `Desk item #id (kind): title` | `handed_words`, `kind_words` (mod.rs:473) | Activity only (card title). The item header shows the title separately. |
| 3 | `You'll see: …` | `handed_words` | Activity only (card "You'll see"). Not in Chat. |
| 4 | `Done when: …` | `handed_words` | Cut (parsed as `parts.D`, never drawn) |
| 5 | `Filed from the owner's message:` + quoted lines | `asked_words` (mod.rs:455), `FILED_FROM` (mod.rs:451) | Cut from the card (`parts.F`). In Chat it's drawn from `item.filed_from` as "You asked" (`deskCItemFirstHtml`, ui/desk/c_item.js:180), not from the brief. |
| 6 | `Pictures you attached: …` | `asked_words` (`SENT_PICTURES`) | Taken out before sending (`as_sent`). The pictures go as images: thumbnails on the card, and in You asked. |
| 7 | `You picked option X on #N.` | `handed_words` (`picked_line`) | Chat line "From your pick of X on #N" (`deskFromPickChat`, lead.js:760). Not on the card. |
| 8 | The item's own `why` (built from a pick) | `handed_words` | Hidden (an unlabelled line before the first label is dropped) |
| 9 | `Why you: …` (the lead's route reason) | `handed_words` (`why` arg) | Activity only (card "Why") |
| 10 | `Fixes and next steps for it stay in #id: … ITEM: …` | `handed_words`, `brief_marker` (mod.rs:277) | Hidden. Everything from here down ends the card's parsing. |
| 11 | `Write DECIDED: … DECIDED (minor):` | `handed_words` | Hidden |
| 12 | `If you put its designs on a canvas … DESIGNS:` | `handed_words` | Hidden |
| 13 | `If what you build opens in a browser … PREVIEW:` | `preview_words` (desk/preview.rs:20) | Hidden |
| 14 | `When you ask the owner to pick … IF PICKED: / PICKED:` | `pick_words` (mod.rs:263) | Hidden |
| 15 | `Tests: …` (the Desk's Tests setting) | `tests_rule` (mod.rs:245), `lands::tests_of` | Hidden |
| 16 | `Commands: run one plain command at a time …` | `COMMANDS_RULE` (mod.rs:258) | Hidden |
| 17 | `Say DONE: #id on a line of its own …` | `handed_words` | Hidden |
| 18 | `With your DONE … CHECK: #id | Where | Do | Expect` | `check_words` (mod.rs:168) | Hidden |
| 19 | `To ask the owner something … last line, ending in "?"` | `handed_words` | Hidden |
| 20 | `Work in its own copy …` / `own branch …` / named copy (+ card tests line) | `own_copy_words` (mod.rs:284), `tree_line` (landing/trees.rs:39) | Hidden |
| 21 | The Desk's Ask me before rule | `rule` arg (`one_way::ask_first`) | Hidden |
| 22 | `The user is <name>. … never "the owner"` | `owner::told_line` (owner.rs:53) | Hidden |
| 23 | Moved: `Hand-off: #id was with X before you … its last reply: > … Check git status …` appended to the brief | `handoff_words` (desk/hub/turn/route.rs:910), appended by `give_started` (route.rs:899) | Hidden (after the cut). Chat shows only the "Handed off from X to Y" band (desk/earlier.js `deskItemEarlierTop`). |
| 24 | Reopened to a fresh session: `Hand-off: … reopened … What isn't right, in the user's words: …` | `reopen_handoff` (turn/act.rs:446) via `handoff_words` | Hidden. Your own words don't show in the new session's chat or on its card. |

## Later Cue messages

| Message | Source | Today |
|---|---|---|
| Lead NOTE: `Note from the Desk lead on Desk item #id (title[, stage]): <words>` | `note` (turn/route.rs:547) | Chat: a band, "From web-lead → host-lead", with the lead's words (`deskLeadNoteRow`, lead.js:182). Activity: shown again as a "Lead's note" card. |
| …NOTE's tail: `If there's more to do on it after all … NOT DONE:` / `It waits for a free copy…` | `not_done_words` (mod.rs), `trees::wait_words` | Cut (`DESK_NOTE_TAIL`, lead.js:161) |
| Send-back: `Desk item #id (title) isn't done[ (you said it looks right…)]: <words>` | `back_to_same` (turn/act.rs:437, 398) | Not in Chat. Activity only: a "Not done" card, your words in quotes, More (`cueSentBack`, cue_said.js:160). |
| …send-back's `Its fixes stay in #id; don't add new items … Say DONE` + `check_words` + PR line | `back_to_same` | Hidden (`CUE_RULES`, cue_said.js:169, drops them under More too) |
| Sent back to a fresh session (session closed or busy) | `to_fresh_session` → `reopen_handoff` (act.rs:409, 446) | See row 24: hidden |
| Moved to another session | `handoff_words` appended to a new brief | See row 23. The old session's chat gets a "moved to Y" band (`deskMovedOff`, earlier.js). |
| Note to a later item after a send-back (`Note from Cue on Desk item #w: #id … was sent back …`) | turn/act.rs:218 | Not set up in this survey |
| The agent's own `DONE:` / `CHECK:` lines in its reply | — | Taken out of the reply in Chat. The check shows only in the item header ("Looked right · Undo"). |
