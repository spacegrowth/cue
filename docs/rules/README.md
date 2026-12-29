# Behaviour that keeps flipping: the rules

Written 5 December 2026 on item #1382, from remedy 6 of docs/reviews/why-fixes-repeat.md: behaviour that has changed
back and forth gets one written rule and tests that hold both sides of it, before the next change.

Each rule below is a behaviour that changed direction more than once since 1 December (read from git history; a few
started flipping in late November and kept going). Each says what is right now, how it got there, and the tests that
pin it. tests/rules.test.js checks that every test named here still exists, so a rule can't quietly lose its test.

## How to use this page

- **Changing one of these behaviours means changing its rule here first**, in the same commit as the code and its
  tests, and only when that change was asked for. A fix that makes one of these tests fail is the old flip coming
  back: find which line of the rule is wrong, don't loosen the test.
- **A bug brief about one of these says which line of the rule is wrong** ("rule 1, line 2: the lead's answer to
  your message went to Activity"), not only what looked odd on screen.
- **A new behaviour that flips twice gets a rule here**, with its tests, before a third fix is filed.

## 1. What shows in the Desk lead's chat

The rule (the full version is docs/cue-messages.md, "Where they show"):

1. Your messages to the lead and the lead's answers to them always show in its chat, even when the answer came
   together with Cue's notices, after a Desk update, or after your message reached the lead late.
2. Cue's own messages to the lead (notices, nudges, its answers to the lead's lines, saved changes with Undo) go to the
   Desk's Activity, never the chat.
3. A turn Cue started (only Cue's messages in it): the lead's whole reply goes to Activity, under the message it
   answers; none of it shows in the chat (#1624: no `TO YOU:` line, no line for you such as If you pick). Cue's
   Queued, Started and "No question waits" answers don't carry your request on, so the lead's echo of them is Activity's.
   Which turn a reply answers is stamped on it by the hub as it is noted (`answers`, `took`: sessions/answers.rs,
   #1439), never guessed. A reply saved before the stamp keeps the old way: words stay, Desk lines go.
4. A notice that needs nothing from the lead (an item finished or landed, a clash back with its holder, Away turned
   off, a full run that passed, what you did yourself) never starts a turn of its own: it goes with the next notice
   that needs the lead. So line 3 never puts a filler reply ("Noted.") in the chat. Ready for your check is not one of
   these (#1374): the lead tells you.
5. The other screens keep the same rule (#1440, fix 6 of docs/reviews/notice-flow-review.md): a loop's chat and a
   crew member's chat show no message of Cue's, whatever its kind (a loop's Activity tab has them; a crew member's lead
   has them). Only the loop's own start and round lines stay. A session's card, its starred and later rows and the
   line under a chat while it works never quote Cue's message as the session's prompt.
6. A session's chat, an item's page and the Board (#1644): a session's reply the hub stamped as answering only Cue,
   whose turn took only Cue's upkeep (a nudge, a follow-up, a Desk change, a hand-off note), goes to Activity under
   it; its work on its hand-off, the lead's notes, a route, crew requests and questions stays. Never a loop's session
   (its rounds are nudges). No chat draws PREVIEW, INBOX, ATTACH, DECISION, FOUND or NOTE FOR NEXT TIME as text.

How it flipped: Cue's notices left the chat (#816, 24 Nov); settings' "Done … Undo" lines left it too (#1286, 2 Dec);
then everything that wasn't a reply to you was hidden (#1338, 5 Dec), which hid some of the lead's answers to you; #1370
(5 Dec) brought those back. Line 4 (#1400, 6 Dec): a clash or Away turning off, alone for five minutes, started a turn
whose only reply was filler, which line 3 then kept in the chat. Line 3 (#1439, 6 Dec, option A picked on #1435): the
lead's sentences about Cue's notices were more than half of its chat, so a reply to a Cue-only turn left the chat,
and the hub, not the window, now says which turn a reply answers.

Tests:
- `tests/ui/specs/chat-rule.spec.mjs` · `the lead's chat: your words a bubble alone, the lead's reply, Cue's answer, nudge and notice only in Activity under Cue`
- `tests/ui/specs/chat-rule.spec.mjs` · `a lead turn Cue started: a reply with words stays in the chat, one of only Desk lines goes to Activity; your turn stays`
- `tests/ui/specs/chat-rule.spec.mjs` · `a lead reply to a Cue notice with a line for you stays in the chat, its line for you drawn, not raw`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `the lead's reply to a turn only Cue started: Activity's whole under the notice, its TO YOU line too`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `a question the lead asks a session for you: Checking with it at the foot of the chat, its answer marked About your question`
- `src-tauri/src/testing/tests/desk_your_chat.rs` · `a_sessions_answer_to_what_the_lead_asked_it_for_you_comes_back_to_your_chat`
- `src-tauri/src/testing/tests/desk_answers_back.rs`, `desk_answers_crew.rs` (#2027) · every answer to what the lead asked for you, from a holder, its crew or another Desk, comes back to your chat
- `tests/ui/specs/lead-answers-back.spec.mjs` · `the lead's answer to its crew member's report on your question is the chat's, marked with your question`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `a reply the hub stamped as answering you is the chat's, never Activity's, wherever it sits`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `the lead's chat: no kind of Cue's message shows in the chat, each is in Activity`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `a Desk session's chat: no kind of Cue's message shows in the chat, each is in Activity`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `an item's page: no kind of Cue's message shows in the chat, each is in Activity`
- `src-tauri/src/testing/tests/sessions.rs` · `a_reply_is_stamped_with_who_its_turn_answers`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `a loop's chat: no kind of Cue's message shows in the chat, each is in its Activity tab; its round line stays`
- `tests/ui/specs/session-chat-upkeep.spec.mjs` · `a Desk session's chat: its replies to Cue's upkeep go to Activity under it; its work stays`
- `tests/ui/specs/session-chat-upkeep.spec.mjs` · `an item's page: its holder's replies to Cue's upkeep go to Activity; its work stays`
- `tests/ui/specs/session-chat-upkeep.spec.mjs` · `the Board's chat: a session's replies to Cue's upkeep are in its Activity tab, not the chat`
- `tests/ui/specs/session-chat-upkeep.spec.mjs` · `a loop's chat: its answer to a round prompt is its work and stays`
- `tests/ui/specs/session-chat-upkeep.spec.mjs` · `lines Cue shows elsewhere (PREVIEW, INBOX, ATTACH, DECISION, FOUND, NOTE FOR NEXT TIME) are never drawn as text`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `a crew member's chat: no kind of Cue's message shows in it; its words, yours and its answer do`
- `tests/ui/specs/chat-every-kind.spec.mjs` · `a session's card, its starred and later rows and the line under its chat never quote Cue's message as its prompt`
- `tests/ui/specs/desk-lead-turns.spec.mjs` · `a reply to a message of yours that reached the lead late stays in the chat, though a Desk answer came with it`
- `tests/ui/specs/desk-lead-turns.spec.mjs` · `a reply with a message of yours still waiting behind it stays in the chat`
- `tests/ui/specs/desk-lead-ask.spec.mjs` · `a change saved at once shows Done with Undo in Activity, not the lead's chat, and Undo puts it back`
- `src-tauri/src/testing/tests/desk_feed.rs` · `a_clash_handed_back_to_its_holder_reaches_the_lead`
- `src-tauri/src/testing/tests/desk_feed.rs` · `away_turning_on_or_off_reaches_the_lead_in_order_with_the_rest`
- `src-tauri/src/testing/tests/desk_feed.rs` · `a_done_never_wakes_the_lead_and_goes_to_activity_and_its_next_desk_block_while_a_stop_still_wakes_it`
- `src-tauri/src/testing/tests/desk_feed.rs` · `ready_for_check_after_a_note_about_another_item_is_in_activity_not_a_wake`

## 2. Which files land with an item

The rule:

1. A file is the item's when its change since the last commit is in the item's own sessions' words: an edit tool, a
   shell command that writes it, or a script that writes the whole line or replaces part of one.
2. A file another session only read (`sed -n`, `git show`, `cat`, a copy) stays the item's and lands with it.
3. A file whose change is in another session's words stays out of the item's commit and stays in the folder.
4. A path a script only names in the text it writes (a test naming another file) doesn't make that file the item's.

How it flipped: files another session only read were left out (fixed 2 Dec, then again as #1253 the same day); the
fix then claimed files a script only named (#1271, 2 Dec), and the fix for that left out files a script changed by
replacing part of a line (#1271's second landing, 2 Dec).

Tests:
- `src-tauri/src/testing/tests/desk_commit.rs` · `a_file_another_session_only_read_lands_with_the_item`
- `src-tauri/src/testing/tests/desk_commit.rs` · `a_file_another_session_still_changes_is_left_out`
- `src-tauri/src/testing/tests/desk_commit.rs` · `files_changed_from_a_folder_inside_the_project_land_and_another_sessions_stay`
- `src-tauri/src/testing/tests/desk_commit.rs` · `a_path_a_script_only_names_isnt_the_items`
- `src-tauri/src/desk/hub/theirs/by_hunk.rs` · `a_hunk_is_held_by_its_lines_or_the_part_replaced_inside_one`

## 3. What your yes to the lead lets through

The rule:

1. A yes you give the lead in its chat counts as your Allow for what you said yes to: no second card for it.
2. For a release, that yes covers the whole release (its push and its publish, and their reruns), for the session
   holding the release item, also when the lead filed the release item from your message.
3. It covers nothing else: a delete still asks, another session still asks, a push you allowed elsewhere is no yes to
   a release, and the lead's own line without your yes lets nothing through.

How it flipped: the lead could change settings after your yes (#1227, 1 Dec); a yes to the lead still brought a second
Allow (#1293, 2 Dec); then the publish asked after the push went (#1296, 2 Dec); then a release you asked the lead for
asked again for its push (#1305, 3 Dec).

Tests:
- `src-tauri/src/testing/tests/desk_yes_by_lead.rs` · `your_yes_to_the_lead_covers_the_releases_push_then_publish`
- `src-tauri/src/testing/tests/desk_yes_by_lead.rs` · `a_whole_release_with_its_reruns_takes_one_allow`
- `src-tauri/src/testing/tests/desk_yes_by_lead.rs` · `a_release_you_asked_the_lead_for_goes_out_without_an_allow`
- `src-tauri/src/testing/tests/desk_yes_by_lead.rs` · `a_new_release_item_without_your_ask_for_it_still_asks`
- `src-tauri/src/testing/tests/desk_yes_by_lead.rs` · `a_push_allowed_elsewhere_is_no_yes_to_a_release`
- `src-tauri/src/testing/tests/desk_yes_by_lead.rs` · `the_leads_line_without_your_yes_lets_nothing_through`

## 4. When a session is compacted or handed off

The rule:

1. A Desk session holding an item, or the lead, that gets too big is compacted in place and keeps going.
2. It is handed off to a fresh session only when compacting fails, and only once.
3. A session holding nothing, or only done items, is never compacted or handed off by Cue.
4. Your message to the lead never waits while it compacts.

How it flipped: Cue stopped handing sessions off by itself (#1071, 29 Nov); hand-offs at a size came back and one
session was handed off twice (#1290, 2 Dec); then compact first, hand off only when that fails (#1291, 2 Dec); then a
message to the lead waited behind its compacting (#1362, 5 Dec).

Tests:
- `src-tauri/src/testing/tests/desk_context.rs` · `a_desk_session_over_the_mark_compacts_in_place_and_is_handed_off_only_when_that_fails`
- `src-tauri/src/testing/tests/desk_context.rs` · `the_lead_compacts_in_place_at_200k_and_hands_its_desk_on_only_when_that_fails`
- `src-tauri/src/testing/tests/desk_context.rs` · `a_desk_session_holding_nothing_or_only_done_items_is_never_compacted_or_handed_off`
- `src-tauri/src/testing/tests/desk_context.rs` · `a_session_handed_off_is_handed_off_once_and_routes_to_it_go_to_its_successor`
- `src-tauri/src/testing/tests/desk_context.rs` · `the_lead_over_its_mark_compacts_between_turns_and_gets_its_desk_at_once`

## 5. What starts a resting session

The rule:

1. Your message, or new work for it, starts a resting session and goes in.
2. Cue's own notices and setting changes never start one: a notice waits and goes in after its next message; a
   setting is read when it next starts. A running session is told at once.
3. Only a few resting sessions start at once; the rest wait their turn.

How it flipped: a message to a resting session started it (28 Nov); then changing Ask me before started every paused
session on the Desk, over a hundred (fixed 3 Dec); then Cue's notices kept starting sessions and got ahead of your
messages (#1344, 5 Dec).

Tests:
- `src-tauri/src/testing/tests/hosted_quiet.rs` · `a_notice_to_a_resting_session_waits_for_its_next_message_and_goes_after_it`
- `src-tauri/src/testing/tests/hosted_quiet.rs` · `work_for_a_resting_session_still_starts_it`
- `src-tauri/src/testing/tests/hosted_quiet.rs` · `a_notice_to_a_running_session_goes_at_once`
- `src-tauri/src/testing/tests/hosted_quiet.rs` · `only_a_few_resting_sessions_start_at_once_the_rest_wait_their_turn`
- `src-tauri/src/testing/tests/ask_before.rs` · `a_change_wakes_no_paused_session_and_reaches_the_running_ones`

## 6. How names look as links

The rule:

1. A name of an item, session, crew member or the lead linked in a chat's words has a light dotted line under it,
   never an underline, with or without the pointer over it.
2. A name in a list (Activity, the Desk's lists, the Desks menu) has no line until the pointer is over it, then the
   ordinary underline, never the dotted one.

How it flipped: item names lost their underline (#850, 24 Nov); then every name got the dotted line, in lists too
(#1265, 2 Dec); then only chat words kept it and lists went back to the underline (#1265's second landing, 2 Dec).

Tests:
- `tests/ui/specs/name-links.spec.mjs` · `a name linked in a chat's words has a light dotted line under it, never an underline`
- `tests/ui/specs/name-links.spec.mjs` · `a name in a list has no line until the pointer is over it, then the old underline, never the dotted one`

## 7. How the machine a session runs on is shown

The rule:

1. On Desk rows and Board cards: plain words in the line's own size and colour, with the small computer icon; no
   border, fill or pill, no hover text. On a Desk row it comes after a " · ".
2. In a chat on another machine: named once, in the title's quiet line, never on each message. This Mac is never named.

How it flipped: a white tag, then a faint-edged one (23 Nov); then named on every message, then once in the title
(#1268, 2 Dec); then the edge went, plain words (#1275, 2 Dec).

Tests:
- `tests/ui/specs/machine-plain.spec.mjs` · `Desk list rows name an item's machine as plain words after a dot, in every section`
- `tests/ui/specs/machine-plain.spec.mjs` · `a Board card names its machine as plain words by the session's name`
- `tests/ui/specs/chat-machine-title.spec.mjs` · `a Desk item's chat on another machine names it once in the title's quiet line, none on its messages; this Mac's none`
- `tests/ui/specs/chat-machine-title.spec.mjs` · `a Board chat on another machine names it once under its title, on the model's line; this Mac's none`

## Looked at and left out

- **"Main passes again" commits** (the code inventory, length limits, Rust tests building): these are a check that ran
  late, not a behaviour that flipped. Remedy 4 of the review (quick checks before a landing) is their fix.
- **Restarting a session that stopped reading its messages** (45 s, then 15 s, then 10 s, then a fresh start after 5
  idle minutes): the same fix tuned again and again for a cause found later (#1251), not a flip. The send reviews in
  docs/reviews/ hold it.
- **Send to under a reply** (#854): changed and reverted three times on 24 November, before this page's window, and
  has held since.
- **The same fix landed twice** (#1356, #1358, #1361): a landing problem, not a behaviour that changed.
