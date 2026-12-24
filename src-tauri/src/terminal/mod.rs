//! How Cue reaches a session's terminal: finding and focusing it, the built-in terminal, dialogs read off
//! the pane, the "!" shell line, Cue's own shells, and dictation.

pub(crate) mod choose;
pub(crate) mod dialog;
pub(crate) mod dictation;
pub(crate) mod speak;
pub(crate) mod focus;
pub(crate) mod go_to;
pub(crate) mod shell;
pub(crate) mod shells;
pub(crate) mod spinner;
pub(crate) mod input;
pub(crate) mod keys;
pub(crate) mod launch;
pub(crate) mod music;
pub(crate) mod term;
#[cfg(test)]
pub(crate) mod fake_tmux;
#[cfg(test)]
pub(crate) mod test_tmux;
