# Question cards: every way you answer one, what's broken, and a fix plan (#1554)

Tests: `tests/ui/specs/zz-1554-question-cards.spec.mjs` (Mac window, 15 tests, git-ignored, not landed) and two throwaway
phone test files in the phone repo (`__tests__/zz-1554-inbox.test.tsx`, `__tests__/zz-1554-chat.test.tsx`, 19 tests).
Each test is written the way it **should** work, so a failing test means that case is broken.
Run: `npx playwright test -c tests/ui/playwright.config.mjs zz-1554-question-cards`. Result: 10 pass, 5 fail (same on two runs).

## Broken today (proven by a failing test)

| # | What you do | What happens | Test | Cause |
|---|---|---|---|---|
| 1 | **Mini panel (notch/rail): Answer on a Desk row whose card asks several questions** | Your words go in as the answer to **question 1** and the **whole card is sent and closed**. The other questions go back with no answer. This matches what you saw: "a typed answer under one question applies to the whole card" | M1 | `ui/mini.js:542-544` `deskAnswerSend` takes `questions(req)[0]` and calls `respond` right away. The row shows one Answer box for the whole card (`mini.js:231-234`), with no way to say which question it's for |
| 2 | **Board / Desk / chat card, pick-any question: tick two options, then type your own** | Your typed words **replace** the ticks. Only "and a Parked band" is sent; "Working, Done" are lost | B2 | `ui/chat/compose.js:65` sets `d.choices[q] = new Set([text])` instead of adding to the set |
| 3 | **Any card with one question: pick an option, then Type answer…** | Sent **at once**, with only your words. The pick is dropped and you never get to press Send | B3 | `ui/chat/compose.js:61`: a card of one question sends right away. Cards with several questions wait for Send |
| 4 | **Send pressed twice quickly** (or a double click) | The answer is sent **twice**. Cue turns the second one away, but you see a false "Already answered somewhere else" | B4 | `qSendBtn` (`ui/board/question.js:66`) never turns itself off while an answer is on its way. The folded Send (`qFoldBtns`) does |
| 5 | **Inbox** | A session's **question never shows in the Inbox**. Only permissions and loop decisions do | I1 | `ui/inbox/core.js` `inbAskRows` keeps only `kind === "permission"` |
| 6 | Phone Inbox: tick options on a pick-any question, then type | Typed words replace the ticks (same as #2) | phone 4c | phone `InboxPage.tsx:148` |
| 7 | Phone Inbox: type an answer but don't press its Answer button, then "Send N answers" | The typed words are **silently dropped** | phone 4d | phone `InboxPage.tsx:471-472` sends only the picks |

## Works today (proven by a passing test)

- Board, several questions: picks and typed words each go with their own question, Send sends them all together (B1, plus the existing `question-tabs.spec`)
- Desk item page, a holder's card of three questions: typed words on question 2 answer only question 2 (D1)
- Desk lead's ASK card: your own typed words answer it (D3). On a card of two questions, words typed on question 2 stay with question 2 (D4). Words typed in the lead's own box are held until you answer the card (L1)
- IF PICKED options: Pick sends that option (P1). The hub answers the holder's question when the pick matches it (existing Rust tests in `desk_pick.rs`)
- Late answer (already answered somewhere else): it tells you so (B5). Decline on a question works (B6). A question with no options can be answered by typing (B7)
- Answering twice on the hub: the second answer is ignored (existing `desk_spec_asks.rs` test)
- After the item moved on: the card closes as "its item is done" (`desk/hub/core/desk.rs:480`). Its page shows the closed footer
- Phone: Inbox and chat show every question and answer each one. Pick-any works. Late answers and taps while one is sending are handled. The lead's card works. The Mac add-on passes the answer through unchanged

## Risks seen in the code, not proven by a test (left out of the plan unless you want them)

- A lead card with several questions: the hub reads only the first answer (`desk.rs:500`, `values().next()`). Today a lead card always has one question (ASK lines), so this can't happen yet
- A pick on an item whose holder asks **several** questions doesn't answer them (`pick.rs:306`, on purpose). The item closes and the card waits for you on the Board
- Codex, pick-any: several picks go to Codex as one joined string (`hosted/codex.rs:431`), not as a list
- Phone Board, crew and lock screen: a card with several questions only offers "Answer…" (opens the chat). That's by design, not a break

## Fix plan, in order (each fix makes its failing test pass; nothing changed until you pick)

1. **Mini panel answers one question at a time** (#1, the one you hit). When a card has several questions, the row's Answer box answers the question shown, says "1 of 3", moves on to the next, and sends once all have answers, the way the Board's tabs work. Choose… still opens the whole card. Test: M1, plus one more for "the next question shows after the first is answered". Size: small, `ui/mini.js` only
2. **Typed words join the ticks on a pick-any question** (#2, phone #6). On the Mac: one line in `compose.js`. On the phone: `InboxPage.tsx:148`. Tests: B2, phone 4c
3. **Typed words on a one-question card wait for Send** (#3). Same as on a card of several: the words show as "Your answer: …" under the question and Send sends them. Test: B3. Small: `compose.js:61`. Note: this adds one click to "type and Enter". The other way is to keep sending at once but keep the ticks (send "Redis, and a disk cache"). I'd go with waiting for Send, so every card behaves the same
4. **Send turns off while the answer is on its way** (#4). `qSendBtn` uses `answering` as `qFoldBtns` already does. Test: B4
5. **Typed words aren't lost on the phone** (phone #7). Send N answers takes what's in the box for the open question, or stays off until you press Answer. Test: phone 4d
6. **Questions in the Inbox** (#5). This is new behaviour, not a regression: the Inbox only ever listed permissions. Adding questions means drawing the whole card there (same `questionHtml`). It should be its own decision, since the Inbox's empty text says only three things land there. Test: I1

Fixes 1–4 are Mac only and come out of the same few files (`ui/mini.js`, `ui/chat/compose.js`, `ui/board/question.js`). One session can do them in one go. Fix 5 goes to the phone repo. Fix 6 should wait for your yes.
