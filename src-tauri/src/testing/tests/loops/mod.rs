//! Loops' World tests (hub/loops/): a loop's rounds, its decisions, its drafts from chat, its edits while it runs.

mod decide;
mod done_when;
mod loop_close;
mod loop_decisions;
mod loop_from_chat;
mod loop_live_edit;
mod loop_mates;
mod loop_codex;
mod loop_pi;
mod runs;
mod loops_fixes;
// Its helpers are shared with the optional add-on's tests too.
pub(crate) mod loops_more;
mod loops_ways_in;
mod report_free;
mod report_stopped;
mod report_watch;
