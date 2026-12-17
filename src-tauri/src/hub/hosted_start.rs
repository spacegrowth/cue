//! What a hosted session's agent starts with (hosted.rs `run_hosted`): its arguments, the prompt it has appended, a
//! Desk lead's skills, and the allowed commands a session on a machine gets from this Mac.

use super::*;
use crate::hosted::Agent;

/// What a hosted session's Claude starts with beyond its conversation.
#[derive(Clone, Debug, Default)]
pub struct HostedStart {
    /// As + New session's Permissions names it; empty: the agent's own default.
    pub permissions: String,
    /// More arguments (an MCP selection, a model), each whole.
    pub args: Vec<String>,
    /// For an agent that takes its model in what Cue sends it rather than as an argument (Codex). None: its own.
    pub model: Option<String>,
}

/// Claude Code's flag that starts it in fast mode.
pub(crate) fn fast_mode() -> [String; 2] {
    ["--settings".to_string(), r#"{"fastMode":true}"#.to_string()]
}

impl Hub {
    /// Where a Desk lead's rules for rarer situations are, as skills it opens when one comes up (#1031): a plugin in
    /// Cue's folder, for a Claude here. None: not a lead, or one that can't load it (another machine, or it couldn't be
    /// written), which is given them all.
    pub(super) fn desk_skills_dir(&self, agent: Agent, origin: &Origin) -> Option<std::path::PathBuf> {
        match self.desk_skill(&origin.session_id) {
            Some(_) if agent == Agent::Claude && origin.machine.is_empty() => crate::desk::lead_skills::plugin_in(&crate::server::cue_dir())
                .map_err(|e| eprintln!("cue: desk: the lead's skills weren't written, so it's given them whole: {e}")).ok(),
            _ => None,
        }
    }

    /// The prompt a hosted session's agent starts with appended (`with_plugin`: its Desk skills are a plugin).
    pub(super) fn hosted_skill(&self, origin: &Origin, with_plugin: bool) -> String {
        // A Claude lead starts with the team skill (team_out.rs), new or resumed: merged into a prompt you append; with
        // what its project counts one-way (Ask me before, desk/one_way.rs), as the setting is at this start.
        // A project's Desk lead (desk/hub/lead/run.rs) gets the Desk's instructions instead: it only hands work out, so no crew.
        let kinds = crate::desk::one_way::kinds(&super::crew_log::project_shown_for(origin));
        let skill = match self.desk_skill(&origin.session_id) {
            // A Pi or Codex lead's rules go with its messages (desk_summary); another Pi or Codex gets the lines Cue
            // reads and its crew lines (#1683, #1711).
            Some(_) if matches!(origin.harness.as_str(), "pi" | "codex") => return String::new(),
            None if matches!(origin.harness.as_str(), "pi" | "codex") => [super::team::out::PI_SKILL.to_string(), crate::desk::one_way::ask_first(&kinds)].join("\n").trim_end().to_string(),
            Some(desk) => {
                let rules = if with_plugin { desk.to_string() } else { crate::desk::lead_skills::whole() };
                [rules, crate::desk::one_way::ask_first(&kinds)].join("\n").trim_end().to_string()
            }
            // With its Desk's crew rule (#943): off, or the most teammates at once.
            None => {
                let crew = self.read(|st| super::team::crew_set::crew_now(st, &origin.session_id));
                let rule = super::team::out::crew_rule(&crew);
                let skill = super::team::out::skill_for(&kinds);
                if rule.is_empty() { skill } else { format!("{skill}\n{rule}") }
            }
        };
        // Your name (owner.rs), so what it writes about you uses it.
        let told = crate::owner::told_line();
        if told.is_empty() { skill } else { format!("{skill}\n{}", told.trim_end()) }
    }

    /// A hosted session's agent's arguments: `with`'s, its prompt `skill`, its name, fast mode for a lead, and the
    /// Desk skills' plugin `desk_skills`.
    pub(super) fn hosted_args(&self, agent: Agent, origin: &Origin, with: &HostedStart, skill: &str, desk_skills: Option<&std::path::Path>) -> Vec<String> {
        let mut args = super::team::out::with_skill(agent, &with.args, skill);
        // Its name in Claude Code's own list (what other sessions message it by, /resume): the one Cue shows,
        // unless it's given one here already (a fork's). Without it, Claude makes one up ("cue-5b").
        if agent == Agent::Claude && !args.iter().any(|a| a == "-n" || a == "--name") {
            let name = self.session_name(&origin.session_id);
            if !name.trim().is_empty() {
                args.extend(["-n".to_string(), name.trim().to_string()]);
            }
        }
        // A Desk lead runs in fast mode: turned on as it starts or resumes (hosted, Claude Code turns it on only when
        // its settings say so), and left to it after that. Other sessions start as they are.
        if agent == Agent::Claude && self.desk_skill(&origin.session_id).is_some() {
            args.extend(fast_mode());
        }
        if let Some(dir) = desk_skills {
            args.extend(["--plugin-dir".to_string(), dir.to_string_lossy().into_owned()]);
        }
        // On another machine (#1246): the commands you allowed on this Mac (yours and the project's), safe ones only.
        if agent == Agent::Claude && !origin.machine.is_empty() {
            super::machine_rules::add_settings(&mut args, &self.machine_rules(origin).allow);
        }
        args
    }

    /// The allowed commands a Claude Code session on a machine gets from this Mac (machine_rules.rs): yours, and its
    /// project's here when this Mac has the project's folder (`rules_folder`).
    pub(crate) fn machine_rules(&self, origin: &Origin) -> super::machine_rules::Shared {
        super::machine_rules::for_machine(self.rules_folder(origin).as_deref().map(std::path::Path::new))
    }

    /// The folder on this Mac of the project a session works for (#1257): by its Desk (the one it leads, or the item it
    /// holds: its repository's when routed to another, else the Desk's folder), never by its folder's name on the
    /// machine, which can differ from this Mac's; a session on no Desk, by its folder's name.
    pub(crate) fn rules_folder(&self, origin: &Origin) -> Option<String> {
        let sid = origin.session_id.as_str();
        let (desk, repo) = self.read(|st| {
            let held = st.desk.items.iter().find(|i| i.holder.as_ref().is_some_and(|h| h.sid == sid));
            let repo = held.and_then(|i| i.in_repo.as_ref()).map(|r| r.repo.clone());
            (st.desk.lead_of(sid).or_else(|| held.map(|i| i.project.clone())), repo)
        });
        repo.or_else(|| self.desk_folder(&desk.unwrap_or_else(|| super::crew_log::project_shown_for(origin))))
    }
}
