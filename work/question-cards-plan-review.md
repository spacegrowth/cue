# Question-card plan: a second look (#1555)

Read with fresh eyes: `work/question-cards-review.md` (#1554), its Mac spec `tests/ui/specs/zz-1554-question-cards.spec.mjs`
and the two phone test files. Every cause it names was checked in the code; all eight hold. Below: what would break,
what it missed, and what to add before building. Nothing in the repo was changed.

## 1. Fixes that would break something else

**Fix 3 (typed words on a one-question card wait for Send) breaks two tests #1554 lists as working.**
B7 (a question with no options, answered by typing) and D3 (the Desk lead's card, answered in your own words) both
type and press Enter, then wait for the answer to go (`cue.called` waits for the call). With fix 3 nothing goes, so
both time out. D3 is the case you use most: the lead's ASK cards, including Cue's own Yes / No cards where your own
words go to the lead (`desk.rs` `desk_card_words`, #651/#880). Every lead card is one question, pick-one
(`desk.rs:440`), so fix 3 adds a click to every typed answer to the lead.

The loss in break #3 only happens on a **pick-any** question: on a pick-one question your words replace the pick
anyway, so nothing is lost by sending at once. **Narrow fix 3:** a one-question pick-any card adds your words to the
ticks and waits for Send; a one-question pick-one card keeps sending at once. That fixes B3 (which is pick-any) and
keeps B7 and D3 as they are. It is also exactly the phone's rule (`InboxPage.tsx:133`: a card is "several" when it
has more than one question or any pick-any one), so both apps behave the same, which the plan's version doesn't
(the phone keeps sending a typed one-question answer at once, test 4a).

**Fix 4 (Send turns off while sending) is too narrow.** Disabling `qSendBtn` covers the mouse only. The same double
send happens with the `a` key (`app/keys.js:208`) and with Enter pressed twice in the typed box (`compose.js:61`:
the draft is only cleared after the answer comes back, so a second Enter sends it again). **Instead:** stop a second
send in `respond` itself (`board/board.js:76`: return when `answering.has(it.id)`), which covers every surface,
key and button at once. Keep the button off too, for the look.

**Fix 2 (typed words join the ticks) needs two more rules.** As written (`add` to the set), typing a second time adds a
second typed answer next to the first, and there is no way to take a typed answer back off a pick-any question
(clicking options only toggles option labels). Keep at most one typed answer per question (a new one replaces it, the
ticks stay), and give the "Your answer: …" line a way to clear it.

**Fix 1 (mini panel answers one question at a time) splits your answers between windows.** Partial answers live in
each window's memory (`draft(it.id).choices`; `saveDrafts` keeps only chat boxes, `window.js:393`). Answer question 1
in the mini panel, press Choose…, and Cue's window shows question 1 unanswered. The cheaper and safer fix: on a card of
several questions the mini row offers no Answer box, only Choose… (and Send its suggestions when it has them). That is
what the phone's Board, crew and lock screen already do (#1554's own "by design" note). If you want stepping in the
mini panel, the picks have to go to Cue's window with Choose…, which is more work than "small, `ui/mini.js` only".

## 2. Cases the plan missed

| # | Case | What happens (from the code) | Add |
|---|---|---|---|
| a | **Mini panel, one pick-any question** (or one with suggestions ticked): Answer, type, Enter | Your words replace the ticks and go at once (`mini.js:542-544` sends only `said`). Same loss as break #2, on a path fix 2 doesn't touch | The mini Answer box uses the same rule as fix 2 / narrowed fix 3. Test: mini, pick-any, ticked + typed |
| b | **Typed answer starting with "! "** ("! not that one") | Run as a shell line in the session, not sent as the answer: `isBang` is checked before the question (`compose.js:57`, `send.js:29`) | In a question's box, check for a question before `isBang`. Test: B-case "! no" answers the card |
| c | **Send fails for a reason other than late** (Cue busy, an error) | Always says "Already answered somewhere else", and your picks and typed words are wiped (`board.js:81-82`: every error turns into `false`, the draft is deleted either way) | Say "Couldn't send: …" for an error, keep the draft; wipe it only when the answer took or truly came late. Test: respond throws |
| d | **IF PICKED options and the holder's question on the same item page**: answer the card with A, then Pick B | The holder already got A, so Pick no longer answers it (`turn/pick.rs:306` only answers a still-open card) and files B's follow-up: the holder works on A while B is built | Decide which wins; at least the Pick bar should say the card was answered with A, or the card should hide while Pick options show. Test: both visible, answer one then the other |
| e | **"Before you go" sheet (Away)** | Draws the same card and buttons (`desk/away.js:121`), so fixes 2-4 reach it, but no test covers it | One test there: pick-any ticked + typed, Send once |
| f | **Lead's card with several questions** (D4) | Listed as "works", but only the window side works: the hub reads only the first answer (`desk.rs:500`). The hub never makes such a card today (`desk.rs:440`) | Move D4 to "can't happen today", or make the hub join every answer when it starts to |
| g | **Pick-any answers that contain commas** | Ticks and typed words are joined with ", " (`answersFor`); after fix 2 a typed "Redis, then LRU" can't be told from two ticks (and Codex gets one string, `hosted/codex.rs:431`) | Accept, but say so in the plan; no fix needed now |

Already covered well and still true: several questions on the Board and Desk page, Decline, late answers, the lead's
own box being held (L1), the item moving on, phone late answers and taps while sending.

## 3. What to add to the plan before building

1. Fix 3 narrowed to pick-any (B7 and D3 must still pass unchanged); mini panel follows the same rule (case a).
2. Fix 4 as one guard in `respond`, plus tests for the `a` key and a double Enter in the typed box.
3. Fix 2 with "one typed answer per question" and a way to clear it; mirror it on the phone (`InboxPage.tsx:148`).
4. Fix 1 as "no Answer box on a card of several questions in the mini panel" unless you want stepping; if stepping,
   carry the picks to Cue's window on Choose….
5. New: a question's typed answer is never a shell line (case b).
6. New: an error isn't "already answered", and your draft stays (case c).
7. New: decide what an item page does when Pick options and its holder's card are both open (case d). This one is
   your call; the rest are plain bugs.
8. Tests to add: mini pick-any typed, `a` key twice, Enter twice, "! no", respond error, Away sheet, Pick after a card
   answer. Fixes 5 (phone typed words lost) and 6 (questions in the Inbox) stand as written; 6 still waits for your yes.
