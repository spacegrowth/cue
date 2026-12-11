# Desk lead chat: why it feels like a stream of messages, and what to change (#1623)

Built on the audit in `desk-lead-chat-audit.md` (#1622) and a read of the lead's chat for 10 Dec, message by
message. A plan only: nothing in the app changes here.

## The short answer

The chat page is doing two jobs in one column: it is your conversation with the lead, and it is the lead's
announcement board. The lead can add to it whenever it likes, in the same voice it answers you with. So the page
moves when you haven't spoken, and what you asked gets buried between things you didn't ask.

The fix is one rule you can hold in your head:

> **The chat only moves when you speak, or when the lead comes back with something you asked for.** Anything else
> the lead starts on its own shows in a small "Needs you" area if it waits on you, and nowhere near the chat if it
> doesn't.

## "Let me go and check": does the answer come back here?

Today, it depends on whom the lead asks, which is why it feels random:

| The lead says "let me check" and… | Where the answer lands today |
|---|---|
| looks at an item or the Desk itself (Cue answers in a second) | Your chat. This works since #1534. |
| asks a session, and the session answers minutes later | **Activity**, unless the lead remembers to add a line for you. Cue treats the session's answer as its own news, not as part of your question. |
| waits for an item to finish, then means to tell you | **Activity**, same reason. |

So a promise made in your chat can be kept somewhere you aren't looking. On 10 Dec your 05:57 question ("why did
closing start without a question?") got its real answer 48 minutes later only because the lead added a line for
you by hand. When it forgets, you see "let me check" and then nothing.

After the change, the promise is tracked by Cue, not left to the lead's memory. When the lead asks a session
something while answering you, the session's answer carries your question with it. Under your message you see a
quiet "Checking with cue-1604…" line, and the answer arrives in that same place, marked "About your question".
It always comes to the chat, because you asked for it.

## The causes, in order of how much they cost you

**1. The lead can talk first, and it sounds the same as an answer.** On 10 Dec, 28 lines reached your chat from turns
you didn't start (the "TO YOU" lines). They are drawn exactly like an answer to you, with nothing saying "this is
news, not a reply". About 18 of the 28 were news: "Bug #1584 is in and ready for you to check", "The release is
held up again". At 02:16 you asked "how long will it take", got the answer, and in the same minute got an unasked
line about a machine that couldn't be reached. That pattern repeats all night.

**2. Only the lead's judgment decides what reaches you, and judgment drifts.** The rule is one sentence in the
lead's instructions ("only what they can act on, or must know now"). Nothing checks it. To a lead that has just
watched an item finish, everything feels like "must know now". The count shows the drift: 9 lines a day, then 14,
23, 28. Each earlier fix for "your reply isn't coming here" (#1370, #1439, #1534) opened one more way for the
lead's words to reach the chat, and each was used for news within a day or two. More wording in its instructions
will drift the same way.

**3. The chat repeats what the Desk already shows.** "Ready for you to check" is a column on the Desk. A line in
the chat saying an item is ready to check is the same fact a second time. So are the four echoes of Cue's own
"Queued" answers ("Task #1618 is queued for cue-1611").

**4. There is nowhere to look, so you have to ask.** 23 of your 69 messages were "how long now" or "where are
we". The page shows no progress, so each look costs a message, a wait and a reply. That is a third of the chat,
and none of it is conversation. Estimates that turned out wrong ("your estimates were so off") made you ask again
sooner.

**5. Answers come as reports.** A five-word question got 400 to 2,100 characters back, with bold headings and
bullet lists; the average was about 700. The lead's instructions ask for "a line or two a busy person reads at a
glance". The answer is in there, but you have to find it. Three times one message of yours got three separate
bubbles back (05:20, 09:24), because the lead looked something up between them.

**6. Loose ends drawn raw.** An `INBOX:` line and a literal `TO YOU:` showed as text, and unlabelled icons
(the target ring on "If you pick…") sit on lines you didn't write. Small, but they make the page look like a log.

Causes 1 to 3 are why it feels like "constant messages". Causes 4 and 5 are why it doesn't feel like talking to
someone even when it is answering you.

## What I recommend: the chat is yours, and the lead gets a "Needs you" area

One approach, in four steps. Each step stands on its own, in this order.

**Step 1. Close the door, and keep promises (about 3 hours of a session).**
"Going with step 1" means building only this list: no new screens, nothing to pick from mocks.
- An answer the lead promised you always comes back to your chat, under the question, as described above. This
  goes in first, so nothing you asked for is lost when the next line takes effect.
- Take "TO YOU" away from the lead. A reply to a turn you didn't start goes to Activity whole, with no way around
  it. The lead keeps the two ways it already has to reach you, and both have a shape Cue can check:
  a question (ASK) for anything that waits on you, and an Inbox message for "tell me when…".
- Cue's "Queued", "Started" and "No question waits" answers stop counting as yours, so the lead's repeat of them
  goes to Activity.
- When the lead looks something up while answering you, its words before and after show as one answer, not three.
- `INBOX:` and `TO YOU:` are never drawn as text. "If you pick…" and the other lines that still stay in the chat
  today follow the same rule as everything else: in the chat only inside an answer to you.
- You are not treated as away while you have written in the last few minutes, so a question isn't decided for you
  while you are typing.

On 10 Dec this alone turns 69 messages, 79 answers and 28 unasked lines into 69 messages and 69 answers.

**Step 2. "Needs you" (mocks first, then about half a day of a session).**
A small area fixed above the box you type in, outside the scrolling chat. It holds only what waits on you: the
lead's open questions, a release waiting for your yes, a step only you can do. One row each, with its buttons.
A row updates in place ("0.1.98 is ready" doesn't arrive three times in two hours) and goes away when you answer.
Empty most of the time, so when it shows, it means something.

Of the 28 unasked lines on 10 Dec, about 7 would have been rows here (and several of those the same row,
updated), 3 would have been Inbox messages you asked for, and 18 would have been nowhere but Activity and the item.

**Step 3. A "where things are" line (mocks first, then about half a day of a session).**
One quiet line at the top of the lead's chat: what is at work, the step each is on, and the next thing that will
ask for you ("Release 0.1.99: running tests, step 3 of 5 · 2 at work · 4 ready to check"). Taken from the items'
own steps, not from the lead's guess. This is what removes the 23 "how long" messages.

**Step 4. Short answers (about 1 hour, then watch for a few days).**
The lead's instructions get a hard shape for answers to you: the answer in the first line, at most three more,
no headings, no bold lists; the detail goes on the item. If answers are still long after a few days, the window
folds an answer after its first lines behind "More". I would not build the fold first: see whether steps 1 to 3
make it unneeded.

**Total: about a day and a half of session time, plus two rounds of mocks for you to pick from.** Step 1 can
land the same day and gives most of the relief.

## What you give up

- **News you didn't ask for.** "Cue 0.1.98 is out" reaches you only if you asked to be told (Inbox) or look at the
  item. If Ready to check is easy to miss, that is a problem with how Ready to check shows, to be fixed there.
- **The lead's "by the way".** A caveat you need before a yes ("one commit mentions…") has to ride on the
  question itself, in the same row. That is where it belongs.

## What I would not do

- **More wording in the lead's instructions alone.** The rule is already there and was broken 18 times in a day.
- **Have the window guess which unasked lines are news and hide those.** It hides the symptom, guesses wrong on the
  line that mattered, and leaves the door open.
- **A second tab or a filter for the lead's own lines.** That keeps the stream and adds a place to check.

## How we'll know it worked

Run the audit's daily table again a few days after each step:
- lines in the chat from turns you didn't start: **0** (28 on 10 Dec);
- answers to you no more than your messages (79 against 69 on 10 Dec);
- "how long" messages under 5 a day after step 3 (23 on 10 Dec);
- answers to you averaging under 300 characters after step 4 (about 700 on 10 Dec).
