//! A machine goes by one name everywhere, the one Cue shows for it (#1840). A session on another machine was told only
//! "You work on another machine", so asked which one it was on it ran `hostname` and answered with the computer's
//! network name, which Cue never shows. Each item's brief now names the machine its session runs on as Cue shows it
//! (`machines::display_name`: what you renamed it to, else its short name), and says to call it nothing else.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::prelude::*;

/// What a session is told of the machine it runs on, `name` as Cue shows it.
pub(crate) fn machine_line(name: &str) -> String {
    format!(
        "You run on {name}: that's what Cue calls this machine, so call it {name} in your replies, items, hand-offs and \
         messages to other sessions, never by the computer's own network name (what hostname or your prompt says)."
    )
}

/// The name Cue shows for the machine session `sid` runs on: "this Mac" for this Mac, said only once you've added a
/// machine (with none, there's only one to mean). None for a session Cue doesn't hold.
fn shown_for(st: &Store, sid: &str) -> Option<String> {
    let s = st.sessions.get(sid)?;
    if s.origin.machine.is_empty() {
        return (!crate::machines::list().is_empty()).then(|| "this Mac".to_string());
    }
    Some(crate::machines::display_name(&s.origin.machine))
}

/// Each item brief in `fx` (`crate::desk::handed_words`, however it goes: a first brief, a send-back, a fresh session's
/// hand-off) told the name of the machine its session runs on, once.
pub(crate) fn name_machines(st: &Store, fx: &mut Effects) {
    let marker = crate::desk::brief_marker("");
    let marker = marker.trim_end_matches(':');
    for (to, text, _) in fx.sends.iter_mut().filter(|(_, text, _)| text.contains(marker)) {
        let Some(name) = shown_for(st, to) else { continue };
        let line = machine_line(&name);
        if !text.contains(&line) {
            text.push('\n');
            text.push_str(&line);
        }
    }
}
