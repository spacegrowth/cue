# Desk lead chat: what shows there today, and what shouldn't (#1622)

Read from Cue's own records, read-only: `cue.db` (`exchanges` for the cue Desk's lead, 10 Dec, 00:18–22:38) and the
lead's transcript. Nothing in the app was changed. Each message is placed by the rules the window uses today (cited
below), not by a screenshot. "Chat" is the lead's chat page; "Activity" is the Desk's Activity tab.

## The short answer

- **Nothing of Cue's own leaks.** All 78 of Cue's messages to the lead (Desk updates, sessions' questions, Cue's answers
  to the lead's lines) are marked Cue's and go to Activity.
- **The noise comes from the lead's own words.** About 170 things reached the chat. Your 69 messages and the lead's
  ~76 answers to them belong there. The other 28 are **TO YOU lines from turns Cue started**, and about two thirds of
  those are routine news ("Bug #N is ready for you to check", "the release is held up again") that the lead's own rules
  say should not be sent.
- **Two raw markers show on the page:** an `INBOX:` line and a `TO YOU:` prefix, both in replies to you. Nothing in
  the window recognizes them there.
- **Four replies only repeat Cue's "Queued" answer** ("Task #1618 is queued for cue-1611…"). They reach the chat because
  that answer carries your request tag.
- **You asked "how long / where are we" 23 times.** The lead's answers to you average about 700 characters (longest
  2,100). Nothing on the page shows progress, so each check costs a message and a long reply.

## Every message, by source

| Source | Count | Where it shows | Verdict | Code path |
|---|---|---|---|---|
| You (typed or spoken), Cue's `<desk>` block removed | 69 | Chat, your bubble | Belongs | `ui/chat/who.js` `chatFrom`/`chatPlace` → "bubble"; block removed by `ui/chat/thread.js` `DESK_BLOCK` |
| Lead's answer to you (`answers = "you"`) | 76 | Chat; any ROUTE/ITEM/NOTE/SEE/DECIDED lines in it move to Activity | Belongs (but see "Long answers") | `src-tauri/src/sessions/answers.rs` `stamp`; lines removed by `ui/desk/runs.js` `dkTake` + `ui/desk/lead_lines.js` `deskLineHtml` |
| …that held only Desk lines (`SHOW: #1600`, a ROUTE+NOTE) | 3 | Activity only | Belongs | same; a reply left with no words leaves the chat |
| Lead's question card (`asked:`) and your answer (`answered: no`) | 1 + 1 | Chat, ask card | Belongs | `chatAsks` (ask rows are kept out of Activity) |
| Your `/fast on` and its "Fast mode ON" reply | 1 + 1 | Chat | Belongs (you typed it) | as any message of yours and reply to it |
| **TO YOU line** in a reply to a Cue-started turn | 28 | Chat: that line only, without "TO YOU:"; the rest of the reply goes to Activity | **Mixed: about 10 belong, about 18 leak** (below) | `ui/desk/runs.js` `dkStampedReply` → `dkAddressed` (`DK_TO_YOU`) |
| Lead reply to a Cue-started turn, no TO YOU | 40 | Activity only | Belongs | `dkStampedReply` (`answers = "cue"`) |
| Cue: Desk updates (finished, landed, full run, stuck, a machine it can't reach, a session's ask passed on, compacted) | 49 | Activity | Belongs | `cue_kind = "desk"` → `chatPlace` → "activity" for the lead chat (`CHAT_DESK_CHATS`) |
| Cue: a session's TO LEAD question (`From cue-1611 on #1611 …`) | 16 | Activity | Belongs | `cue_kind = "question"` → "activity" |
| Cue: answers to the lead's lines (Queued, Started, Refused, `#1600 in full`, "the owner is away", your ASK answer passed on) | 13 | Activity | Belongs | `cue_kind = "answer"` → "activity" |
| DECIDED / DECIDED (minor) lines | 11 lines | Activity (the "Decided on its own" block) | Belongs; high-risk ones also go to the Inbox (#1610) | `ui/core/md.js` `decidedHtml` marks it `data-dk="decided"` → `dkTake` |
| **INBOX line** in a reply to you | 1 (of 3) | **Chat, raw**: `INBOX: when #1611 lands \| Cue 0.1.98 is out \| …` | **Leak** | `INBOX` is in neither `MD_DESK_WORDS` (`ui/core/md.js:282`) nor `DESK_SAY` (`ui/desk/lead_lines.js:13`), so it's drawn as text |
| **TO YOU line** in a reply to you | 1 | **Chat, with a literal "TO YOU:"** | **Leak** (minor) | "TO YOU:" is only removed for Cue-turn replies (`dkNoticeReply`); a reply to you draws it as text |
| Replies that only repeat Cue's Queued/Refused answer | 4 | Chat | **Leak** (echo) | Cue's answer carries your request tag (#1534, `answers.rs` `reqs_of`), so the next reply counts as answering you |

## The 28 TO YOU lines

The lead's rules (`src-tauri/src/desk/lead_skills/core.md`, the paragraph on your chat) allow TO YOU only for
"something only they can act on, or must know now", and say "work to check reaches them by itself".

**Belong (about 10):** each asks you for something only you can do, or answers something you asked earlier.
- "Cue 0.1.98 is ready to publish … Should I publish?" (06:12), "0.1.99 passed every test … say 'release it'" (22:37)
- "Before you say yes to 0.1.98: one commit already on GitHub mentions … in its message" (06:12)
- "Feature #1604 is ready … Why closing started without you seeing a question: a single click answered yes" (06:45):
  answers your 05:57 question.
- "To put it on your device, sign in to Xcode … then tell me" (12:03)
- "Cue 0.1.98 is out on GitHub" (10:35): you asked to be told.

**Leak, routine "ready for you to check" (about 11):** each one repeats an item that has just appeared under Ready to
check. Examples: "Bug #1584 is in, installed, and ready for you to check" (02:56); "The kept check copy works … That's
Task #1599, ready for you to check" (03:38); "Bug #1598 is in and ready for you to check" (05:29); "High-risk
decisions now reach your Inbox … (Feature #1610, ready for you to check)" (07:49).

**Leak, progress news (about 5):** "The release is waiting again. The old-sessions change broke two tests …" (05:44),
"0.1.98 didn't publish. Both tries stopped in the checks" (07:05), "The release is held up again" (08:06), "The flaky
test is fixed … 0.1.99 is now running" (09:57), and the 00:18 summary of the night's work. These are status you'd
read on the item, not something you act on.

**Leak, repeats (2):** the same Xcode sign-in request twice within a minute (12:03, from two Cue messages about the same
ask), and the "waits only for your yes" release line (08:18) one hour after the same question (06:12).

A TO YOU line is drawn as the lead's own words in the chat, with no mark showing it answers a Cue notice. So 28
unprompted messages read as the lead talking at you.

## The four echoes

Replies to Cue's answers, stamped as answering you because those answers carry your request tag:

- 03:20 "Release item #1600 is queued for cue-1565 and starts once #1598 lands." (after Cue's "Queued: #1600 …")
- 04:32 "The release, Task #1600, now waits for the session-closing build (Feature #1604) to land, then goes to cue-1565."
- 09:21 "Task #1611 now has your answer to rerun the release." (after Cue's "No question from #1611 waits on you")
- 09:24 "Task #1618 is queued for cue-1611. It starts once Bug #1617's test fix lands."

Each repeats a Cue answer that is already in Activity. The tag is there on purpose: after SHOW or a refusal, the lead
has to finish what it was telling you. But a reply to "Queued:" or "No question waits" has nothing left to tell you.
Three other replies to Cue's answers (04:15, 07:05, 10:44) came at the end of Cue-started turns and went to Activity,
so the same kind of answer lands in a different place depending on what came before it.

## Other things seen

- **Your ASK was decided for you while you were typing.** At 09:24 the lead asked whether to remove the "tests were
  skipped" line. Cue answered "The owner is away: Cue didn't show them this ASK", and the lead decided it alone. You had
  sent four messages in the two minutes before. Away was on, but you were at the chat. (This is a Desk setting, not a
  chat-page leak.)
- **Long answers to short questions.** "how long now" got replies with headed bullet lists ("**Next 15–20 minutes:** …,
  **About 45 minutes:** …"). The lead's rules ask for "a line or two a busy person reads at a glance". Your 23 status
  questions plus their answers make up about a third of the chat.
- **Activity takes a lot.** About 78 Cue messages and 68 lead replies went there today. Most are routine and correctly
  out of the chat, but the lead still wrote 40 replies to notices that needed nothing. Its rules say to "end your turn
  without writing anything" for those (e.g. "the other Mac still isn't answering … Nothing needs to move", written
  three times).
- **The transcript has more than the page.** The lead's transcript holds about 150 `<desk>` block turns and 200 other
  prompts for the same stretch, against 148 messages to it in `exchanges`. Its non-message entries (hook output,
  tool results, Cue's held lines arriving together) never reach the page, so they're outside this audit.

## The target icon

A ring inside a ring, in a small round tile, is the sign the window gives an **"If you pick …"** line
(`ui/desk/lead_lines.js` `DESK_SIGNS["if-picked"]`, drawn by `deskLinePicked`). A session's `IF PICKED:` lines
describe what follows each option it offers. The lead page keeps that sign in the chat: "if-picked" is in `DK_FOR_YOU`
(`ui/desk/runs.js:9`), the set of Desk lines treated as meant for you. Every other Desk line is moved to Activity.

A second shape looks almost the same: a single ring in the round tile. It's the fallback sign for any Desk line kind
without a drawing of its own (`DESK_SIGNS.act`): SHOW, PARK, HOLD, DROP, PAUSE, RESUME, TELL DESK, FINDING, PICKED,
LOOP. Of those, TELL DESK, FINDING, PICKED and LOOP also stay in the chat (`DK_FOR_YOU`). The rest show in Activity.

The lead's records for today hold no IF PICKED or CHECK line in its own replies. So whichever ring you saw came from
somewhere other than the lead's words: a session's pick options, or a line in Activity. A screenshot would settle which
one it is. Either way, it's an icon with no label, on lines you didn't write and that ask nothing of you.

## The rule today: chat or Activity

Each message is placed by who sent it. Its words don't decide it.

1. **What you send** → chat. Cue's `<desk>` block on it is hidden.
2. **Anything Cue sends the lead** (updates, a session's question, Cue's answer to a lead line, another Desk's message)
   → Activity (`ui/chat/who.js` `chatPlace`: every Cue kind is "activity" in the lead chat).
3. **The lead's reply.** As the reply is noted, the hub stamps whom it answers (`src-tauri/src/sessions/answers.rs`
   `stamp`):
   - The turn took in a message of yours, or a Cue message carrying your request tag (SHOW's answer, a refusal,
     Queued, Started, your ASK answer passed on: #1534) → **"you"**. The reply goes to the chat whole, minus its Desk
     lines (ROUTE, ITEM, NOTE, SEE, DECIDED…), which move to Activity. A reply that was only Desk lines leaves the chat.
   - The turn took in only Cue's untagged messages → **"cue"**. The whole reply goes to Activity, under the message it
     answers. Only its `TO YOU:` lines, and lines meant for you (How to check, If you pick…), are copied into the chat
     (`ui/desk/runs.js` `dkStampedReply` → `dkAddressed`).
   - The turn took in nothing new → it keeps the stamp of the reply before it.
4. **The lead's ASK** → a question card in the chat. Your answer sits beside it.

So whether a lead reply reaches you depends on what *started* its turn, and a TO YOU line goes around that. The lead
decides what to put in TO YOU. Nothing in the window checks it.

## Which change made the lead reach the chat, and did it make it chatty

The history, from `git log`:

| When | Change | What it did to the chat |
|---|---|---|
| 24 Nov | #816 | Cue's notices to the lead go to Activity; a reply to a notice-only turn goes under it |
| 5 Dec | #1338, #1370 | "The Desk lead's answer to you always shows… even when it comes after a Desk update." Any reply with words in it stays in the chat, whatever started it (`dkSays`) |
| 6 Dec | #1439 | The hub stamps whom each reply answers. A reply to Cue-only turns goes to Activity **whole**, and the lead gets **TO YOU** to reach you from such a turn |
| 8 Dec | #1534 (+ #1536, Fable's review of its plan) | Cue's answers to the lead's lines carry your request tag, so "I'm checking… here's the answer" reaches you |

#1370 and #1534 are the "your reply isn't coming here" fixes. #1439 is where TO YOU came from.

Lead chat traffic per day (`exchanges`, this lead):

| Day | Your messages | Replies stamped "you" | TO YOU lines from Cue-started turns |
|---|---|---|---|
| 6 Dec (#1439 lands mid-morning) | 151 | 88 | 0 |
| 7 Dec | 41 | 40 | 9 |
| 8 Dec (#1534 lands in the evening) | 30 | 30 | 14 |
| 9 Dec | 95 | 123 | 23 |
| 10 Dec | 69 | 79 | 28 |

**What this shows:**

- **#1439 cut chatter.** Before it, under #1370, any lead reply to a Cue notice with words in it stayed in the chat
  whole. Today that rule would have kept 19 of the 68 Cue-turn replies, plus whatever the 28 TO YOU lines would have
  been written as.
- **The chatter came back through TO YOU, and it keeps growing:** 9, then 14, 23 and 28 a day. On 10 Dec there were 28
  of them against your 69 messages. The lead uses TO YOU for news ("ready for you to check", "the release
  is held up"), not only for things you must act on. The rule allowing it is one sentence in its prompt
  (`core.md`, the paragraph on your chat), and nothing in the window checks it.
- **#1534 added the echoes,** and the request tag also makes replies after Cue's answers count as answering you.
  Replies stamped "you" ran ahead of your messages on 9 and 10 Dec (123 vs 95, 79 vs 69). A reply to "Queued:" or
  "No question waits" now reaches you as if you'd asked something.

**Answer:** the earlier fix didn't put Cue's notices in your chat. It gave the lead a way to talk to you from any turn
(TO YOU), and #1534 made Cue's answers count as yours. The lead now uses both for routine news. That's what makes it
chatty, not a leak of Cue's own messages.

## What would cut the noise (for the follow-up plan, not done here)

1. Don't show TO YOU in the chat when it only says an item is ready to check or reports progress. The lead's rules
   already say so; the window could also drop a TO YOU line whose item just moved to Ready to check.
2. Recognize `INBOX:` (and `TO YOU:` in any reply) as Desk lines, so neither is drawn raw.
3. Don't carry your request tag on Cue's "Queued:", "Started:" and "No question waits" answers, only on SHOW, a refusal
   and an ASK sent back, so the lead's echo of them goes to Activity.
4. Give the page a live "where things are" line (what's working, ETA from current steps), so "how long now" isn't a
   message every 15 minutes.
5. Don't treat Away as on while you've sent a message in the last few minutes.
