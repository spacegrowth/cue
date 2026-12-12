# Every chat: what shows that shouldn't (#1644)

The Desk lead's chat was cleaned up by #1622 (audit), #1624 (rule) and #1625 (layout). This audit asks the same
question of the other chats: a Desk session's, an item's page, the Board's, a crew lead's, a crew member's and a
loop's. Counts were read read-only from Cue's own records (`exchanges`, 10–11 Dec, and 4–11 Dec for the week), each
message placed by the rules the window used before this change. Nothing in the app was changed to read them.

## The short answer

- **Cue's own messages already leave every chat.** Since #837, #872 and #1440, the session, item and Board chats move
  every kind of Cue's message to Activity, the loop chat leaves them out for its Activity tab, and the crew member's
  chat leaves them out. That part was already done; this audit found no Cue message drawn in any of them.
- **The leak is the session's replies to Cue's upkeep.** The lead's replies to Cue-only turns go to Activity (#1624).
  No other chat did this: a session's answer to "Done?" or to "your check line needs another go" stayed in its chat
  as if you'd asked it something. 12 such replies in 11 chats on 10–11 Dec; 81 in 49 chats over the week.
- **Six kinds of Cue lines were drawn as raw text** outside the lead's chat: PREVIEW (8 in the week, session chats),
  and in loop chats FOUND (5), INBOX (3), ATTACH (2), NOTE FOR NEXT TIME (2), DECISION (1).
- **A crew member's steps sometimes didn't fold** (the item's second point). Half the teammates read in the last two days (6
  of 12) never wrote a word before their last step, 11 to 51 steps each, and those steps showed one row each.

## Each chat

| Chat | Cue's messages | Replies to Cue's upkeep | Raw lines | Verdict before #1644 |
|---|---|---|---|---|
| Desk lead | Activity (#1624) | Activity, all 115 replies stamped "Cue" on 10–11 Dec | INBOX (10), TO YOU (31) handled by #1624 | Clean |
| Desk session (59 chats, 10–11 Dec) | Activity: 155 messages (54 hand-offs, 71 notes, 12 follow-ups, 11 routes, 4 notices, 1 nudge, 2 answers) | **12 stayed in the chat** (11 to a follow-up, 1 to "Done?") | **PREVIEW** | Leak |
| Item page | Same session thread, same rules | **Same 12** | **PREVIEW** | Leak |
| Board (same sessions, and 5 on no Desk) | Activity tab (#872) | **Same 12**; the 5 sessions on no Desk got no Cue messages | **PREVIEW** | Leak |
| Crew lead (48 of the 59 have a crew) | Crew requests: Activity on the Desk, the CREW card on the Board | Replies to a crew request (review, Send fixes) are work you asked for: they stay | as the session | As the session |
| Crew member | Left out (#1440) | n/a | n/a | **Steps unfolded** for a member that never talks |
| Loop (3 runs) | Left out, start and round lines kept (#1440) | 6 replies to Cue: all to a round prompt (its work) | **FOUND, INBOX, ATTACH, NOTE FOR NEXT TIME, DECISION** | Raw lines only |

What a session's reply to Cue answers was read from the hub's stamp (`answers`, `took`, #1439), the same as the lead's.
Of the 220 replies stamped "Cue" in Desk sessions on 10–11 Dec, most answer the item's hand-off (89), the lead's notes
(97, often with your answer in them) or a route back to it (19). Those are the session's work on what you asked, and
belong. Only the replies to Cue's upkeep don't:

- "CHECK: #1601 | Nothing to try: …" (a check line written again after Cue's follow-up)
- "#1602 needs no commit because it didn't change anything" (to a follow-up)
- "#1619 isn't done: Cue 0.1.99 hasn't been released …" (to "Done? Write DONE: #1619")

## The rule now (#1644)

- **A session's chat, an item's page, the Board:** a reply the hub stamped as answering only Cue, whose turn took only
  Cue's upkeep (a nudge, a follow-up, a Desk change, a hand-off note to write), goes to Activity whole, under the
  message it answers. Everything else stays (`ui/desk/runs.js` `dkChoreReply`, `DK_CHORES`). A loop's session is never
  moved: its rounds come as nudges.
- **Every chat:** PREVIEW, INBOX, ATTACH, DECISION, FOUND and NOTE FOR NEXT TIME are Cue's lines and are never drawn as
  text (`ui/core/md.js` `CUE_LINE`). Each shows in its own place: the item's preview, the Inbox, the loop's decisions,
  findings and notes.
- **A crew member's chat:** a run of more than three steps with no words between them folds under one bullet, "N
  steps ›", like a member that talks (`ui/chat/render.js` `bulletsBlock` `whole`).

Kept as they are, on purpose: replies to the item's hand-off, the lead's notes and a route back (the session's work),
and replies to crew requests (you pressed the button). The leads' and sessions' own instructions don't change: nothing
here asks them to write differently, so `lead_skills/*.md` and the Desk block are unchanged.

Tests: `tests/ui/specs/session-chat-upkeep.spec.mjs` (each chat, and the raw lines), and
`tests/ui/specs/crew-chat-same.spec.mjs` "a crew member that never talks between steps still folds them under one
bullet". docs/rules/README.md rule 1, line 6.
