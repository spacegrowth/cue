//! The Desk lead's rules for rarer situations, as skills it opens when one comes up (#1031). Its core (LEAD_SKILL,
//! lead_skills/core.md) goes with every start and names each skill; the skills are a plugin Cue writes into its own
//! folder and starts the lead's Claude with (`--plugin-dir`), so it reads one only when it needs it. A lead that
//! can't open them (another agent, another machine, a session made the lead while running) is sent them whole, and
//! any lead can ask for one with `SHOW: rules <name>`.

use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

/// One skill: its name (desk:<name>), when to open it, and its text.
pub(crate) struct Skill {
    pub name: &'static str,
    pub about: &'static str,
    pub body: &'static str,
}

/// The plugin's name: the lead opens a skill as desk:<name>. Not "cue-desk" (#1238): a lead of another project read
/// that as Cue's own Desk and talked about it there.
pub(crate) const PLUGIN: &str = "desk";

pub(crate) const SKILLS: &[Skill] = &[
    Skill { name: "landing", about: "Use before changing how work lands on the Desk or any Desk setting (model, machines, branch, Away, limits, project folder, lands on, lead runs on, install after, who commits: yours to decide, saved at once with Undo; Ask me before, build folders and Lead hands work off: asking less only on the user's own words), or installing (LANDS:, WAY:, INSTALL:), or to unstick an item finishing, landing or waiting for a copy (LAND FIRST:, COPY FIRST:, TAKE COPY:, START:), or to put back files an item left changed in the shared folder (PUT BACK:).", body: include_str!("lead_skills/landing.md") },
    Skill { name: "machines", about: "Use before routing an item to another of the user's machines or another repository (ROUTE … on: / repo:), or keeping work on a branch off main (COPY:), or when Cue says a machine is low on disk or your Desk block says you run on another machine or stand in for a lead that does.", body: include_str!("lead_skills/machines.md") },
    Skill { name: "other-desks", about: "Use when work touches code another Desk on this repository may touch, or to talk with, move an item to, or disagree with another Desk's lead (HOLD:, UNHOLD:, TELL DESK:, TELL DESKS:, MOVE:, DISAGREE:), or to hand a problem you found in another project to the Desk that owns it (FINDING:).", body: include_str!("lead_skills/other_desks.md") },
    Skill { name: "pause-park", about: "Use before pausing, parking or resuming an item in any state or the whole Desk, or keeping a session's context (PAUSE:, RESUME:, PARK:, UNPARK:, CONTEXT:).", body: include_str!("lead_skills/pause_park.md") },
    Skill { name: "picks", about: "Use when an item asks the user to pick an option, they picked one in your chat, an item has designs, or items are pieces of one big feature (IF PICKED:, PICKED:, DESIGNS:, FEATURE:).", body: include_str!("lead_skills/picks.md") },
    Skill { name: "loops", about: "Use before drafting a loop the user asks for (LOOP:).", body: include_str!("lead_skills/loops.md") },
    Skill { name: "crew", about: "Use before handing a quick job (a lookup, a merge, cleaning up, checking a release) to a crew member instead of a new session, or when Cue refused your own change with \"hand it to your crew or route it\" (CREW:, CREW TO:, CREW STOP:).", body: include_str!("lead_skills/crew.md") },
];

/// Skill `name`'s text (with or without desk:, or the cue-desk: a lead started before #1238 knows), for SHOW: rules.
pub(crate) fn body(name: &str) -> Option<&'static str> {
    let n = name.trim().trim_matches(['`', '*', '.', ',']).to_ascii_lowercase();
    let n = n.strip_prefix("cue-desk:").or_else(|| n.strip_prefix("desk:")).unwrap_or(&n).replace('_', "-");
    SKILLS.iter().find(|s| s.name == n).map(|s| s.body)
}

/// The core with every skill after it: for a lead that can't open them.
pub(crate) fn whole() -> String {
    let mut out = crate::desk::LEAD_SKILL.trim_end().to_string();
    for s in SKILLS {
        out.push_str("\n\n");
        out.push_str(s.body.trim_end());
    }
    out
}

/// The plugin folder in `root` (Cue's own folder), written when what's there differs: its path.
pub(crate) fn plugin_in(root: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let dir = root.join("desk-skills");
    let mut files = vec![(dir.join(".claude-plugin/plugin.json"), serde_json::json!({
        "name": PLUGIN,
        "description": "How a Desk lead works in rarer situations",
    }).to_string())];
    for s in SKILLS {
        files.push((dir.join("skills").join(s.name).join("SKILL.md"), format!("---\nname: {}\ndescription: {}\n---\n\n{}", s.name, s.about, s.body)));
    }
    for (path, text) in files {
        if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(dir)
}

/// Leads started with the plugin, while Cue runs: their Desk blocks carry the core alone.
fn with_plugin() -> &'static Mutex<HashSet<String>> {
    static W: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    W.get_or_init(Mutex::default)
}

/// Session `sid` was started with the plugin (true) or without it.
pub(crate) fn mark(sid: &str, on: bool) {
    let mut w = crate::locking::lock(with_plugin(), "desk skills plugin");
    if on {
        w.insert(sid.to_string());
    } else {
        w.remove(sid);
    }
}

/// Session `sid` can open the Desk skills.
pub(crate) fn has_plugin(sid: &str) -> bool {
    crate::locking::lock(with_plugin(), "desk skills plugin").contains(sid)
}

/// The rules a lead `sid` is sent in its Desk block: the core when it has the skills, else all of them.
pub(crate) fn rules_for(sid: &str) -> String {
    if !sid.is_empty() && has_plugin(sid) { crate::desk::LEAD_SKILL.to_string() } else { whole() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skill_is_named_in_the_core_and_found_by_its_name() {
        for s in SKILLS {
            assert!(crate::desk::LEAD_SKILL.contains(&format!("- {}: ", s.name)), "{} isn't named in the core", s.name);
            assert_eq!(body(s.name), Some(s.body));
            assert_eq!(body(&format!("desk:{}", s.name)), Some(s.body));
            assert_eq!(body(&format!("cue-desk:{}", s.name)), Some(s.body), "a lead started before the rename");
            assert!(s.body.starts_with("# "), "{}", s.name);
        }
        assert!(body("nothing").is_none());
        assert!(whole().contains("LOOP: <project>") && !crate::desk::LEAD_SKILL.contains("LOOP: <project>"));
    }

    /// A Pi or Codex lead moving an item to a stronger model (#1713) is told where its models' names come from (its
    /// own agent's list, which a refused route repeats), not a model line its Desk block doesn't have.
    #[test]
    fn a_pi_or_codex_lead_names_a_stronger_model_from_its_own_agents_list() {
        let core = crate::desk::LEAD_SKILL;
        assert!(core.contains("name a stronger model of your own agent's, as pi --list-models or Codex's /model names it, never a Claude one"), "the rule is in the lead's core");
        assert!(!core.contains("as your Desk block's model line names them"), "the block names no strongest model");
    }

    /// The lead's words show in your chat (docs/rules rule 1, line 3), so on a routine notice of Cue's it writes none
    /// (#1389: "Nothing to do." to each "Told:" and finish notice showed as messages of its own).
    #[test]
    fn the_lead_is_told_to_write_nothing_to_a_notice_that_needs_nothing() {
        let core = crate::desk::LEAD_SKILL;
        assert!(core.contains("end your turn without writing anything") && core.contains("never write \"Nothing to do.\""), "the rule is in the lead's core");
    }

    /// A reply to a turn only Cue started goes to Activity whole (#1439, #1624: TO YOU taken away): the core says so,
    /// names no TO YOU line, and says how a question asked for you comes back.
    #[test]
    fn the_lead_is_told_its_replies_to_cue_go_to_activity_whole() {
        let core = crate::desk::LEAD_SKILL;
        assert!(core.contains("goes to the Desk's Activity") && core.contains("no line of it reaches them"), "the rule is in the lead's core");
        assert!(!core.contains("TO YOU"), "no TO YOU line");
        assert!(core.contains("a session's TO LEAD answer to a NOTE you sent while answering them"));
        // Every answer to what it asked for you, crew's and another Desk's too, however late (#2027).
        assert!(core.contains("your crew member's report or stop, after CREW or CREW TO") && core.contains("another Desk's lead's answer to your TELL DESK") && core.contains("When none comes in a day, Cue tells you so"));
        assert!(core.contains("Queued, Started and \"No question waits\" answers carry nothing on"));
    }

    /// The lead chat's "Needs you" strip and its line under the header (#1625) already say what waits and where things
    /// are, so the core tells the lead not to say it again (how short its answers are is #1626's rule, below).
    #[test]
    fn the_lead_is_told_what_its_chat_page_already_shows() {
        let core = crate::desk::LEAD_SKILL;
        assert!(core.contains("the \"Needs you\" strip above where they type") && core.contains("never ask the same thing again while it's open"));
        assert!(core.contains("the line under the header shows what is at work"));
    }

    /// Answers to you have a hard shape (#1626, docs/reviews/desk-lead-chat-plan.md step 4): the answer first, at most
    /// three more lines, no headings or bold lists, detail on the item. The old softer "a line or two" is gone.
    #[test]
    fn the_lead_is_told_answers_to_you_are_short() {
        let core = crate::desk::LEAD_SKILL;
        // How long is the user's setting (#1741, reply_style.rs): the rule says so first, and holds under Short.
        let rule = core.lines().find(|l| l.starts_with("How long your answers are is the user's setting")).expect("the rule has its own paragraph");
        for want in ["the How you write line of your Desk block", "Under Short + full, the detail you would have written goes after the line <!-- full reply -->", "Under Full, answer as fully as the question needs", "every answer to the user has one shape", "the answer itself in its first line", "at most three more lines", "No headings, no bold, no bullet or numbered lists", "stays on the item"] {
            assert!(rule.contains(want), "{want}");
        }
        assert!(!core.contains("a line or two a busy person"), "no second, softer rule");
        assert!(whole().contains(rule), "a lead without the skills gets it too");
    }

    /// A busy lead hands quick jobs to its crew and stays free to answer (#1864): the core says what it answers
    /// inline, what goes to crew and what is an item, and that Cue refuses its own changes; the crew line's form is in
    /// the crew skill alone, which a lead without the skills still gets whole.
    #[test]
    fn the_lead_is_told_when_to_answer_inline_give_its_crew_or_make_an_item() {
        let core = crate::desk::LEAD_SKILL;
        for want in ["Answer inline what the Desk block or one SHOW already says", "takes under about 10 minutes", "goes to your crew (CREW:, desk:crew)", "a code change, a merge, push or release, or anything the user should check, is an item you route or Cue's own landing", "hand it to your crew or route it", "saving your own memory stay yours"] {
            assert!(core.contains(want), "core: {want}");
        }
        assert!(!core.contains("start teammates or subagents, or run"), "the old blanket no-crew rule is gone");
        assert!(!core.contains("CREW: <name>"), "the form is in the skill, not the core");
        let crew = body("crew").expect("the crew skill");
        for want in ["CREW: <name> | <the question", "CREW TO: <name> | <message>", "CREW STOP: <name>", "light model", "Ask me before", "reads and reports only", "every merge, push, release and clean-up", "At most 2", "After about 10 minutes", "your hand-off note stay yours", "(Cue) Your crew member <name> finished", "An item (ITEM: and ROUTE:)"] {
            assert!(crew.contains(want), "crew skill: {want}");
        }
        assert!(whole().contains("CREW TO: <name> | <message>"));
    }

    #[test]
    fn the_plugin_is_written_once_and_again_only_when_it_changed() {
        let root = std::env::temp_dir().join(format!("cue-desk-skills-{}", std::process::id()));
        let dir = plugin_in(&root).unwrap();
        let skill = dir.join("skills/loops/SKILL.md");
        let text = std::fs::read_to_string(&skill).unwrap();
        assert!(text.starts_with("---\nname: loops\ndescription: ") && text.contains("LOOP: <project>"), "{text}");
        assert!(std::fs::read_to_string(dir.join(".claude-plugin/plugin.json")).unwrap().contains("\"name\":\"desk\""));
        std::fs::write(&skill, "old").unwrap();
        plugin_in(&root).unwrap();
        assert_eq!(std::fs::read_to_string(&skill).unwrap(), text);
        let _ = std::fs::remove_dir_all(&root);
    }
}
