# Your talk with a session, and the lead's messages to it (#2069)

## The cause

What you type into an item's page (or a session's own chat) goes straight to that session as a note about its item,
and the Desk lead gets no copy (#276, `ui/desk/view.js` `deskBoxItem`, the hub's `turn/act.rs` `note_to_holder`). So
the lead's NOTE, ANSWER, ROUTE back and STOP were written without knowing what you'd said: the session could get two
people's words that disagree.

### Cue's own messages taken for yours (29 Dec)

The lead sent an item's session two NOTEs in a row while it worked; after the second, Cue told the lead "The user wrote
to that session while you worked" and quoted the lead's own first NOTE. The cause: a message to a busy session is kept
for its turn's end (`sessions/kept_message.rs`), and a kept message is never marked Cue's whole (`cue` stays false):
which words in it are Cue's is kept apart (`cue_parts`), because it can hold yours and Cue's together. Reading your
words, `turn/talk.rs` trusted `cue` alone, so the kept NOTE counted as yours. The same went for any crew report or
notice Cue kept for a busy session. Once a kept message goes, its copy in the chat is marked Cue's by its words
(`sessions/cue_said.rs` `mark_cue`), here and on another machine alike: the prompt hook reports what the session got,
and Cue matches it against what it sent.

That repair still read "yours" as "not known to be Cue's", and two more of Cue's own lines got through: after a lead's
STOP, Cue writes "⏹ the Desk lead stopped it" into the session's chat itself (`desk/hub/turn/said/stop_said.rs`, via
`Hub::interrupt_noted`), never marked Cue's; and a reopening after a failed full run ("Desk item #… is open again: …",
`desk/hub/landing/main_line.rs`), sent long before its copy came back, was no longer in Cue's memory of its words
(`sessions/cue_said.rs` keeps 64, for 30 minutes), so the session's report of it read as typed by you.

### Who sent it, said where it's sent

A message counts as yours only when it's marked so (`Exchange::by_you`, `sessions/by_you.rs`):

- **Sent by you from Cue** (typed, dictated, a card's button that sends words, the add-on): `Hub::send_saved` with
  `Said::You` notes it (`Sessions::you_send`), and its copy in the chat, a kept message holding it, and the session's
  report of it are marked yours.
- **Typed into the session's own terminal**: the session reports a prompt (its hook here, its events from another
  machine, a session's first prompt) that Cue didn't send (`Sessions::reported`).
- **Anything Cue or a lead sends** goes through `Sessions::cue_says` as it's sent and is remembered by its start (the
  last 512, no time limit, spacing and a paste's wrapper left out), so its report is marked Cue's however late or
  changed it comes back. What Cue writes into the chat itself (a stop's "⏹" line, a session's older messages read back
  on resume) is never reported, so never yours.

Every place Cue writes into a session's chat goes one of those two ways: briefs and queued starts (`turn/route.rs`,
`turn/queue.rs`, `lead/new_start.rs`), reopenings and send-backs (`landing/main_line.rs`, `turn/act.rs`,
`landing/put_back.rs`), stops (`said/stop_said.rs`), the lead's notes and answers (`turn/act.rs`, `said.rs`), landing
and full-run messages (`landing/*`, `stall/lead_land.rs`), hand-offs (`hub/hand_off_note.rs`), carry-ons after a limit
or a restart (`hub/send_at.rs`, `stall/unstick.rs`), answers from another item (`turn/peer.rs`, `turn/peer_hub.rs`),
crew reports and notices (`hub/team/*`, `feed.rs`). The lead's block and what it's told after a line read only
messages marked yours (`talk.rs` `words`), with Cue's parts of a kept message and anything the Desk sent lately taken
out. Nothing sent to a session ever says one of those lines was yours.

## The rule now

- **The lead sees your words.** The item's line in its Desk block carries your latest words to its session that the
  lead hasn't had (written after its last block was made, and not told it already: `turn/talk.rs` `seen_till`), cut
  short, with how long ago: `| the user wrote to its session 4m ago (their words win): "…"`. They're read from what
  you wrote (`Hub::prompt_from_you` notes it in the session's chat), with the lead's next message; they never wake the
  lead (`talk.rs` `block_words`, `lead/item_lines.rs`).
- **The lead's line goes as written, and the lead is told once, straight after.** A NOTE, ANSWER or ROUTE back to a
  session you wrote to after the lead's last block is carried out as it always was; once its message went to that
  session, the lead is told `Sent: … The user wrote to that session while you worked (2m ago): "<your words>"`, so it
  can correct with a NOTE or STOP if its line went against them (`turn/said/talk_said.rs`). Those words are never
  told again, in a second line or a later turn (`DeskRun::talk_told`). Nothing is held, handed back or kept waiting.
- **The order is the one it always was.** Your words reach the session first; a message of the lead's or Cue's to a
  session at work goes once that turn ends, as any message to a busy session does; yours, written after one of theirs
  was kept, still go first, theirs after (`Sessions::held_cue_apart`); your answer in its chat answers its question
  before the lead's ANSWER, which then finds nothing to answer.
- **Everyone is told.** The lead's rules say not to write to a session you're talking to unless it can't wait, and
  that your words there win (`lead_skills/core.md`); every brief says the same, and to tell the lead in a TO LEAD line
  when its message differs from yours (`desk/mod.rs` `OWNER_WINS`).
- Your words are read from the session's own chat, so it's the same for a session on another machine, and with Away on
  or off. For a message about an item, only words written since the session began on that item count.

## Every way a message reaches a session you're talking to

| From | What | What happens |
|---|---|---|
| Lead | NOTE (another Desk's lead's NOTE on the item too) | goes; the lead is told once, after, if you wrote it after its last block |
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

The add-on: your words it sends count when they go through `Hub::send` / `Hub::send_saved` as `Said::You`, as the window's do; one sent any other way would not count (no copy of it on ayla-mac to check).

Tests: `src-tauri/src/testing/tests/desk_talk.rs`.
