# Why a lead's note went again, days later, to a session whose item was done

Item #1399, 6 December 2026. Finding the cause only: the code is unchanged; one test shows the repeat on purpose.

## What was seen

A plain session held one Desk item, which finished on 3 December. The lead's NOTE on that item went to it on
3 December at 17:41 UTC, while the item was at work. The same note went to it again on 5 December at 21:27 and on
6 December at 02:33, word for word, with one change: the item's title in its head now ended ", done"
("Note from the Desk lead on Desk item #N (Title, done): …"). The lead wrote it only once.

## What the ", done" proves

The words are made fresh each time, not replayed from a saved message: `note` (desk/hub/turn/route.rs) builds them
from the item's state at the moment it's called, and only it adds ", done". A send kept and sent again later (a Retry, a
message held while the Desk was paused, a notice held for a resting session) carries its words as they were made, with
no ", done". So on 5 and 6 December `note` itself ran again on the finished item.

`note` has three callers that write the lead's words: the lead's `NOTE:` line (desk/hub/turn/said.rs, `lead_said`),
kept notes for an item nobody held yet (`deliver_kept_notes`), and an answer to a holder's question. A kept note is
only kept while nobody holds the item, and this one had a holder from start to end. The question's answer starts
"Answer to your question:". That leaves the `NOTE:` line: **a turn of the lead's that held the 3 December NOTE line
was read again, and its NOTE acted on again.**

## Why reading it again sends it again

Three guards could each have stopped the second send. None did:

1. **The turn's own sent list** (#1172, desk/hub/turn/heard.rs `turn_read`, `sent_once`). Cue reads a turn whole each
   time it stops (hook/mod.rs `final_turn`: everything since the turn's prompt), so the list remembers what this turn
   already sent. But `turn_read` treats any text that doesn't go on from the last text read as a new turn, and clears
   the list. Once the lead has ended any other turn with a Desk line in it since, an old turn read again counts as
   new, with nothing sent. (A turn with no Desk lines isn't read at all, so it leaves the list as it was: the test
   needs a later turn with a line, as a working lead's always has.)
2. **The note's own guard** (#1147, `st.desk.run.notes_sent`). It refuses the same words to the same holder only until
   that holder's turn ends (said.rs clears it then). The holder answered on 3 December.
3. **The item being done.** `note` sends to whoever still holds the item, at any stage, done included. It refuses a
   done item only when nobody holds it (`keep_note`). A finished item keeps its holder, so the session that finished
   it gets the note again, its title marked ", done".

Guards 1 and 2 live only in memory (`st.desk.run`), so a restart or an install clears both anyway.

Nothing checks what's already on record: the first send is a step on the item's Thread, with its delivery (who it
went to, the words, "sent"). A NOTE whose words already went to that holder could be checked against that.

## Made to happen on purpose

`a_leads_old_turn_read_again_doesnt_send_its_note_again` in src-tauri/src/testing/tests/desk_notes.rs (a World
test, headless). An item goes to a session, and the lead ends a turn with `NOTE: #id | …`, which goes once. The holder
answers, the lead ends another turn with a Desk line (an ITEM), and the item is set done. Then the lead's first turn
is heard again as if it had just ended. The holder gets the note a second time:
"Note from the Desk lead on Desk item #1 (Spacing, done): The trouble began with the new setting". The test asserts the right outcome
(once), so it fails today and is marked `#[ignore]` until the fix. Run it with
`cargo test --manifest-path src-tauri/Cargo.toml --lib -- desk_notes::a_leads_old_turn_read_again --ignored`.

## What read the old turn again (not proven here)

Cue's records of that Desk aren't on the Mac this was worked on, so the trigger at 21:27 and 02:33 is not proven.
Two known ways hand Cue an old turn's words as a turn just ended, each to look for in Cue's records at those times:

- **A compaction or other turn that ends with no words.** Cue then looks the reply up in the transcript
  (`final_turn`), from the last entry that reads as a prompt (`turn_start`, `opens_a_turn`). Entries it doesn't take
  for a prompt (a compaction summary starting with `<`, other sessions' messages, Claude Code's own notes) make it
  reach back past them, into older turns (docs/reviews/chat-entries-review.md, B: a lead's reply shown again after a
  compaction). #1389 stopped a hosted compaction counting as a turn's end; `turn_start` is still blind to the summary.
  What to look for: the lead compacting, or a turn ending empty, at 21:27 and 02:33.
- **Cue starting again and taking a hosted session's old run as new.** #1383 fixed one way (an older host's run read
  from the wrong place). It landed between the two repeats, so if this was the trigger, another way is still open.
  What to look for: a restart or install of Cue just before each time.

Whichever it was, the three guards above are what let it through. Closing them (below) stops the repeat whatever reads
an old turn again.

## Fixed (#1415)

- `turn_read` keeps what each of a session's last 32 turns sent, not only the last one: an older turn read again
  after others sends nothing it sent. Memory only, as before, so a restart still clears it.
- `note` refuses a done item even with a holder: the lead is told "#N note not sent: it's done".
- The Thread check below wasn't added: a lead's same words after its holder answered are a new note by design (#1147),
  and the Thread can't tell that from an old turn read again. With done items refused, what's left is a re-read
  after a restart on an item still at work.
- The test runs (no `#[ignore]`), with one for each fix on its own.

## What closes it (as proposed by #1399)

- A NOTE isn't sent to a done item's holder: refused like a done item with nobody holding it ("it's done"), and the
  lead told so.
- A NOTE whose words already went to that holder, by the item's Thread (a note step with that delivery), isn't sent
  again from a turn read again. That record is kept on disk, so it holds across a restart, unlike the two memory guards.
- Then take the test's `#[ignore]` off.
