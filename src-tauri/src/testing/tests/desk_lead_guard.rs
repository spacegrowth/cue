//! A Desk lead hands work off (#1864, desk/hub/lead/lead_guard.rs): Cue refuses the lead's own changes in the project
//! and its crew's, saying to hand it to its crew or route it, while reads and its own memory pass; another session's
//! same call passes; a yes passed on never lets one through; and "Lead hands work off" is the user's alone to turn off.

use super::desk::{ends, second};
use super::hosted::turn_ends;
use crate::hosted::{Agent, HostedEvent};
use crate::testing::World;
use serde_json::{json, Value};

const PHRASE: &str = "hand it to your crew or route it";

/// What a stopped call's hook was told: its "deny" and why.
fn denied(ask: Option<crate::testing::Ask>) -> String {
    let told: Value = ask.expect("stopped").told().expect("answered at once");
    assert_eq!(told["behavior"], "deny", "{told}");
    told["message"].as_str().unwrap().to_string()
}

/// A Pi Desk on the World's repository, its lead up: (Desk id, lead).
fn pi_desk(w: &World) -> (String, String) {
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Desk"), Agent::Pi).unwrap();
    let lead = r["sid"].as_str().unwrap().to_string();
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    (r["id"].as_str().unwrap().to_string(), lead)
}

#[test]
fn a_lead_and_its_crew_hand_changes_off_and_only_the_user_turns_it_off() {
    let w = World::new();
    let (desk, lead) = pi_desk(&w);
    let repo = w.home().to_path_buf();
    let l = w.session(&lead).in_folder(&repo);

    // The lead's own changes in the project: refused, saying what to do instead.
    let why = denied(l.guard_tool("Edit", json!({ "file_path": repo.join("a.txt") })));
    assert!(why.contains(PHRASE) && why.contains("you lead this Desk") && why.contains("CREW:"), "{why}");
    for c in ["git commit -am 'x'", "git merge desk/3", "git push origin main", "npm install left-pad", "cargo build", "sqlite3 db \"update items set state='done'\""] {
        assert!(denied(l.guard_tool("Bash", json!({ "command": c }))).contains(PHRASE), "{c}");
    }
    assert!(denied(l.guard_tool("Agent", json!({ "description": "look", "subagent_type": "general-purpose" }))).contains("CREW: line"));
    // Reads, and writes outside the project: they pass.
    for c in ["git log --oneline -3", "git status && git diff", "grep -rn x .", "sqlite3 -readonly db \"select 1\""] {
        assert!(l.guard_tool("Bash", json!({ "command": c })).is_none(), "{c}");
    }
    let home = std::env::var("HOME").unwrap();
    assert!(l.guard_tool("Write", json!({ "file_path": format!("{home}/.claude/projects/x/memory/a.md") })).is_none(), "its memory");
    assert!(l.guard_tool("Write", json!({ "file_path": repo.join(format!("HANDOFF-{}.md", &lead.chars().filter(char::is_ascii_alphanumeric).take(8).collect::<String>())) })).is_none(), "its hand-off note");
    // A shell write into the project, by the same place test; elsewhere it passes.
    assert!(denied(l.guard_tool("Bash", json!({ "command": "echo x > a.txt" }))).contains("a write into the project"));
    assert!(l.guard_tool("Bash", json!({ "command": format!("echo x > {home}/.claude/projects/x/memory/b.md") })).is_none());
    // Claude Code's settings hold Cue's hooks: not its own.
    assert!(denied(l.guard_tool("Write", json!({ "file_path": format!("{home}/.claude/settings.json") }))).contains("Claude Code's settings"));
    // A Codex edit: one whose files can't be read, or one into the project, refused.
    assert!(denied(l.guard_tool("apply_patch", json!({ "command": "" }))).contains("couldn't be read"));
    assert!(denied(l.guard_tool("apply_patch", json!({ "command": "*** Begin Patch\n*** Add File: b.txt\n+x\n*** End Patch" }))).contains(PHRASE));

    // Nor can it turn its switch off behind the screen: Cue's own settings and database are the user's.
    let cue = crate::server::cue_dir();
    assert!(denied(l.guard_tool("Write", json!({ "file_path": cue.join("config.json") }))).contains("Cue's own settings"));
    assert!(denied(l.guard_tool("Bash", json!({ "command": format!("sed -i '' s/false/true/ {}", cue.join("config.json").display()) }))).contains("Cue's own settings"));
    assert!(denied(l.guard_tool("Bash", json!({ "command": format!("sqlite3 {} \"delete from items\"", cue.join("cue.db").display()) }))).contains(PHRASE));

    // Another session's same call passes as before.
    let free = second(&w, "free");
    let f = w.session(&free).in_folder(&repo);
    assert!(f.guard_tool("Edit", json!({ "file_path": repo.join("a.txt") })).is_none());
    assert!(f.guard_tool("Bash", json!({ "command": "npm install left-pad" })).is_none());

    // A yes passed on (a release's, standing an hour) never lets the lead's push through.
    w.hub().write(|st| crate::hub::said_yes::stand(st, &lead));
    assert!(denied(l.guard_tool("Bash", json!({ "command": "git push origin main" }))).contains(PHRASE));

    // Its crew reads and reports only, under the same refusal.
    ends(&w, &lead, "CREW: survey | List the open items' files.");
    w.settle();
    let team = w.snapshot().session(&lead)["team"].clone();
    let m = team.as_array().and_then(|t| t.iter().find(|r| r["name"] == "survey")).and_then(|r| r["session"].as_str()).unwrap_or_else(|| panic!("a member: {team}")).to_string();
    w.turn_starts(&m);
    let c = w.session(&m).in_folder(&repo);
    let why = denied(c.guard_tool("Edit", json!({ "file_path": repo.join("a.txt") })));
    assert!(why.contains("you're the Desk lead's crew") && why.contains(PHRASE), "{why}");
    assert!(denied(c.guard_tool("Bash", json!({ "command": "git merge desk/3" }))).contains("crew"));
    assert!(c.guard_tool("Bash", json!({ "command": "git log -1" })).is_none());
    turn_ends(&w, &m, "Files: a.rs.");

    // The lead can't turn it off on its own (#2097): a LANDS: line naming it, with no words of the user's asking, is refused.
    for part in ["lead hands work off", "lead_hands_off", "lead guard"] {
        ends(&w, &lead, &format!("LANDS: {part} -> off | why: quicker myself"));
        assert!(crate::desk::hub::lead::lead_guard::hands_off(&desk), "{part}");
        assert!(super::desk::sent_to(&w, &lead).iter().any(|t| t.starts_with(&format!("Not asked: LANDS: {part} -> off")) && t.contains("never on your judgment")), "{part}");
    }

    // The user turns it off for this Desk: the lead's and its crew's changes run.
    let view = w.hub().desk_lands_set(&desk, &json!({ "lead_hands_off": false })).unwrap();
    assert_eq!(view["lead_hands_off"], false, "{view}");
    assert!(l.guard_tool("Edit", json!({ "file_path": repo.join("a.txt") })).is_none());
    assert!(l.guard_tool("Bash", json!({ "command": "git merge desk/3" })).is_none());
    assert!(w.session(&m).in_folder(&repo).guard_tool("Edit", json!({ "file_path": repo.join("a.txt") })).is_none());
    // And on again.
    let view = w.hub().desk_lands_set(&desk, &json!({ "lead_hands_off": true })).unwrap();
    assert_eq!(view["lead_hands_off"], true);
    denied(l.guard_tool("Edit", json!({ "file_path": repo.join("a.txt") })));

    // A lead on another machine: its folder by its words (no look at a disk Cue can't see), refused inside, passing
    // outside.
    let far = w.session(&lead).in_folder(std::path::Path::new("/home/me/app")).on_machine("box");
    assert!(denied(far.guard_tool("Edit", json!({ "file_path": "/home/me/app/src/a.rs" }))).contains(PHRASE));
    assert!(far.guard_tool("Edit", json!({ "file_path": "/home/me/notes.md" })).is_none());
}
