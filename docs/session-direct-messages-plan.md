# Plan: sessions ask each other directly

Item #1823. A plan only: no code changes. Written to be read aloud. Mocks are on the current ideas canvas, page
"Sessions ask each other directly (#1823)": a Today row and three options, A, B and C.

## In short

Today, when one Desk session needs a fact from another, it goes through the Desk lead: the asker writes TO LEAD, the
lead reads it and sends a NOTE to the other session, that session answers with TO LEAD, and the lead sends a NOTE
back. That is two hops each way, four lead turns, and the lead's tokens spent passing words on.

The idea: a session asks a related session straight, through Cue. Cue carries the question and the answer, shows both
on the two items, and tells the lead one line when the thread ends. Choices still come to you. Sessions only swap
facts: which files, what the plan is, what state something is in, when it lands.

It works the same for a session on this Mac and one on another machine, because Cue on this Mac carries every message
over the connection it already keeps to each machine.

## What Cue does today

Read from the code as it is now.

- **TO LEAD.** A session writes `TO LEAD: <words>`, or `TO LEAD: #<id> | <words>` about another item. Cue sends it to
  whoever runs the Desk, and both chats draw it as a band: "From <sender> → <lead>", the words, "Delivered · the lead
  answers it below". It is kept as a band record (sender, receiver, when it was delivered, the answer).
- **NOTE.** The lead writes `NOTE: #<id> | <words>`. Cue sends it to whoever holds that item, at any stage, and shows
  it on the item. One for an item nobody holds yet waits for whoever takes it.
- **Bands between Desks.** Leads of two Desks talk with TELL DESK. Each is kept with whether it was answered, and one
  left unanswered comes to you as a question.
- **Direct messages between sessions already happen, outside Cue.** Some agents can message another session of
  theirs directly. Cue notes such a message and draws it as a band in the receiving chat, but it didn't carry it: it
  only works between sessions of the same agent on the same machine, Cue can't hold it, cap it or tell the lead, and
  the sending item doesn't show it.
- **Remote sessions.** A hosted session on another machine is reached over Cue's one connection per machine. A message
  to it is held while the connection is made again, then sent once, in order. Cue copies the session's log back as it
  is written, so its lines (DONE, TO LEAD) read here like a local session's. A machine that doesn't answer is marked
  so on its sessions, and Cue reads it less and less often, down to every five minutes.

## What it should do

The guards you set, and the lead's additions, as rules Cue enforces, not rules the sessions are asked to keep.

1. **Every message shows on both items.** The asker's item and the answerer's item each show the question and the
   answer, in the same place, with who sent it and when.
2. **Choices still go to you.** Sessions swap facts. A question that asks the other session to decide something about
   the product (how it looks, what's left out, a trade-off) isn't answered between them: the answerer says it's a
   choice, and Cue turns it into a question for you on the Desk, with both items named.
3. **Only related sessions can ask each other.** Cue checks before it carries anything. Related means: both items on
   the same Desk and linked, one waiting `after:` the other or filed `from:` it; or one item worked in two repos (its
   two halves). Anything else is refused at once with why, and the asker can still use TO LEAD.
4. **No passing on what a session may not do.** A session can't ask another to run, push, delete or release anything
   its own permissions or Ask me before would stop. Cue reads the question for such asks (the same words it holds for
   Ask me before) and refuses it; the answerer is also told in its message that it takes facts only.
5. **A session can ask, not hand out work.** "Can you also change X" is refused: that's a route, and routes are the
   lead's. Cue refuses a question that asks for a change and says "ask the lead to route it".
6. **Through Cue's own channel.** Not the agent's own remote control: Cue's send, the same as a NOTE. So it works on
   any machine, for any agent Cue runs (Claude, Codex, Pi), and every message shows on the Desk.
7. **About three rounds, then the lead.** A round is one question and its answer. After the third, Cue closes the
   thread and sends it to the lead as one TO LEAD with the whole exchange folded in.
8. **The lead hears one line when a thread ends.** In the Desk's Activity: "#1831 asked #1832 · 2 rounds · settled:
   <a few words>". Not in your chat.
9. **A question unanswered for a few minutes goes to the lead.** Five minutes by default. The lead sees it as a
   TO LEAD from the asker, and can NOTE the other session or answer itself.

## The lines

Two new lines a session writes, each on a line of its own, read by Cue the same way it reads TO LEAD:

```
ASK: #1832 | Which word will the send state carry while it retries?
REPLY: #1831 | "retrying", with a try count. It lands in about 20 minutes.
```

- `ASK: #<id> | <question>` goes to whoever holds #<id>. Cue answers the asker at once: "Asked #1832", or why not.
- `REPLY: #<id> | <words>` answers the open question from #<id>. A REPLY with no open question is refused.
- `CHOICE: #<id> | <the question for you>` is the answerer's way to say "that's not mine to settle". Cue closes the
  thread and puts the question on the Desk's Needs you, naming both items. Your answer goes to both sessions.
- Either side can end a thread with `REPLY: #<id> | … | done`. Cue then writes the lead's one line.

The session's brief gets one paragraph: who it can ASK (Cue lists the related items, their holders and where they
run), the three-round cap, facts only, and that a REPLY is expected within a few minutes.

## How a message gets there

Cue on this Mac is the one place every message passes through, wherever the two sessions run.

**Both on this Mac.** Cue reads the ASK in the asker's chat as it is written, checks the guards, saves the thread, and
sends the question to the holder the way a NOTE goes: live, or kept until its turn ends. The holder's REPLY comes back
the same way.

**One or both on another machine.** Nothing new on the wire. The ASK line reaches Cue here because Cue already copies
every remote session's log to this Mac. The question goes out over Cue's existing connection to that machine, the same
send a NOTE uses, held while the connection is made again and sent once, in order. The REPLY comes back in the log copy.
Two sessions on two other machines still talk through this Mac: each line comes here, and goes out from here.

**That machine is offline.** The question waits in Cue, saved with the thread, so it survives Cue quitting or an
install. The asker is told at once, in its own chat and on its item: "#1832's machine isn't answering. Your question
waits and goes when it's back." The thread shows "Waiting for the machine" with how long. The five-minute clock for
going to the lead starts only once the question is delivered, so the lead isn't told about a machine being away; the
Desk already shows that on the machine's sessions. If the machine stays away past 30 minutes, the asker is told again
and the question goes to the lead, so the asker isn't left waiting.

**The asker's machine goes away before the REPLY arrives.** The REPLY is saved here and shown on both items at once;
it reaches the asker when its machine is back, the same held send.

**Showing it here.** Both items' pages are drawn on this Mac from the thread Cue saved, not from either session's
chat. So the exchange shows on both items even while a machine is offline.

## Three ways to show it

All three use the same lines, guards and delivery. They differ in where the exchange shows on an item.

### A. Bands in each chat (picked 19 December 2026)

Each question and its answer is a band in both items' chats, the same band TO LEAD and messages between Desks use
today: "#1831 → #1832", the question, the answer under it, "Round 1 of 3". A choice shows as a band with "Sent to
you". When the thread ends, a thin line closes it: "Done · 2 rounds · the lead was told".

- Changes: the band already drawn for TO LEAD now also carries ASK and REPLY; a round counter; a closing line.
- Cost: S. The band and its record exist; this adds two kinds and the counter.
- Weak spot: a long back-and-forth fills the chat you read for the session's own work.

### B. One folded card per thread (suggested)

Each thread is one card in both items' chats, at the time it started: "Asked #1832 · Send state words · Settled · 2
rounds". Folded by default once it ends; open while it's live, with "Waiting for #1832 · 1 min" or "Waiting for the
machine". Opened, it shows the exchange as question and answer pairs. A choice in it shows as "Sent to you" and links
to the Needs you card.

- Changes: a new card kind in the item chat, drawn from the saved thread.
- Cost: M. A new card, with its folded and open states.
- Why suggested: one card per conversation keeps the chat readable, and the card says the state at a glance.

### C. A "Between sessions" tab on the item

The item page gets a third tab next to Chat and Activity: "Between sessions", with a count while a thread is live.
The chat keeps only the session's own work and your words; threads live in the tab, newest first.

- Changes: a new tab on the item page, with a count on it.
- Cost: M. A new tab and list; the chat itself is untouched.
- Weak spot: you have to open the tab to see that two sessions are talking.

In every option the lead's one line goes to the Desk's Activity, and a choice goes to Needs you, as the mocks show.

## Round 2: a colour for each kind of band

Bands were picked. Round 2 asks whether a band between two sessions should look different from a session's band to
the lead. The mocks are screenshots of Cue's real item chat: the band that runs the chat's full width with the two-arrow
tile, "To <lead> · #<id> <title>", the lead's reply and "Answered by <lead> · Open its chat". In every option the band
with the lead stays as it is; only the "To <session>" and "From <session>" bands change.

- **Today.** Both kinds are the same moss tint; only the name in the head says which.
- **A. Deeper moss for the lead, grey for sessions.** A grey alone was too close to today's moss tint, which is nearly
  grey in light. So the band with the lead goes from a 16% to a 26% moss tint, and bands between sessions take the
  chat's second panel colour, a neutral grey, with their two-arrow tile drawn as an outline. Two signs, no new colour.
  Cost: XS.
- **B. Outline for sessions.** No fill, a hairline above and below across the chat. No new colour; the quietest.
  Cost: XS.
- **C. Blue for sessions.** A soft blue band with a blue tile, deep blue in dark. The clearest at a glance, but it adds
  a second hue to a design system that keeps to one, and needs a new colour pair checked for contrast. Cost: S.

## What's new to build

1. The ASK, REPLY and CHOICE lines, read from every session's chat (local and copied from remote).
2. The thread record, saved: the two items, their holders, each message, rounds, state (asking, waiting for the
   machine, answered, done, sent to lead, sent to you).
3. The guards: related items only, no actions, no handing out work, three rounds, five minutes.
4. Delivery through the existing send, with the offline wait and the two messages to the asker.
5. The lead's one line in Activity, and the TO LEAD it gets when a thread is capped or unanswered.
6. The item page view, by the option picked.
7. The paragraph in each session's brief, and the lead's own guide updated to say threads exist and what it's told.

## Left out

- Sessions that aren't on a Desk item can't ASK. Without an item there's no place to show it.
- Asks between Desks stay with the leads (TELL DESK). A later step could allow it for items linked across Desks.
- Pictures and files in a question. Words only; a session can name a file path.

## Where the build (#1824) differs

- The lines are `ASK ITEM: #<id> | …` and `REPLY ITEM: #<id> | …`, not `ASK:` and `REPLY:`: `ASK:` is already the
  lead's question for you. `CHOICE: #<id> | …` is as planned.
- Cue doesn't answer "Asked #1832" on every question: only a refusal, or the machine-away notice, goes back to the
  asker, so a delivered question costs it no turn.
- Related also counts an item split from the other (SPLIT), and two pieces split from the same item ("halves"), on any
  Desk. A question for an item nobody holds yet is refused (use TO LEAD).
- A CHOICE is a card on Needs you in the asker's name, on the asker's item; your answer on that card goes to both
  sessions. A CHOICE not yet answered is raised again if Cue restarted, and two CHOICEs on one item are two cards. One you
  dismiss stays dismissed.
- A thread ends without `| done` too: after 30 quiet minutes with no new question, at once when either item is done or
  dropped, or when one is held or paused and nothing in the thread waits on an answer (a question already handed to
  a paused item still takes its answer, #1835). Each end writes the lead's one Activity line.
- The 5 minutes count from when the question reaches the session, not when Cue queues it: a question kept for a busy
  session shows "Sending…" until it's taken. Time the holder's machine is away doesn't count; the question waits and
  goes again when the machine is back, never twice. A question not taken after 30 minutes goes to the lead.
- An answer that comes after a question went to the lead is still shown and passed to the asker.
- A REPLY answers the oldest open question asked of the sender; an answer already saved is never replaced.
- The check against handing out work or actions covers questions, answers and choices ("can you push…", "you need to
  run…"); a fact question such as "when will you push it?" still goes.
- The window: bands with the lead are a deeper moss with a filled tile; bands between sessions are grey with an
  outlined tile. The line after a thread says "the lead was told", "sent to you" or "went to the lead".

## A session's messages with its lead, in its own chat (#1847)

- Why they didn't show: on the item's page, a reply to one of Cue's nudges ("Done?") goes to Activity whole (#1644),
  and its TO LEAD band went with it; and the lead's NOTE, like every message of Cue's in a Desk chat, went to Activity.
  So a session that wrote to the lead while answering a nudge showed neither its message nor the answer.
- Now a reply with a TO LEAD or ASK ITEM stays in the chat, whatever it answered. The lead's NOTE is the lead's band,
  "From <lead> → <session>", the item, the words, "<session> answers it below", on the item's page and the Board alike
  (and still Cue's line in the Desk's Activity, which keeps every message Cue passed to a session).
  A NOTE that answered the session's TO LEAD isn't drawn again: it's under that band as "<lead> replied".
