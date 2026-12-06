# What reaches a session's chat, and where the wrong things get in

Item #1391, 5 December 2026. Finding the causes only: nothing in the code changes here. Proven from real transcripts
and Cue's own records (its database, read only), with times in UTC.

## Where a chat's entries come from

A session's chat is drawn from four places. Everything that showed wrongly came in through one of them.

1. **The session's thread** (its last few exchanges, kept by the hub and saved in `exchanges`). Written by:
   - your prompt (the prompt hook, or a hosted session taking your message): `you`
   - Cue's own messages to it (briefs, notes, Desk blocks, answers to Desk lines): `you`, marked as Cue's (`by_cue`,
     with a kind) so the window draws them as Cue's, not yours (docs/cue-messages.md lists them all)
   - the reply at each turn's end (`hub/turn_end.rs`): `agent`. Its words are the turn's last reply as Claude Code
     reports it, or, when that is empty, what Cue reads back from the transcript (`hook::final_turn`)
   - an ask it made ("Bash: …") and your answer to it (`note_ask`, `note_decision`)
   - other sessions' messages to it (`note_teammates`, peer messages): `peer`
   - when Cue takes in or resumes a session: its last few turns, read from the transcript (`Hub::resumed` with
     `transcript::recent_context`)
2. **The turn's card**, when a session waits for you: the window adds the card's words as a reply when the thread
   has no such reply (`ui/chat/thread.js`, `finishedText` in `ui/core/md.js`). The add-on's chat copies this.
3. **The steps** of each turn, read from the transcript (`logs/steps`): its tool calls and what it said between them.
4. **Older messages** you load by scrolling up: Cue's saved log, then the transcript itself
   (`transcript::conversation_before`).

## Every kind of entry, and whether it should show

| Entry | Should it show? | Today |
|---|---|---|
| Your message | Yes, as yours | Yes |
| The agent's reply at a turn's end | Yes | Yes, but see A and B: the wrong words can be taken for it |
| What it said between steps | Yes, inside the turn's steps | Yes |
| An ask and your answer | Yes, small | Yes |
| Another session's message | Yes, as theirs | Yes |
| Cue's messages to a session (brief, note) | Yes, as Cue's | Yes |
| Cue's messages to a Desk lead, and Desk lines | Desk's Activity, not the chat | Yes (docs/rules rule 1) |
| A Desk lead's words in a turn Cue started | Only when it tells you something you need | Always shown: see D |
| Filler ("Nothing to do.", "Noted.") | No | Shown when written: see C |
| Compaction summary ("This session is being continued…") | No, never | Shown as Claude's reply or as yours: see A |
| A reply repeated after a compaction | No | Shown again: see B (fixed in #1389) |
| Old turns repeated when Cue starts | No | Shown again: fixed in #1383 (a resume read an older host's run from the wrong place) |
| Claude Code's own notes (`<local-command…>`, `/compact` echo, task notices, Stop hook feedback, "No response requested.") | No | Kept out: filtered by `harness_text`, `placeholder_reply`, the `<` check and `isMeta` |

## A. The compaction summary shown as Claude Code's reply

**Seen:** cue-1370's chat, 03:47 (19:47 local): "Claude Code · 5m ago" over "This session is being
continued from a previous conversation…".

**How it got there, step by step** (transcript `906f60f9…`, lines 2089 to 2112; Cue's records for that session):

1. At 03:46:55 Cue sent `/compact` to the session, which Cue runs itself (hosted). It finished at 03:47:37.
2. Claude Code reports a compaction as a turn of its own that ends with no words. The installed app then (installed
   19:46 local) still took that for the end of a real turn: the session's record shows a 64 ms "working" stretch at
   03:47:37.6, then "waiting".
3. With no words, Cue looked in the transcript for the turn's reply (`hook::final_turn`). Its turn starts after the
   last entry that reads like a prompt (`turn_start` with `opens_a_turn`). The summary entry is a "user" entry, not
   marked meta, and starts with plain words, so it counted as a prompt: nothing after it, so no reply.
4. With no reply, the card's context was read from the transcript (`recent_context(path, 2)` in
   `hub/turn_end.rs` `stopped_for_you`). `recent_context` skips meta entries and ones starting with `<`, but not the
   summary (`isCompactSummary`), so the summary became the context's last entry, as "user".
5. The window shows a waiting card's words as the agent's reply when the thread has none: `finishedText` takes the
   card's message, or else **the last context entry, whoever said it**. So the summary was drawn as a reply.

**How often:** 10 such cards in Cue's records since 3 December (empty message, context ending in the summary), on 9
sessions, all hosted: cue-desk-lead-28 twice, cue-1274, cue-1291, cue-1339, cue-1333, cue-1343, cue-1354-2, cue-1373
and cue-1370.

**Where it gets through (three holes, any one closed would have stopped it):**
- the compaction counted as a turn's end. Closed by #1389 (`hosted/translate.rs`).
- no reader of the transcript knows the summary entry: `isCompactSummary` is skipped only by the steps
  (`logs/steps/take.rs`). `recent_context`, `conversation_before` and `turn_start` all take it for something said.
  Still open: a resumed session whose last turns include a compaction gets the summary in its chat as **your**
  message (`Hub::resumed`), and scrolling up into the transcript shows it as yours too. Cue's records hold one
  (8 November, session `c2260dc2…`, as "you").
- the card's fallback (`finishedText`) shows a context entry of yours, or of anyone, as the agent's reply. Still open:
  any turn that ends with no words (only tool calls, say) puts its last context entry up as a reply.

## B. The lead's message shown twice after a compaction

**Seen:** another Desk's lead (`faa258dd…`): "Bug #759 is ready for you to check…" at 02:33:23 and again at
02:34:08. The transcript has it once (line 1854).

**How:** the same steps 1 to 3 as A, with one difference. This summary starts with
`<artifact-content-authored-by-others/>` (line 1870), so it did **not** read as a prompt (step 3), and the turn was
taken to start back at the last real prompt, before the compaction. The reply in it was "Bug #759 is ready…", so
that was noted again as the new turn's reply.

So A and B are one cause: the compaction's empty end was read as a turn, and its reply was looked up in the
transcript by readers that don't know a summary entry. Which of the two showed depended only on the summary's first
characters.

**Where it gets through:** `hosted/translate.rs` (the compaction's result taken as a turn's end) and `hook/mod.rs`
`turn_start` (blind to the summary). The first is closed by #1389; the second is still open, as in A.

## C. "Nothing to do." from the lead

**Seen:** cue-desk-lead-28 wrote "Nothing to do." at 02:37:03, 03:17:42, 03:19:57, 03:39:33 and 03:39:35, each in
answer to a Cue notice. Each is the lead's own words, in its transcript.

**Where it gets through:** nothing in the chat drops a reply for its wording, by design (docs/rules rule 1, line 3:
a reply with words to a turn Cue started stays in the chat). Before #1389 nothing in the lead's rules told it to stay
quiet. #1389 added: "A message from Cue that needs nothing from you … end your turn without writing anything"
(`desk/lead_skills/core.md`). Since that rule landed (05:10), the cue lead has written no "Nothing to do." (Cue's
records to 06:17). A lead started before then keeps its old rules until it starts again.

## D. A lead narrating every routine step

**Seen:** that same Desk's lead, 04:47 to 04:53, on #760 and #763 (a screenshot of its chat): "Swapping Task #760's
… copy for a Cue copy.", "…so I've told it to stop and wait.", "…is working again in its new Cue copy.",
"I've told Task #763's session it can wait idle…", and five more. Each is its own turn, in answer to one of Cue's
messages (an answer to TAKE COPY, a route, a stop, a Desk update), and each is a sentence followed by a Desk line.

**Where it gets through:**
- **The chat shows it by rule.** Rule 1, line 3 (docs/rules/README.md, `ui/desk/lead_lines.js`): in a turn Cue
  started, the Desk lines go to Activity and any words stay in the chat. A sentence in front of a TAKE COPY line is
  "words", so it stays.
- **The lead's rules ask for it, and nothing says otherwise.** `desk/lead_skills/core.md`: "you hand it out … and
  say why", "Say why in one line each time: who takes it and why them", and "Your job is to steer … unstick it
  yourself". The why already has a place in each line (`| why:`), but nothing says so, so leads write it twice: once
  as a sentence for the chat, once in the line. #1389's new line covers only messages that need nothing from the
  lead; a step the lead takes (a swap, a route, a note) isn't covered, so it's narrated.
- **The lead's promise doesn't last.** Asked at 05:12, it answered "From now on I'll write to [you] only when [you]
  need to act, decide or look", but that lives only in its conversation: a compaction or a fresh lead loses it.

## What closes each (for a fix item, not done here)

- **A, B:** one reader of "is this something said?" for every transcript reader (`recent_context`,
  `conversation_before`, `turn_start`, `final_turn`), that skips `isCompactSummary` as the steps already do; and the
  card fallback showing only the agent's own context entries, never one of yours.
- **C, D:** decide rule 1, line 3: either a Cue-started turn's words show only when they ask or tell the user
  something (a line for them, a question), or the lead's rules say plainly that a routine step needs no sentence: its
  why goes in the line's `why:`, and Activity shows it. Either way it's a change to the rule, so it starts in
  docs/rules/README.md.
