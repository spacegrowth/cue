# Why Cue's own notices keep showing up as chat messages

Item #1435, 6 December 2026. A review only: nothing in the code changed. It was read from the code on main, the
git history of every earlier fix, and the running app's own records (its database, read only). No tests were run
and nothing was tried in the running app.

## In plain words

A notice of Cue's gets into a chat through three doors. The earlier fixes each closed part of one door, on one
screen.

1. **The lead's sentence about the notice (most of what you see).** Cue's notice itself is kept out of the lead's
   chat. But the notice wakes the lead, the lead writes a sentence about it ("Feature #1404 bounced back at landing,
   I sent it back", "Nothing new: still waiting for disk space"), and any reply with words stays in the chat. In the
   last 7 hours of the cue Desk's records the lead wrote **93** such replies to Cue's notices and **25** replies to
   you. Over 2 days it was 220 against 163. So more than half of that chat is the lead talking about Cue's notices.
2. **The mark that says "this is Cue's" gets lost (rare).** The mark does not travel with the message. Cue keeps a
   short list of what it sent and later compares text to find its own messages again. When the text changed, the
   list was emptied by a restart, or 30 minutes passed, the message is stored as yours and drawn as your bubble.
   The records show a handful of these among about 1,080 Cue messages in 3 days.
3. **Each screen decides for itself.** The window decides "chat or Activity" in 16 places, 12 of them by reading
   the message's words. The loop's chat, a crew member's chat and the one-line places (a session's card, the line
   under a chat) each have rules of their own. Anything no rule recognises is drawn in the chat. So every new kind
   of notice, new wording or new screen leaks until somebody adds a case for it.

**Why it keeps coming back:** about 20 of the 34 fixes changed only the window's drawing, one screen or one wording
at a time. The rule for the lead's chat changed direction 8 times. Nothing in the hub says who a reply is for, so
the window guesses, and each fix moved the guess.

**The one fix:** the hub, not the window, says where every entry goes, once, when it is written. A chat holds only
what a person wrote to the session and what the session wrote back to that person. Everything else is Activity,
and that is the default for anything new. One test puts every kind of notice on every screen and fails if any
shows in a chat.

One part of it is a choice for you (the last section): whether the lead's sentences about Cue's notices leave the
chat for Activity unless the lead addresses you on purpose.

## 1. Every path a Cue-made notice takes into a chat

### 1.1 How a notice travels today

1. **Cue writes it and names its kind.** Every send goes through `Hub::send_saved` (`src-tauri/src/hub/send.rs`),
   reached by `tell`, `tell_now`, `cue_says`, the Desk's `desk_send_cue` (`desk/hub/lead/send.rs`) and
   `desk_send_out` / `desk_send_bands` (`desk/hub/core/desk.rs`), and for loops `tell_hosted`
   (`hub/hosted.rs`). Each names one of 13 kinds (`sessions/cue_said.rs` `Kind`): brief, route, note, nudge,
   followup, desk, question, answer, crew, handoff, peer, notice, saved. `testing/tests/send_rules.rs` reads the
   source and fails when a send names no kind.
2. **The kind is remembered beside the text, not on the message.** `Sessions::cue_says` puts the text and kind in a
   list (`CueSaid`): in memory only, at most 64 entries, each kept 30 minutes, one list for all sessions.
3. **The message reaches the session.** A session that is working has it kept until its turn ends
   (`send_saved_hosted`). A resting session is not woken for kinds notice and saved, or for kind desk unless it is
   a lead (`hub/quiet.rs` `only_informs`). Everything else wakes it.
4. **The session's thread gets a "you" entry, and Cue looks for its own words.** `Sessions::mark_cue`
   (`sessions/cue_said.rs`), called from `note_with` and `note_yours_sent` (`sessions/thread.rs`), marks the entry
   `cue` with its kind only when its text is exactly one remembered text, or made only of remembered texts. The
   mark is saved (`exchanges.by_cue`, `cue_kind`).
5. **The session takes a turn and replies.** `hub/turn_end.rs` saves the reply as an "agent" entry. Nothing on it
   says what started the turn. An empty reply is saved as nothing at all.
6. **The window draws the chat.** `chatHtml` and `chatRowHtml` (`ui/chat/render.js`) draw each entry, then the
   Desk's chats take rows back out (`dkFoldRows` in `ui/desk/runs.js`).
7. **Activity is the same thread, drawn a second time.** `dkActivityOf` and `dkActivityRows` (`ui/desk/runs.js`)
   run the thread through `dkLinesOf` and list what the chat left out, merged with the hub's own record of moves
   (`deskActivity` in `ui/desk/activity.js`). The hub's Activity stores (`desk_moves`, `desk_decisions`,
   `desk_feed`, `desk_bands`) hold no notices. So a notice reaches Activity only if the window recognised it. One
   it did not recognise is not in Activity. It is in the chat.

### 1.2 Door 1: the session's reply to the notice

**In the lead's chat.** `dkNoticeReply` (`ui/desk/runs.js`) works out which messages a reply answered, then keeps
the reply in the chat when `dkSays` finds any words left once its Desk lines (ROUTE, NOTE, DONE…) are taken out.
That is rule 1, line 3 of `docs/rules/README.md`.

Which messages a reply answered is a guess. The hub does not record it, so `chatLeadTurns` (`ui/chat/who.js`)
pairs replies with messages first in, first out, helped by delivery times and a 2 minute rule
(`LEAD_TURN_GAP_MS`). It is wrong by design when:

- a notice's turn wrote nothing (no reply is saved, so every later pairing shifts by one);
- a message reached the lead in the middle of a turn and has no delivery time;
- Cue restarted (messages are sent again, a cut-off turn has no reply);
- the lead ran in a terminal, or the thread's start was trimmed.

A shifted pairing is how #1338 hid answers to you, and how a filler reply can sit under your message.

What the records show for the cue Desk's lead (my count reads a reply's words more roughly than `dkSays` does, so
take the numbers as close, not exact):

| Window | Replies to Cue's notices, with words (stay in chat) | Replies of only Desk lines (Activity) | Replies to you |
|---|---|---|---|
| Last 2 days | 220 | 46 | 163 |
| Last 7 hours | 93 | 3 | 25 |

Which kind of notice started the 93: Desk changes 46, a session's question or a landing stop 30, Cue's answer to
the lead's own line ("Noted:", "Queued:", "No question from #… waits on you") 14, others 3. Many say the same
thing again: "… are ready for you to check" five times in three hours, the same machine's disk four times.

Most of the 7 hours were before the build with #1400 was installed, so its effect can't be judged from this yet.

**In a session's, an item's and the Board's chat.** The reply to a Cue-started turn is always drawn
(`chatAgentHtml` in `ui/chat/render.js`). That is mostly right: it is the session's work. But the message it
answers is in Activity, so "Yes, it's done" can sit in the chat with nothing above it.

### 1.3 Door 2: the mark is lost, and Cue's words become your bubble

Proven by reading the code:

| How | Where |
|---|---|
| Cue restarted between sending and the session reporting the message: the list is gone, messages kept for later go out with no mark | `CueSaid` in `sessions/mod.rs`, not rebuilt by `restore` in `hub/mod.rs` |
| A message kept through a turn longer than 30 minutes, or pushed out by 64 newer ones | `KEEP_MS`, `MOST` in `sessions/cue_said.rs`; `send_held_gated` in `hub/send.rs` does not remember it again |
| A Cue message with a picture, when the session's own report of it arrives first: the report has the picture's path in its text, the list does not, and the later copy is folded in without looking again | `with_paths` in `hub/send.rs`; `note_sent` in `sessions/thread.rs` |
| Older messages read back from the session's transcript when you scroll up, or when Cue takes in or resumes a session: all come back as yours | `conversation_before`, `recent_context` in `logs/transcript/conversation.rs`; `Hub::resumed` |
| Commands Cue types (`/compact` and others) never say they are Cue's | `type_command` in `hub/send.rs` |
| The opposite: your words marked as Cue's, when the lead is resumed with your message and Cue sent the same words before | `desk_send_with` in `desk/hub/lead/send.rs` skips `you_say` |

Sent as yours on purpose, though Cue wrote the words around yours: your note or send-back from an item's page, your
words on Cue's question card.

What the records show: of about 1,080 Cue messages in 3 days, a handful were stored without the mark. Two were
a session's questions for the lead, sent again after the lead was restarted on 3 December, the same words that
were stored with the mark 13 minutes earlier. At least one was a note from the lead to a session on 5 December.
So this door is real and small.

### 1.4 Door 3: how each screen decides

The shared decider is `chatFrom` and `chatPlace` in `ui/chat/who.js`: from the marks alone, a message is yours,
the AI's or Cue's, and Cue's goes to "activity" in the Desk's chats, else a card or a quiet line. It is one of 16
places that decide, and one of only two that use the marks alone.

| Screen | How it decides | What a Cue message with no mark does | What a new kind does |
|---|---|---|---|
| The Desk lead's chat (`deskChat` in `ui/desk/page.js`) | marks, then word patterns (`deskLeadNote`, `CUE_MSGS` in `ui/desk/cue_said.js`), then marks on the drawn row (`dkMark`, `dkRow`), then the turn guess | Activity if a word pattern knows it, else your bubble | Activity |
| A Desk session's chat (`deskCSessChat` in `ui/desk/c_item.js`) | the same, with `deskCueNote` | the same | Activity |
| An item's page (`deskCItemChat`) | the same; earlier holders through `deskItemEarlierTop` in `ui/desk/earlier.js` | the same | Activity |
| The Board's open chat, the small panel, a parked session (`activeChat` in `ui/chat/pane.js` with `deskChatPage`) | drawn as a Desk session's chat | the same | Activity |
| A loop's chat (`lpvChat` in `ui/loops/view.js`) | nothing moves to Activity; `lpvCueOut` drops kinds answer and desk, and four word patterns | your bubble | **shows in the chat** as a line or card |
| A crew member's chat (`agentChatHtml` in `ui/chat/helpers.js`) | marks only; no Activity tab | your bubble | **shows in the chat** as a quiet line |
| A session's card, starred and later rows, the line under a chat while it works (`sessionCard` in `ui/board/board.js`, `statusLine` in `ui/chat/render.js`) | words only: a known pattern is shortened, anything else is quoted | quoted as the prompt | quoted as the prompt |
| Bands between Desks (`deskToldBand`, `deskRelayBands`, `deskPeerBand` in `ui/desk/lead.js`) | word patterns `DESK_TOLD`, `DESK_RELAY`, checked before `chatPlace` | n/a | n/a |

Three things follow.

- **The default is the chat.** A row leaves a chat only when something recognises it. Whatever nothing recognises
  is drawn.
- **Two screens were never under the rule.** The loop's chat and the crew member's chat draw Cue's lines in the
  chat by design. `docs/chat-rule.md` still says the Board does too; the Board was moved to Activity by #872.
- **The deciders disagree with each other.** `chatPlace` says a message from another Desk goes to Activity in the
  lead's chat. `chatRowHtml` checks for the band first, so it stays. `chatTurnOf` treats Cue's answers as starting
  no turn; the hub sends them as messages that wake the lead. `chatCueRow` asks "lead or session" from a
  different option than `chatHtml` does.

## 2. Why it keeps coming back

34 fixes since 10 November. About 20 changed only the window, 11 the sending side, 3 only tests or docs. The ones
that matter:

| Date | Item | What it did | Why it didn't hold |
|---|---|---|---|
| 18 Nov | #244 | Stop notices drawn as Cue's card, picked by their words | Words: each new wording needed a new pattern |
| 21 Nov | #616 | Long Cue messages shortened by `CUE_MSGS` patterns | The same |
| 23 Nov | #789 | Desk moves out of every chat, into Activity | Window only. Activity was built as a second drawing of the chat, so the two can never disagree safely |
| 24 Nov | #816 | Notices to the lead to Activity; the lead's answer too, unless it acts | Read from words. "Unless it acts" was the first version of the line that moved 3 more times |
| 24 Nov | #820 | Finished, landed and installed don't wake the lead | Right idea, a few kinds only. Extended in #1400 |
| 24 Nov | #836, #837 | Cue's messages marked where they are sent, with a kind; "one rule for every chat" in `who.js` | The best fix so far. But the mark is found again by comparing text (door 2), the rule covered only the chats named in one list (loop, crew, kept messages, older pages and the Board were each fixed later: #1191, #905, #869, #872), and the word paths stayed beside it |
| 24 Nov | #869 | The chat was empty after hiding so much; it now loads earlier pages by itself | A side effect of hiding in the window |
| 25 Nov | #914 | A turn that left for Activity took its steps with it | The same |
| 29 Nov | #993 | A crew review was drawn nowhere, then twice | Activity and chat are two drawings of one list |
| 29 Nov | #1143 | Messages from other Desks back in the lead's chat | Reversed #837 for these |
| 30 Nov | #1186 | Show only what you asked for, fold the rest; the hub noted what started a turn (`started_by`) | Messages flashed, then folded. Removed whole by #1199, and with it the only hub-side note of who started a turn |
| 30 Nov | #1191 | The loop's chat drops Cue's answers | A list of kinds and words for one screen |
| 1 Dec | #1199 | Nothing between the lead and its own sessions in its chat | Held |
| 2 Dec | #1258, #1286 | Saved changes shown in the lead's chat, then moved out | A case per kind, added and removed |
| 5 Dec | #1338 | Only replies to you in the lead's chat, by pairing replies with messages | The pairing is a guess. It hid answers to you |
| 5 Dec | #1344 | Notices don't wake a resting session | Held. Decided by kind in the hub, in one place |
| 5 Dec | #1370 | Any reply with words stays | Brought back every sentence the lead writes about a notice. Its own comment says it relies on "the lead says nothing on a routine notice", which nothing makes true |
| 5 Dec | #1389 | The lead is told never to write "Nothing to do." or "Noted." | An instruction. The lead now narrates instead of writing filler. A test checks only that the sentence is in the file |
| 5 Dec | #1378, #1397 | Cue's updates to the lead shorter; every lead line answered | #1397 added answers, and each answer wakes the lead |
| 6 Dec | #1400 | A clash and Away turning off don't wake the lead | Two more kinds on the no-wake list |

The causes behind the table:

1. **The fixes were made where the symptom was seen.** The window can only hide. It cannot know who a reply was
   for, and the hub does not tell it.
2. **The rule for the lead's chat changed direction 8 times** (#816, #837, #1143, #1186, #1199, #1258 then #1286,
   #1338, #1370). Each time it was "hide more" answered by "show more", because the thing being decided, who the
   reply is for, was never written down by the lead or the hub. It was guessed from words.
3. **The default is "show".** Every list in the code is a list of what to take out, so anything new is in.
4. **Each kind and each screen has its own case.** Three word tables (`CUE_MSGS`, `CUE_SAID`, the loop's), four
   sets of kinds, five options a screen passes in, three timing rules.
5. **The lead's behaviour is held by a sentence.** Leads follow it for the two words it names.
6. **The written rule is out of date in three places.** `docs/chat-rule.md` still says another Desk's message goes
   to Activity, a whole Cue-started turn goes to Activity, and the Board shows quiet lines. `docs/rules/README.md`
   rule 1 points at a section of `docs/cue-messages.md` that still describes cards in the lead's chat.
7. **No test covers every kind on every screen.** The seven window specs hand-list kinds. Route, followup,
   handoff and saved are in none. No spec uses a kind that doesn't exist yet. Nothing tests `who.js` directly.
   `send_rules.rs` checks that a kind is named, not that the mark arrives.

## 3. What belongs in a chat, and what belongs only in Activity

**In the chat:**

- What you typed or said, and your words that Cue carries for you: a note or question from an item's page, your
  send-back, your pick ("You picked B").
- The session's or lead's reply to you.
- Lines the session or lead wrote for you: How to check, For you to try, Not done, If you pick with Open the
  mocks, a loop drafted for you to start, its question to you (the ASK card).
- The Looks right and Send back bar on an item. It is the item's state, not a message.
- A message from another Desk, as its band, with this lead's answer under it. The lead's own TELL DESK band.
- The hand-off band where a new lead or a fresh session took over.
- One line under the chat saying what the session is doing now.

**Only in Activity:**

- Every notice Cue writes: Desk changes, finished, landed, stuck, stopped while landing, a clash, machines, full
  test runs, installs, Away, paused and resumed.
- Cue's answers to the lead's or a session's own lines: Noted, Queued, Refused, Told, SHOW, not closed.
- What passes between the lead and its own sessions: a session's question, the lead's NOTE and ROUTE.
- An item's hand-off to a session, nudges (done?), follow-ups (write the check line again), crew requests and
  reviews, saved changes with Undo.
- The lead's Desk lines, and (the choice in the last section) its sentences about a notice.
- In the one-line places: the prompt of a turn Cue started. They should say what the session is doing, not quote
  Cue's notice as if you had asked it.

## 4. The flow today and after the fix

Today:

```mermaid
flowchart TD
  A["Something happens: an item lands, a session gets stuck, the lead writes NOTE"] --> B["Cue writes a message and names its kind"]
  B --> C["The kind is kept in a short list beside the text, not on the message"]
  C --> D["The session's thread gets the message as a 'you' entry"]
  D --> E{"Does its text still match the list?"}
  E -- "no: restart, 30 minutes, picture, read back from the transcript" --> F["Stored as yours"]
  E -- "yes" --> G["Marked Cue's, with its kind"]
  D --> H["The session wakes, takes a turn, replies"]
  H --> I["Reply saved. Nothing says what started the turn"]
  F --> W
  G --> W
  I --> W
  W["The window: 16 places decide, 12 by reading words"]
  W --> X{"Which screen?"}
  X -- "lead, Desk session, item, Board" --> Y{"Recognised as Cue's?"}
  Y -- "yes" --> ACT["Activity: the same thread drawn a second time"]
  Y -- "no" --> CHAT["Shown in the chat"]
  X -- "loop, crew member" --> CHAT
  X -- "session card, line under a chat" --> ONE["Quoted as the session's prompt"]
  W --> R{"A lead's reply: which messages did it answer? A guess by order and time"}
  R -- "has words" --> CHAT
  R -- "only Desk lines" --> ACT
```

After the fix:

```mermaid
flowchart TD
  A["Something happens"] --> B["Cue writes a message and names its kind"]
  B --> C["The message carries who it is from, all the way: you, Cue with its kind, or another Desk"]
  C --> D["The session takes a turn. Cue notes what started it: your words, or only Cue's"]
  D --> E["The reply is saved with who it answers"]
  C --> P
  E --> P
  P["One function in the hub gives every entry its place when it is written: chat, band or Activity. Activity unless it is yours or an answer to you"]
  P --> S["Saved with the entry"]
  S --> Q{"The window reads the place. It decides nothing"}
  Q -- "chat or band" --> CHAT["Every chat: lead, session, item, Board, loop, crew"]
  Q -- "Activity" --> ACT["Activity: listed from the same entries, not drawn a second time"]
  T["One test: every kind, and one made-up kind, on every screen"] -. "fails if any shows in a chat" .-> P
```

## 5. One rule, one place, one test

**The rule.** A chat holds an entry only when a person wrote it to the session, or the session wrote it for that
person. Everything else is Activity. "For that person" is known, never guessed: the entry says who it is from, and
a reply says who it answers. Something with neither is Activity.

**The place.** One function in the hub, next to the kinds in `src-tauri/src/sessions/cue_said.rs`: given who an
entry is from (you, Cue with its kind, another Desk, the agent) and, for a reply, who it answers, it returns chat,
band or Activity. It is called where every thread entry is written (`note_with` and `note_yours_sent` in
`sessions/thread.rs`, the reply in `hub/turn_end.rs`), and the result is saved with the entry and sent to the
window with it. Three things make it hold:

1. **The mark travels with the message.** `send_saved` already knows who is sending (`Said::You` or
   `Said::Cue(kind)`). That goes with the message to the point where the thread entry is written, for every
   session Cue runs itself, which is every Desk lead, Desk session and loop. Comparing text stays only for a
   session in a terminal, where the agent's own report is all Cue has, and its list is saved so a restart doesn't
   empty it. Entries read back from a transcript are matched against Cue's saved log, and one with no match is
   not shown as yours.
2. **The hub notes what started each turn.** When Cue hands a session its messages, it knows whose they are. It
   notes that on the session, and at the turn's end stamps the reply: answers you, answers Cue, or answers another
   Desk. `chatLeadTurns` and its timing rules go.
3. **The window obeys.** `chatHtml` draws entries whose place is chat or band. Activity lists entries whose place
   is Activity. The word tables stay only to choose how a row of Cue's looks (which card, which short line), and
   for history saved before the marks, behind one function. Every screen that draws a chat names itself from one
   list of screens, including the loop's and the crew member's.

**The test.** Two halves, both generated so nobody has to remember to extend them:

- **In the hub.** The function matches on every kind with no catch-all, so a new kind does not compile until it
  is given a place. A test walks `Kind::ALL` and each sender through the real send path, with a restart, a kept
  message and a picture among the cases, and checks each entry arrives with its mark and with place Activity,
  except the short list from section 3. A second test starts a turn with only Cue's messages and checks the reply
  is stamped "answers Cue".
- **In the window.** One spec takes the list of kinds from the hub (written out by a test, as the Desk's line
  words already are since #1203), adds one made-up kind, and for every screen in the list of screens puts in one
  message of each kind with a marker word, and a reply to a Cue-started turn with another. It fails when a marker
  shows in any chat or one-line place, or is missing from Activity. A screen that draws a chat without being in
  the list fails the same spec.

It goes in `docs/rules/README.md` as rule 1, replacing today's four lines, and `docs/chat-rule.md` is rewritten to
match.

## 6. The fixes, ranked

All of these stay in #1435. They are in order of how much they change what you see.

1. **The lead's replies to Cue's notices leave the chat** (door 1; the choice below). The hub stamps each reply
   with what started its turn. A reply to a Cue-only turn goes to Activity under the notice, whole. To tell you
   something from such a turn the lead writes one line that starts with a word for it, as it already does for How
   to check and its questions, and that line alone shows in the chat. Done when the count in 1.2 is near zero
   apart from those lines, and no answer to you is ever in Activity.
2. **Fewer turns to begin with.** Cue's answers to the lead's own lines that only confirm (Noted, Queued, Told,
   Taken) stop waking the lead and go with its next message, as finished rows do. Only a refusal or a failure
   wakes it. The same notice is not raised again while nothing changed (a machine's state, "ready for your
   check"). This is about a seventh of the wake-ups counted, and each one is a full turn of the lead to pay for.
3. **One place decides, and the window obeys** (door 3). The function in section 5, the place saved with each
   entry, the window's deciders removed, Activity listed from the entries. The default for anything new is
   Activity.
4. **The test in section 5,** written before fix 3 lands so it can be seen failing first, and added to rule 1.
5. **The mark travels with the message** (door 2). Small today in what you see, but it is what makes fix 3 safe.
6. **The loop's chat, the crew member's chat and the one-line places come under the rule.** Each gets its
   Activity, or drops Cue's rows, and the card and the line under a chat stop quoting Cue's notice as the prompt.
7. **The written rule is brought up to date:** `docs/chat-rule.md`, `docs/cue-messages.md` "Where they show", and
   rule 1 in `docs/rules/README.md`.

## What this did not check

- The numbers are from one Desk's lead on this Mac. Other Desks and sessions on other machines were not counted.
- My count of "a reply with words" reads lines more roughly than the window does.
- The lost-mark cases that depend on timing (a report arriving before Cue's own copy) were read in the code, not
  made to happen.
- The fix was not tried. In particular, whether every lead and session is one Cue runs itself, so the mark can
  always travel with the message, was read from the code paths, not tested.
- Nothing was looked at outside this repository.

## The choice for you

Fix 1 changes what the lead's chat is: only your conversation with the lead, plus lines the lead addresses to
you on purpose. What it tells you today about landings, bounces and machines would be in Activity, and what needs
you would reach you as a question card, an item waiting for your check, or one addressed line.

The other way is to keep today's rule (any reply with words stays) and only cut the wake-ups (fix 2). That is less
work and keeps the lead's running commentary, but the chat stays mostly commentary, and the guess about which
reply answers which message stays too.
