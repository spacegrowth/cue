// Permission cards, questions and Ask me before. See checks.mjs for the kinds of check.
import { cant, feature, node, rust } from "./checks.mjs";

const t = (p) => rust(`testing::tests::${p}`);
const PI_EXT = node("tests/pi_extension.test.js");

export default {
  group: "Permissions and asks",
  features: [
    feature("Permission card for a command: Allow and Deny", {
      claude: [t("asks::allow_reaches_the_hook_and_the_card_goes_to_history"), t("asks::deny_with_a_reason_reaches_the_hook_with_it"), t("hosted::a_permission_is_a_card_whose_answer_goes_back_to_the_session")],
      pi: [t("hosted_agents::a_hosted_pis_gate_asks_on_a_card_and_gets_the_answer"), rust("hosted::pi_tests::cues_own_gate_asks_through_a_dialog_and_gets_the_decision_back")],
      codex: [rust("hosted::codex_tests::a_command_and_a_file_change_are_permission_cards_answered_as_codex_takes_them"), t("asks_edges::a_codex_ask_is_answered_the_same_way")],
    }),
    feature("Edits ask first under Ask", {
      claude: t("parity_asks::a_claude_started_under_ask_asks_before_an_edit"),
      pi: [t("parity_asks::a_pi_started_under_ask_asks_before_an_edit"), PI_EXT],
      codex: [rust("hosted::codex_tests::a_command_and_a_file_change_are_permission_cards_answered_as_codex_takes_them"), rust("hosted::codex_tests::each_mode_opens_the_conversation_with_codexs_approval_policy_and_sandbox")],
    }),
    feature('"Always allow" on a card', {
      claude: t("asks::allow_always_carries_the_suggestion_chosen"),
      pi: rust("hosted::pi_tests::always_on_its_card_lets_the_same_call_through_for_the_session"),
      codex: rust("hosted::codex_tests::a_commands_card_offers_what_codex_lists_and_sends_the_one_picked"),
    }),
    feature("Permission modes at + New", {
      claude: t("parity_asks::each_mode_new_offers_claude_starts_it_with_that_mode"),
      pi: [t("parity_asks::each_mode_new_offers_pi_starts_it_with_that_mode"), t("hosted_agents::pi_starts_hosted_with_its_gate_as_chosen_and_takes_its_first_message")],
      codex: [t("parity_asks::each_mode_new_offers_codex_starts_it_with_that_mode"), rust("hosted::codex_tests::it_sets_up_then_opens_the_conversation_with_the_permissions_chosen"), rust("hosted::codex_tests::each_mode_opens_the_conversation_with_codexs_approval_policy_and_sandbox")],
    }),
    feature("Skip all kept when the session wakes", {
      claude: t("parity_asks::skip_all_lasts_when_a_hosted_claude_wakes"),
      pi: t("pi_commands::skip_all_lasts_when_a_hosted_pi_wakes"),
      codex: t("codex_gate::the_mode_picked_for_a_hosted_codex_lasts_when_it_wakes_and_when_cue_restarts"),
    }),
    feature("Questions: single choice", {
      claude: t("asks::a_question_answered_in_cue_gives_the_hook_its_answers"),
      pi: [t("parity_asks::a_hosted_pis_question_of_one_choice_is_answered"), rust("hosted::pi_tests::cues_own_gate_asks_through_a_dialog_and_gets_the_decision_back")],
      codex: rust("hosted::codex_tests::a_question_is_a_card_of_one_choice_answered_under_its_id"),
    }),
    feature("Questions: multiple choice", {
      claude: t("parity_asks::a_claude_question_can_be_pick_any_and_every_pick_reaches_it"),
      pi: [t("parity_asks::a_hosted_pis_question_can_be_pick_any_and_every_pick_reaches_it"), PI_EXT],
      codex: cant("Codex's questions (request_user_input) have no multiple choice: one answer each"),
    }),
    feature("Ask me before (push, release, delete), hosted", {
      claude: t("parity_asks::ask_me_before_holds_a_hosted_claudes_push"),
      pi: t("parity_asks::ask_me_before_holds_a_hosted_pis_push"),
      codex: [rust("hosted::codex_cue_tests::the_conversation_opens_with_cues_guard_trusted_so_ask_me_before_holds"), rust("hosted::codex_hooks::tests::only_cues_own_guard_from_your_hooks_file_is_trusted_and_only_when_it_isnt_yet")],
    }),
    feature("Ask me before, terminal session", {
      claude: t("ask_before::each_ticked_step_waits_on_your_yes_and_only_on_a_desk"),
      pi: [t("parity_asks::ask_me_before_holds_a_terminal_pis_push"), PI_EXT],
      codex: t("parity_asks::ask_me_before_holds_a_terminal_codexs_push"),
    }),
    feature("Commands you allowed are answered at once", {
      // Claude Code runs them itself; Cue passes nothing, so: it starts where it reads them, and on a machine with them.
      claude: [t("parity_asks::a_hosted_claude_starts_where_claude_code_reads_the_commands_you_allowed"), t("machine_trust::a_session_on_a_machine_starts_with_the_commands_you_allowed_here_without_private_paths")],
      pi: t("parity_asks::a_hosted_pis_command_your_allowed_commands_name_runs_without_a_card"),
      codex: t("codex_gate::a_hosted_codexs_command_your_allowed_commands_name_runs_without_a_card"),
    }),
    feature("Edits outside its copy are guarded", {
      claude: t("desk_copy_guard::a_holder_is_stopped_from_leaving_its_copy_and_works_in_it_freely"),
      pi: [t("pi_gate::a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says"), t("parity_asks::a_hosted_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says")],
      codex: t("codex_gate::a_codex_holders_patch_stays_in_its_copy"),
    }),
    feature("Tests guard", {
      claude: t("desk_tests_guard::a_holders_test_runs_go_as_its_desks_tests_setting_says"),
      pi: [t("pi_gate::a_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says"), t("parity_asks::a_hosted_pi_holder_stays_in_its_copy_and_tests_as_its_desk_says")],
      codex: t("parity_asks::a_codex_holders_test_runs_go_as_its_desks_tests_setting_says"),
    }),
  ],
};
