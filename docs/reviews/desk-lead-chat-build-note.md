# Desk lead chat: build note for option A (#1623 → #1624, #1625)

The user picked option A of `desk-lead-chat-plan.md`:

- "Needs you" sits as a strip just above the message box.
- The "where things are" line sits under the lead chat's header.

Mocks are on the "Lead chat: only your conversation" page of the current ideas canvas, in rows Today, A, B and C.

**Where it stands:**

- **Step 1 (the chat rule) landed in #1624.** Replies to Cue's notices go to Activity whole. TO YOU is gone. A
  session's answer to a NOTE the lead sent while answering the user comes back to the chat. Cue's Queued, Started
  and "No question waits" answers carry no request tag.
- **Steps 2 and 3 are #1625.**
- **Step 4 (short answers)** is a few lines in the lead's instructions, also done in #1625.

All paths below are under `src-tauri/src/` unless they start with `ui/`.

## Step 1: what #1624 used

- **Recording and using a "let me check" request:**
  - `desk/hub/turn/for_you.rs` (new).
  - The NOTE branch of `item_line_said` in `desk/hub/turn/said.rs`.
  - `to_lead_said` in `desk/hub/turn/heard.rs`.
  - The pending requests live on the Desk run state in `desk/state.rs`, which isn't saved, so a restart loses them.
- **Routine answers untagged:** `route_answers` in `said.rs`. These keep their tags: SHOW (`said/show.rs`), refusals
  (`core/lead_told.rs`) and an ASK sent back.
- **TO YOU removed:**
  - from the lead's instructions, `desk/lead_skills/core.md`, in the paragraph on the user's chat;
  - from the window, `ui/desk/runs.js`;
  - its test in `desk/lead_skills.rs` was replaced by `the_lead_is_told_its_replies_to_cue_go_to_activity_whole`.
- **World tests:** `testing/tests/desk_your_chat.rs`.

### Still open from step 1

Each is small and can go on a later item:

- **"Not away while writing."** `lead_said` in `said.rs` sets
  `away = away_in_force(..) && yours_answered(..).is_none()`. The fix adds a third condition: no message of the
  user's own in the lead's thread in the last 5 minutes. The World test
  `a_turn_a_plain_notice_started_neither_closes_on_your_word_nor_shows_its_ask_while_away` then needs its clock moved
  past 5 minutes, so it still tests a user who really is away.
- **"Checking with <session>…" line.** It would go under the lead's promise while a check is pending. That needs the
  pending checks in the lead's view (`desk/hub/core/view.rs` `desk_view`).
- **One answer when SHOW splits a turn.** Consecutive lead replies that share a request tag would show as one bubble.

## Step 2: "Needs you" strip (option A)

- A strip fixed above the message box on the lead's chat page, outside the scroll.
- It holds:
  - the lead's open ASK cards (`chatAsks` draws them in the chat today);
  - items asking the user;
  - a held release, push or delete;
  - a step only the user can do.
- One row per thing, with its buttons. A row updates in place and is gone once answered.
- No space taken when the strip is empty.
- Open ask cards move out of the chat into the strip, so nothing shows twice.

## Step 3: "Where things are" line

- One line under the header, taken from the items' own steps (the same data the Items list shows):
  - what is at work, and its step;
  - how many are ready to check;
  - the next thing that will ask the user.
- No estimate from the lead.

## Step 4: Short answers

- `core.md`, at the end of the paragraph naming the Items columns:
  - the answer comes in the first line, with at most three more;
  - no headings, bold lead-ins or lists unless the user asks for them;
  - detail goes on the item.
- The chat paragraph also names the strip and the line, so the lead doesn't repeat them in words.
- Watch it for a few days before adding a fold in the window.

## What isn't part of this build

The handheld app's lead chat. It lives in a separate project and becomes its own item once the Mac side is in.
