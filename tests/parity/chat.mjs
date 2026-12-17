// Chat, sending, and what Cue reads from a turn. See checks.mjs for the kinds of check.
import { feature, rust, spec, todo } from "./checks.mjs";

const t = (p) => rust(`testing::tests::${p}`);
// The same check on each agent: testing/tests/parity_chat.rs, a hosted session of each started as + New starts it.
const each = (name) => ({ claude: t(`parity_chat::${name}_on_claude`), pi: t(`parity_chat::${name}_on_pi`), codex: t(`parity_chat::${name}_on_codex`) });
// What Cue reads from a hosted session's own file, each agent's written as it writes it: testing/tests/parity_chat_read.rs.
const read = (name) => t(`parity_chat_read::${name}`);
const eachRead = (name) => ({ claude: read(`${name}_on_claude`), pi: read(`${name}_on_pi`), codex: read(`${name}_on_codex`) });

export default {
  group: "Chat and sending",
  features: [
    feature("Send a message and see the reply", each("send_and_reply")),
    feature("Several messages sent at once run as one turn", each("several_as_one_turn")),
    feature("Send now (steer) while it works", {
      claude: each("send_now_while_it_works").claude,
      pi: [each("send_now_while_it_works").pi, rust("hosted::pi_tests::a_message_goes_as_a_prompt_that_steers_when_it_is_busy_and_stop_aborts")],
      codex: [each("send_now_while_it_works").codex, rust("hosted::codex_cue_tests::pictures_go_as_pictures_held_steered_and_sent_again_when_a_steer_is_refused")],
    }),
    feature("Queued messages: kept, edited, taken back", {
      ...each("kept_edited_taken_back"),
      claude: [each("kept_edited_taken_back").claude, t("typing_edges::a_kept_message_taken_back_is_not_typed_when_the_turn_ends")],
    }),
    feature("Stop", {
      ...each("stop"),
      pi: [each("stop").pi, rust("hosted::pi_tests::a_turn_you_stopped_ends_as_stopped_not_failed"), t("parity_chat::a_stop_that_ended_no_turn_leaves_the_next_one_finished_on_pi")],
      codex: [each("stop").codex, rust("hosted::codex_cue_tests::a_turn_you_stopped_ends_as_stopped_not_failed"), t("parity_chat::a_stop_that_ended_no_turn_leaves_the_next_one_finished_on_codex")],
    }),
    feature("Pictures and files attached reach the model", {
      claude: t("parity_chat::a_picture_reaches_it_on_claude"),
      pi: [t("pi_commands::a_picture_reaches_a_hosted_pi_as_a_picture"), rust("hosted::pi_tests::pictures_go_in_the_prompt_as_pis_image_blocks")],
      codex: [t("codex_commands::a_picture_reaches_a_hosted_codex_as_a_picture_on_the_model_picked"), rust("hosted::codex_cue_tests::a_picture_goes_on_the_model_picked")],
    }),
    feature('"/" menu offers only commands it runs', {
      claude: t("hosted_agents::claude_codes_own_screens_are_in_the_slash_menu_marked_as_for_a_terminal_and_mcp_as_cues"),
      pi: t("pi_commands::model_switches_by_pis_own_request_and_the_menu_offers_only_what_works"),
      codex: t("codex_commands::its_slash_menu_offers_the_codex_commands_cue_runs"),
    }),
    feature("/btw side question", {
      claude: [rust("btw::tests::the_answer_is_the_result_line_and_an_error_result_says_why"), spec("chat-same-everywhere", "a session's page on the Desk: Send to… and links on a reply, and btw opens its panel")],
      pi: [rust("btw::tests::a_pi_side_question_asks_a_copy_and_leaves_the_session_s_file_as_it_was"), spec("btw-pi", "a Pi session: btw in its header, /btw in its menu, and the answer in the panel (#1684)")],
      codex: [rust("btw::codex::tests::a_side_question_goes_to_an_ephemeral_fork_and_comes_back_answered"), spec("btw-pi", "a Codex session: btw in its header, /btw in its menu, and the answer in the panel (#1713)")],
    }),
    feature("Voice: talk and read aloud", {
      claude: rust("voice::talk::voice_tests::talks_to_a_hosted_claude"),
      pi: rust("voice::talk::voice_tests::talks_to_a_hosted_pi"),
      codex: rust("voice::talk::voice_tests::talks_to_a_hosted_codex"),
    }),
    // A hosted session's INBOX: line in the first message of its turn, its ATTACH: under it: in the Inbox with its file.
    feature("INBOX: and ATTACH: lines reach the Inbox", eachRead("an_inbox_line_from_any_message_reaches_the_inbox_with_its_file")),
    // A hosted holder's PREVIEW: line: its item's port kept, and let go when it says stopped.
    feature("PREVIEW: lines", eachRead("a_preview_line_is_read")),
    feature("Reply lines read from every message of a turn", {
      claude: read("an_inbox_line_from_any_message_reaches_the_inbox_with_its_file_on_claude"),
      pi: t("pi_conversation::a_hosted_pi_leads_lines_count_from_any_message_of_its_turn"),
      codex: rust("logs::steps::tests::codex_edits::a_codex_turns_messages_are_all_read_for_its_desk_lines"),
    }),
    // Cue posts on the Mac only for a permission it waits on (Claude's prompt, Pi's gate, Codex's approval).
    feature("Notifications when it finishes or needs you", {
      claude: t("notifications::the_mac_notifies_only_a_session_waiting_on_a_permission_prompt"),
      pi: read("notified_when_it_needs_you_on_pi"),
      codex: read("notified_when_it_needs_you_on_codex"),
    }),
    feature('Activity line ("Running: …")', {
      claude: rust("logs::transcript::tests::says_what_a_working_session_is_doing"),
      pi: read("the_activity_line_reads_a_pi_log"),
      codex: rust("logs::transcript::tests::says_what_a_codex_session_is_doing"),
    }),
    feature("Load earlier messages", {
      claude: rust("logs::transcript::tests::the_conversation_before_a_time_is_prompts_and_each_turns_last_reply"),
      pi: read("earlier_conversation_is_read_on_pi"),
      codex: rust("logs::steps::tests::codex_edits::a_codexs_earlier_conversation_is_read_from_its_rollout"),
    }),
    feature("Chat rebuilt from its conversation file: replies, tool steps, edits", {
      claude: rust("logs::steps::tests::hooks::steps_read_as_lines_with_how_they_went"),
      pi: rust("logs::steps::tests::reading::a_pi_log_reads_as_steps_too"),
      codex: rust("logs::steps::tests::codex::a_codex_log_reads_as_steps_too"),
    }),
    // The message Cue handed each agent (words, then the picture's path), logged as that agent logs it: rebuilt, its
    // words and the picture apart, as Cue's own log keeps them.
    feature("Pictures shown when the chat is rebuilt", eachRead("pictures_shown_when_rebuilt")),
    // Claude Code and Pi read CLAUDE.md themselves: the check is that a hosted one starts in its project with nothing
    // in its launch that turns that off (Claude's --bare, Pi's --no-context-files…). Codex is handed it by Cue.
    feature("Project instructions (CLAUDE.md) read", {
      claude: read("a_hosted_claude_starts_in_its_project_with_claude_md_and_skills_on"),
      pi: read("a_hosted_pi_starts_in_its_project_with_its_context_files_and_skills_on"),
      codex: rust("hosted::codex_cue_tests::claude_md_is_added_to_the_files_codex_reads_for_instructions_never_put_in_their_place"),
    }),
    feature("Project skills (.claude/skills) seen", {
      claude: read("a_hosted_claude_starts_in_its_project_with_claude_md_and_skills_on"),
      pi: read("a_hosted_pi_starts_in_its_project_with_its_context_files_and_skills_on"),
      codex: [rust("hosted::codex_cue_tests::a_new_codex_opens_with_the_projects_skills"), rust("hosted::codex_cue_tests::a_fork_opens_as_a_copy_with_the_projects_skills")],
    }),
  ],
};
