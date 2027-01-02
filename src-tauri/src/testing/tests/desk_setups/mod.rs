//! Every common kind of Desk, from start to finish (#2100): docs/dev/desk-setups.md is the table, a row a kind. `rig.rs`
//! makes the Desk and reads it as you'd see it, `day.rs` is the day each one goes through, the rest are the kinds.

mod agents;
mod alone;
mod day;
mod folders;
mod github;
mod long_day;
mod machines;
mod pairs;
mod paused;
mod paused_handoff;
mod projects;
mod pull_requests;
pub(super) mod real;
mod refiled;
mod restarts;
mod resumed_offline;
mod rig;
mod start_there;
mod still_running;
mod told_once;
mod two_desks;
mod your_start;
