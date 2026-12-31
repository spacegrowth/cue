//! Cue's hooks on a machine (+ New → Machine), for the agents installed there. Cue's own hook is a
//! Mac program, so a machine gets a small POSIX script instead, ~/.cue/cue-hook: it drops each hook
//! event into ~/.cue/in/ and, for a permission question, waits for Cue's answer in ~/.cue/out/ while
//! Cue is watching. On the Mac, one SSH stream per machine picks the events up and hands each to Cue
//! as a local hook would, so everything after that is the same as on this Mac. Nothing listens on the
//! network. When Cue isn't watching, the script leaves at once and the agent asks in its terminal.
//! Pi has no hooks of its own: Cue's Pi extension (pi/cue.ts, put in Pi's extensions folder there by `setup`) hands
//! its events and checks to this same script (`cue-hook pi pi`, `cue-hook guard pi`) when it finds no Cue beside it.
//! Ask me before works the same way: a tool call that may be a step it checks (a push, a release,
//! deleting files) waits in ~/.cue/out/ for the answer the Mac's hook would give (hook::guard_answer).
//!
//! The scripts put on the machine live in `scripts`, setting them up in `setup`, the SSH stream that
//! watches a machine in `watch`, and handing each event to Cue in `events`.

mod answers;
mod events;
mod scripts;
mod setup;
mod watch;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_answer_trip;
#[cfg(test)]
mod tests_full;
#[cfg(test)]
mod tests_pi;
#[cfg(test)]
mod tests_restart;
#[cfg(test)]
mod tests_unwatched;

pub(crate) use answers::late as answer_late;
pub(crate) use events::log_raw;
pub(crate) use scripts::hostname;
pub use setup::setup;
pub use watch::{disk_full, on_disk, on_heard, on_reached, unwatch, watch, watch_all};
/// The tests' World runs a machine's stream itself.
#[cfg(test)]
pub(crate) use watch::stream;
#[cfg(test)]
pub(crate) use scripts::SCRIPT;
