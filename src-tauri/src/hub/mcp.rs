//! A hosted session's MCP servers, the part its list (ipc/mcp_live.rs) needs of the hub (#2070):
//! - a resting session is started again to be asked, as a message starts it, and rested again when nobody uses it;
//! - a switch is that session's alone. Claude Code keeps an "off" for the whole project, so every other session of the
//!   project keeps what it had (hosted/claude_mcp.rs), and each is given its own as it starts;
//! - Claude Code answers nothing else while it connects to a server just turned on, for up to 30 s: meanwhile a message
//!   it hasn't taken says nothing about whether it reads its input (not_reading.rs).

use super::*;
use crate::hosted::{claude_mcp, Agent};
use crate::ipc::mcp_log;
use crate::model::Origin;
use serde_json::json;

/// What's under way with sessions' MCP servers, by session.
#[derive(Default)]
pub(super) struct Kept {
    /// How many changes to its servers are under way.
    pub changing: HashMap<String, usize>,
    /// When it was last started, resting, to be asked about them: it rests again as long after that as after a turn.
    pub woken: HashMap<String, u64>,
    /// When its Claude Code last started (mcp_truth.rs `mcp_filling`).
    pub started: HashMap<String, u64>,
    /// The claude.ai connectors you're signing in to from its list, and when that was last checked.
    pub signing: HashMap<String, (Vec<String>, u64)>,
    /// The connectors (by machine) found signed in to, and when.
    pub signed: HashMap<(String, String), u64>,
}

/// A change to a session's servers under way, until it's dropped (`Kept::changing`).
pub(crate) struct Changing<'a>(&'a Hub, String);

impl Drop for Changing<'_> {
    fn drop(&mut self) {
        self.0.write(|st| {
            let left = st.mcp.changing.get_mut(&self.1).map(|n| {
                *n -= 1;
                *n
            });
            if left == Some(0) {
                st.mcp.changing.remove(&self.1);
            }
        });
    }
}

/// The project a session in `o` shares its servers' switches with, as Claude Code keeps them.
fn project_of(o: &Origin) -> String {
    crate::logs::mcp::shared_folder(&o.machine, &o.cwd)
}

/// A brand-new session `sid`'s switches: its fork's (`fork_of`), else the project's last ones made in Cue; `picked`
/// (+ New's own list) on, whatever the project has off.
pub(super) fn new_session(machine: &str, dir: &str, sid: &str, fork_of: &str, picked: Option<&[String]>) -> Result<(), String> {
    let mut all = if fork_of.is_empty() { claude_mcp::project(machine, &crate::logs::mcp::shared_folder(machine, dir)) } else { claude_mcp::switches(fork_of) };
    all.extend(picked.into_iter().flatten().map(|n| (n.clone(), json!(true))));
    if all.is_empty() {
        return Ok(());
    }
    claude_mcp::keep(sid, all)
}

impl Hub {
    /// Hosted session `sid` running, started again if it was resting: its servers are its agent's to say. Up to a few
    /// seconds: call it off the main thread.
    pub(crate) fn mcp_awake(&self, sid: &str) -> Result<(), String> {
        if self.hosted_for(sid).running(sid) {
            return Ok(());
        }
        let origin = self.hosted_origin(sid).ok_or("only a hosted session's servers can be changed from here")?;
        let gate = self.typing_gate(sid);
        let _typing = super::send::wait_turn(&gate, true)?;
        let woken = self.wake_hosted(&origin);
        self.start_slot_free(sid);
        woken.map_err(|e| format!("Couldn't start it to ask: {e}"))?;
        mcp_log::step(sid, "*", "list", "it was resting: started again to be asked");
        self.write(|st| st.mcp.woken.insert(sid.to_string(), now_ms()));
        Ok(())
    }

    /// A change to `sid`'s servers starts: under way until what this gives is dropped.
    pub(crate) fn mcp_change(&self, sid: &str) -> Changing<'_> {
        self.write(|st| *st.mcp.changing.entry(sid.to_string()).or_default() += 1);
        Changing(self, sid.to_string())
    }

    /// Whether the project of `o` has `server` on right now, before a switch to `on`: what its other sessions would
    /// start with. Another machine's settings aren't read for this: there, it's what the switch changes it from.
    pub(crate) fn mcp_project_has_on(&self, o: &Origin, server: &str, on: bool) -> bool {
        if !o.machine.is_empty() {
            return !on;
        }
        !crate::logs::mcp::off_in_project(&o.cwd).iter().any(|n| n == server)
    }

    /// You switched `server` of session `o` to `on`: kept for its every start, and for the project's new sessions.
    /// `was_on`: whether the project had it on before, which its other open sessions keep, a running one what it has.
    pub(crate) fn mcp_switched(&self, o: &Origin, server: &str, on: bool, was_on: bool) -> Result<(), String> {
        claude_mcp::set(&o.session_id, server, on)?;
        claude_mcp::set_project(&o.machine, &project_of(o), server, on)?;
        self.mcp_others_keep(o, server, was_on)
    }

    /// The other open sessions of `o`'s project keep `server` as it was for them.
    pub(crate) fn mcp_others_keep(&self, o: &Origin, server: &str, was_on: bool) -> Result<(), String> {
        let project = project_of(o);
        let others: Vec<Origin> = self.read(|st| st.sessions.all().into_iter().map(|s| s.origin).filter(|x| x.hosted && x.harness == "claude" && x.machine == o.machine && x.session_id != o.session_id).collect());
        for x in others {
            let sid = x.session_id.clone();
            if claude_mcp::switches(&sid).contains_key(server) || project_of(&x) != project {
                continue;
            }
            claude_mcp::set(&sid, server, was_on)?;
            // One running may have it otherwise (the project's changed since it started): it says so itself.
            if self.hosted_for(&sid).running(&sid) {
                let server = server.to_string();
                self.later(0, move |h| {
                    let now = h.hosted().control(&sid, json!({ "subtype": "mcp_status" })).ok().and_then(|v| crate::ipc::mcp_status_of(&v, &server));
                    if let Some(now) = now.filter(|s| (s != "disabled") != was_on) {
                        let _ = claude_mcp::set(&sid, &server, now != "disabled");
                    }
                });
            }
        }
        Ok(())
    }

    /// Claude Code session `sid` just started: it's given its switches where it has them otherwise (`mcp_give`).
    pub(super) fn mcp_after_start(&self, agent: Agent, sid: &str) {
        if agent != Agent::Claude {
            return;
        }
        self.mcp_started(sid);
        if !claude_mcp::switches(sid).is_empty() {
            let sid = sid.to_string();
            self.later(0, move |h| h.mcp_give(&sid, now_ms()));
        }
    }

    /// The servers `sid` has on or off by a switch of yours, set so: ones its project has otherwise, and ones that
    /// weren't listed yet when it was told as it started (a claude.ai connector, up to 6 s later on a machine), looked
    /// for again until `LISTED_BY` after `since`.
    fn mcp_give(&self, sid: &str, since: u64) {
        let Ok(status) = self.hosted().control(sid, json!({ "subtype": "mcp_status" })) else { return };
        let mut unlisted = false;
        for (server, on) in claude_mcp::switches(sid) {
            let on = on == json!(true);
            match crate::ipc::mcp_status_of(&status, &server) {
                None => unlisted = true,
                Some(s) if (s != "disabled") != on => {
                    let _change = self.mcp_change(sid);
                    let said = self.hosted().control(sid, json!({ "subtype": "mcp_toggle", "serverName": server, "enabled": on }));
                    mcp_log::step(sid, &server, if on { "on" } else { "off" }, &format!("as you had it, as it started: {}", said.map_or_else(|e| e, |_| "done".into())));
                    if let Some(o) = self.hosted_origin(sid).filter(|_| on) {
                        self.mcp_waits(&o, &server);
                    }
                }
                Some(_) => {}
            }
        }
        if unlisted && now_ms() < since + super::mcp_truth::LISTED_BY {
            let sid = sid.to_string();
            self.later(1000, move |h| h.mcp_give(&sid, since));
        }
    }
}
