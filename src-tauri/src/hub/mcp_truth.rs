//! What a Claude Code session's own word about its MCP servers leaves out (#2070), found on real machines:
//! - its claude.ai connectors aren't in its list at once: up to 6 s after it starts on a machine (longest while its
//!   sign-in there is renewed). Until `LISTED_BY` the list is still filling, and a server it doesn't know may be coming.
//! - a connector nobody signed in to reads "connected" once it's turned off and on again, or reconnected, and only
//!   refuses each call. So one turned on is checked with a Claude Code started for a moment (hosted/connectors.rs),
//!   and said to need its sign-in until that finds it signed in to.

use super::*;
use crate::hosted::claude_mcp;
use crate::ipc::mcp_log;
use crate::model::Origin;
use serde_json::{json, Value};

/// By how long after its start a session has listed all it has.
pub(super) const LISTED_BY: u64 = 15_000;
/// How often a sign-in under way is checked, and how long it's waited for.
const CHECK_EVERY: u64 = 8_000;
/// How long a connector found signed in to isn't checked again.
const SIGNED_FOR: u64 = 10 * 60_000;

/// Whether `server` is one of your claude.ai account's.
fn connector(server: &str) -> bool {
    server.starts_with("claude.ai ")
}

impl Hub {
    /// Claude Code session `sid` just started: what it says of its connectors now is right.
    pub(super) fn mcp_started(&self, sid: &str) {
        self.write(|st| {
            st.mcp.started.insert(sid.to_string(), now_ms());
            st.mcp.signing.remove(sid);
        });
        claude_mcp::forget_waits(sid);
    }

    /// Whether `sid` may still be about to list more servers.
    pub(crate) fn mcp_filling(&self, sid: &str) -> bool {
        self.read(|st| st.mcp.started.get(sid).is_some_and(|at| now_ms() < at + LISTED_BY))
    }

    /// Wait for `sid`, just started, to list `server`: whether it does.
    pub(crate) fn mcp_listed(&self, sid: &str, server: &str) -> bool {
        self.mcp_filling(sid) && crate::clock::within(LISTED_BY, 500, || self.hosted().control(sid, json!({ "subtype": "mcp_status" })).is_ok_and(|v| crate::ipc::mcp_status_of(&v, server).is_some()))
    }

    /// Whether `server` of session `o`, which says it's connected, still waits for a sign-in: kept for its list. Up to
    /// 15 s for a claude.ai connector not checked lately; any other server's own word is right.
    pub(crate) fn mcp_waits(&self, o: &Origin, server: &str) -> bool {
        let sid = o.session_id.as_str();
        let key = (o.machine.clone(), server.to_string());
        if !connector(server) || self.read(|st| st.mcp.signed.get(&key).is_some_and(|at| now_ms() < at + SIGNED_FOR)) {
            return false;
        }
        let found = self.hosted().connectors(&o.machine).map(|all| all.into_iter().find(|(n, _)| n == server).map(|(_, waits)| waits));
        mcp_log::step(sid, server, "check", &match &found {
            Ok(Some(true)) => "it waits for a sign-in on claude.ai".to_string(),
            Ok(Some(false)) => "it's signed in to".to_string(),
            Ok(None) => "a new Claude Code doesn't list it".to_string(),
            Err(e) => format!("couldn't be checked: {e}"),
        });
        let waits = found.ok().flatten().unwrap_or_else(|| claude_mcp::waits(sid).iter().any(|n| n == server));
        let _ = claude_mcp::set_waits(sid, server, waits);
        if !waits {
            self.write(|st| st.mcp.signed.insert(key, now_ms()));
        }
        waits
    }

    /// Its sign-in page on claude.ai was opened from `sid`'s list: checked as the list is asked, until it's done.
    pub(crate) fn mcp_signing(&self, sid: &str, server: &str) {
        if connector(server) {
            self.write(|st| {
                let s = st.mcp.signing.entry(sid.to_string()).or_default();
                s.0.retain(|n| n != server);
                s.0.push(server.to_string());
                s.1 = now_ms();
            });
        }
    }

    /// The connectors being signed in to from `o`'s list, checked again if it's time: one that's done is connected
    /// (Claude Code doesn't notice by itself).
    pub(crate) fn mcp_signed_by_now(&self, o: &Origin) {
        let sid = o.session_id.as_str();
        let due: Vec<String> = self.write(|st| {
            let Some(s) = st.mcp.signing.get_mut(sid).filter(|s| now_ms() >= s.1 + CHECK_EVERY) else { return vec![] };
            s.1 = now_ms();
            s.0.clone()
        });
        for server in due.into_iter().filter(|s| !self.mcp_waits(o, s)) {
            let said = self.hosted().control(sid, json!({ "subtype": "mcp_reconnect", "serverName": server }));
            mcp_log::step(sid, &server, "sign-in", &format!("signed in on claude.ai, reconnected: {}", said.map_or_else(|e| e, |_| "done".into())));
            self.write(|st| {
                if let Some(s) = st.mcp.signing.get_mut(sid) {
                    s.0.retain(|n| *n != server);
                }
                st.mcp.signing.retain(|_, s| !s.0.is_empty());
            });
        }
    }

    /// `list` (ipc/mcp_live.rs `rows`) of session `sid` put right: a connector known to wait for its sign-in says so.
    pub(crate) fn mcp_put_right(&self, sid: &str, list: &mut Value) {
        let waits = claude_mcp::waits(sid);
        for r in list["servers"].as_array_mut().into_iter().flatten().filter(|r| r["status"] == "connected" && waits.iter().any(|n| r["name"] == n.as_str())) {
            r["status"] = json!("needs-auth");
            r["tools"] = json!([]);
        }
    }
}
