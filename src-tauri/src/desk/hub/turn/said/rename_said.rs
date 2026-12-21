//! RENAME: <session> -> <new name>, from a lead (#1849): any session on its Desk, here or on another machine, renamed
//! as your ✎ does, and kept as a name you gave it (items it's put to don't rename it).

use super::*;
use crate::desk::hub::core::desk::{goes_by, routable, successor};
use crate::sessions::Session;

/// The lead said to rename session `who` to `name`: the session found on Desk `project` (`find`) goes in
/// `fx.renames`, renamed a moment later. Refused (wrong or ambiguous name, a teammate, a name another session goes
/// by): what the lead is told.
pub(super) fn rename_said(st: &mut Store, project: &str, lsid: &str, who: &str, name: &str, fx: &mut Effects) -> Option<String> {
    let line = format!("RENAME: {who} -> {name}");
    let sid = match find(st, project, lsid, who) {
        Ok(sid) => sid,
        Err(why) => return Some(format!("Refused: {line}: {why}")),
    };
    let new = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let now = st.sessions.get(&sid).map(shown_name).unwrap_or_default();
    if now == new {
        return Some(format!("{line}: it goes by {new} already."));
    }
    let clash = routable(st, project).into_iter().find(|s| s.origin.session_id != sid && shown_name(s).eq_ignore_ascii_case(&new));
    if let Some(other) = clash {
        return Some(format!("Refused: {line}: {} goes by {new} already, and two sessions under one name can't be told apart. Pick another name.", described(other)));
    }
    if !fx.renames.iter().any(|(s, n)| *s == sid && *n == new) {
        fx.renames.push((sid, new));
    }
    None
}

/// The one live session of Desk `project` that `who` names, the lead's (`lsid`) way: "me"; its name (yours or its
/// agent's); "#<n>" or its old "<desk>-<n>" for the one started for item n; the start of its id (six characters or
/// more); its folder. The first of those that any session matches decides: two there, and it's ambiguous. Err: why
/// none is meant.
fn find(st: &Store, project: &str, lsid: &str, who: &str) -> Result<String, String> {
    let want = who.trim().trim_start_matches('@').trim().to_lowercase();
    if want == "me" {
        return Ok(lsid.to_string());
    }
    let all = routable(st, project);
    let item = want.strip_prefix('#').map(|n| st.desk.canon(n));
    let id = want.strip_prefix("sid:").unwrap_or(&want).trim().to_string();
    let ways: [&dyn Fn(&Session) -> bool; 4] = [
        &|s| s.name.to_lowercase() == want || s.claude_name.as_deref().is_some_and(|n| n.to_lowercase() == want),
        &|s| item.as_deref().is_some_and(|n| s.item_no == n) || goes_by(st, s, &want),
        &|s| id.len() >= 6 && s.origin.session_id.to_lowercase().starts_with(&id),
        &|s| crate::model::folder_of(&s.origin.cwd).to_lowercase() == want,
    ];
    for way in ways {
        // A session handed off goes on in the one that took over (#1290), as a route to it does.
        let mut found: Vec<String> = all.iter().filter(|s| way(s)).map(|s| successor(st, &s.origin.session_id)).collect();
        found.sort();
        found.dedup();
        match found.as_slice() {
            [] => continue,
            [one] => return Ok(one.clone()),
            many => {
                let named: Vec<String> = many.iter().filter_map(|sid| st.sessions.get(sid)).map(described).collect();
                return Err(format!("{who} could be any of {}. Name one by its #number or the start of its id.", named.join(", ")));
            }
        }
    }
    if all.iter().any(|s| s.team.iter().any(|t| t.name.to_lowercase() == want)) {
        return Err(format!("{who} is a teammate in a session's crew, not a session: its lead names it."));
    }
    let names: Vec<String> = all.iter().map(|s| described(s)).collect();
    let on = if names.is_empty() { "none is open".to_string() } else { format!("those open are {}", names.join(", ")) };
    Err(format!("no session on this Desk goes by {who} ({on})."))
}

/// A session as the lead knows it: its name, with its item's number and its id's start.
fn described(s: &Session) -> String {
    let no = if s.item_no.is_empty() { String::new() } else { format!(" #{}", s.item_no) };
    let id: String = s.origin.session_id.chars().take(8).collect();
    format!("{}{no} ({id})", shown_name(s))
}
