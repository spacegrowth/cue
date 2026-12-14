//! A session's crew settings as they hold (#943): its own pick from its Crew settings menu first, then the choices of
//! the Desk it works for (desk/lands.rs `Crew`), then Cue's defaults. A session with no Desk has only its own and the
//! defaults, as before. Read wherever a crew setting decides what happens (hub/team/out.rs, hub/team/review.rs).

use crate::hub::*;
use std::collections::HashMap;

/// A session's crew settings, resolved. The words are the session's own spellings: `mode` "" (auto), "on" or "off";
/// `commit` "" (Cue handles a review) or "wait"; `review` "" (only code in a repo), "always", "never" or "commit".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CrewNow {
    pub mode: String,
    pub commit: String,
    pub review: String,
    /// Rounds of fixes Cue sends back by itself.
    pub rounds: u32,
    /// The most teammates at once: only a Desk sets it (None with no Desk, which says nothing of it).
    pub at_once: Option<u32>,
}

/// One setting: the session's own when it picked one, else its Desk's (`desk`, in the session's spelling), else "".
/// The default spelled out ("auto", "code") is a pick of its own: kept so a session can say no to its Desk's choice.
fn resolve(own: &str, desk: Option<&str>, default: &str) -> String {
    let own = own.trim();
    if !own.is_empty() {
        return if own == default { String::new() } else { own.to_string() };
    }
    desk.filter(|d| *d != default).unwrap_or("").to_string()
}

/// A Desk's crew choices in the session's spellings (the Desk's "auto", "code" are the session's "").
fn resolved(own: (&str, &str, &str), desk: Option<&crate::desk::lands::Crew>) -> CrewNow {
    CrewNow {
        mode: resolve(own.0, desk.map(|d| d.split), "auto"),
        commit: resolve(if own.1 == "clean" { "auto" } else { own.1 }, desk.map(|d| d.back), "auto"),
        review: resolve(own.2, desk.map(|d| d.review), "code"),
        rounds: desk.map_or(super::review::AUTO_FIX_ROUNDS, |d| d.rounds),
        at_once: desk.map(|d| d.at_once),
    }
}

/// How a session is tied to a Desk, best first: it leads it, holds an open item of it (or leads its holder), is on
/// it, held a done item of it, worked an item of it.
const LEADS: u8 = 0;
const HOLDS: u8 = 1;
const ON: u8 = 2;
const HELD: u8 = 3;
const WORKED: u8 = 4;

/// Every session tied to a Desk: session → (how it's tied, the Desk), in one pass over the Desks. Among Desks it's
/// tied to the same way, an item's: the first item; on it or worked: the Desk first by name.
fn desk_map(st: &Store) -> HashMap<String, (u8, String)> {
    let d = &st.desk;
    let mut map: HashMap<String, (u8, String)> = HashMap::new();
    let mut put = |sid: &str, rank: u8, desk: &str| {
        if sid.is_empty() {
            return;
        }
        let better = |(r, was): &(u8, String)| rank < *r || (rank == *r && matches!(rank, ON | WORKED) && desk < was.as_str());
        match map.get(sid) {
            Some(had) if !better(had) => {}
            _ => {
                map.insert(sid.to_string(), (rank, desk.to_string()));
            }
        }
    };
    for (desk, l) in &d.lead {
        put(&l.sid, LEADS, desk);
    }
    for i in &d.items {
        let Some(h) = i.holder.as_ref() else { continue };
        let rank = if i.state != "done" { HOLDS } else { HELD };
        put(&h.sid, rank, &i.project);
        put(&h.lead_sid, rank, &i.project);
    }
    for (desk, m) in &d.members {
        for sid in m {
            put(sid, ON, desk);
        }
    }
    for (desk, m) in &d.worked {
        for sid in m {
            put(sid, WORKED, desk);
        }
    }
    map
}

/// The Desk session `sid` works for (`desk_map`). None: no Desk.
pub(crate) fn desk_of(st: &Store, sid: &str) -> Option<String> {
    if sid.is_empty() {
        return None;
    }
    desk_map(st).remove(sid).map(|(_, d)| d)
}

/// Session `sid`'s crew settings as they hold now. Reads config (held in memory): safe under the store's lock.
pub(crate) fn crew_now(st: &Store, sid: &str) -> CrewNow {
    crew_now_in(st, sid, &crate::config::load())
}

/// `crew_now`, its Desk's choices read from config `c`.
pub(crate) fn crew_now_in(st: &Store, sid: &str, c: &Value) -> CrewNow {
    let desk = desk_of(st, sid).map(|p| crate::desk::lands::crew_in(c, &p));
    let own = st.sessions.get(sid);
    let own = own.map_or(("", "", ""), |s| (s.team_mode.as_str(), s.crew_commit.as_str(), s.crew_review.as_str()));
    resolved(own, desk.as_ref())
}

/// Each live session with a Desk, its leads left out (a Desk lead has no crew): its crew settings as they hold, in
/// its Crew menu's words (`mode` auto/on/off, `commit` auto/wait, `review` code/always/never/commit), with its Desk and
/// whether each is its own pick. One pass over the Desks, each Desk's choices read once.
pub(crate) fn crew_view(st: &Store) -> Value {
    crew_view_in(st, &crate::config::load())
}

fn crew_view_in(st: &Store, c: &Value) -> Value {
    let map = desk_map(st);
    let mut crews: HashMap<&str, crate::desk::lands::Crew> = HashMap::new();
    let mut out = serde_json::Map::new();
    for s in st.sessions.iter() {
        let sid = &s.origin.session_id;
        let Some((rank, desk)) = map.get(sid) else { continue };
        if *rank == LEADS {
            continue;
        }
        let crew = crews.entry(desk.as_str()).or_insert_with(|| crate::desk::lands::crew_in(c, desk));
        let now = resolved((s.team_mode.as_str(), s.crew_commit.as_str(), s.crew_review.as_str()), Some(crew));
        let or = |v: &str, d: &'static str| if v.is_empty() { d.to_string() } else { v.to_string() };
        out.insert(sid.clone(), json!({
            "desk": desk, "mode": or(&now.mode, "auto"), "commit": or(&now.commit, "auto"), "review": or(&now.review, "code"),
            "rounds": now.rounds, "at_once": now.at_once,
            "own": { "mode": !s.team_mode.is_empty(), "commit": !s.crew_commit.is_empty(), "review": !s.crew_review.is_empty() },
        }));
    }
    Value::Object(out)
}

/// What a session's own pick of `value` (its menu's spelling) is saved as: with a Desk (`desk`), the word itself, so
/// it holds over whatever the Desk says now or later; with none, any but the default as picked, the default "".
pub(crate) fn own_pick(value: &str, default: &str, desk: Option<&str>) -> String {
    let value = if value == "clean" { "auto" } else { value };
    if value != default || desk.is_some() { value.to_string() } else { String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::lands::Crew;

    #[test]
    fn a_sessions_own_pick_wins_then_its_desks_then_the_default() {
        let none = resolved(("", "", ""), None);
        assert_eq!(none, CrewNow { mode: "".into(), commit: "".into(), review: "".into(), rounds: 1, at_once: None }, "no Desk: as before");
        let desk = Crew { split: "off", back: "wait", review: "always", at_once: 2, rounds: 3 };
        let follows = resolved(("", "", ""), Some(&desk));
        assert_eq!(follows, CrewNow { mode: "off".into(), commit: "wait".into(), review: "always".into(), rounds: 3, at_once: Some(2) }, "left at the default: the Desk's");
        let own = resolved(("on", "auto", "never"), Some(&desk));
        assert_eq!((own.mode.as_str(), own.commit.as_str(), own.review.as_str()), ("on", "", "never"), "its own pick, the default's too, over the Desk's");
        let own = resolved(("auto", "", "code"), Some(&desk));
        assert_eq!((own.mode.as_str(), own.commit.as_str(), own.review.as_str()), ("", "wait", ""), "auto and code picked: no crew rule from the Desk");
        assert_eq!(resolved(("off", "wait", "commit"), None).review, "commit", "no Desk: its own");
        assert_eq!(resolved(("", "clean", ""), Some(&desk)).commit, "", "clean, the old name of auto, is a pick");
        assert_eq!(resolved(("", "", ""), Some(&Crew::default())), CrewNow { mode: "".into(), commit: "".into(), review: "".into(), rounds: 1, at_once: Some(3) }, "a Desk with nothing saved: the defaults");
    }

    #[test]
    fn a_pick_is_kept_spelled_out_whenever_the_session_has_a_desk() {
        assert_eq!(own_pick("auto", "auto", None), "", "no Desk: the default is no setting");
        assert_eq!(own_pick("on", "auto", None), "on");
        assert_eq!(own_pick("auto", "auto", Some("off")), "auto", "the Desk says off: auto held over it");
        assert_eq!(own_pick("off", "auto", Some("off")), "off", "its own pick holds if the Desk changes");
        assert_eq!(own_pick("auto", "auto", Some("auto")), "auto", "a Desk: its own pick holds if the Desk changes later");
        assert_eq!(own_pick("clean", "auto", Some("wait")), "auto");
    }

    #[test]
    fn the_view_lists_a_desks_sessions_but_not_its_lead_each_by_its_best_tie() {
        // Only test data: a store in memory and the settings as a value.
        let mut st = Store::default();
        for sid in ["L", "M", "N", "X"] {
            let o = crate::model::Origin { session_id: sid.into(), harness: "claude".into(), hosted: true, ..Default::default() };
            st.sessions.mark(&o, "stopped", None);
        }
        st.desk.lead.insert("d".into(), crate::desk::model::Lead { sid: "L".into(), name: "lead".into(), ..Default::default() });
        st.desk.join("d", "L");
        st.desk.join("e", "M");
        st.desk.join("d", "M");
        st.desk.join("e", "N");
        let c = json!({ "project": { "lands": { "d": { "crew_split": "off", "crew_at_once": 2 }, "e": { "crew_review": "never" } } } });
        let v = crew_view_in(&st, &c);
        assert!(v.get("L").is_none(), "a Desk lead has no crew: {v}");
        assert!(v.get("X").is_none(), "no Desk: not listed");
        assert_eq!((v["M"]["desk"].as_str(), v["M"]["mode"].as_str(), v["M"]["at_once"].as_u64()), (Some("d"), Some("off"), Some(2)), "on two Desks: the first by name");
        assert_eq!((v["N"]["desk"].as_str(), v["N"]["review"].as_str(), v["N"]["mode"].as_str()), (Some("e"), Some("never"), Some("auto")));
        assert_eq!(v["N"]["own"], json!({ "mode": false, "commit": false, "review": false }));
        assert_eq!(desk_of(&st, "L").as_deref(), Some("d"), "a lead's Desk is the one it leads");
    }
}
