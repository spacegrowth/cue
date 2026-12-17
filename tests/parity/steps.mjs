// Steps, edits, context and Insights. See checks.mjs for the kinds of check.
import { feature, rust } from "./checks.mjs";

const t = (p) => rust(`testing::tests::${p}`);
const p = (name) => t(`parity_steps::${name}`);

export default {
  group: "Steps, edits and Insights",
  features: [
    feature("Files it changed, read from its conversation", {
      claude: p("a_claude_transcripts_edits_and_writes_are_named_in_its_folder"),
      pi: rust("logs::steps::tests::pi_edits::a_pis_edits_and_writes_are_named_in_its_folder"),
      codex: rust("logs::steps::tests::codex_edits::every_file_a_codex_patch_or_command_changes_is_named_in_its_folder"),
    }),
    feature("A stopped turn is marked (interrupted card)", {
      claude: rust("hub::activity::tests::a_turn_cue_stopped_to_send_now_isnt_called_interrupted_and_one_you_stopped_is"),
      pi: [p("a_terminal_pi_stopped_by_esc_shows_as_interrupted"), t("parity_chat::stop_on_pi")],
      codex: [t("codex_conversation::a_terminal_codex_stopped_by_esc_shows_as_interrupted_until_your_next_message"), rust("logs::steps::tests::codex_edits::a_codex_interrupt_is_read_from_its_rollout")],
    }),
    feature("Context use in the chat header", {
      claude: rust("logs::steps::tests::reading::the_window_claude_code_reports_sets_the_context_share"),
      pi: rust("logs::steps::tests::pi_edits::a_pis_size_and_cache_reach_the_desk_and_its_hand_off_is_seen_written_and_answered"),
      codex: rust("logs::steps::tests::codex_edits::a_codexs_context_is_read_from_its_token_counts"),
    }),
    feature("Cost or tokens in the chat header", {
      claude: t("transcripts::a_sessions_cost_from_its_status_line_is_kept"),
      pi: p("a_pis_cost_is_read_from_its_log"),
      // Codex logs no cost: its tokens so far are shown in its place.
      codex: p("a_codexs_tokens_are_shown_in_place_of_a_cost"),
    }),
    feature("Insights tab", {
      claude: t("insights::a_turn_is_priced_by_kind_and_a_split_reply_counted_once"),
      pi: p("a_pis_turns_are_in_insights"),
      codex: p("a_codexs_turns_are_in_insights"),
    }),
    feature('Stuck and "wrote just now" checks', {
      claude: p("stuck_and_wrote_just_now_on_claude"),
      pi: p("stuck_and_wrote_just_now_on_pi"),
      codex: p("stuck_and_wrote_just_now_on_codex"),
    }),
  ],
};
