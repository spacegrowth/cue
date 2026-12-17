// A session's life: starting, naming, models, compacting, hand-off, search. See checks.mjs for the kinds of check.
import { feature, rust, spec, node, cant } from "./checks.mjs";

const T = "testing::tests::";
const P = `${T}parity_sessions::`;

export default {
  group: "Session life",
  features: [
    feature("+ New with a Model menu", {
      claude: [rust(`${P}a_claude_started_by_new_runs_on_the_model_picked`), spec("parity-sessions", "+ New's Model row for Claude lists Claude Code's models and passes the model you pick")],
      pi: [rust(`${T}pi_model::the_model_you_pick_reaches_pi_as_given_a_claude_one_included`), spec("new-session", "+ New's Model row for Pi lists Pi's models, starts on Pi's own default, and passes the model you pick")],
      codex: [rust(`${T}codex_session_actions::a_codex_started_by_new_runs_on_the_model_picked_under_the_name_given`), spec("new-session", "+ New's Model row for Codex lists Codex's models, starts on Codex's default, and passes the model you pick")],
    }),
    feature("The name typed at + New reaches the agent", {
      claude: rust(`${T}hosted_agents::its_name_is_on_claudes_command_line_when_it_starts_and_when_it_starts_again`),
      pi: rust(`${T}pi_model::a_pi_with_no_model_picked_and_no_default_in_pis_settings_starts_on_chatgpt_under_the_name_you_gave`),
      codex: rust(`${T}codex_session_actions::naming_a_codex_at_new_tells_it_as_a_rename_does`),
    }),
    feature("Model switch mid-session (/model)", {
      claude: rust(`${P}a_claudes_model_changes_mid_session_by_its_own_model_command`),
      pi: rust(`${T}pi_commands::model_switches_by_pis_own_request_and_the_menu_offers_only_what_works`),
      codex: rust(`${T}hosted_agents::hosted_codex_models_are_picked_and_changed_without_sending_a_prompt`),
    }),
    feature("Rename, kept by the agent too", {
      claude: rust(`${T}hosted_agents::renaming_it_sends_claude_its_rename_and_the_turn_that_reports_it_isnt_shown`),
      pi: rust(`${T}pi_names::name_typed_to_a_hosted_pi_in_cue_renames_it_and_never_reaches_its_model`),
      codex: rust(`${T}codex_commands::rename_names_codexs_conversation_by_its_own_request`),
    }),
    feature("Park, resume, restart", {
      claude: [rust(`${T}parking::park_stops_its_agent_and_keeps_it_under_parked`), rust(`${T}parking::resumed_from_parked_it_is_back_at_its_prompt_as_it_was`), rust(`${T}hosted::a_parked_hosted_session_resumes_hosted`)],
      pi: rust(`${P}a_pi_parks_resumes_and_restarts_on_its_conversation`),
      codex: rust(`${P}a_codex_parks_resumes_and_restarts_on_its_thread`),
    }),
    feature("Fork", {
      claude: rust(`${T}launching::a_fork_starts_hosted_as_a_named_copy_of_its_session`),
      pi: rust(`${T}pi_session_actions::a_pi_forks_as_pis_own_fork_on_the_model_it_ran_on`),
      codex: rust(`${T}codex_commands::a_new_codex_and_a_fork_of_it_get_their_names_from_new`),
    }),
    feature("Move to terminal", {
      claude: rust(`${T}hosted::move_to_terminal_closes_it_and_resumes_it_in_a_tab_as_a_terminal_session`),
      pi: rust(`${T}hosted_agents::move_to_terminal_resumes_a_hosted_pi_with_pi_not_claude_code`),
      codex: rust(`${P}move_to_terminal_resumes_a_hosted_codex_with_codex`),
    }),
    feature("Move into Cue (terminal to hosted)", {
      claude: rust(`${T}hosted::move_to_cue_resumes_a_terminal_session_hosted`),
      pi: rust(`${T}pi_session_actions::a_terminal_pi_moves_into_cue_on_the_same_conversation`),
      codex: rust(`${T}codex_session_actions::a_terminal_codex_moves_into_cue_on_the_same_thread`),
    }),
    feature("Search old sessions and resume from search", {
      claude: [rust(`${P}an_older_claude_conversation_is_found_by_its_name_and_resumed_hosted`), rust(`${T}hosted::an_old_terminal_session_resumes_hosted_with_its_conversation`)],
      pi: rust(`${T}pi_session_actions::an_older_pi_conversation_is_found_by_its_name_and_resumed_hosted`),
      codex: rust(`${T}codex_session_actions::an_older_codex_thread_is_found_by_its_name_in_codexs_list_and_resumed_hosted`),
    }),
    feature("Delete, with its conversation file", {
      claude: rust(`${P}deleting_a_claude_session_removes_its_conversation_file`),
      pi: rust(`${T}pi_conversation::deleting_a_pi_session_removes_its_conversation_file`),
      codex: rust(`${T}codex_conversation::deleting_a_codex_session_removes_its_rollout`),
    }),
    feature("Compact, with the Compacting line", {
      claude: rust(`${T}hosted::compacting_shows_as_such_and_what_you_send_meanwhile_goes_when_it_is_done`),
      pi: rust(`${T}pi_commands::compact_asks_pi_itself_and_its_compacting_line_follows_what_pi_says`),
      codex: rust(`${T}codex_commands::compact_asks_codex_itself_and_is_never_sent_as_a_message`),
    }),
    feature("Compact's keep note", {
      claude: rust(`${P}a_claudes_compact_keeps_what_its_note_says`),
      // Pi's RPC compact takes customInstructions: the same test checks the Desk's "/compact Keep: …" reaches it.
      pi: rust(`${T}pi_commands::compact_asks_pi_itself_and_its_compacting_line_follows_what_pi_says`),
      codex: cant("Codex's compact (thread/compact/start) takes no instructions"),
    }),
    feature("Messages sent while compacting", {
      claude: [rust(`${T}hosted::compacting_shows_as_such_and_what_you_send_meanwhile_goes_when_it_is_done`), rust(`${T}typing::a_reply_to_a_card_whose_session_is_compacting_is_kept_not_typed_mid_compaction`)],
      pi: rust(`${P}what_you_send_a_compacting_pi_goes_when_it_is_done`),
      codex: rust("hosted::codex_cue_tests::a_message_while_codex_compacts_is_no_steer_and_goes_as_a_turn_once_it_ends"),
    }),
    feature("Context and cache warnings (Compact now, Fresh session)", {
      claude: [rust(`${T}insights::a_cache_running_out_posts_no_notification`), rust(`${T}desk_context::cue_compacts_a_session_holding_an_item_in_place_as_its_cache_runs_out_and_its_desk_says_so`)],
      pi: [rust(`${P}a_pi_over_the_desks_mark_shows_its_size_and_is_compacted_by_pi`), rust("logs::steps::tests::pi_edits::a_pis_size_and_cache_reach_the_desk_and_its_hand_off_is_seen_written_and_answered")],
      codex: [rust(`${P}a_codex_over_the_desks_mark_shows_its_size_and_is_compacted_by_codex`), rust("logs::steps::tests::codex::a_codex_call_that_read_its_cache_is_taken_as_cached_five_minutes")],
    }),
    feature("Hand off, keeping the model", {
      claude: rust(`${P}a_claude_handed_off_goes_on_on_its_model`),
      pi: rust(`${P}a_pi_handed_off_goes_on_on_its_model`),
      codex: rust(`${T}desk_codex::a_codex_handed_off_goes_on_on_its_model`),
    }),
    feature("Board usage and limits", {
      claude: [rust("hosted::translate_tests::a_rate_limit_event_reports_the_plans_usage_as_the_status_line_would"), rust(`${T}relaunch::the_plans_usage_is_back_after_a_relaunch_and_a_window_that_reset_meanwhile_is_not`)],
      pi: [node("tests/pi_extension.test.js"), spec("usage", "a Pi on ChatGPT's plan limits show as ChatGPT (#1682)")],
      codex: rust("logs::codex_usage::tests::reader_uses_event_time_caches_and_expires_windows"),
    }),
    feature("One-shot questions (titles, summaries)", {
      claude: rust("btw::tests::a_claude_side_question_asks_a_fork_that_saves_nothing_and_comes_back_answered"),
      pi: rust("btw::tests::a_pi_side_question_asks_a_copy_and_leaves_the_session_s_file_as_it_was"),
      codex: rust("btw::codex::tests::a_side_question_goes_to_an_ephemeral_fork_and_comes_back_answered"),
    }),
    feature("A session Cue started is seen as Cue's", {
      claude: rust("hosted::session_tests::it_starts_headless_marked_hosted_outside_any_tmux_and_sets_up_first"),
      pi: [rust(`${T}hosted_agents::pi_starts_hosted_with_its_gate_as_chosen_and_takes_its_first_message`), node("tests/pi_extension.test.js")],
      codex: rust(`${T}hosted_agents::codex_starts_hosted_under_the_id_it_picks_and_resumes_by_it`),
    }),
    feature("Cold and too-big sessions; Close cold sessions", {
      claude: [rust(`${T}close_cold::a_cold_session_closes_after_three_days_or_one_at_the_desks_cold_mark`), rust(`${T}desk_context::a_big_cold_session_is_marked_for_no_new_work`)],
      pi: [rust(`${P}a_cold_pi_closes_by_itself`), rust(`${P}a_big_cold_pi_is_marked_for_no_new_work`)],
      codex: [rust(`${P}a_cold_codex_closes_by_itself`), rust(`${P}a_big_cold_codex_is_marked_for_no_new_work`)],
    }),
  ],
};
