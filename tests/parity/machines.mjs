// MCP servers and other machines. See checks.mjs for the kinds of check.
import { cant, feature, node, rust, spec, todo } from "./checks.mjs";

const t = (p) => rust(`testing::tests::${p}`);
const PI_MCP = node("tests/pi_mcp.test.js");

export default {
  group: "MCP and other machines",
  features: [
    feature("MCP servers listed with their state", {
      claude: [t("hosted_agents::mcp_in_a_hosted_session_asks_its_claude_code_directly_and_a_paused_one_says_so"), rust("ipc::mcp_live::tests::claude_codes_status_reads_as_rows_with_tool_names_and_only_web_servers_signed_out_of")],
      pi: [t("pi_mcp::a_hosted_pis_servers_are_asked_of_its_extension_and_switched_from_cues_list"), t("pi_mcp::a_terminal_pis_servers_are_read_from_its_file_and_switched_down_its_connection"), PI_MCP],
      codex: [t("parity_machines::a_hosted_codexs_servers_are_listed_with_their_state_from_its_app_server"), rust("ipc::mcp_codex::tests::codexs_server_states_read_as_claude_codes_with_their_tools")],
    }),
    feature("MCP servers on, off and reconnect", {
      claude: [t("hosted_agents::mcp_in_a_hosted_session_asks_its_claude_code_directly_and_a_paused_one_says_so"), t("hosted_agents::a_switch_on_another_machine_answers_with_its_new_state_or_says_why_not_and_each_step_is_logged")],
      pi: [t("pi_mcp::a_hosted_pis_servers_are_asked_of_its_extension_and_switched_from_cues_list"), PI_MCP],
      codex: t("parity_machines::a_hosted_codexs_server_is_switched_off_and_on_for_its_conversation_only_and_reconnected"),
    }),
    feature("MCP server sign-in", {
      claude: [rust("ipc::mcp_live::tests::each_action_is_claude_codes_own_request_and_nothing_else_is_one"), rust("ipc::mcp_live::tests::the_address_is_asked_for_only_on_another_machine_when_claude_code_waits_on_its_own_page")],
      pi: [t("pi_mcp::a_pis_server_is_signed_in_to_through_its_extension_and_the_link_comes_back_to_cues_list"), PI_MCP],
      codex: t("parity_machines::a_hosted_codex_signs_in_to_a_server_with_its_own_link_and_on_a_machine_says_what_to_run_there"),
    }),
    feature("claude.ai connectors", {
      claude: t("hosted_agents::a_session_on_another_machine_lists_every_server_its_own_claude_code_has_and_nothing_of_this_macs"),
      pi: cant("claude.ai connectors come through Claude's account, which Pi doesn't sign in to"),
      codex: cant("claude.ai connectors come through Claude's account, which Codex doesn't sign in to"),
    }),
    feature("Hosted on another machine: chat history", {
      claude: t("parity_machines::a_hosted_claudes_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy"),
      pi: t("parity_machines::a_hosted_pis_conversation_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy"),
      codex: t("parity_machines::a_hosted_codexs_rollout_on_a_machine_is_copied_here_and_its_chat_read_from_the_copy"),
    }),
    feature("Hosted on another machine: gate and asks", {
      claude: [t("machine_trust::an_untrusted_folder_on_a_machine_is_asked_once_and_trust_marks_it_trusted_there"), t("parity_machines3::a_hosted_claudes_turn_on_a_machine_that_ends_with_cues_trust_card_open_waits_on_you"), rust("machines::hooks::tests::a_hosted_agents_events_stay_on_the_machine")],
      pi: t("parity_machines::a_hosted_pi_on_a_machine_asks_through_its_cue_host_and_is_answered_there"),
      codex: t("parity_machines::a_hosted_codex_on_a_machine_asks_through_its_cue_host_and_is_answered_there"),
    }),
    feature('Hosted on another machine: activity, rename, "/" refresh', {
      claude: rust("testing::tests::parity_machines3::a_hosted_claude_on_a_machine_works_is_renamed_by_a_message_and_its_menu_is_read_there"),
      pi: [t("parity_pi_remote::a_hosted_pi_on_a_machine_is_renamed_and_its_menu_asked_as_its_own_requests_and_says_what_its_doing"), t("parity_pi_remote::a_hosted_pi_that_doesnt_take_the_name_says_so_in_its_chat"), t("parity_pi_remote::a_pi_on_this_mac_with_no_connection_is_told_nothing_the_machine_way"), rust("hosted::pi_tests::a_rename_and_the_slash_menu_are_pis_own_rpc_requests_answered_by_its_response"), rust("hosted::pi_tests::a_log_of_a_pi_started_again_counts_the_later_runs_lines_too")],
      codex: rust("testing::tests::parity_machines3::a_hosted_codex_on_a_machine_works_is_renamed_by_its_own_request_and_has_its_fixed_menu"),
    }),
    feature("Terminal session on another machine is seen", {
      claude: t("machine_stream::events_from_a_machine_reach_cue_placed_on_that_machine_reading_a_copy_of_its_log"),
      pi: rust("machines::hooks::tests_pi::a_terminal_pis_event_reaches_cue_through_the_machines_hook_as_on_this_mac"),
      codex: rust("testing::tests::parity_machines3::a_terminal_codexs_event_on_a_machine_reaches_cue_placed_on_that_machine"),
    }),
    feature("Terminal session on another machine: replies, rename, stop", {
      claude: [t("parity_machines2::a_terminal_claude_on_a_machine_is_replied_to_renamed_and_stopped_in_its_tmux_pane_there"), t("uploads::a_message_with_an_image_to_a_machines_session_types_the_path_there_escaped")],
      pi: t("parity_pi_remote::a_terminal_pi_on_a_machine_gets_replies_and_stop_in_its_tmux_pane_and_a_rename_as_slash_name"),
      codex: t("parity_machines2::a_terminal_codex_on_a_machine_is_replied_to_renamed_and_stopped_in_its_tmux_pane_there"),
    }),
    feature("Install the agent on a machine", {
      claude: [rust("machines::install::tests::claude_code_is_installed_with_its_own_installer_there_and_a_folder_off_the_path_is_said"), spec("parity-machines.spec.mjs", "Install Claude Code on a machine: the button, without npm there, and the machine checked again")],
      pi: [rust("machines::install::tests::pi_is_installed_with_npm_there_and_found_on_the_path_after"), spec("machine-install.spec.mjs", "Install Pi on a machine: the button, its progress, the result, and the machine checked again")],
      codex: [rust("machines::install::tests::codex_is_installed_with_npm_there_and_found_on_the_path_after"), spec("parity-machines.spec.mjs", "Install Codex on a machine: the button with npm there, its progress, the result, and the machine checked again")],
    }),
    feature("A machine's log read back once", {
      claude: rust("hosted::claude_tests::cues_own_lines_read_back_from_a_machine_count_once"),
      pi: rust("hosted::pi_tests::cues_own_lines_read_back_from_a_machine_count_once"),
      codex: rust("hosted::codex_cue_tests::cues_own_lines_read_back_from_a_machine_count_once_so_compact_still_goes"),
    }),
  ],
};
