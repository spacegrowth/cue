//! "Go to session" and "reply": find the agent's terminal and bring it forward, read it, or type into it.
//! tmux by pane (tmux.rs); iTerm by session id (the reliable path), else by tty, Terminal.app by tty, and
//! WezTerm and kitty through their own CLIs (apps.rs); what a screen shows (screen.rs); typing and its
//! keys (typing.rs); the command lines that start an agent (lines.rs); ending one (agents.rs); and how each
//! program is found and cut off when it doesn't answer (exec.rs).

mod agents;
mod apps;
mod lines;
mod exec;
mod screen;
mod tmux;
mod typing;

pub use agents::{agents_installed, end_agent, end_machine_agent, AGENT_PATH};
pub use apps::{open_tab_with, terminal_name, NewTab};
pub use lines::{claude_trusts, model_args, new_session_id, permission_flags, resume_line_for, resume_line_for_with, resume_line_local, shq};
pub(crate) use exec::{capped, capped_group, end_gently};
#[cfg(test)]
pub(crate) use exec::find_bin;
pub use screen::{agent_gone, box_empty_of, dialog_on, text_in_box};
#[cfg(test)]
pub use screen::box_empty;
pub use tmux::{tmux_bin, tmux_installed, TMUX_SESSION};
#[cfg(test)]
pub(crate) use tmux::tmux_screen;
pub(crate) use tmux::pane_is_cues;
pub use typing::{press_enter, press_escape, press_number, type_into};

use crate::model::Origin;

/// Close a session's terminal tab (after its agent has ended): its tmux pane, its iTerm session (by
/// id, else tty), or a Terminal window whose only tab it is. Terminal can't close one tab of several
/// from a script: that's an error the caller reports.
pub fn close_tab(o: &Origin) -> Result<String, String> {
    if !o.tmux_pane.is_empty() {
        return if tmux::tmux_for(o, &["kill-pane", "-t", &o.tmux_pane]) { Ok(format!("tmux pane {}", o.tmux_pane)) } else { Err(format!("tmux pane {} is gone", o.tmux_pane)) };
    }
    apps::close_app_tab(o).unwrap_or_else(|| Err("couldn't find its tab".into()))
}

/// Bring the session's terminal forward: its tmux pane in whichever window shows it (or one opened on it),
/// its iTerm session or Terminal.app tab, its WezTerm pane or kitty window, else just its app.
pub fn focus(o: &Origin) -> Result<String, String> {
    if !o.machine.is_empty() {
        return Err(format!("It runs on {}: Move to terminal (in ⋯) resumes it in a terminal of yours", o.machine));
    }
    if o.hosted {
        return Err("it runs in Cue, with no terminal: Move to terminal (over its reply box) gives it one".into());
    }
    if !o.tmux_pane.is_empty() {
        return focus_tmux(&o.tmux_pane);
    }
    if o.term_program == "iTerm.app" {
        return apps::focus_iterm(o);
    }
    if o.term_program == "Apple_Terminal" {
        return apps::by_tty_now(o);
    }
    if !o.wezterm_pane.is_empty() && exec::run("wezterm", &["cli", "activate-pane", "--pane-id", &o.wezterm_pane]) {
        let _ = apps::activate_app("WezTerm");
        return Ok(format!("WezTerm pane {}", o.wezterm_pane));
    }
    if !o.kitty_window_id.is_empty() && apps::kitty(o, &["focus-window", "--match", &format!("id:{}", o.kitty_window_id)]) {
        let _ = apps::activate_app("kitty");
        return Ok(format!("kitty window {}", o.kitty_window_id));
    }
    apps::by_tty(&o.tty).or_else(|_| apps::activate_app(&o.term_program))
}

/// `pane` made the one its tmux session shows.
pub(crate) fn select_pane(pane: &str) {
    exec::run("tmux", &["select-window", "-t", pane]);
    exec::run("tmux", &["select-pane", "-t", pane]);
}

/// The tmux session `pane` is in; None when it's gone.
pub(crate) fn session_of_pane(pane: &str) -> Option<String> {
    tmux::tmux_out(&["display-message", "-p", "-t", pane, "#{session_name}"]).filter(|s| !s.is_empty())
}

/// A tmux pane, selected, in the terminal tab whose client shows it.
fn focus_tmux(pane: &str) -> Result<String, String> {
    let name = session_of_pane(pane).ok_or(format!("tmux pane {pane} is gone"))?;
    select_pane(pane);
    // Every terminal showing this tmux session, the one used last first: the first Cue can bring forward.
    let clients = tmux::tmux_out(&["list-clients", "-t", &format!("={name}"), "-F", "#{client_activity}|#{client_tty}"]).unwrap_or_default();
    let mut clients: Vec<(u64, &str)> = clients.lines().filter_map(|l| l.split_once('|')).map(|(at, tty)| (at.parse().unwrap_or(0), tty)).collect();
    clients.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    let mut why = None;
    for (_, tty) in clients {
        match apps::by_tty(tty) {
            Ok(d) => return Ok(format!("tmux pane {pane} via {d}")),
            Err(e) => why = why.or(Some(e)),
        }
    }
    if let Some(e) = why {
        return Err(format!("tmux pane {pane} (session \"{name}\") is open in a window Cue can't bring forward: {e}"));
    }
    // No window shows this tmux session (it's detached): open one attached to it.
    apps::attach_in_new_window(&name).map(|app| format!("tmux session \"{name}\" (wasn't open in any window; opened it in {app})"))
}

#[cfg(test)]
mod typing_tests;
