//! A Desk's lead moved to another machine, to a folder of the project there that Claude Code hasn't been trusted in
//! for Cue (#2106, found by #2100). Hosted Claude Code never asks "Do you trust the files in this folder?", so Cue asks
//! you, as + New does (hub/starting.rs UNTRUSTED): one card in the lead's chat. The lead moves only on your Trust and
//! move; Don't move it, or any other answer, leaves the lead and Lead runs on where they were, the lead told why. Neither
//! Cue nor the lead ever takes the trust for granted. The question is kept in Cue's settings (`desk.lead_trust`: Desk →
//! { machine, folder, dir, said }) until answered, so it's asked again after a restart.

use crate::desk::hub::landing::health;
use crate::desk::hub::prelude::*;

/// What marks the card, in its tool_input: { desk, machine, dir }.
pub(crate) const KEY: &str = "desk_lead_trust";
pub(crate) const YES: &str = "Trust and move";
pub(crate) const NO: &str = "Don't move it";
const SAVED: &str = "desk.lead_trust";

/// Every kept question, by Desk.
fn kept_all() -> serde_json::Map<String, Value> {
    crate::config::load().pointer("/desk/lead_trust").and_then(Value::as_object).cloned().unwrap_or_default()
}

/// Desk `desk`'s kept question set to `v`, or taken away.
fn keep(desk: &str, v: Option<Value>) {
    let saved = crate::config::update_with(SAVED, |c| {
        let mut all = c.pointer("/desk/lead_trust").and_then(Value::as_object).cloned().unwrap_or_default();
        match v {
            Some(v) => all.insert(desk.to_string(), v),
            None => all.remove(desk),
        };
        Ok((Some(Value::Object(all)), ()))
    });
    if let Err(e) = saved {
        eprintln!("cue: desk: {desk}'s question about trusting its lead's folder wasn't kept: {e}");
    }
}

/// Settings, Lead runs on (#1719): `desk_set_lead_machine`, and when Claude Code hasn't been trusted in the folder
/// there, you asked in the lead's chat instead ({ asked: <folder> }): nothing moves until your yes.
pub(crate) fn desk_set_lead_machine_asking(h: &Arc<Hub>, desk: &str, machine: &str, folder: &str, trust: bool) -> Result<Value, String> {
    match super::lead_place::desk_set_lead_machine(h, desk, machine, folder, trust) {
        Err(e) if !trust && e.starts_with(crate::hub::UNTRUSTED) => {
            let dir = e[crate::hub::UNTRUSTED.len()..].to_string();
            h.desk_lead_trust_ask(desk, machine, folder, &dir, None);
            Ok(json!({ "asked": dir }))
        }
        r => r,
    }
}

impl Hub {
    /// Desk `desk`'s lead's move to `machine` (its copy at `folder`, "" for the one Cue knows) stopped at folder `dir`
    /// there not being trusted: kept, and you asked. `said`: Cue's line about the change, sent once it has moved.
    pub(crate) fn desk_lead_trust_ask(&self, desk: &str, machine: &str, folder: &str, dir: &str, said: Option<String>) {
        keep(desk, Some(json!({ "machine": machine, "folder": folder, "dir": dir, "said": said })));
        self.desk_lead_trust_card(desk);
    }

    /// Desk `desk`'s kept question, put up in its lead's chat unless it's open already.
    fn desk_lead_trust_card(&self, desk: &str) {
        // Answered yes already: its move is under way, not asked again.
        let Some(a) = kept_all().get(desk).cloned().filter(|a| a["yes"] != true) else { return };
        if self.read(|st| st.items.iter().any(|i| i.status == "pending" && i.tool_input[KEY]["desk"] == desk)) {
            return;
        }
        let Some(origin) = self.desk_lead_sid(desk).and_then(|l| self.session_origin(&l)) else { return };
        let (machine, dir) = (a["machine"].as_str().unwrap_or_default(), a["dir"].as_str().unwrap_or_default());
        let (name, here) = (health::shown(machine), health::shown(&origin.machine));
        let options = json!([
            { "label": YES, "description": format!("Cue and Claude Code both trust {dir} on {name}, as if you'd trusted it there yourself, so the new lead isn't asked again; this Desk's lead moves there once its turn ends, with its last reply.") },
            { "label": NO, "description": format!("Nothing is trusted. The lead stays on {here}.") },
        ]);
        let question = format!("Move this Desk's lead to {name}? Claude Code hasn't been trusted in {dir} there. Yes trusts only that folder, on {name} only, for both Cue and Claude Code: trust it?");
        let input = json!({ "questions": [{ "question": question, "header": "", "options": options, "multiSelect": false }], KEY: { "desk": desk, "machine": machine, "dir": dir } });
        let before = self.read(|st| st.sessions.state(&origin.session_id));
        let ask = NewAsk { kind: "question".into(), tool_name: "AskUserQuestion".into(), tool_input: input, suggestions: Value::Null, context: vec![], agent_id: String::new() };
        let _ = self.add_ask(origin.clone(), ask);
        // Cue asks, not the lead: it goes on as it was.
        if let Some(state) = before.filter(|s| !s.is_empty() && s != "deciding") {
            self.write(|st| st.sessions.mark(&origin, &state, None));
            self.changed();
        }
    }

    /// Card `id` answered with `d`: Trust and move moves the lead (once its turn ends), anything else leaves it where
    /// it is, the lead told. False for any other card.
    pub(crate) fn desk_lead_trust_answered(&self, id: &str, d: &Decision) -> bool {
        let Some((sid, desk)) = self.read(|st| st.items.iter().find(|i| i.id == id && i.status == "pending").and_then(|i| Some((i.origin.session_id.clone(), i.tool_input[KEY]["desk"].as_str()?.to_string())))) else { return false };
        let answer = d.answers.as_ref().and_then(|a| a.as_object()).and_then(|a| a.values().next()).and_then(|v| v.as_str()).map(|a| crate::desk::parse::plain_choice(a).to_string());
        let yes = d.behavior != "deny" && answer.as_deref() == Some(YES);
        self.close_trust_card(id, &sid, &format!("answered: {}", if yes { YES } else { NO }));
        let Some(a) = kept_all().get(&desk).cloned().filter(|a| a["yes"] != true) else { return true };
        keep(&desk, None);
        let s = |k: &str| a[k].as_str().unwrap_or_default().to_string();
        let (machine, folder, dir) = (s("machine"), s("folder"), s("dir"));
        let back = self.read(|st| super::lead_place::lead_machine(st, &desk));
        let said = |h: &Hub, words: String| {
            if let Err(e) = h.tell(&sid, &words, crate::sessions::Kind::Answer) {
                eprintln!("cue: desk: {desk}'s lead wasn't told about its move: {e}");
            }
        };
        if !yes {
            said(self, format!("The user didn't trust {dir} on {}, so you stay on {}, and Lead runs on says so. Don't ask to move again unless they do.", health::shown(&machine), health::shown(&back)));
            return true;
        }
        // Your yes: Lead runs on saved, and the move goes ahead as its turn ends, trusting the folder for Cue and
        // Claude Code then. The yes is kept until the move is over, so a restart meanwhile carries it on.
        match super::lead_place::prepare(self, &desk, &machine, &folder) {
            Ok(()) => {
                self.changed();
                keep(&desk, Some(json!({ "yes": true, "machine": machine, "dir": dir, "said": a["said"], "back": back })));
                self.write(|st| st.desk.run.lead_trust_moving.insert(desk.clone()));
                self.desk_lead_move(&desk, a["said"].as_str().map(str::to_string), back, Some(dir));
            }
            Err(e) => said(self, format!("Couldn't move this Desk's lead to {} ({e}): you stay on {}.", health::shown(&machine), health::shown(&back))),
        }
        true
    }

    /// From the Desk's lead tick: a kept question with no card open (Cue restarted) is asked again, and a move you
    /// said yes to that a restart cut off goes ahead again, still only for that folder on that machine.
    pub(crate) fn desk_lead_trust_tick(&self) {
        for (desk, a) in kept_all() {
            if a["yes"] != true {
                self.desk_lead_trust_card(&desk);
                continue;
            }
            let lead_machine = self.read(|st| st.desk.spaces.get(&desk).map(|_| super::lead_place::lead_machine(st, &desk)));
            let (machine, dir) = (a["machine"].as_str().unwrap_or_default(), a["dir"].as_str().unwrap_or_default().to_string());
            // Lead runs on changed since (or the Desk is gone): that yes doesn't carry over to it.
            if lead_machine.as_deref() != Some(machine) {
                keep(&desk, None);
                continue;
            }
            if self.write(|st| st.desk.run.lead_trust_moving.insert(desk.clone())) {
                self.desk_lead_move(&desk, a["said"].as_str().map(str::to_string), a["back"].as_str().unwrap_or_default().to_string(), Some(dir));
            }
        }
    }

    /// Desk `desk`'s move on your yes is over, moved or not: the yes is used up.
    pub(crate) fn desk_lead_trust_used(&self, desk: &str) {
        self.write(|st| st.desk.run.lead_trust_moving.remove(desk));
        if kept_all().get(desk).is_some_and(|a| a["yes"] == true) {
            keep(desk, None);
        }
    }
}
