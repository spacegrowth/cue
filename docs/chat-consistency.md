# Every chat the same (#1319)

Each chat screen on the Mac, compared in the UI harness. It builds on docs/chat-compare.md (round 1, #832) and
docs/chat-surfaces-inventory.md.

## The chats, and what draws them

| Chat | Messages | Status line under it | Box |
|---|---|---|---|
| A session's chat on the Board | the shared drawing (chat/render.js `chatHtml`) | `statusLine` | `box()` |
| The mini window | the same, through the Board's (`activeChat`) | `statusLine` | `box()` |
| The Desk lead's chat | the shared drawing (`deskChatRows`) | `statusLine` (was `whereNow` alone) | `box()` |
| A session's chat on the Desk | the shared drawing (`deskChatRows`) | `statusLine` | `box()` |
| An item's chat | the shared drawing (`deskChatRows`), with earlier holders over it | `statusLine` | `box()` |
| A parked or closed session | the shared drawing (was its own copy) | its own line: Parked/Closed · Resume picks up here | the Resume box |
| A session while it restarts | the shared drawing, as the rest of the time (was a bare copy) | `statusLine`, under the restart cover | covered |
| A crew member | its own (`agentChatHtml`): its brief, steps and answer come from the lead's feed, not a thread | its own | the lead's |
| A Quiet session (started before Cue) | its own (`quietTurn`): from its transcript, read-only | none | none |

## What was different, and where it stands

1. **A parked or closed session drew its messages by hand.**
   - The differences: Cue's own messages read as your bubbles, a send-back showed Cue's wrapper around your words,
     there was no "Claude Code · 6m ago" turn head, and no Listen, Read or Show all.
   - **Fixed:** it draws through `chatHtml`, as the Board does.
2. **A session restarting (after an MCP change) drew its chat without the Board's settings.**
   - The differences: Cue's messages stayed in the chat instead of going to Activity, item numbers weren't links, and
     there was no status line.
   - **Fixed:** it uses the Board's `activeChat`, so nothing under the cover changes as it comes and goes.
3. **The Desk lead's status line was a cut-down copy** (`whereNow` alone).
   - The difference: no cache-gone, hand-off or written-ahead notes, and no rename notice.
   - **Fixed:** it uses `statusLine`. Its own hand-off line ("Handing off to …") still takes its place while a new lead
     takes over.
4. **A name the agent didn't take showed only on the Board.**
   - The rename notice with Try again sat outside the status line.
   - **Fixed:** it's part of `statusLine` now, so every chat has it (Board, mini window, lead, session, item).
5. **An old Desk session page (`deskSessChat`) could never show, but was still in the code.** **Removed.**
6. **A crew member's chat is its own drawing.**
   - The differences: no turn heads, Listen, Read or links.
   - **Waiting:** step 8 of docs/chat-compare.md. Its thread has to be built from the lead's feed first, and the crew
     page needs a design pick.
7. **A Quiet session is its own drawing.**
   - **Left as it is:** it reads a transcript, not Cue's thread, and you can't answer it, so there is nothing of Cue's
     in it to draw differently.
8. **A parked session's box is a reduced one** (no pictures, no "/" menu).
   - **Waiting:** step 3 of docs/chat-compare.md (one box).
9. **Cancel and Esc on a message that hasn't gone yet did different things in different chats** (#1349).
   - The differences: Cancel dropped it; Edit on an item's page or in a loop's chat put it in a box that wasn't on
     screen; Esc did nothing for it in a loop's chat, on a crew lead's page or in the mini window.
   - **Fixed:** Edit, Cancel and Esc all go through `chatTakeBack` (chat/compose.js): the words back in the box under
     that chat, the cursor at their end. tests/ui/specs/take-back-everywhere.spec.mjs does Cancel and Esc in each chat.

Tests: tests/ui/specs/chat-same-everywhere.spec.mjs covers a parked chat's turn head and send-back, and the rename
notice under the lead's chat and the Board's.
