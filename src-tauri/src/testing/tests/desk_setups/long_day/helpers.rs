//! The long day's helpers: agents a session starts in the background, as Claude Code logs them. One started works on
//! until it reports, is stopped, or goes quiet by never writing again.

use super::play::Play;
use super::steps::{Step, What};
use super::truth::Helper;
use crate::hosted::HostedEvent;
use crate::testing::transcript::Transcript;
use serde_json::{json, Value};

/// What a session's helpers are all called when they aren't told apart.
const SAME: &str = "Review the fixes";

/// Helper `id`'s own log, beside its session's `log`.
fn own_log(log: &str, id: &str) -> Transcript {
    Transcript::at(crate::logs::steps::helper_path_for_test(log, id).unwrap())
}

/// A search and its result: a line written, nothing left open.
fn writes(log: &str, id: &str) {
    let a = own_log(log, id);
    let side = |kind: &str, content: Value| json!({ "type": kind, "isSidechain": true, "agentId": id, "message": { "content": content } });
    a.entry(side("assistant", json!([{ "type": "tool_use", "id": "g1", "name": "Grep", "input": { "pattern": "page" } }])));
    a.entry(side("user", json!([{ "type": "tool_result", "tool_use_id": "g1", "content": "Found 2 files" }])));
}

/// Claude Code's own result of a TaskStop, as it logs it.
fn stopped(log: &str, call: &str, h: &Helper) {
    let said = json!({ "message": format!("Successfully stopped task: {} ({})", h.id, h.desc), "task_id": h.id, "task_type": "local_agent" });
    Transcript::at(log).tool_use(call, "TaskStop", json!({ "task_id": h.id })).entry(json!({
        "type": "user", "toolUseResult": said, "message": { "content": [{ "type": "tool_result", "tool_use_id": call, "content": said.to_string() }] } }));
}

fn starts(p: &mut Play, sid: &str, log: &str, same: bool) {
    let k = p.t.next();
    let (id, desc) = (format!("helper{k}"), if same { SAME.to_string() } else { format!("Look into part {k}") });
    Transcript::at(log).background_agent(&id, &desc);
    writes(log, &id);
    p.touch(&desc);
    p.t.helpers_began.push((sid.into(), crate::clock::now_ms()));
    p.t.agents.entry(sid.into()).or_default().helpers.push(Helper { id, desc, lives: true, stopped: false });
}

pub(super) fn acts(p: &mut Play, s: Step) {
    let Some(sid) = p.holder(s.on) else { return };
    let Some(log) = p.d.w.hub().session_origin(&sid).map(|o| o.transcript_path).filter(|l| !l.is_empty()) else { return };
    if s.what == What::Helper {
        starts(p, &sid, &log, s.with % 2 == 1);
        return p.ends(&sid, "A helper is on it.");
    }
    let living: Vec<usize> = p.t.agents[&sid].helpers.iter().enumerate().filter(|(_, h)| h.lives).map(|(i, _)| i).collect();
    let at = living[s.with % living.len()];
    let h = p.t.agents[&sid].helpers[at].clone();
    p.touch(&h.desc);
    match s.what {
        What::HelperWrites => writes(&log, &h.id),
        What::HelperEnds => {
            p.t.agents.get_mut(&sid).unwrap().helpers[at].lives = false;
            // Its report wakes its session, which goes on with it.
            let text = Transcript::at(&log).task_done(&h.id);
            p.d.w.hosted_says(&sid, HostedEvent::TurnStarted);
            p.d.w.hosted_says(&sid, HostedEvent::Taken { text });
            p.begins(&sid);
        }
        _ => {
            if !p.t.agents[&sid].mid_turn {
                p.d.w.hosted_says(&sid, HostedEvent::TurnStarted);
                p.begins(&sid);
            }
            let call = format!("stop{}", p.t.next());
            stopped(&log, &call, &h);
            let helper = &mut p.t.agents.get_mut(&sid).unwrap().helpers[at];
            (helper.lives, helper.stopped) = (false, true);
            if s.with % 2 == 1 {
                starts(p, &sid, &log, h.desc == SAME);
            }
            p.ends(&sid, "I stopped that helper.");
        }
    }
}
