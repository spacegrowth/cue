//! No way through to an agent's service (#2126): what is down is found out and named, and a session whose turn ended
//! for it waits quietly (sessions/no_link.rs) and is sent on, once, when it's back.
//!
//! - **What's down.** While a session can't connect, Cue looks at the network where it runs (reach.rs): this Mac (or
//!   that machine) has no internet, or it has and the agent's service doesn't answer. One look at a time per place and
//!   agent, however many sessions wait there, less and less often, and at once when this Mac's network changes or it wakes.
//! - **Waiting.** An agent gives up after its own tries. That was its turn's end: a card, a notification, its Desk's
//!   lead and its loop told, for each session, each time. Now it's held as it was, its line saying what's down.
//! - **Sent on.** Back, each is told to carry on, once. Failing again with the way open, it's tried less and less often
//!   and given up on after TRIES. Where the look itself can't get out (a proxy only agents know), one goes every
//!   BLIND_MS all the same.
//!
//! A service that answers with its own failure (overloaded, an error 500) is waited out the same way, by time alone.

use super::*;
use crate::logs::usage::Retry;
use crate::reach::Reach;
use crate::sessions::no_link::{pace, CARRY_ON, TRIES};
use std::collections::BTreeMap;

/// How long after a look the next one comes: this, doubled each time it's still down, up to LOOK_MOST_MS.
const LOOK_FIRST_MS: u64 = 5_000;
const LOOK_MOST_MS: u64 = 60_000;
/// Failures in a row kept in mind once the connection is seen down again: it comes and goes, which is no fault of the
/// session's to give up on, but it's sent on less often.
const FLAPS: u32 = 4;
/// A session is sent on this long after the connection came back: one that comes and goes settles first.
const SETTLE_MS: u64 = 5_000;
/// Sent on this long after it last failed though the look says it's still down (the look may be what can't get out),
/// each time twice as long as before.
const BLIND_MS: u64 = 30 * 60_000;

/// A place asked about (`look_here_now`) is looked at for this long after, each minute while it's up.
const ASKED_MS: u64 = 2 * 60_000;
/// How long a look's answer stands for one who asks.
const STANDS_MS: u64 = 90_000;
/// The agent name whose look is only at the internet, no service (Pi's provider isn't known): "is there any at all".
const ANY: &str = "Pi";

/// What Cue knows of the network where sessions can't connect, by place ("": this Mac) and agent.
#[derive(Default)]
pub(crate) struct Ways {
    looks: BTreeMap<(String, &'static str), Look>,
    /// The places asked about, and until when (by the forward-only clock) they're looked at for it.
    asked: BTreeMap<(String, &'static str), u64>,
    /// This Mac's address when last asked.
    here: Option<String>,
    /// `reach::changes` when last asked.
    changes: u64,
}

#[derive(Default)]
struct Look {
    found: Option<Reach>,
    looking: bool,
    downs: u32,
    /// The next look, the last one, and when it was found back up (0: never down), by the forward-only clock.
    next: u64,
    at: u64,
    back: u64,
}

impl Look {
    fn down(&self) -> bool {
        matches!(self.found, Some(Reach::Offline | Reach::NoService))
    }

    /// Back up for less than a quiet spell: what went silent with it is only now going on.
    fn just_back(&self, mono: u64) -> bool {
        self.back > 0 && mono < self.back + crate::sessions::quiet::quiet_ms()
    }
}

/// Agent `harness`, by name.
fn who(harness: &str) -> &'static str {
    match harness {
        "codex" => "Codex",
        "pi" => "Pi",
        _ => "Claude",
    }
}

/// What an agent `who` on `machine` that can't connect says is down.
fn down_label(found: Option<Reach>, machine: &str, who: &str) -> String {
    match found {
        Some(Reach::Offline) if machine.is_empty() => "This Mac is offline".into(),
        Some(Reach::Offline) => format!("{} has no internet", crate::machines::display_name(machine)),
        Some(Reach::NoService) => format!("Can't reach {who}"),
        _ => "No connection".into(),
    }
}

/// A turn's failure (`kind`, `said`: its agent's words; `retry`: the tries it gave up on) that is a connection's or its
/// service's own, as the retry it waits on, and whether it's the service's. None for any other.
fn lost(kind: &str, said: &str, retry: Option<Retry>, who: &str) -> Option<(Retry, bool)> {
    if matches!(kind, "exited" | "rate_limit" | "authentication_failed" | "billing_error" | "invalid_request" | "max_output_tokens") {
        return None;
    }
    if let Some(r) = retry.filter(|r| r.network || r.status >= 500 || r.label.ends_with("is overloaded")) {
        let failing = !r.network;
        return Some((r, failing));
    }
    if crate::reach::no_connection(said) {
        return Some((Retry::new("network".into(), 0, 0, 0, true, 0).by(who), false));
    }
    let low = said.to_ascii_lowercase();
    if kind == "overloaded" || low.contains("overloaded") {
        return Some((Retry::new("overloaded".into(), 0, 0, 0, false, 529).by(who), true));
    }
    let status = ["api error: ", "status: ", "status code "].iter().find_map(|w| low.split_once(w)).and_then(|(_, r)| r.get(..3)?.parse::<u64>().ok());
    status.filter(|s| (500..600).contains(s)).map(|s| (Retry::new("server_error".into(), 0, 0, 0, false, s).by(who), true))
}

impl Hub {
    /// Session `origin`'s turn ended on an error (`kind`, `said`): whether it was for want of a connection, and it waits.
    pub(super) fn hold_for_link(&self, origin: &Origin, kind: &str, said: &str) -> bool {
        let who = who(&origin.harness);
        let held = self.write(|st| {
            let retry = st.sessions.get(&origin.session_id).and_then(|s| s.retry.clone());
            let Some((mut r, failing)) = lost(kind, said, retry, who) else { return false };
            if r.network {
                r.label = st.ways.label(&origin.machine, who);
            }
            st.sessions.hold_for_link(origin, r, failing)
        });
        if held {
            eprintln!("cue: {} can't get through to {who}: it waits, and carries on by itself", origin.session_id);
            self.changed();
        }
        held
    }

    /// `r`, its label saying what's down as far as Cue knows.
    pub(super) fn named_down(&self, sid: &str, mut r: Retry) -> Retry {
        if r.network {
            r.label = self.read(|st| st.sessions.get(sid).map_or(r.label, |s| st.ways.label(&s.origin.machine, who(&s.origin.harness))));
        }
        r
    }

    /// Whether what runs on `machine` as `harness` is silent only because it can't get through, or its connection came
    /// back a moment ago: then it isn't stuck, and nobody is told it is. Known by the time it has been quiet long enough
    /// to be called that (`places`).
    pub(crate) fn no_way(&self, machine: &str, harness: &str) -> bool {
        let who = who(harness);
        self.read(|st| st.ways.silenced(machine, &[who, ANY]))
    }

    /// This Mac's own internet looked at now, on this thread, unless it just was: before a machine that doesn't answer is
    /// said to be away.
    pub(crate) fn look_here_now(&self) {
        let place = (String::new(), ANY);
        if self.write(|st| st.ways.ask(place, crate::clock::now_mono_ms())) {
            let found = self.ports.net.look("", ANY);
            self.looked(String::new(), ANY, found);
        }
    }

    fn look_at(&self, machine: String, who: &'static str) {
        self.later(0, move |h| {
            let found = h.ports.net.look(&machine, who);
            h.looked(machine, who, found);
        });
    }

    /// Each second: this Mac's network looked at, what's down found out where a session can't connect, and the sessions
    /// whose connection is back sent on. `woke`: this Mac slept until now.
    pub(crate) fn no_link_tick(&self, woke: bool) {
        let here = self.ports.net.here();
        let (now, mono) = (now_ms(), crate::clock::now_mono_ms());
        let (looks, go, over) = self.write(|st| {
            let moved = st.ways.here.replace(here.clone()).is_some_and(|was| was != here);
            if moved || woke {
                crate::reach::note_change();
            }
            let n = crate::reach::changes();
            if std::mem::replace(&mut st.ways.changes, n) != n {
                st.ways.look_again();
                st.out_of_reach.try_again();
            }
            let (go, over) = due(st, now);
            for p in quiet_helpers(st, now) {
                st.ways.asked.insert(p, mono + ASKED_MS);
            }
            (st.ways.due(places(st), mono), go, over)
        });
        for sid in over {
            self.link_given_up(&sid);
        }
        for (machine, who) in looks {
            self.look_at(machine, who);
        }
        for sid in go {
            self.later(0, move |h| h.carry_on_linked(&sid));
        }
    }

    /// A look at the network on `machine` for agent `who` found `found`.
    fn looked(&self, machine: String, who: &'static str, found: Reach) {
        let (now, mono) = (now_ms(), crate::clock::now_mono_ms());
        let down = matches!(found, Reach::Offline | Reach::NoService);
        let (changed, came_back) = self.write(|st| {
            let was_offline = st.ways.offline_here();
            let back = st.ways.found((machine.clone(), who), found, mono);
            let label = down_label(Some(found), &machine, who);
            let changed = places_of(st, &machine, who).into_iter().fold(false, |any, sid| {
                st.sessions.no_link_mut(&sid, |n| {
                    if down {
                        n.tries = n.tries.min(FLAPS);
                    } else if back {
                        // Back just now: as soon as it has settled, unless it failed a moment ago as it came and went.
                        n.due_ms = (now + SETTLE_MS).max(n.failed_ms + pace(n.tries));
                    }
                });
                st.sessions.relabel_retry(&sid, &label) || any
            });
            (changed || st.ways.offline_here() != was_offline, back)
        });
        if changed {
            self.changed();
        }
        if matches!(found, Reach::Up) && who == "Claude" && came_back {
            // At their prompts there: their MCP servers went with the connection too.
            let idle: Vec<String> = self.read(|st| st.sessions.iter().filter(|s| s.origin.hosted && s.origin.machine == machine && s.state == "waiting").map(|s| s.origin.session_id.clone()).collect());
            self.later(0, move |h| idle.iter().for_each(|sid| h.mcp_back(sid)));
        }
    }

    /// Claude Code session `sid`'s MCP servers that failed while there was no connection (it tries each a few times, then
    /// leaves it failed until you reconnect it), reconnected. Never one that waits for a sign-in, or that's off.
    fn mcp_back(&self, sid: &str) {
        if !self.hosted_origin(sid).is_some_and(|o| o.harness == "claude") || !self.hosted().running(sid) {
            return;
        }
        let Ok(all) = self.hosted().control(sid, json!({ "subtype": "mcp_status" })) else { return };
        for server in crate::ipc::mcp_failed(&all) {
            let said = self.hosted().control(sid, json!({ "subtype": "mcp_reconnect", "serverName": server }));
            crate::ipc::mcp_log::step(sid, &server, "reconnect", &format!("the connection is back: {}", said.map_or_else(|e| e, |_| "done".into())));
        }
    }

    /// Session `sid` failed each time it was sent on, the way there open: an error, for you, as its agent's own is.
    fn link_given_up(&self, sid: &str) {
        let Some((origin, said)) = self.read(|st| st.sessions.get(sid).map(|s| (s.origin.clone(), s.retry.as_ref().map(|r| r.gave_up()).unwrap_or_default()))) else { return };
        // Crew news its turn took in, never answered: told to it again, as at any error.
        let news = self.crew_news_taken(sid);
        self.event(origin, "stopped", said.clone(), vec![], "");
        self.crew_news_again(sid, news);
        self.loops_turn_ended(sid, super::loops::TurnEnd::Failed(said));
    }

    /// Session `sid`, which waited for its connection, told to carry on.
    fn carry_on_linked(&self, sid: &str) {
        // You wrote to it, or stopped it, as this was on its way.
        if !self.read(|st| st.sessions.get(sid).is_some_and(|s| s.waits_for_link())) {
            return;
        }
        self.mcp_back(sid);
        let sent = self.send_saved(sid, CARRY_ON, vec![], false, crate::sessions::Said::Cue(crate::sessions::Kind::Nudge));
        if let Err(e) = sent {
            eprintln!("cue: couldn't tell {sid} the connection is back: {e}");
            self.write(|st| st.sessions.no_link_mut(sid, |n| (n.going, n.due_ms) = (false, now_ms() + 60_000)));
        }
        self.changed();
    }
}

/// Your answer `given` to session `sid`'s `request_id`, just handed over: kept (db/answers_on_way.rs) when it only waits
/// for the connection to its machine, which a restart of Cue would lose it in.
pub(super) fn answer_on_way(hosted: &dyn crate::hosted::Hosted, sid: &str, request_id: &str, given: &crate::hosted::Answer) {
    if hosted.holding(sid) {
        if let Ok(a) = serde_json::to_string(given) {
            crate::db::put_answer_on_way(sid, request_id, &a);
        }
    }
}

impl Hub {
    /// Whether session `sid` asks (`request_id`) what you answered already, that answer kept as it waited to go: it goes
    /// now.
    pub(super) fn answered_on_way(&self, sid: &str, request_id: &str) -> bool {
        let Some(a) = crate::db::take_answer_on_way(sid, request_id).and_then(|a| serde_json::from_str::<crate::hosted::Answer>(&a).ok()) else { return false };
        match self.ports.hosted.answer(sid, request_id, &a) {
            Ok(()) => true,
            Err(e) => {
                eprintln!("cue: your answer kept for {sid} didn't go, so it asks again: {e}");
                false
            }
        }
    }
}

/// Where sessions can't connect now, and as which agent. Not on a machine Cue can't reach: its sessions say that.
fn places(st: &Store) -> Vec<(String, &'static str)> {
    let on = |s: &crate::sessions::Session| matches!(s.state.as_str(), "working" | "deciding") && s.retry.as_ref().is_some_and(|r| r.network) && machine_quiet_since(st, &s.origin.machine).is_none();
    // A machine out of reach: whether it's this Mac that has no internet.
    let cut = !st.unreachable.is_empty() || st.sessions.iter().any(|s| s.unheard == "connection");
    st.sessions.iter().filter(|s| on(s)).map(|s| (s.origin.machine.clone(), who(&s.origin.harness))).chain(cut.then(|| (String::new(), ANY))).collect()
}

/// Where sessions wait on helpers quiet for a while, and as which agent: looked at each minute, so it's known whether
/// they can get through before they are called stuck.
fn quiet_helpers(st: &Store, now: u64) -> Vec<(String, &'static str)> {
    let long = |at: u64| now.saturating_sub(at) > crate::sessions::quiet::quiet_ms() / 3;
    let on = |s: &crate::sessions::Session| (s.state == "agent" && long(s.since_ms)) || s.team.iter().any(|t| t.working() && t.session.is_empty() && long(t.step_ms));
    st.sessions.iter().filter(|s| on(s) && machine_quiet_since(st, &s.origin.machine).is_none()).map(|s| (s.origin.machine.clone(), who(&s.origin.harness))).collect()
}

/// The sessions of agent `who` on `machine` that can't connect.
fn places_of(st: &Store, machine: &str, who_: &str) -> Vec<String> {
    let on = |s: &crate::sessions::Session| s.origin.machine == machine && who(&s.origin.harness) == who_ && s.retry.as_ref().is_some_and(|r| r.network);
    st.sessions.iter().filter(|s| on(s)).map(|s| s.origin.session_id.clone()).collect()
}

/// What a waiting session does now.
enum Goes {
    /// Sent on, the way open as far as Cue can see or not.
    On { open: bool },
    /// Given up on.
    Over,
}

/// Whether waiting session `s` goes on as of `now`, and how. None: not yet.
fn goes(st: &Store, s: &crate::sessions::Session, now: u64) -> Option<Goes> {
    // Asking you something meanwhile: once you've answered.
    let n = s.no_link.as_ref().filter(|n| n.held && !n.going && s.state == "working")?;
    // Its machine out of reach itself, or its Desk paused (#366): later.
    if machine_quiet_since(st, &s.origin.machine).is_some() || not_picked_up(st, &s.origin.session_id) || crate::desk::hub::away::pause::holds(st, &s.origin.session_id) {
        return None;
    }
    let found = st.ways.looks.get(&(s.origin.machine.clone(), who(&s.origin.harness))).and_then(|l| l.found);
    let open = n.failing || matches!(found, Some(Reach::Up | Reach::Unknown));
    if !open {
        return (found.is_some() && now >= n.failed_ms + (BLIND_MS << n.blind.min(5))).then_some(Goes::On { open });
    }
    (now >= n.due_ms).then_some(if n.tries >= TRIES { Goes::Over } else { Goes::On { open } })
}

/// The waiting sessions to send on as of `now`, each marked as going, and those given up on.
fn due(st: &mut Store, now: u64) -> (Vec<String>, Vec<String>) {
    let all: Vec<(String, Goes)> = st.sessions.iter().filter_map(|s| Some((s.origin.session_id.clone(), goes(st, s, now)?))).collect();
    let (mut on, mut over) = (vec![], vec![]);
    for (sid, g) in all {
        match g {
            Goes::Over => over.push(sid),
            Goes::On { open } => {
                st.sessions.no_link_mut(&sid, |n| {
                    n.going = true;
                    if open { (n.tries, n.blind) = (n.tries + 1, 0) } else { n.blind += 1 }
                });
                on.push(sid);
            }
        }
    }
    (on, over)
}

impl Ways {
    fn label(&self, machine: &str, who: &'static str) -> String {
        down_label(self.looks.get(&(machine.to_string(), who)).and_then(|l| l.found), machine, who)
    }

    /// Whether this Mac is known to have no internet.
    pub(crate) fn offline_here(&self) -> bool {
        self.looks.iter().any(|((m, _), l)| m.is_empty() && l.found == Some(Reach::Offline))
    }

    /// Whether an agent on `machine` is known to have no way through now, or had none until a moment ago.
    pub(crate) fn down_for(&self, machine: &str) -> bool {
        self.silenced(machine, &["Claude", "Codex", ANY])
    }

    fn silenced(&self, machine: &str, who: &[&str]) -> bool {
        let mono = crate::clock::now_mono_ms();
        self.looks.iter().any(|((m, w), l)| m == machine && who.contains(w) && (l.down() || l.just_back(mono)))
    }

    /// `place` asked about at `mono`: whether a look at it starts now, what's known of it being too old to go by.
    fn ask(&mut self, place: (String, &'static str), mono: u64) -> bool {
        self.asked.insert(place.clone(), mono + ASKED_MS);
        let l = self.looks.entry(place).or_default();
        let known = l.found.is_some() && mono <= l.at + STANDS_MS;
        let look = !known && !l.looking;
        l.looking |= look;
        look
    }

    /// The looks due at `mono` among `places` and those asked about, each now under way. Any other place is let go.
    fn due(&mut self, places: Vec<(String, &'static str)>, mono: u64) -> Vec<(String, &'static str)> {
        self.asked.retain(|_, until| *until > mono);
        let asked = &self.asked;
        self.looks.retain(|k, l| l.looking || l.just_back(mono) || places.contains(k) || asked.contains_key(k));
        for p in places.iter().chain(asked.keys()) {
            self.looks.entry(p.clone()).or_default();
        }
        let now = |k: &(String, &'static str), l: &Look| {
            let next = if places.contains(k) || asked.contains_key(k) && l.down() { l.next } else if asked.contains_key(k) { if l.found.is_some() { l.at + LOOK_MOST_MS } else { 0 } } else { u64::MAX };
            !l.looking && next <= mono
        };
        self.looks.iter_mut().filter(|(k, l)| now(k, l)).map(|(k, l)| { l.looking = true; k.clone() }).collect()
    }

    /// What a look at `place` found: whether the connection came back with it.
    fn found(&mut self, place: (String, &'static str), found: Reach, mono: u64) -> bool {
        let Some(l) = self.looks.get_mut(&place) else { return false };
        let was_down = l.down();
        l.found = Some(found);
        (l.looking, l.at) = (false, mono);
        l.next = mono + (LOOK_FIRST_MS << l.downs.min(6)).min(LOOK_MOST_MS);
        l.downs = if l.down() { l.downs + 1 } else { 1 };
        let back = was_down && !l.down();
        if back {
            l.back = mono;
        }
        back
    }

    /// This Mac's network changed, or it woke: everything looked at again now.
    fn look_again(&mut self) {
        for l in self.looks.values_mut() {
            (l.next, l.downs) = (0, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_waited_out_only_when_its_the_connections_or_the_services() {
        let lost_ = |k: &str, s: &str| lost(k, s, None, "Claude").map(|(r, failing)| (r.label, failing));
        assert_eq!(lost_("unknown", "API Error: Unable to connect to API (ConnectionRefused)"), Some(("No connection".into(), false)));
        assert_eq!(lost_("overloaded", "API Error: 529 Overloaded"), Some(("Claude is overloaded".into(), true)));
        assert_eq!(lost_("server_error", "API Error: 500 Internal server error"), Some(("API error 500".into(), true)));
        for (k, s) in [("invalid_request", "API Error: 400 bad request"), ("authentication_failed", "Please run /login"), ("error", "Codex's turn failed"), ("exited", "Claude Code exited (code 1): connection error"), ("error", "API Error: 413 too large")] {
            assert_eq!(lost_(k, s), None, "{k} {s}");
        }
    }
}
