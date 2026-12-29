# One rule for every chat

Item #837. Cue has six chats: the lead's chat on a Desk, a session's chat on a Desk, an item's page, the Board's open
card, a loop's chat, and a crew member's chat. All six follow this rule, and so do the one-line places that say what a
session is on (#1440): its card, its starred and later rows, and the line under a chat while it works never quote a
message of Cue's as its prompt.

## The rule

**In a chat you see what you typed and what the AI wrote to you. Everything else is Cue's, and looks like Cue's.**

Every message in a chat is from one of three:

| From | What it is | How it shows |
| --- | --- | --- |
| You | What you typed or said, a quick phrase you pressed, your note or question from an item's page, your send-back | your bubble at the right |
| The AI | The session's or lead's reply | its reply at the left |
| Cue | Anything Cue wrote and sent: item briefs, routes, notes, nudges, follow-ups, Desk updates, questions passed on, answers to the lead, crew messages | a quiet Cue line, Cue's card, or in Activity; never your bubble |

Who a message is from is set where it is sent, never guessed from its words. The same words typed by you are yours.

## How it's kept

- **Where it's sent.** Every way text goes into a session names its sender. Your words go through one path
  (`Hub::send_to_session`); Cue's go through `Hub::tell`, `tell_now`, `cue_says` or the Desk's sends, and each must
  name its kind. The compiler refuses one that doesn't, and a test fails if any code hands text into a session
  another way.
- **What the chat gets.** The session's copy of a message of Cue's is marked `cue`, with its `kind`, and saved so.
  An older page of the chat has it too.
- **One filter.** All five chats ask the same filter (`ui/chat/who.js`) who a message is from and where it goes in
  that chat. Words may still choose how Cue's message is drawn (which card, which short line), never whether it's yours.
  A message of Cue's that nothing knows how to draw is one quiet Cue line.
- **Older history.** Messages saved before the marks existed keep how they showed before.

## Cue's kinds and where each shows

"Activity" means the chat's Activity tab, under Cue, by its item. The lead's, a Desk session's and an item's chat move
Cue's messages there; the Board shows the quiet line in place. A loop's chat leaves every kind out for its Activity
tab, all but its own start and round lines and another Desk's band (#1440). A crew member's chat has no Activity tab:
it leaves every kind out (its lead's chat and Activity have them, #1440).

| Kind | What Cue sent | Lead | Desk session, item | Board | Crew member |
| --- | --- | --- | --- | --- | --- |
| brief | an item handed to a session | n/a | the hand-off card | the hand-off card | n/a |
| route | where an item went, or its new state (moved, parked, paused, resumed, closed, copy given or taken back) | Activity | Activity | quiet line | left out |
| note | the lead's NOTE, an option you picked, one item folded into another | Activity | Activity | quiet line | left out |
| nudge | done?, stuck, a quiet teammate, carry on, Resume or Stop of a background agent | Activity | Activity | quiet line | left out |
| followup | DONE and CHECK follow-ups: not done, write the check line again, not a new item | Activity | Activity | quiet line | left out |
| desk | Desk changes, the Desk paused or resumed, Away | Activity | Activity | quiet line | left out |
| question | a session's TO LEAD, a landing question, a wait circle, your answer for several leads | Activity, with the lead's answer under it | Activity | quiet line | left out |
| answer | Cue's answers to the lead's own lines: SHOW ("#852 in full, as you asked:"), refusals, Queued, route results, your Yes or No on its ask | Activity | n/a | quiet line | n/a |
| crew | review, Send fixes, Stop, Commit, hand out a task, crew carried over | Activity | Activity | the CREW card | left out |
| handoff | write a hand-off note, a new lead's hello | Activity | Activity | quiet line | left out |
| peer | another Desk's lead, through Cue | Activity, as the band from that Desk with the lead's answer under it | n/a | quiet line | n/a |
| notice | anything else, and any kind added later | Activity | Activity | quiet line | left out |

A message from another session (not a Desk's) shows as Cue's FROM A SESSION card in every chat; in the lead's chat it
goes to Activity.

## The lead's chat

The lead's chat holds only your messages and the lead's replies to them. When a lead's turn was started by Cue (a
notice, a question passed on, another Desk's band) and none of your words, the whole turn goes to Activity: the
notice with the lead's reply under it, none of it in the chat (#1624: the lead's `TO YOU:` line is gone). A
question the lead asks a session while answering you comes back with that session's answer: the reply under it is
yours, marked "About your question". While the lead waits for it, or looks something up (SHOW), one live line at the
foot of its chat, with its working line, says so ("Checking with <session>…", "Checking #12…"): never a message, at
most one, for your newest request still unanswered; it goes when the answer comes, when what it waited on ends, or
when the lead's turn ends with nothing left to wait for (#2064, `ui/desk/lead_wait.js`). A reply of only Desk lines
says once, in its place, what it did ("Started Bug #12"). Back to your chat the
same way comes every answer to what the lead asked while answering you (#2027): a holder's after a NOTE or ROUTE (TO LEAD, DONE,
words in its own chat, its session ending), a crew member's report or stop, another Desk's lead's answer to TELL
DESK, however late and across a restart; one that never comes is said once, after a day. One answer per question:
once the lead answers it in words, asking nothing more, it's closed, and later news on it is Activity's; work routed
while answering keeps its finishing, landing and stopping in Activity (only its holder's TO LEAD comes back).
Which turn is whose is stamped on each reply by the hub as it is noted (#1439), never guessed from the thread's
order or the words. A reply with nothing left once its Desk lines are taken out shows nothing.

## A session's chat, an item's page, the Board

The same, for the session's replies (#1644): a reply the hub stamped as answering only Cue, whose turn took only
Cue's upkeep (a "Done?" or carry-on nudge, a DONE or CHECK line to write again, a Desk change, a hand-off note to
write), goes to Activity whole, under the message it answers. Its work on its hand-off, on the lead's notes (your
answers ride on them), on a route back to it, a crew request or a question stays the chat's. A loop's session is never
moved: its rounds come as nudges, and its answers are its work.

Lines Cue shows in a place of its own are never drawn as text in any chat: PREVIEW (the item's preview), INBOX and
ATTACH (the Inbox), and a loop's DECISION, FOUND and NOTE FOR NEXT TIME (its decisions, findings and notes).
IF PICKED lines are one quiet "N options to pick from" line in every chat, the lead's too (#1671): the options and
their Pick buttons are on the item's page, its Needs you card and the Inbox.

## What stays as it is

- In the lead's chat: the hand-off band and the "+ Desk update" fold under your words.
- Your words that Cue wraps (your note or question from an item's page, your send-back) stay yours: your bubble, the
  item's head on it, Cue's words around them left out.
- A message kept while the session works that holds your words and Cue's: your bubble shows only yours; yours go
  first, Cue's at its next turn.

## Adding a new kind of message

Send it with `tell`/`tell_now` (or the Desk's sends) and its kind, nothing else is needed: it shows as Cue's quiet
line in every chat. Give it a card of its own only if a short line isn't enough (`ui/desk/cue_said.js`), and add its
row to `docs/cue-messages.md`.
