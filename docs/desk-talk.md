# Your talk with a session, and the lead's messages to it (#2069)

## The cause

What you type into an item's page (or a session's own chat) goes straight to that session as a note about its item,
and the Desk lead gets no copy (#276, `ui/desk/view.js` `deskBoxItem`, the hub's `turn/act.rs` `note_to_holder`). So
the lead's NOTE, ANSWER, ROUTE back and STOP were written without knowing what you'd said: the session could get two
people's words that disagree.

## The rule now

- **The lead sees your words.** The item's line in its Desk block carries your latest words to its session since the
  lead's last turn (its last block, or the message its latest turn began on, the later: `turn/talk.rs`
  `lead_turn_at`), cut short: `| the user wrote to its session since your last turn (their words win): "…"`. It's read
  with the lead's next message; it never wakes the lead (`talk.rs` `block_words`, `lead/item_lines.rs`).
- **The lead's line goes as written, and the lead is told straight after.** A NOTE, ANSWER or ROUTE back to a session
  you wrote to while the lead worked is carried out as it always was; once its message went to that session, the lead
  is told `Sent: … The user wrote to that session while you worked: "<your words>"`, so it can follow up with a NOTE
  if its line went against them (`turn/said/talk_said.rs`). Nothing is held, handed back or kept waiting.
- **The order is the one it always was.** Your words reach the session first; a message of the lead's to a session at
  work on them goes once that turn ends, as any message to a busy session does; your answer in its chat answers its
  question before the lead's ANSWER, which then finds nothing to answer.
- **The session knows.** Every brief says the owner's words in its own chat win over the lead's, and to tell the lead
  so when they differ (`desk/mod.rs` `OWNER_WINS`); the lead's rules say the same (`lead_skills/core.md`).
- Your words are read from the session's own chat, so it's the same for a session on another machine, and with Away on
  or off. For a message about an item, only words written since the session began on that item count.

## Every way a message reaches a session you're talking to

| From | What | What happens |
|---|---|---|
| Lead | NOTE (another Desk's lead's NOTE on the item too) | goes; the lead is told after if you wrote it while it worked |
| Lead | ANSWER to a holder's question to you (sent as a note) | goes; told after. Your own answer in its chat comes first and settles the question |
| Lead | ANSWER to a landing clean-up card | answers Cue's card, as ever (not a chat message) |
| Lead | ROUTE back to its holder | goes; told after |
| Lead | ROUTE of an item to a session that doesn't hold it (its brief) | goes: new work, queued as ever |
| Lead | STOP | at once |
| Lead | PAUSE / RESUME / CLOSE, PARK, MOVE, COPY taken back, MERGE fold, CUT | at once: notices of a step taken on the item |
| Cue | "Done?" nudge as its turn ends | as ever, at its turn's end |
| Cue | follow-ups to its own lines (a DONE or CHECK line to write again) | at once: an answer to what it just wrote |
| Cue | "isn't done" after a failed install, landing questions | as ever, during finishing |
| Cue | briefs from Start now or the queue | as ever |
| Session | ASK ITEM / REPLY ITEM from a related item's session | as ever: facts between sessions |
| You | your own words from its page or chat | straight to it, first |

Tests: `src-tauri/src/testing/tests/desk_talk.rs`.
