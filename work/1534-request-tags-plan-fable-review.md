# Fable review of the #1534 plan (request tags)

Item #1536, 8 December 2026. Reviews `work/1534-request-tags-plan.md` as written in #1534's copy. I read the plan, then
the code on my own: `sessions/answers.rs`, `sessions/cue_said.rs`, `sessions/thread.rs`, `hub/turn_end.rs`,
`hub/send.rs`, `hub/quiet.rs`, `desk/hub/core/desk.rs`, `desk/hub/turn/said.rs`, `desk/hub/stall/unstick.rs`,
`ui/chat/who.js`, `ui/desk/runs.js`, `docs/chat-rule.md`, the earlier fixes (#816, #1370, #1439) and #1534's own patch.
I also counted, read-only, what the installed app's chat history holds. Nothing was built and no tests were run.

## Verdict: change first, then build

The idea is right. Deciding from "whose request does this reply serve" instead of "what started this turn" is the
correct cut, and the plan's reading of why the earlier fixes kept breaking is accurate.

It does not fix silent replies for good as written, for three reasons:

1. It misses the most common silent path in the real data (your own answers, below).
2. It has no way to carry a tag on Cue's messages; the code it relies on does not exist in that shape.
3. Two of its paths (P5, P6) still depend on the lead remembering something, which is the failure it sets out to remove.

Fix 1 and 2 in the plan, cut the scope as in "What to build", and it is safe to build.

## What the real history says

Replies stamped as answering Cue since #1439 landed (two days), by the message of Cue's that started their turn, for
the "answer" kind only (84 replies with words, 4 of them with a TO YOU line):

| What started the turn | Replies kept out of the chat | With TO YOU |
|---|---|---|
| Your answer to steps Cue held for you | 28 | 1 |
| Your answer to the lead's ASK | 12 | 2 |
| A refused line | 7 | 0 |
| Cue's answer to SHOW (the plan's P1) | 5 | 0 |
| An ASK sent back (the plan's P2) | 4 | 0 |
| Queued | 4 | 0 |
| Other refusals and results, one or two each | about 24 | 1 |

So the case the plan was built around (SHOW) is 5 of 84. Forty are turns that began with your own answer.
Another 72 replies with words began with a session's question to the lead (10 with TO YOU). Not all of these 84 hid
something you needed: many are routine. But TO YOU is used on about 1 reply in 20, so the lead's discipline cannot be
the safety net.

## Gaps, most serious first

### 1. Your own answers are not requests (missing from the plan's table)

When you answer the lead's ASK card, Cue sends the lead "Your ASK…: … The answer: …" as its own message of kind
"answer" (`desk/hub/core/desk.rs:522-531`). The stamp counts it as Cue's (`answers.rs:64`), so the lead's reply to
your answer goes to Activity. The same holds for your answer on held steps, your Yes or No on Cue's cards, and your
answer passed to several leads.

The plan only tags these if the ASK itself was written in a tagged reply. Most ASKs are written in turns Cue started
(a session's question comes in, the lead asks you). Those stay untagged, so after the build you would still answer a
question and get silence.

Change: anything that carries your decision or words to the lead opens a request, exactly like a typed message. That
means every place the hub turns your click or words into a message for the lead, not only `send_to_session`.

#1534's patch makes this slightly worse for one case: it carries the stamp of the reply before, so an answer to an
ASK from a Cue-started turn is now explicitly kept as Cue's.

### 2. There is nothing to hang a tag on

The plan says tags are "attached where Cue sends the message (`fx.sends` / `fx.tells`)". In the code a send is a
(session, text, kind) triple. The chat's copy of the message is created later, from the agent's own report of what it
got, and is recognised as Cue's by comparing its text with a list of what Cue sent in the last 30 minutes
(`cue_said.rs:11`, `mark_cue` at `:169`, `kind_of` at `:115`). There is no id that survives from send to chat.

A tag has to ride that same text list, and the plan must say what happens in each of these, all of which exist today:

- Several of Cue's messages kept while the lead works and sent as one: one chat message, one kind (the first). Tags
  must be the union.
- A message that waits more than 30 minutes behind a busy lead: forgotten by the list, then shown as your own bubble.
  With tags it also loses its tag. The limit has to go, or the tag has to be kept with the kept message itself.
- Answers held for the next Desk block (P4): they are appended to one string per Desk (`said.rs:664`) and sent inside
  a block whose text is made fresh as it goes. The tag has to be stored beside that string and put on the block.
- Your words glued onto Cue's in one message: today that counts as yours. Keep that.

Without this the build will re-create "worked out later from the words", which the plan itself lists as risk 4.

### 3. "Open" and "expired" are not defined

The plan needs to know which requests are still open (hand-off carries "open tags", tags "expire … or after 2 h"),
but nothing in it says when a request opens or closes. For P1 to P4 no such notion is needed: the chain ends by itself
when a tagged reply causes no further message from Cue. Only P6 and P10 need a list of open requests. Either define it
(my suggestion: open while a tagged message of Cue's is still on its way or unanswered, nothing else) or drop the
parts that need it. A 2 hour timer is a guess and will produce the next "why did this one go silent" item.

### 4. One tag, two meanings: where a reply shows, and what the lead may do on your word

`yours_answered` (`unstick.rs:462`) is not only the Away check. Eight places use it to let the lead act on your word:
closing an item you were to check, Looks right, done-when, showing an ASK while Away. Step 2 switches it to tags.
That is right for the direct chain (you ask, SHOW, Cue answers, the lead closes: refused today, a second face of the
same bug). It is wrong once a tag has travelled through another session or a hand-off: the lead would close items
"on your word" for something you said to a different lead, or hours ago.

Change: two questions, two rules. Showing in your chat follows the tag wherever it goes. Acting on your word, and
showing an ASK while Away, need the chain to have stayed inside the lead's own turns (your message, then only Cue's
direct answers to its lines).

### 5. P5 and P6 still depend on the lead

- P6 (`TELL ME: #n`) is a new line the lead must remember at promise time. It is the same discipline as TO YOU, moved
  earlier. It may be remembered more often; it is not "by itself".
- P5 relies on a session's reply to a tagged NOTE carrying the tag back. The session can raise any question in that
  turn, or answer in a later one. This is the part most likely to misfire, and it crosses machines.

Neither is in the 84 measured cases as a clear group. Build them second, each on its own, after P1 to P4 are
proven in use.

### 6. The wait itself is not covered

The complaint is "you said checking and then you just go silent". While the lead works a turn that Cue's answer
started, the chat decides what to show under it from the message that began the turn (`who.js:121`
`chatBusyElsewhere`): Cue's, so it reads as busy with something else. With tags that turn is your request's and must
show as working on your message. P12 (a reply of only Desk lines shows nothing) belongs here too: I would show the
one quiet line. Both are small, and they are the half of the bug you actually see.

### 7. Smaller points

- **Keep `answers`.** The plan replaces `answers` with `reqs` in the window. Don't. Add `reqs` in the hub and derive
  `answers = you` whenever the reply has any. The window, the add-on and saved history keep reading one field, and the
  first build is hub-only. The window reads `reqs` later, only for grouping.
- **A turn that writes nothing is skipped** (`turn_end.rs:240`), and what it took goes to the next reply. A tagged
  answer the lead says nothing to would put its tag on the next, unrelated reply. Tags of a turn that ends with no
  words should be dropped, not carried.
- **A turn that ends while a permission card is open leaves no reply in the chat at all** (`turn_end.rs:194`, the
  early return comes before the reply is noted). Rare for a lead, and not this plan's to fix, but a tagged turn that
  ends this way drops its answer. Worth one test so it is known.
- **Tests.** One test per path is right. Add the two that matter most from the data: your answer to an ASK from a
  Cue-started turn, and your answer to held steps. And one for each carrier case in gap 2.
- **Names.** The plan file has a personal name in it. This repository is public: it will fail the private-words check
  or leak. Rewrite as "you" before it lands.
- **The patch already in #1534's copy** keys on kind, as the plan admits. Don't land it as a stopgap: it fixes 5 + 7 of
  the 84 and bakes in the rule the plan wants to remove.

## The two gaps the plan names itself

### The "#n finished" notice the lead promised to tell you about (P6, `TELL ME: #n`)

The plan is right that tags cannot cover this: nothing Cue can see links the promise to the notice. It is right to
reject option (b) (tag every notice about an item a tagged reply touched): that would fill your chat.

`TELL ME: #n` is workable but is not a fix "by itself", and as written it has holes:

- It is the lead's memory again, at promise time instead of at notice time. If the lead writes "I'll tell you when
  it's done" without the line, nothing happens and nothing notices.
- "That item's next notice" is the wrong trigger. The next notice about an item is often "stuck", "copy given" or
  "landing", not "finished". It must name what it waits for: done, landed, or ready for you to check.
- It needs the list of open requests that the plan never defines (gap 3), and an end: the item dropped, merged into
  another, or handed to a new lead.
- A promise about something that is not one item ("when the tests pass", "once all three land") has no `#n`.

A simpler rule gets most of it with no new line: when a reply to you names an item and that item later reaches done
or ready to check, the lead's reply to that one notice shows in your chat. Reaching done already reaches you by
itself as work to check, so the real loss here is small. I would leave P6 out of the first build and decide it with
numbers after.

### Saved replies (P9)

Checked closely; this one is smaller than the plan makes it, in the direction that matters:

- A reply stamped as answering you is always the chat's, whatever page its messages are on
  (`runs.js` dkStampedReply returns at once). Paging cannot make a reply to you go silent.
- A reply stamped as answering Cue whose messages are on an earlier page falls back to pairing, and with nothing to
  pair it stays in the chat. That errs toward showing, never toward hiding.
- Replies saved before 6 December have no stamp and keep the old guessing. That is history only. Do not write stamps
  back onto old replies: the messages before #837 have no mark saying whose they are, so it would be a new guess.
- For new replies there is one way in: `turn_end.rs:234` is the only place a turn's reply is noted, and the stamp
  follows it at `:241`. The other place a reply enters a chat is a session's history read from its own record when
  Cue first meets it (`hub/sessions.rs:76`): those replies have no stamp and no tags. For a lead that Cue started
  that does not happen, but the build should say so with a test: every lead reply noted after the build has a stamp.

So P9 needs no design, only that test, and the rule the plan already states: no new rules on the guessing path.

## What to build, in order

1. **Carrier first** (gap 2): tags ride Cue's sent-words list and kept messages; union on join; no 30 minute loss.
   Tests for each case. Nothing changes on screen yet.
2. **Requests**: your typed messages and every answer of yours that Cue passes to the lead (gap 1) open a request.
   Cue's direct answers to the lines of a tagged reply inherit its tags (P1, P3, P4). Reply gets `reqs`; `answers`
   derived. Hub-only.
3. **Your word** (gap 4): the strict rule for closing, Looks right and ASK while Away (P2).
4. **The wait** (gap 6): working line under your message, the quiet line for a Desk-lines-only reply.
5. Stop and use it for a few days. Run the same count as above: replies with words that left the chat, by what
   started them. Only then decide P5, P6 and hand-off (P10), with numbers.

Of the 84 measured replies, steps 1 to 4 put the 40 that began with your own answer in your chat for certain. The
other 44 follow whenever the lines Cue answered were in a reply to you; I could not count how many were.
