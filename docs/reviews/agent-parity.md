# Every Cue feature on Claude, Pi and Codex (#1714)

Written by `node scripts/agent-parity.mjs` on 2026-12-17. Don't edit it by hand: change the feature list
(`tests/parity/*.mjs`) or the code, and run it again.

Each feature has a check per agent: a Rust test (a real hub driven headless, the agent a stand-in that answers as
it does), a UI spec on the fake bridge, a node test, or a step of the live run, where the real `claude`, `pi` and
`codex` run in a private Cue against a stand-in model on this machine. A feature an agent truly can't do is listed
with why, and not counted.

Live run: Claude 2.1.337 (Claude Code), Pi 0.87.1, Codex codex-cli 0.178.0.

## Score

| | Claude | Pi | Codex |
|---|---|---|---|
| Passed | **100%** (92 of 92) | **100%** (91 of 91) | **100%** (88 of 88) |
| Can't do (below, not counted) | 1 | 2 | 5 |

✔ passed · ✖ failed (below) · — the agent can't (below)

## Chat and sending

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| Send a message and see the reply | ✔ | ✔ | ✔ |
| Several messages sent at once run as one turn | ✔ | ✔ | ✔ |
| Send now (steer) while it works | ✔ | ✔ | ✔ |
| Queued messages: kept, edited, taken back | ✔ | ✔ | ✔ |
| Stop | ✔ | ✔ | ✔ |
| Pictures and files attached reach the model | ✔ | ✔ | ✔ |
| "/" menu offers only commands it runs | ✔ | ✔ | ✔ |
| /btw side question | ✔ | ✔ | ✔ |
| Voice: talk and read aloud | ✔ | ✔ | ✔ |
| INBOX: and ATTACH: lines reach the Inbox | ✔ | ✔ | ✔ |
| PREVIEW: lines | ✔ | ✔ | ✔ |
| Reply lines read from every message of a turn | ✔ | ✔ | ✔ |
| Notifications when it finishes or needs you | ✔ | ✔ | ✔ |
| Activity line ("Running: …") | ✔ | ✔ | ✔ |
| Load earlier messages | ✔ | ✔ | ✔ |
| Chat rebuilt from its conversation file: replies, tool steps, edits | ✔ | ✔ | ✔ |
| Pictures shown when the chat is rebuilt | ✔ | ✔ | ✔ |
| Project instructions (CLAUDE.md) read | ✔ | ✔ | ✔ |
| Project skills (.claude/skills) seen | ✔ | ✔ | ✔ |

## Steps, edits and Insights

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| Files it changed, read from its conversation | ✔ | ✔ | ✔ |
| A stopped turn is marked (interrupted card) | ✔ | ✔ | ✔ |
| Context use in the chat header | ✔ | ✔ | ✔ |
| Cost or tokens in the chat header | ✔ | ✔ | ✔ |
| Insights tab | ✔ | ✔ | ✔ |
| Stuck and "wrote just now" checks | ✔ | ✔ | ✔ |

## Permissions and asks

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| Permission card for a command: Allow and Deny | ✔ | ✔ | ✔ |
| Edits ask first under Ask | ✔ | ✔ | ✔ |
| "Always allow" on a card | ✔ | ✔ | ✔ |
| Permission modes at + New | ✔ | ✔ | ✔ |
| Skip all kept when the session wakes | ✔ | ✔ | ✔ |
| Questions: single choice | ✔ | ✔ | ✔ |
| Questions: multiple choice | ✔ | ✔ | — |
| Ask me before (push, release, delete), hosted | ✔ | ✔ | ✔ |
| Ask me before, terminal session | ✔ | ✔ | ✔ |
| Commands you allowed are answered at once | ✔ | ✔ | ✔ |
| Edits outside its copy are guarded | ✔ | ✔ | ✔ |
| Tests guard | ✔ | ✔ | ✔ |

## Session life

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| + New with a Model menu | ✔ | ✔ | ✔ |
| The name typed at + New reaches the agent | ✔ | ✔ | ✔ |
| Model switch mid-session (/model) | ✔ | ✔ | ✔ |
| Rename, kept by the agent too | ✔ | ✔ | ✔ |
| Park, resume, restart | ✔ | ✔ | ✔ |
| Fork | ✔ | ✔ | ✔ |
| Move to terminal | ✔ | ✔ | ✔ |
| Move into Cue (terminal to hosted) | ✔ | ✔ | ✔ |
| Search old sessions and resume from search | ✔ | ✔ | ✔ |
| Delete, with its conversation file | ✔ | ✔ | ✔ |
| Compact, with the Compacting line | ✔ | ✔ | ✔ |
| Compact's keep note | ✔ | ✔ | — |
| Messages sent while compacting | ✔ | ✔ | ✔ |
| Context and cache warnings (Compact now, Fresh session) | ✔ | ✔ | ✔ |
| Hand off, keeping the model | ✔ | ✔ | ✔ |
| Board usage and limits | ✔ | ✔ | ✔ |
| One-shot questions (titles, summaries) | ✔ | ✔ | ✔ |
| A session Cue started is seen as Cue's | ✔ | ✔ | ✔ |
| Cold and too-big sessions; Close cold sessions | ✔ | ✔ | ✔ |

## Desk, loops and crew

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| A Desk item routed to this agent | ✔ | ✔ | ✔ |
| The brief and Cue's reply lines reach the holder | ✔ | ✔ | ✔ |
| Item steps and progress | ✔ | ✔ | ✔ |
| Landing commits only the holder's own lines | ✔ | ✔ | ✔ |
| Other sessions' edits are seen (theirs) | ✔ | ✔ | ✔ |
| Held steps and deletes on a Desk item | ✔ | ✔ | ✔ |
| Desk lead: routes, rules, a fresh start | ✔ | ✔ | ✔ |
| Model pick for items | ✔ | ✔ | ✔ |
| Allowed-commands note to a holder | ✔ | ✔ | ✔ |
| Waking a cold holder; too big for new work | ✔ | ✔ | ✔ |
| An idle holder with a hidden ask | ✔ | ✔ | ✔ |
| Loops run on it | ✔ | ✔ | ✔ |
| A loop's teammates | ✔ | ✔ | ✔ |
| Make this a loop, from its chat | ✔ | ✔ | ✔ |
| A loop's spend limit | ✔ | ✔ | — |
| Crew members (CREW:, CREW TO:, CREW STOP:) | ✔ | ✔ | ✔ |

## MCP and other machines

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| MCP servers listed with their state | ✔ | ✔ | ✔ |
| MCP servers on, off and reconnect | ✔ | ✔ | ✔ |
| MCP server sign-in | ✔ | ✔ | ✔ |
| claude.ai connectors | ✔ | — | — |
| Hosted on another machine: chat history | ✔ | ✔ | ✔ |
| Hosted on another machine: gate and asks | ✔ | ✔ | ✔ |
| Hosted on another machine: activity, rename, "/" refresh | ✔ | ✔ | ✔ |
| Terminal session on another machine is seen | ✔ | ✔ | ✔ |
| Terminal session on another machine: replies, rename, stop | ✔ | ✔ | ✔ |
| Install the agent on a machine | ✔ | ✔ | ✔ |
| A machine's log read back once | ✔ | ✔ | ✔ |

## Live run on this Mac

| Feature | Claude | Pi | Codex |
|---|---|---|---|
| Real agent: send and reply | ✔ | ✔ | ✔ |
| Real agent: a command under Ask shows a card, Allow runs it | ✔ | ✔ | ✔ |
| Real agent: Deny holds the command | ✔ | ✔ | ✔ |
| Real agent: DECIDED: and INBOX: lines reach Cue | ✔ | ✔ | ✔ |
| Real agent: its own question tool asks in Cue, the answer gets back | ✔ | ✔ | — |
| Real agent: a rename in Cue reaches the agent itself | ✔ | ✔ | ✔ |
| Real agent: Compact is its own compaction, "/compact" never sent | ✔ | ✔ | ✔ |
| Real agent: Codex's per-conversation MCP switch, by reopening the conversation, its config file untouched | — | — | ✔ |
| Real agent: a delete held for your yes | ✔ | ✔ | ✔ |
| Real agent: a push held for your yes | ✔ | ✔ | ✔ |

## What an agent can't do

- **Questions: multiple choice**, Codex: Codex's questions (request_user_input) have no multiple choice: one answer each
- **Compact's keep note**, Codex: Codex's compact (thread/compact/start) takes no instructions
- **A loop's spend limit**, Codex: Codex reports no cost; Cue would have to make up a price from its tokens. Its loop stops on rounds and time and shows tokens.
- **claude.ai connectors**, Pi: claude.ai connectors come through Claude's account, which Pi doesn't sign in to
- **claude.ai connectors**, Codex: claude.ai connectors come through Claude's account, which Codex doesn't sign in to
- **Real agent: its own question tool asks in Cue, the answer gets back**, Codex: Codex 0.178 offers its question tool (request_user_input) only in Plan mode; in Default mode, the one Cue runs it in, it's an unfinished feature that's off (`codex features list`: default_mode_request_user_input, under development, false)
- **Real agent: Codex's per-conversation MCP switch, by reopening the conversation, its config file untouched**, Claude: Claude Code switches a server for one conversation in the running session, with no restart, so this reopening step doesn't apply; its switch is checked under "MCP servers on, off and reconnect"
- **Real agent: Codex's per-conversation MCP switch, by reopening the conversation, its config file untouched**, Pi: Pi (Cue's extension) switches a server for one conversation in the running session, with no restart, so this reopening step doesn't apply; its switch is checked under "MCP servers on, off and reconnect"

## Failures

None.

## The checks

### Chat and sending

- **Send a message and see the reply**
  - Claude: `parity_chat::send_and_reply_on_claude`
  - Pi: `parity_chat::send_and_reply_on_pi`
  - Codex: `parity_chat::send_and_reply_on_codex`
- **Several messages sent at once run as one turn**
  - Claude: `parity_chat::several_as_one_turn_on_claude`
  - Pi: `parity_chat::several_as_one_turn_on_pi`
  - Codex: `parity_chat::several_as_one_turn_on_codex`
- **Send now (steer) while it works**
  - Claude: `parity_chat::send_now_while_it_works_on_claude`
  - Pi: `parity_chat::send_now_while_it_works_on_pi`; `hosted::pi_tests::a_message_goes_as_a_prompt_that_steers_when_it_is_busy_and_stop_aborts`
  - Codex: `parity_chat::send_now_while_it_works_on_codex`; `hosted::codex_cue_tests::pictures_go_as_pictures_held_steered_and_sent_again_when_a_steer_is_refused`
- **Queued messages: kept, edited, taken back**
  - Claude: `parity_chat::kept_edited_taken_back_on_claude`; `typing_edges::a_kept_message_taken_back_is_not_typed_when_the_turn_ends`
  - Pi: `parity_chat::kept_edited_taken_back_on_pi`
  - Codex: `parity_chat::kept_edited_taken_back_on_codex`
- **Stop**
  - Claude: `parity_chat::stop_on_claude`
  - Pi: `parity_chat::stop_on_pi`; `hosted::pi_tests::a_turn_you_stopped_ends_as_stopped_not_failed`; `parity_chat::a_stop_that_ended_no_turn_leaves_the_next_one_finished_on_pi`
  - Codex: `parity_chat::stop_on_codex`; `hosted::codex_cue_tests::a_turn_you_stopped_ends_as_stopped_not_failed`; `parity_chat::a_stop_that_ended_no_turn_leaves_the_next_one_finished_on_codex`
- **Pictures and files attached reach the model**
  - Claude: `parity_chat::a_picture_reaches_it_on_claude`
  - Pi: `pi_commands::a_picture_reaches_a_hosted_pi_as_a_picture`; `hosted::pi_tests::pictures_go_in_the_prompt_as_pis_image_blocks`
  - Codex: `codex_commands::a_picture_reaches_a_hosted_codex_as_a_picture_on_the_model_picked`; `hosted::codex_cue_tests::a_picture_goes_on_the_model_picked`
- **"/" menu offers only commands it runs**
  - Claude: `hosted_agents::claude_codes_own_screens_are_in_the_slash_menu_marked_as_for_a_terminal_and_mcp_as_cues`
  - Pi: `pi_commands::model_switches_by_pis_own_request_and_the_menu_offers_only_what_works`
  - Codex: `codex_commands::its_slash_menu_offers_the_codex_commands_cue_runs`
- **/btw side question**
  - Claude: `btw::tests::the_answer_is_the_result_line_and_an_error_result_says_why`; `chat-same-everywhere.spec.mjs` "a session's page on the Desk: Send to… and links on a reply, and btw opens its panel"
  - Pi: `btw::tests::a_pi_side_question_asks_a_copy_and_leaves_the_session_s_file_as_it_was`; `btw-pi.spec.mjs` "a Pi session: btw in its header, /btw in its menu, and the answer in the panel (#1684)"
  - Codex: `btw::codex::tests::a_side_question_goes_to_an_ephemeral_fork_and_comes_back_answered`; `btw-pi.spec.mjs` "a Codex session: btw in its header, /btw in its menu, and the answer in the panel (#1713)"
- **Voice: talk and read aloud**
  - Claude: `voice::talk::voice_tests::talks_to_a_hosted_claude`
  - Pi: `voice::talk::voice_tests::talks_to_a_hosted_pi`
  - Codex: `voice::talk::voice_tests::talks_to_a_hosted_codex`
- **INBOX: and ATTACH: lines reach the Inbox**
  - Claude: `parity_chat_read::an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_claude`
  - Pi: `parity_chat_read::an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_pi`
  - Codex: `parity_chat_read::an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_codex`
- **PREVIEW: lines**
  - Claude: `parity_chat_read::a_preview_line_is_read_on_claude`
  - Pi: `parity_chat_read::a_preview_line_is_read_on_pi`
  - Codex: `parity_chat_read::a_preview_line_is_read_on_codex`
- **Reply lines read from every message of a turn**
  - Claude: `parity_chat_read::an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_claude`
  - Pi: `pi_conversation::a_hosted_pi_leads_lines_count_from_any_message_of_its_turn`
  - Codex: `logs::steps::tests::codex_edits::a_codex_turns_messages_are_all_read_for_its_desk_lines`
- **Notifications when it finishes or needs you**
  - Claude: `notifications::the_mac_notifies_only_a_session_waiting_on_a_permission_prompt`
  - Pi: `parity_chat_read::notified_when_it_needs_you_on_pi`
  - Codex: `parity_chat_read::notified_when_it_needs_you_on_codex`
- **Activity line ("Running: …")**
  - Claude: `logs::transcript::tests::says_what_a_working_session_is_doing`
  - Pi: `parity_chat_read::the_activity_line_reads_a_pi_log`
  - Codex: `logs::transcript::tests::says_what_a_codex_session_is_doing`
- **Load earlier messages**
  - Claude: `logs::transcript::tests::the_conversation_before_a_time_is_prompts_and_each_turns_last_reply`
  - Pi: `parity_chat_read::earlier_conversation_is_read_on_pi`
  - Codex: `logs::steps::tests::codex_edits::a_codexs_earlier_conversation_is_read_from_its_rollout`
- **Chat rebuilt from its conversation file: replies, tool steps, edits**
  - Claude: `logs::steps::tests::hooks::steps_read_as_lines_with_how_they_went`
  - Pi: `logs::steps::tests::reading::a_pi_log_reads_as_steps_too`
  - Codex: `logs::steps::tests::codex::a_codex_log_reads_as_steps_too`
- **Pictures shown when the chat is rebuilt**
  - Claude: `parity_chat_read::pictures_shown_when_rebuilt_on_claude`
  - Pi: `parity_chat_read::pictures_shown_when_rebuilt_on_pi`
  - Codex: `parity_chat_read::pictures_shown_when_rebuilt_on_codex`
- **Project instructions (CLAUDE.md) read**
  - Claude: `parity_chat_read::a_hosted_claude_starts_in_its_project_with_claude_md_and_skills_on`
  - Pi: `parity_chat_read::a_hosted_pi_starts_in_its_project_with_its_context_files_and_skills_on`
  - Codex: `hosted::codex_cue_tests::claude_md_is_added_to_the_files_codex_reads_for_instructions_never_put_in_their_place`
- **Project skills (.claude/skills) seen**
  - Claude: `parity_chat_read::a_hosted_claude_starts_in_its_project_with_claude_md_and_skills_on`
  - Pi: `parity_chat_read::a_hosted_pi_starts_in_its_project_with_its_context_files_and_skills_on`
  - Codex: `hosted::codex_cue_tests::a_new_codex_opens_with_the_projects_skills`; `hosted::codex_cue_tests::a_fork_opens_as_a_copy_with_the_projects_skills`

### Steps, edits and Insights

- **Files it changed, read from its conversation**
  - Claude: `parity_steps::a_claude_transcripts_edits_and_writes_are_named_in_its_folder`
  - Pi: `logs::steps::tests::pi_edits::a_pis_edits_and_writes_are_named_in_its_folder`
  - Codex: `logs::steps::tests::codex_edits::every_file_a_codex_patch_or_command_changes_is_named_in_its_folder`
- **A stopped turn is marked (interrupted card)**
  - Claude: `hub::activity::tests::a_turn_cue_stopped_to_send_now_isnt_called_interrupted_and_one_you_stopped_is`
  - Pi: `parity_steps::a_terminal_pi_stopped_by_esc_shows_as_interrupted`; `parity_chat::stop_on_pi`
  - Codex: `codex_conversation::a_terminal_codex_stopped_by_esc_shows_as_interrupted_until_your_next_message`; `logs::steps::tests::codex_edits::a_codex_interrupt_is_read_from_its_rollout`
- **Context use in the chat header**
  - Claude: `logs::steps::tests::reading::the_window_claude_code_reports_sets_the_context_share`
  - Pi: `logs::steps::tests::pi_edits::a_pis_size_and_cache_reach_the_desk_and_its_hand_off_is_seen_written_and_answered`
  - Codex: `logs::steps::tests::codex_edits::a_codexs_context_is_read_from_its_token_counts`
- **Cost or tokens in the chat header**
  - Claude: `transcripts::a_sessions_cost_from_its_status_line_is_kept`
  - Pi: `parity_steps::a_pis_cost_is_read_from_its_log`
  - Codex: `parity_steps::a_codexs_tokens_are_shown_in_place_of_a_cost`
- **Insights tab**
  - Claude: `insights::a_turn_is_priced_by_kind_and_a_split_reply_counted_once`
  - Pi: `parity_steps::a_pis_turns_are_in_insights`
  - Codex: `parity_steps::a_codexs_turns_are_in_insights`
- **Stuck and "wrote just now" checks**
  - Claude: `parity_steps::stuck_and_wrote_just_now_on_claude`
  - Pi: `parity_steps::stuck_and_wrote_just_now_on_pi`
  - Codex: `parity_steps::stuck_and_wrote_just_now_on_codex`

### Permissions and asks

- **Permission card for a command: Allow and Deny**
  - Claude: `asks::allow_reaches_the_hook_and_the_card_goes_to_history`; `asks::deny_with_a_reason_reaches_the_hook_with_it`; `hosted::a_permission_is_a_card_whose_answer_goes_back_to_the_session`
  - Pi: `hosted_agents::a_hosted_pis_gate_asks_on_a_card_and_gets_the_answer`; `hosted::pi_tests::cues_own_gate_asks_through_a_dialog_and_gets_the_decision_back`
  - Codex: `hosted::codex_tests::a_command_and_a_file_change_are_permission_cards_answered_as_codex_takes_them`; `asks_edges::a_codex_ask_is_answered_the_same_way`
- **Edits ask first under Ask**
  - Claude: `parity_asks::a_claude_started_under_ask_asks_before_an_edit`
  - Pi: `parity_asks::a_pi_started_under_ask_asks_before_an_edit`; `tests/pi_extension.test.js`
  - Codex: `hosted::codex_tests::a_command_and_a_file_change_are_permission_cards_answered_as_codex_takes_them`; `hosted::codex_tests::each_mode_opens_the_conversation_with_codexs_approval_policy_and_sandbox`
- **"Always allow" on a card**
  - Claude: `asks::allow_always_carries_the_suggestion_chosen`
  - Pi: `hosted::pi_tests::always_on_its_card_lets_the_same_call_through_for_the_session`
  - Codex: `hosted::codex_tests::a_commands_card_offers_what_codex_lists_and_sends_the_one_picked`
- **Permission modes at + New**
  - Claude: `parity_asks::each_mode_new_offers_claude_starts_it_with_that_mode`
  - Pi: `parity_asks::each_mode_new_offers_pi_starts_it_with_that_mode`; `hosted_agents::pi_starts_hosted_with_its_gate_as_chosen_and_takes_its_first_message`
  - Codex: `parity_asks::each_mode_new_offers_codex_starts_it_with_that_mode`; `hosted::codex_tests::it_sets_up_then_opens_the_conversation_with_the_permissions_chosen`; `hosted::codex_tests::each_mode_opens_the_conversation_with_codexs_approval_policy_and_sandbox`
- **Skip all kept when the session wakes**
  - Claude: `parity_asks::skip_all_lasts_when_a_hosted_claude_wakes`
  - Pi: `pi_commands::skip_all_lasts_when_a_hosted_pi_wakes`
  - Codex: `codex_gate::the_mode_picked_for_a_hosted_codex_lasts_when_it_wakes_and_when_cue_restarts`
- **Questions: single choice**
  - Claude: `asks::a_question_answered_in_cue_gives_the_hook_its_answers`
  - Pi: `parity_asks::a_hosted_pis_question_of_one_choice_is_answered`; `hosted::pi_tests::cues_own_gate_asks_through_a_dialog_and_gets_the_decision_back`
  - Codex: `hosted::codex_tests::a_question_is_a_card_of_one_choice_answered_under_its_id`
- **Questions: multiple choice**
  - Claude: `parity_asks::a_claude_question_can_be_pick_any_and_every_pick_reaches_it`
  - Pi: `parity_asks::a_hosted_pis_question_can_be_pick_any_and_every_pick_reaches_it`; `tests/pi_extension.test.js`
  - Codex: Codex's questions (request_user_input) have no multiple choice: one answer each
- **Ask me before (push, release, delete), hosted**
  - Claude: `parity_asks::ask_me_before_holds_a_hosted_claudes_push`
  - Pi: `parity_asks::ask_me_before_holds_a_hosted_pis_push`
  - Codex: `hosted::codex_cue_tests::the_conversation_opens_with_cues_guard_trusted_so_ask_me_before_holds`; `hosted::codex_hooks::tests::only_cues_own_guard_from_your_hooks_file_is_trusted_and_only_when_it_isnt_yet`
- **Ask me before, terminal session**
  - Claude: `ask_before::each_ticked_step_waits_on_your_yes_and_only_on_a_desk`
  - Pi: `parity_asks::ask_me_before_holds_a_terminal_pis_push`; `tests/pi_extension.test.js`
  - Codex: `parity_asks::ask_me_before_holds_a_terminal_codexs_push`
- **Commands you allowed are answered at once**
  - Claude: `parity_asks::a_hosted_claude_starts_where_claude_code_reads_the_commands_you_allowed`; `machine_trust::a_session_on_a_machine_starts_with_the_commands_you_allowed_here_without_private_paths`
  - Pi: `parity_asks::a_hosted_pis_command_your_allowed_commands_name_runs_without_a_card`
  - Codex: `codex_gate::a_hosted_codexs_command_your_allowed_commands_name_runs_without_a_card`
- **Edits outside its copy are guarded**
  - Claude: `desk_copy_guard::a_holder_is_stopped_from_leaving_its_copy_and_works_in_it_freely`
  - Pi: `pi_gate::a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says`; `parity_asks::a_hosted_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says`
  - Codex: `codex_gate::a_codex_holders_patch_stays_in_its_copy`
- **Tests guard**
  - Claude: `desk_tests_guard::a_holders_test_runs_go_as_its_desks_tests_setting_says`
  - Pi: `pi_gate::a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says`; `parity_asks::a_hosted_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says`
  - Codex: `parity_asks::a_codex_holders_test_runs_go_as_its_desks_tests_setting_says`

### Session life

- **+ New with a Model menu**
  - Claude: `parity_sessions::a_claude_started_by_new_runs_on_the_model_picked`; `parity-sessions.spec.mjs` "+ New's Model row for Claude lists Claude Code's models and passes the model you pick"
  - Pi: `pi_model::the_model_you_pick_reaches_pi_as_given_a_claude_one_included`; `new-session.spec.mjs` "+ New's Model row for Pi lists Pi's models, starts on Pi's own default, and passes the model you pick"
  - Codex: `codex_session_actions::a_codex_started_by_new_runs_on_the_model_picked_under_the_name_given`; `new-session.spec.mjs` "+ New's Model row for Codex lists Codex's models, starts on Codex's default, and passes the model you pick"
- **The name typed at + New reaches the agent**
  - Claude: `hosted_agents::its_name_is_on_claudes_command_line_when_it_starts_and_when_it_starts_again`
  - Pi: `pi_model::a_pi_with_no_model_picked_and_no_default_in_pis_settings_starts_on_chatgpt_under_the_name_you_gave`
  - Codex: `codex_session_actions::naming_a_codex_at_new_tells_it_as_a_rename_does`
- **Model switch mid-session (/model)**
  - Claude: `parity_sessions::a_claudes_model_changes_mid_session_by_its_own_model_command`
  - Pi: `pi_commands::model_switches_by_pis_own_request_and_the_menu_offers_only_what_works`
  - Codex: `hosted_agents::hosted_codex_models_are_picked_and_changed_without_sending_a_prompt`
- **Rename, kept by the agent too**
  - Claude: `hosted_agents::renaming_it_sends_claude_its_rename_and_the_turn_that_reports_it_isnt_shown`
  - Pi: `pi_names::name_typed_to_a_hosted_pi_in_cue_renames_it_and_never_reaches_its_model`
  - Codex: `codex_commands::rename_names_codexs_conversation_by_its_own_request`
- **Park, resume, restart**
  - Claude: `parking::park_stops_its_agent_and_keeps_it_under_parked`; `parking::resumed_from_parked_it_is_back_at_its_prompt_as_it_was`; `hosted::a_parked_hosted_session_resumes_hosted`
  - Pi: `parity_sessions::a_pi_parks_resumes_and_restarts_on_its_conversation`
  - Codex: `parity_sessions::a_codex_parks_resumes_and_restarts_on_its_thread`
- **Fork**
  - Claude: `launching::a_fork_starts_hosted_as_a_named_copy_of_its_session`
  - Pi: `pi_session_actions::a_pi_forks_as_pis_own_fork_on_the_model_it_ran_on`
  - Codex: `codex_commands::a_new_codex_and_a_fork_of_it_get_their_names_from_new`
- **Move to terminal**
  - Claude: `hosted::move_to_terminal_closes_it_and_resumes_it_in_a_tab_as_a_terminal_session`
  - Pi: `hosted_agents::move_to_terminal_resumes_a_hosted_pi_with_pi_not_claude_code`
  - Codex: `parity_sessions::move_to_terminal_resumes_a_hosted_codex_with_codex`
- **Move into Cue (terminal to hosted)**
  - Claude: `hosted::move_to_cue_resumes_a_terminal_session_hosted`
  - Pi: `pi_session_actions::a_terminal_pi_moves_into_cue_on_the_same_conversation`
  - Codex: `codex_session_actions::a_terminal_codex_moves_into_cue_on_the_same_thread`
- **Search old sessions and resume from search**
  - Claude: `parity_sessions::an_older_claude_conversation_is_found_by_its_name_and_resumed_hosted`; `hosted::an_old_terminal_session_resumes_hosted_with_its_conversation`
  - Pi: `pi_session_actions::an_older_pi_conversation_is_found_by_its_name_and_resumed_hosted`
  - Codex: `codex_session_actions::an_older_codex_thread_is_found_by_its_name_in_codexs_list_and_resumed_hosted`
- **Delete, with its conversation file**
  - Claude: `parity_sessions::deleting_a_claude_session_removes_its_conversation_file`
  - Pi: `pi_conversation::deleting_a_pi_session_removes_its_conversation_file`
  - Codex: `codex_conversation::deleting_a_codex_session_removes_its_rollout`
- **Compact, with the Compacting line**
  - Claude: `hosted::compacting_shows_as_such_and_what_you_send_meanwhile_goes_when_it_is_done`
  - Pi: `pi_commands::compact_asks_pi_itself_and_its_compacting_line_follows_what_pi_says`
  - Codex: `codex_commands::compact_asks_codex_itself_and_is_never_sent_as_a_message`
- **Compact's keep note**
  - Claude: `parity_sessions::a_claudes_compact_keeps_what_its_note_says`
  - Pi: `pi_commands::compact_asks_pi_itself_and_its_compacting_line_follows_what_pi_says`
  - Codex: Codex's compact (thread/compact/start) takes no instructions
- **Messages sent while compacting**
  - Claude: `hosted::compacting_shows_as_such_and_what_you_send_meanwhile_goes_when_it_is_done`; `typing::a_reply_to_a_card_whose_session_is_compacting_is_kept_not_typed_mid_compaction`
  - Pi: `parity_sessions::what_you_send_a_compacting_pi_goes_when_it_is_done`
  - Codex: `hosted::codex_cue_tests::a_message_while_codex_compacts_is_no_steer_and_goes_as_a_turn_once_it_ends`
- **Context and cache warnings (Compact now, Fresh session)**
  - Claude: `insights::a_cache_running_out_posts_no_notification`; `desk_context::cue_compacts_a_session_holding_an_item_in_place_as_its_cache_runs_out_and_its_desk_says_so`
  - Pi: `parity_sessions::a_pi_over_the_desks_mark_shows_its_size_and_is_compacted_by_pi`; `logs::steps::tests::pi_edits::a_pis_size_and_cache_reach_the_desk_and_its_hand_off_is_seen_written_and_answered`
  - Codex: `parity_sessions::a_codex_over_the_desks_mark_shows_its_size_and_is_compacted_by_codex`; `logs::steps::tests::codex::a_codex_call_that_read_its_cache_is_taken_as_cached_five_minutes`
- **Hand off, keeping the model**
  - Claude: `parity_sessions::a_claude_handed_off_goes_on_on_its_model`
  - Pi: `parity_sessions::a_pi_handed_off_goes_on_on_its_model`
  - Codex: `desk_codex::a_codex_handed_off_goes_on_on_its_model`
- **Board usage and limits**
  - Claude: `hosted::translate_tests::a_rate_limit_event_reports_the_plans_usage_as_the_status_line_would`; `relaunch::the_plans_usage_is_back_after_a_relaunch_and_a_window_that_reset_meanwhile_is_not`
  - Pi: `tests/pi_extension.test.js`; `usage.spec.mjs` "a Pi on ChatGPT's plan limits show as ChatGPT (#1682)"
  - Codex: `logs::codex_usage::tests::reader_uses_event_time_caches_and_expires_windows`
- **One-shot questions (titles, summaries)**
  - Claude: `btw::tests::a_claude_side_question_asks_a_fork_that_saves_nothing_and_comes_back_answered`
  - Pi: `btw::tests::a_pi_side_question_asks_a_copy_and_leaves_the_session_s_file_as_it_was`
  - Codex: `btw::codex::tests::a_side_question_goes_to_an_ephemeral_fork_and_comes_back_answered`
- **A session Cue started is seen as Cue's**
  - Claude: `hosted::session_tests::it_starts_headless_marked_hosted_outside_any_tmux_and_sets_up_first`
  - Pi: `hosted_agents::pi_starts_hosted_with_its_gate_as_chosen_and_takes_its_first_message`; `tests/pi_extension.test.js`
  - Codex: `hosted_agents::codex_starts_hosted_under_the_id_it_picks_and_resumes_by_it`
- **Cold and too-big sessions; Close cold sessions**
  - Claude: `close_cold::a_cold_session_closes_after_three_days_or_one_at_the_desks_cold_mark`; `desk_context::a_big_cold_session_is_marked_for_no_new_work`
  - Pi: `parity_sessions::a_cold_pi_closes_by_itself`; `parity_sessions::a_big_cold_pi_is_marked_for_no_new_work`
  - Codex: `parity_sessions::a_cold_codex_closes_by_itself`; `parity_sessions::a_big_cold_codex_is_marked_for_no_new_work`

### Desk, loops and crew

- **A Desk item routed to this agent**
  - Claude: `desk_land::a_routed_item_gets_its_own_copy_from_the_main_line_and_its_holder_is_told_to_work_there`
  - Pi: `desk_pi::a_claude_lead_hands_an_item_to_a_new_pi_that_starts_with_cues_lines_and_the_skills`
  - Codex: `desk_codex::a_claude_lead_hands_an_item_to_a_new_codex_on_a_codex_model`
- **The brief and Cue's reply lines reach the holder**
  - Claude: `desk_filed_from::an_item_filed_from_your_message_keeps_your_words_and_picture_and_its_brief_sends_them`
  - Pi: `parity_desk::a_pi_holder_gets_its_items_brief_and_cues_lines`; `desk_pi::a_claude_lead_hands_an_item_to_a_new_pi_that_starts_with_cues_lines_and_the_skills`
  - Codex: `parity_desk::a_codex_holder_gets_its_items_brief_and_cues_lines`
- **Item steps and progress**
  - Claude: `desk_check_line::done_with_three_plain_steps_keeps_them_and_sends_nothing_back`
  - Pi: `parity_desk::a_pi_holders_check_steps_are_kept_on_its_item`
  - Codex: `parity_desk::a_codex_holders_check_steps_are_kept_on_its_item`
- **Landing commits only the holder's own lines**
  - Claude: `desk_land::done_lands_everything_in_the_copy_as_one_commit_and_removes_the_copy`
  - Pi: `parity_desk::a_pi_holders_done_lands_its_own_work_as_one_commit`; `pi_gate::a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says`; `logs::steps::tests::pi_edits::a_pis_edits_and_writes_are_named_in_its_folder`
  - Codex: `parity_desk::a_codex_holders_done_lands_its_own_work_as_one_commit`; `codex_gate::a_codex_holders_patch_stays_in_its_copy`; `logs::steps::tests::codex_edits::every_file_a_codex_patch_or_command_changes_is_named_in_its_folder`
- **Other sessions' edits are seen (theirs)**
  - Claude: `desk_theirs::another_sessions_python_heredoc_edit_leaves_its_file_out_of_the_commit`
  - Pi: `pi_conversation::a_terminal_pis_edit_stays_out_of_the_items_commit`
  - Codex: `desk_theirs::an_ended_codex_sessions_patch_stays_out_of_the_commit_and_in_the_file`
- **Held steps and deletes on a Desk item**
  - Claude: `desk_held::away_holds_deletes_and_pushes_and_runs_only_what_you_allow_in_order`
  - Pi: `parity_desk::a_pi_holders_delete_and_push_are_held_while_away`
  - Codex: `parity_desk::a_codex_holders_delete_and_push_are_held_while_away`; `hosted::codex_cue_tests::the_conversation_opens_with_cues_guard_trusted_so_ask_me_before_holds`
- **Desk lead: routes, rules, a fresh start**
  - Claude: `desk_lead::a_new_lead_starts_with_the_lead_skill_and_the_summary_and_gets_each_message`
  - Pi: `desk_pi::a_pi_lead_is_shown_as_pi_and_a_new_lead_for_its_desk_stays_pi`; `desk_pi::a_pi_lead_gets_its_full_rules_again_after_it_compacts`
  - Codex: `desk_codex::a_codex_lead_is_shown_as_codex_and_its_desk_stays_codex`; `desk_codex::a_codex_lead_is_told_its_new_sessions_are_codex_on_codexs_models`
- **Model pick for items**
  - Claude: `desk_model::the_model_is_the_items_then_the_desks_then_its_leads`
  - Pi: `pi_model::a_pi_desk_names_pis_models_and_never_hands_its_sessions_a_claude_default`
  - Codex: `desk_codex::a_claude_leads_route_to_a_codex_checks_its_model_against_codexs_own_list`
- **Allowed-commands note to a holder**
  - Claude: `machine_trust::a_desk_items_session_gets_its_projects_allowed_commands_where_the_folder_is_named_otherwise`
  - Pi: `parity_desk_more::a_hosted_pis_command_your_allowed_commands_name_runs_without_a_card`; `parity_desk_more::a_pi_holder_on_a_machine_has_its_lead_told_which_allowed_commands_stayed_here`
  - Codex: `codex_gate::a_hosted_codexs_command_your_allowed_commands_name_runs_without_a_card`; `parity_desk_more::a_codex_holder_on_a_machine_has_its_lead_told_which_allowed_commands_stayed_here`
- **Waking a cold holder; too big for new work**
  - Claude: `desk_block::a_cold_session_small_enough_to_wake_stays_listed`; `desk_context::a_big_cold_session_is_marked_for_no_new_work`
  - Pi: `parity_desk_more::a_cold_pi_holder_is_woken_for_new_work_unless_its_too_big`
  - Codex: `parity_desk_more::a_cold_codex_holder_is_woken_for_new_work_unless_its_too_big`
- **An idle holder with a hidden ask**
  - Claude: `desk_holders::an_item_needs_you_while_its_holder_asks`; `desk_land::a_queued_item_whose_holder_is_on_it_anyway_shows_its_question_and_its_ask`
  - Pi: `parity_desk::a_pi_holders_question_shows_on_its_item`
  - Codex: `parity_desk::a_codex_holders_command_ask_shows_on_its_item`
- **Loops run on it**
  - Claude: `loops::runs::start_begins_a_hosted_session_with_the_goal_and_green_on_round_one_stops_there`
  - Pi: `loops::loop_pi::a_loop_set_to_run_on_pi_starts_a_pi_that_asks_only_as_its_gate_says`
  - Codex: `loops::loop_codex::a_loop_set_to_run_on_codex_starts_a_codex_without_auto_mode`
- **A loop's teammates**
  - Claude: `loops::loops_more::a_loop_with_two_teammates_owning_separate_files_waits_for_both_before_its_check`
  - Pi: `loops::loop_mates::a_pi_loop_s_teammates_each_own_their_files_and_the_check_waits_for_all`
  - Codex: `loops::loop_mates::a_codex_loop_s_teammates_each_own_their_files_and_the_check_waits_for_all`
- **Make this a loop, from its chat**
  - Claude: `loops::loop_from_chat::a_draft_starts_a_loop_in_its_folder_after_its_setup_made_it`
  - Pi: `loops::loop_mates::make_this_a_loop_in_a_pi_or_codex_chat_takes_its_open_crew_members_as_teammates`
  - Codex: `loops::loop_mates::make_this_a_loop_in_a_pi_or_codex_chat_takes_its_open_crew_members_as_teammates`
- **A loop's spend limit**
  - Claude: `loops::loops_more::the_spend_budget_stops_it_and_raising_it_carries_on`
  - Pi: `parity_desk_more::a_loop_on_pi_stops_past_its_spend`; `hosted::pi_tests::a_turns_end_says_its_last_words_and_what_it_cost_so_far`
  - Codex: Codex reports no cost; Cue would have to make up a price from its tokens. Its loop stops on rounds and time and shows tokens.
- **Crew members (CREW:, CREW TO:, CREW STOP:)**
  - Claude: `team::a_named_agent_is_a_teammate_from_its_agent_call_its_row_titled_by_its_name_and_keyed_by_its_agent_id_once_started`
  - Pi: `crew_lines::a_pi_lead_starts_hears_from_and_stops_a_crew_member`
  - Codex: `crew_lines::a_codex_lead_starts_hears_from_and_stops_a_crew_member`

### MCP and other machines

- **MCP servers listed with their state**
  - Claude: `hosted_agents::mcp_in_a_hosted_session_asks_its_claude_code_directly_and_a_paused_one_says_so`; `ipc::mcp_live::tests::claude_codes_status_reads_as_rows_with_tool_names_and_only_web_servers_signed_out_of`
  - Pi: `pi_mcp::a_hosted_pis_servers_are_asked_of_its_extension_and_switched_from_cues_list`; `pi_mcp::a_terminal_pis_servers_are_read_from_its_file_and_switched_down_its_connection`; `tests/pi_mcp.test.js`
  - Codex: `parity_machines::a_hosted_codexs_servers_are_listed_with_their_state_from_its_app_server`; `ipc::mcp_codex::tests::codexs_server_states_read_as_claude_codes_with_their_tools`
- **MCP servers on, off and reconnect**
  - Claude: `hosted_agents::mcp_in_a_hosted_session_asks_its_claude_code_directly_and_a_paused_one_says_so`; `hosted_agents::a_switch_on_another_machine_answers_with_its_new_state_or_says_why_not_and_each_step_is_logged`
  - Pi: `pi_mcp::a_hosted_pis_servers_are_asked_of_its_extension_and_switched_from_cues_list`; `tests/pi_mcp.test.js`
  - Codex: `parity_machines::a_hosted_codexs_server_is_switched_off_and_on_for_its_conversation_only_and_reconnected`
- **MCP server sign-in**
  - Claude: `ipc::mcp_live::tests::each_action_is_claude_codes_own_request_and_nothing_else_is_one`; `ipc::mcp_live::tests::the_address_is_asked_for_only_on_another_machine_when_claude_code_waits_on_its_own_page`
  - Pi: `pi_mcp::a_pis_server_is_signed_in_to_through_its_extension_and_the_link_comes_back_to_cues_list`; `tests/pi_mcp.test.js`
  - Codex: `parity_machines::a_hosted_codex_signs_in_to_a_server_with_its_own_link_and_on_a_machine_says_what_to_run_there`
- **claude.ai connectors**
  - Claude: `hosted_agents::a_session_on_another_machine_lists_every_server_its_own_claude_code_has_and_nothing_of_this_macs`
  - Pi: claude.ai connectors come through Claude's account, which Pi doesn't sign in to
  - Codex: claude.ai connectors come through Claude's account, which Codex doesn't sign in to
- **Hosted on another machine: chat history**
  - Claude: `parity_machines::a_hosted_claudes_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy`
  - Pi: `parity_machines::a_hosted_pis_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy`
  - Codex: `parity_machines::a_hosted_codexs_rollout_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy`
- **Hosted on another machine: gate and asks**
  - Claude: `machine_trust::an_untrusted_folder_on_a_machine_is_asked_once_and_trust_marks_it_trusted_there`; `parity_machines3::a_hosted_claudes_turn_on_a_machine_that_ends_with_cues_trust_card_open_waits_on_you`; `machines::hooks::tests::a_hosted_agents_events_stay_on_the_machine`
  - Pi: `parity_machines::a_hosted_pi_on_a_machine_asks_through_its_cue_host_and_is_answered_there`
  - Codex: `parity_machines::a_hosted_codex_on_a_machine_asks_through_its_cue_host_and_is_answered_there`
- **Hosted on another machine: activity, rename, "/" refresh**
  - Claude: `parity_machines3::a_hosted_claude_on_a_machine_works_is_renamed_by_a_message_and_its_menu_is_read_there`
  - Pi: `parity_pi_remote::a_hosted_pi_on_a_machine_is_renamed_and_its_menu_asked_as_its_own_requests_and_says_what_its_doing`; `parity_pi_remote::a_hosted_pi_that_doesnt_take_the_name_says_so_in_its_chat`; `parity_pi_remote::a_pi_on_this_mac_with_no_connection_is_told_nothing_the_machine_way`; `hosted::pi_tests::a_rename_and_the_slash_menu_are_pis_own_rpc_requests_answered_by_its_response`; `hosted::pi_tests::a_log_of_a_pi_started_again_counts_the_later_runs_lines_too`
  - Codex: `parity_machines3::a_hosted_codex_on_a_machine_works_is_renamed_by_its_own_request_and_has_its_fixed_menu`
- **Terminal session on another machine is seen**
  - Claude: `machine_stream::events_from_a_machine_reach_cue_placed_on_that_machine_reading_a_copy_of_its_log`
  - Pi: `machines::hooks::tests_pi::a_terminal_pis_event_reaches_cue_through_the_machines_hook_as_on_this_mac`
  - Codex: `parity_machines3::a_terminal_codexs_event_on_a_machine_reaches_cue_placed_on_that_machine`
- **Terminal session on another machine: replies, rename, stop**
  - Claude: `parity_machines2::a_terminal_claude_on_a_machine_is_replied_to_renamed_and_stopped_in_its_tmux_pane_there`; `uploads::a_message_with_an_image_to_a_machines_session_types_the_path_there_escaped`
  - Pi: `parity_pi_remote::a_terminal_pi_on_a_machine_gets_replies_and_stop_in_its_tmux_pane_and_a_rename_as_slash_name`
  - Codex: `parity_machines2::a_terminal_codex_on_a_machine_is_replied_to_renamed_and_stopped_in_its_tmux_pane_there`
- **Install the agent on a machine**
  - Claude: `machines::install::tests::claude_code_is_installed_with_its_own_installer_there_and_a_folder_off_the_path_is_said`; `parity-machines.spec.mjs` "Install Claude Code on a machine: the button, without npm there, and the machine checked again"
  - Pi: `machines::install::tests::pi_is_installed_with_npm_there_and_found_on_the_path_after`; `machine-install.spec.mjs` "Install Pi on a machine: the button, its progress, the result, and the machine checked again"
  - Codex: `machines::install::tests::codex_is_installed_with_npm_there_and_found_on_the_path_after`; `parity-machines.spec.mjs` "Install Codex on a machine: the button with npm there, its progress, the result, and the machine checked again"
- **A machine's log read back once**
  - Claude: `hosted::claude_tests::cues_own_lines_read_back_from_a_machine_count_once`
  - Pi: `hosted::pi_tests::cues_own_lines_read_back_from_a_machine_count_once`
  - Codex: `hosted::codex_cue_tests::cues_own_lines_read_back_from_a_machine_count_once_so_compact_still_goes`

### Live run on this Mac

- **Real agent: send and reply**
  - Claude: live: send
  - Pi: live: send
  - Codex: live: send
- **Real agent: a command under Ask shows a card, Allow runs it**
  - Claude: live: ask
  - Pi: live: ask
  - Codex: live: ask
- **Real agent: Deny holds the command**
  - Claude: live: deny
  - Pi: live: deny
  - Codex: live: deny
- **Real agent: DECIDED: and INBOX: lines reach Cue**
  - Claude: live: reply-lines
  - Pi: live: reply-lines
  - Codex: live: reply-lines
- **Real agent: its own question tool asks in Cue, the answer gets back**
  - Claude: live: question
  - Pi: live: question
  - Codex: Codex 0.178 offers its question tool (request_user_input) only in Plan mode; in Default mode, the one Cue runs it in, it's an unfinished feature that's off (`codex features list`: default_mode_request_user_input, under development, false)
- **Real agent: a rename in Cue reaches the agent itself**
  - Claude: live: rename
  - Pi: live: rename
  - Codex: live: rename
- **Real agent: Compact is its own compaction, "/compact" never sent**
  - Claude: live: compact
  - Pi: live: compact
  - Codex: live: compact
- **Real agent: Codex's per-conversation MCP switch, by reopening the conversation, its config file untouched**
  - Claude: Claude Code switches a server for one conversation in the running session, with no restart, so this reopening step doesn't apply; its switch is checked under "MCP servers on, off and reconnect"
  - Pi: Pi (Cue's extension) switches a server for one conversation in the running session, with no restart, so this reopening step doesn't apply; its switch is checked under "MCP servers on, off and reconnect"
  - Codex: live: mcp-switch
- **Real agent: a delete held for your yes**
  - Claude: live: held-delete
  - Pi: live: held-delete
  - Codex: live: held-delete
- **Real agent: a push held for your yes**
  - Claude: live: held-push
  - Pi: live: held-push
  - Codex: live: held-push
