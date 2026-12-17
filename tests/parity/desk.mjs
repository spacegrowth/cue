// The Desk, loops and crew. See checks.mjs for the kinds of check.
import { cant, feature, rust, todo } from "./checks.mjs";

const t = (p) => rust(`testing::tests::${p}`);

export default {
  group: "Desk, loops and crew",
  features: [
    feature("A Desk item routed to this agent", {
      claude: t("desk_land::a_routed_item_gets_its_own_copy_from_the_main_line_and_its_holder_is_told_to_work_there"),
      pi: t("desk_pi::a_claude_lead_hands_an_item_to_a_new_pi_that_starts_with_cues_lines_and_the_skills"),
      codex: t("desk_codex::a_claude_lead_hands_an_item_to_a_new_codex_on_a_codex_model"),
    }),
    feature("The brief and Cue's reply lines reach the holder", {
      claude: t("desk_filed_from::an_item_filed_from_your_message_keeps_your_words_and_picture_and_its_brief_sends_them"),
      pi: [t("parity_desk::a_pi_holder_gets_its_items_brief_and_cues_lines"), t("desk_pi::a_claude_lead_hands_an_item_to_a_new_pi_that_starts_with_cues_lines_and_the_skills")],
      codex: t("parity_desk::a_codex_holder_gets_its_items_brief_and_cues_lines"),
    }),
    feature("Item steps and progress", {
      claude: t("desk_check_line::done_with_three_plain_steps_keeps_them_and_sends_nothing_back"),
      pi: t("parity_desk::a_pi_holders_check_steps_are_kept_on_its_item"),
      codex: t("parity_desk::a_codex_holders_check_steps_are_kept_on_its_item"),
    }),
    feature("Landing commits only the holder's own lines", {
      claude: t("desk_land::done_lands_everything_in_the_copy_as_one_commit_and_removes_the_copy"),
      pi: [t("parity_desk::a_pi_holders_done_lands_its_own_work_as_one_commit"), t("pi_gate::a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says"), rust("logs::steps::tests::pi_edits::a_pis_edits_and_writes_are_named_in_its_folder")],
      codex: [t("parity_desk::a_codex_holders_done_lands_its_own_work_as_one_commit"), t("codex_gate::a_codex_holders_patch_stays_in_its_copy"), rust("logs::steps::tests::codex_edits::every_file_a_codex_patch_or_command_changes_is_named_in_its_folder")],
    }),
    feature("Other sessions' edits are seen (theirs)", {
      claude: t("desk_theirs::another_sessions_python_heredoc_edit_leaves_its_file_out_of_the_commit"),
      pi: t("pi_conversation::a_terminal_pis_edit_stays_out_of_the_items_commit"),
      codex: t("desk_theirs::an_ended_codex_sessions_patch_stays_out_of_the_commit_and_in_the_file"),
    }),
    feature("Held steps and deletes on a Desk item", {
      claude: t("desk_held::away_holds_deletes_and_pushes_and_runs_only_what_you_allow_in_order"),
      pi: t("parity_desk::a_pi_holders_delete_and_push_are_held_while_away"),
      codex: [t("parity_desk::a_codex_holders_delete_and_push_are_held_while_away"), rust("hosted::codex_cue_tests::the_conversation_opens_with_cues_guard_trusted_so_ask_me_before_holds")],
    }),
    feature("Desk lead: routes, rules, a fresh start", {
      claude: t("desk_lead::a_new_lead_starts_with_the_lead_skill_and_the_summary_and_gets_each_message"),
      pi: [t("desk_pi::a_pi_lead_is_shown_as_pi_and_a_new_lead_for_its_desk_stays_pi"), t("desk_pi::a_pi_lead_gets_its_full_rules_again_after_it_compacts")],
      codex: [t("desk_codex::a_codex_lead_is_shown_as_codex_and_its_desk_stays_codex"), t("desk_codex::a_codex_lead_is_told_its_new_sessions_are_codex_on_codexs_models")],
    }),
    feature("Model pick for items", {
      claude: t("desk_model::the_model_is_the_items_then_the_desks_then_its_leads"),
      pi: t("pi_model::a_pi_desk_names_pis_models_and_never_hands_its_sessions_a_claude_default"),
      codex: t("desk_codex::a_claude_leads_route_to_a_codex_checks_its_model_against_codexs_own_list"),
    }),
    feature("Allowed-commands note to a holder", {
      claude: t("machine_trust::a_desk_items_session_gets_its_projects_allowed_commands_where_the_folder_is_named_otherwise"),
      pi: [t("parity_desk_more::a_hosted_pis_command_your_allowed_commands_name_runs_without_a_card"), t("parity_desk_more::a_pi_holder_on_a_machine_has_its_lead_told_which_allowed_commands_stayed_here")],
      codex: [t("codex_gate::a_hosted_codexs_command_your_allowed_commands_name_runs_without_a_card"), t("parity_desk_more::a_codex_holder_on_a_machine_has_its_lead_told_which_allowed_commands_stayed_here")],
    }),
    feature("Waking a cold holder; too big for new work", {
      claude: [t("desk_block::a_cold_session_small_enough_to_wake_stays_listed"), t("desk_context::a_big_cold_session_is_marked_for_no_new_work")],
      pi: t("parity_desk_more::a_cold_pi_holder_is_woken_for_new_work_unless_its_too_big"),
      codex: t("parity_desk_more::a_cold_codex_holder_is_woken_for_new_work_unless_its_too_big"),
    }),
    feature("An idle holder with a hidden ask", {
      claude: [t("desk_holders::an_item_needs_you_while_its_holder_asks"), t("desk_land::a_queued_item_whose_holder_is_on_it_anyway_shows_its_question_and_its_ask")],
      pi: t("parity_desk::a_pi_holders_question_shows_on_its_item"),
      codex: t("parity_desk::a_codex_holders_command_ask_shows_on_its_item"),
    }),
    feature("Loops run on it", {
      claude: t("loops::runs::start_begins_a_hosted_session_with_the_goal_and_green_on_round_one_stops_there"),
      pi: t("loops::loop_pi::a_loop_set_to_run_on_pi_starts_a_pi_that_asks_only_as_its_gate_says"),
      codex: t("loops::loop_codex::a_loop_set_to_run_on_codex_starts_a_codex_without_auto_mode"),
    }),
    feature("A loop's teammates", {
      claude: t("loops::loops_more::a_loop_with_two_teammates_owning_separate_files_waits_for_both_before_its_check"),
      pi: rust("testing::tests::loops::loop_mates::a_pi_loop_s_teammates_each_own_their_files_and_the_check_waits_for_all"),
      codex: rust("testing::tests::loops::loop_mates::a_codex_loop_s_teammates_each_own_their_files_and_the_check_waits_for_all"),
    }),
    feature("Make this a loop, from its chat", {
      claude: t("loops::loop_from_chat::a_draft_starts_a_loop_in_its_folder_after_its_setup_made_it"),
      pi: t("loops::loop_mates::make_this_a_loop_in_a_pi_or_codex_chat_takes_its_open_crew_members_as_teammates"),
      codex: t("loops::loop_mates::make_this_a_loop_in_a_pi_or_codex_chat_takes_its_open_crew_members_as_teammates"),
    }),
    feature("A loop's spend limit", {
      claude: t("loops::loops_more::the_spend_budget_stops_it_and_raising_it_carries_on"),
      pi: [t("parity_desk_more::a_loop_on_pi_stops_past_its_spend"), rust("hosted::pi_tests::a_turns_end_says_its_last_words_and_what_it_cost_so_far")],
      codex: cant("Codex reports no cost; Cue would have to make up a price from its tokens. Its loop stops on rounds and time and shows tokens."),
    }),
    feature("Crew members (CREW:, CREW TO:, CREW STOP:)", {
      claude: t("team::a_named_agent_is_a_teammate_from_its_agent_call_its_row_titled_by_its_name_and_keyed_by_its_agent_id_once_started"),
      pi: t("crew_lines::a_pi_lead_starts_hears_from_and_stops_a_crew_member"),
      codex: t("crew_lines::a_codex_lead_starts_hears_from_and_stops_a_crew_member"),
    }),
  ],
};
