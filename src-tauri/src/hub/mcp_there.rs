//! The MCP servers this Mac has for a session's project that its machine doesn't (#2070): said in its list with what's
//! missing, and set up there on your word when nothing of yours has to be copied for it (logs/mcp/there.rs says which).

use super::*;
use crate::ipc::mcp_log;
use crate::logs::mcp::{absent_there, Absent};
use crate::machines;
use crate::model::Origin;
use serde_json::{json, Value};

/// How long a program found (or not) on a machine is taken as so.
const LOOKED_FOR: u64 = 60_000;

/// The programs looked for on each machine: whether it was there, and when that was asked.
fn looked() -> &'static std::sync::Mutex<HashMap<(String, String), (bool, u64)>> {
    static L: std::sync::OnceLock<std::sync::Mutex<HashMap<(String, String), (bool, u64)>>> = std::sync::OnceLock::new();
    L.get_or_init(Default::default)
}

/// Whether `program` is on the PATH sessions get on `machine`; None when it can't be asked.
fn has_program(machine: &str, program: &str) -> Option<bool> {
    let key = (machine.to_string(), program.to_string());
    if let Some((has, _)) = crate::locking::lock(looked(), "programs looked for").get(&key).filter(|(_, at)| now_ms() < at + LOOKED_FOR) {
        return Some(*has);
    }
    let m = machines::get(machine)?;
    let said = machines::run(&m.host, &format!("command -v {} >/dev/null 2>&1 && echo yes || echo no", machines::shq(program))).ok()?;
    let has = said.trim() == "yes";
    crate::locking::lock(looked(), "programs looked for").insert(key, (has, now_ms()));
    Some(has)
}

impl Hub {
    /// The servers this Mac has for `o`'s project that `status` (Claude Code's list there) lacks.
    fn mcp_absent(&self, o: &Origin, status: &Value) -> Vec<Absent> {
        let listed: Vec<(String, String)> = status["mcpServers"].as_array().into_iter().flatten()
            .map(|s| (s["name"].as_str().unwrap_or_default().to_string(), s.pointer("/config/url").and_then(Value::as_str).unwrap_or_default().to_string()))
            .collect();
        absent_there(self.rules_folder(o).as_deref(), &listed)
    }

    /// Those, for its list: `[{ name, why, can }]`, `can` when Cue can set it up there. None for a session on this Mac,
    /// or while it's still listing its own.
    pub(crate) fn mcp_missing(&self, o: &Origin, status: &Value) -> Vec<Value> {
        if o.machine.is_empty() || self.mcp_filling(&o.session_id) {
            return vec![];
        }
        let there = machines::display_name(&o.machine);
        self.mcp_absent(o, status).into_iter().map(|a| match self.mcp_cant(o, &a, &there) {
            Some(why) => json!({ "name": a.name, "why": why, "can": false }),
            None => json!({ "name": a.name, "why": format!("Not set up on {there}"), "can": true }),
        }).collect()
    }

    /// Why Cue can't set `a` up on `o`'s machine (`there`, as Cue shows it), if it can't.
    fn mcp_cant(&self, o: &Origin, a: &Absent, there: &str) -> Option<String> {
        if let Err(why) = &a.add {
            return Some(format!("Not on {there}: {why}"));
        }
        let program = a.program.as_deref()?;
        (has_program(&o.machine, program) == Some(false)).then(|| format!("Not on {there}: it needs {program}, which isn't installed there"))
    }

    /// Set `server` up on `sid`'s machine as this Mac has it, in Claude Code's own settings there (`claude mcp add`).
    /// Its session has it from its next start.
    pub(crate) fn mcp_set_up(&self, sid: &str, server: &str) -> Result<(), String> {
        let o = self.hosted_origin(sid).filter(|o| o.harness == "claude" && !o.machine.is_empty()).ok_or("only a Claude Code session on another machine can be given one")?;
        let m = machines::get(&o.machine).ok_or("that isn't one of your machines any more")?;
        let status = self.hosted().control(sid, json!({ "subtype": "mcp_status" }))?;
        let a = self.mcp_absent(&o, &status).into_iter().find(|a| a.name == server).ok_or_else(|| format!("{server} is there already, or this Mac doesn't have it any more: Refresh"))?;
        if let Some(why) = self.mcp_cant(&o, &a, &machines::display_name(&o.machine)) {
            return Err(why);
        }
        let words: Vec<String> = a.add.unwrap_or_default().iter().map(|w| machines::shq(w)).collect();
        let folder = crate::logs::mcp::shared_folder(&o.machine, &o.cwd);
        let said = machines::run(&m.host, &format!("cd -- {} && claude mcp add {} 2>&1 && echo CUE-ADDED", machines::remote_dir(&folder), words.join(" ")));
        let said = said.and_then(|s| if s.trim_end().ends_with("CUE-ADDED") { Ok(()) } else { Err(s.trim().to_string()) });
        mcp_log::step(sid, server, "set up", &said.as_ref().map_or_else(|e| format!("not done: {e}"), |()| format!("set up on {}", o.machine)));
        said.map_err(|e| format!("Claude Code there didn't take it: {e}"))
    }
}
