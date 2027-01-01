//! How work goes out to a hosted lead's team (docs/dev/cue-teams.md §6, T4, T5): the team skill every hosted Claude
//! lead starts with, the Crew switch on its box (auto, on, off; `/crew` for one message), a task dragged onto the
//! lead to hand out as a new teammate (with the files it would likely touch that a teammate already touches), and the
//! team carried over to the lead that carries on after a handoff. The user never types any of it.

use crate::hub::*;
use crate::sessions::team::carried_note;

/// The team skill's text, with `$more` (Loops' rules, hub/loops/mod.rs `team_rules!`) after its first rule.
macro_rules! team_skill {
    ($($more:tt)*) => {
        concat!("# Working as a crew lead (Cue)
You run inside Cue, which shows each teammate you start under you as your crew; the user looks over and commits their work there.
- When a task has two or more independent parts (different files, no part needing another's result) and each is real work, not a one-line change, don't do them yourself: start one teammate per part with the Agent tool, each with a short plain `name` for its part (letters, digits, - or _, no spaces, like \"parser-tests\"), `run_in_background: true` and `isolation: \"worktree\"`.
", $($more)*, "- One teammate per part, never two on the same files. Tell each what to do, which files are its own, not to commit, and to open each image (a mock, a screenshot) once and note what it needs from it.
- Brief each teammate to work in big steps, since every turn re-reads its whole context: read what it needs in one command, not one file or grep per turn; run tests once at the end, not after each edit; past about 80k of context, end the step there, so the next step goes to a fresh teammate. A design teammate reads only the canvas page it changes, not the whole artifact.
- Don't set a `model`: teammates run on yours.
- Then wait: you're told as each one finishes. When all have, say in plain words what each did. Don't commit their work. One whose work you took into your own copy, or carried on with another teammate, is done: write `Done with <name>` on a line of its own and Cue clears it from your crew.
- Look over a teammate's work at most twice: once, and once more after its fixes. Do it with a fresh agent given a short brief, never a fork: a fork starts with your whole context. That look only reads the change: no builds, no test runs, no launching the app (the teammate's own run, landing and the full run do those); a check that needs a run is named in what it finds.
- One part that will take long (more than about 20 minutes of work): hand it to one teammate too, so you stay free to answer the user while it runs. A list of steps goes out one step per teammate, the next started fresh when the one before ends, never all to one teammate.
- One short part, small quick changes, or parts that share files: do it yourself.
- A message that ends with \"(Crew: on …)\" or \"(Crew: off …)\" is the user's choice for that message.
- When you make a judgment call the user didn't settle (one approach over another, skipping a should-fix, cutting scope, committing despite a note, not testing something), write it in your reply on a line of its own: `DECIDED: what you chose — why`. Cue shows the user each one, and they can ask you to undo it. Not for routine steps: starting a teammate, sending fixes back, a commit you were asked for. If your task asks you to write judgment calls another way (as `DECISION:` lines), write them only that way, never as DECIDED: too.
- When the user asks you to send them a message (to tell them when something happens or is found), write a line of its own: `INBOX: a few words | the message`, and under it an `ATTACH: <path>` line for each file it should come with (a picture, a chart, any file). It lands in their Inbox in Cue. Never write one unasked. When they ask for a sound at a moment they name (\"ring when the tests pass\"), write a line of its own `RING: <what happened>` when it happens, once; Cue plays it. For \"when you're done\" Cue rings by itself. Never write one unasked.")
    };
}
use crate::hub::loops::team_rules as more_rules;

/// The team skill, appended to a hosted Claude lead's system prompt at every start (`--append-system-prompt`): when
/// a task splits, the lead forms a team on its own. Kept short: it's in every turn's context.
pub(crate) const TEAM_SKILL: &str = team_skill!(more_rules!());

/// The Team switch's words after your message: "on" splits it among teammates, "off" keeps the lead on it alone;
/// auto adds nothing (the skill decides). The agent gets them; your bubble doesn't show them: a change here goes to
/// ui/chat/thread.js CREW_NOTE too (#1163).
const TEAM_ON: &str = "(Crew: on. Split this into its independent parts and hand each to its own named background teammate, as your team instructions say.)";
const TEAM_OFF: &str = "(Crew: off. Do this yourself: start no teammates.)";

/// The Team switch's "on" words, with the most teammates at once when its Desk sets it (#943).
fn team_on(at_once: Option<u32>) -> String {
    match at_once {
        Some(n) => format!("{} At most {n} {} at once.)", TEAM_ON.trim_end_matches(')'), mates(n)),
        None => TEAM_ON.to_string(),
    }
}

fn mates(n: u32) -> &'static str {
    if n == 1 { "teammate" } else { "teammates" }
}

/// The skill's crew rule from a session's Desk (#943), after the skill: off, no teammates unless a message turns
/// Crew on; else the most at once. "" with no Desk.
pub(crate) fn crew_rule(now: &super::crew_set::CrewNow) -> String {
    match now.at_once {
        None => String::new(),
        Some(_) if now.mode == "off" => "- Crew is off for this session: start no teammates unless a message ends with \"(Crew: on …)\".".into(),
        Some(n) => format!("- Run at most {n} {} at once; start the next when one finishes.", mates(n)),
    }
}

/// The team skill for a lead in a project whose Ask me before is `kinds` (desk/one_way.rs): the skill, then what the lead
/// asks the user first before there (nothing more when nothing's one-way there).
pub(crate) fn skill_for(kinds: &[&str]) -> String {
    let ask = crate::desk::one_way::ask_first(kinds);
    if ask.is_empty() { TEAM_SKILL.to_string() } else { format!("{TEAM_SKILL}\n{ask}") }
}

/// What a hosted Pi or Codex starts with appended to its prompt (#1683; Codex as its developer instructions, #1711), in
/// place of the team skill (neither has an Agent tool): the lines Cue reads from any agent's reply, so a Pi or Codex
/// holder or session sends them as a Claude one does, and its crew lines (hub/team/members.rs).
pub(crate) const PI_SKILL: &str = "# Working in Cue
You run inside Cue, which shows the user your replies and asks.
- When a task has two or more independent parts (different files, no part needing another's result) and each is real work, not a one-line change, hand each part to a crew member: write a line of its own `CREW: <short-name> | <what it does, which files are its own, and not to commit>` (the name: letters, digits, - or _). Cue starts it as a session of its own in your folder and sends you its reply as a message when it finishes. One member per part, never two on the same files. After starting them, end your turn: don't do their parts yourself. When all have reported, say in plain words what each did; don't commit their work.
- `CREW TO: <name> | <message>` tells a member more (fixes, a next step); `CREW STOP: <name>` stops it. One short part, small quick changes, or parts that share files: do it yourself.
- A message that ends with \"(Crew: on …)\" means: split it among crew members with CREW: lines (a \"teammate\" there is a crew member). \"(Crew: off …)\" means: start none.
- When you make a judgment call the user didn't settle (one approach over another, skipping a should-fix, cutting scope, not testing something), write it in your reply on a line of its own: `DECIDED: what you chose — why`. Cue shows the user each one, and they can ask you to undo it. If your task asks you to write judgment calls another way (as `DECISION:` lines), write them only that way.
- When the user asks you to send them a message (to tell them when something happens or is found), write a line of its own: `INBOX: a few words | the message`, and under it an `ATTACH: <path>` line for each file it should come with (a picture, a chart, any file). It lands in their Inbox in Cue. Never write one unasked. When they ask for a sound at a moment they name (\"ring when the tests pass\"), write a line of its own `RING: <what happened>` when it happens, once; Cue plays it. For \"when you're done\" Cue rings by itself. Never write one unasked.
- The project's skills (its .claude/skills folder) are yours too: when a task fits one, read its SKILL.md and follow it.";

/// Pi's skills from the project's `.claude/skills` (#1683): Pi reads `.pi/skills` and `.agents/skills` only. Relative,
/// so it's the folder Pi starts in, on whichever machine; Pi only warns when it isn't there.
const PI_SKILLS_DIR: &str = ".claude/skills";

/// `args` (yours) with the team skill added (`skill`, skill_for's): Claude Code's; a Pi's or Codex's `skill` (PI_SKILL,
/// "" for a Desk lead, whose rules come with its messages), Pi's as one more appended prompt with the project's skills,
/// Codex's as its developer instructions (its project skills are named when it opens: hosted/codex.rs).
pub(in crate::hub) fn with_skill(agent: crate::hosted::Agent, args: &[String], skill: &str) -> Vec<String> {
    let mut out = args.to_vec();
    if agent == crate::hosted::Agent::Pi {
        // Pi takes the option many times: yours stays as it is.
        if !skill.is_empty() {
            out.extend(["--append-system-prompt".to_string(), skill.to_string()]);
        }
        out.extend(["--skill".to_string(), PI_SKILLS_DIR.to_string()]);
        return out;
    }
    // Codex (#1711): as its developer instructions, a config value Codex reads as TOML (a JSON string is one). One of
    // yours stays: a later `-c` would replace it.
    if agent == crate::hosted::Agent::Codex {
        let yours = out.iter().any(|a| a.contains("developer_instructions"));
        if !skill.is_empty() && !yours {
            out.extend(["-c".to_string(), format!("developer_instructions={}", serde_json::Value::String(skill.to_string()))]);
        }
        return out;
    }
    if agent != crate::hosted::Agent::Claude {
        return out;
    }
    const FLAG: &str = "--append-system-prompt";
    // Yours already appends a prompt: the skill goes after your text in the same option (Claude takes one), so both
    // reach it. A prompt appended from a file (`--append-system-prompt-file`) can't be merged: the skill is left out.
    if out.iter().any(|a| a == "--append-system-prompt-file" || a.starts_with("--append-system-prompt-file=")) {
        return out;
    }
    if let Some(i) = out.iter().position(|a| a == FLAG) {
        if let Some(yours) = out.get_mut(i + 1) {
            *yours = format!("{yours}\n\n{skill}");
            return out;
        }
        out.push(skill.into());
        return out;
    }
    if let Some(yours) = out.iter_mut().find(|a| a.starts_with("--append-system-prompt=")) {
        *yours = format!("{yours}\n\n{skill}");
        return out;
    }
    out.extend([FLAG.to_string(), skill.to_string()]);
    out
}

/// `typed` as it goes to a lead whose Crew switch is `mode`: "/crew …" is on for that one message (the command taken
/// off); a command or a shell line goes as typed.
/// `at_once`: the most teammates at once its Desk sets (None: no Desk, none said); on auto it goes with each message
/// too, so a Desk's change reaches a session already running (#943).
pub(crate) fn with_team(typed: &str, mode: &str, at_once: Option<u32>) -> String {
    let t = typed.trim();
    let (rest, mode) = match t.strip_prefix("/crew") {
        Some(r) if r.is_empty() || r.starts_with(char::is_whitespace) => (r.trim(), "on"),
        _ if t.starts_with('/') || t.starts_with('!') => return typed.to_string(),
        _ => (t, mode),
    };
    match mode {
        _ if rest.is_empty() => String::new(),
        "on" => format!("{rest}\n\n{}", team_on(at_once)),
        "off" => format!("{rest}\n\n{TEAM_OFF}"),
        _ => match at_once {
            Some(n) => format!("{rest}\n\n(Crew: at most {n} {} at once.)", mates(n)),
            None => typed.to_string(),
        },
    }
}

/// Whether a hosted session of `harness` leads a crew: Claude Code with its Agent tool, Pi and Codex with crew lines
/// (#1711, members.rs).
pub(crate) fn leads_crew(harness: &str) -> bool {
    harness == "claude" || super::members::takes_crew_lines(harness)
}

/// The message that hands a dragged task to a Pi or Codex lead as a new member (#1711): a `CREW:` line of its own.
fn hand_out_line(task: &str) -> String {
    format!("Hand this to a new crew member: write a CREW: line for it, as your instructions say. Don't do it yourself, and don't hold it for your current work.\n\n{}", task.trim())
}

/// The message that hands a dragged task to the lead as a new teammate.
fn hand_out_text(task: &str) -> String {
    format!("Hand this to a new teammate: one named background teammate with `isolation: \"worktree\"`, as your team instructions say. Don't do it yourself, and don't hold it for your current work.\n\n{}", task.trim())
}

/// SHORTCUT: a task's files are only the paths it names, so a task that names none shows nothing taken. Upgrade
/// path (the canvas's "a guess from the task and the files nearby"): ask a small model for the files it would touch.
/// File paths named in `text` ("ui/board.js", "`src/hub/team/mod.rs:40`", "a.txt"): a word with an extension that has a
/// letter in it, without quotes, backticks, a line number or the punctuation after it. Not a link or a version.
pub(crate) fn paths_named(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '[' | ']' | '"' | '\'' | '`' | '<' | '>')) {
        if w.contains("://") {
            continue;
        }
        let w = w.trim_start_matches('*').trim_end_matches(|c: char| matches!(c, '.' | ':' | '!' | '?' | '*'));
        // "file.rs:40" or "file.rs:40:2": its line off.
        let w = w.split(':').next().unwrap_or("");
        let w = w.strip_prefix("./").unwrap_or(w);
        let Some((stem, ext)) = w.rsplit_once('.') else { continue };
        let name = stem.rsplit('/').next().unwrap_or("");
        // "e.g", "i.e": an abbreviation, not a file.
        let ok = !name.is_empty()
            && !(name.len() == 1 && ext.len() == 1 && !w.contains('/'))
            && (1..=6).contains(&ext.len())
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
            && ext.chars().any(|c| c.is_ascii_alphabetic())
            && w.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-'))
            && !stem.chars().all(|c| c.is_ascii_digit() || c == '.');
        if ok && !out.iter().any(|o| o == w) {
            out.push(w.to_string());
        }
    }
    out
}

/// Whether a path named in a task and a file someone touches are the same file: equal, or one ends the other at a
/// folder ("board.js" is "ui/board.js").
fn same_file(named: &str, touched: &str) -> bool {
    named == touched || touched.ends_with(&format!("/{named}")) || named.ends_with(&format!("/{touched}"))
}

impl Hub {
    /// The Team switch on `sid`'s box: "on", "off", or "auto".
    pub fn set_team_mode(&self, sid: &str, mode: &str) -> Result<(), String> {
        if !matches!(mode, "on" | "off" | "auto") {
            return Err(format!("“{mode}” isn't a Crew setting"));
        }
        if !self.write(|st| {
            let desk = super::crew_set::desk_of(st, sid).map(|d| crate::desk::lands::crew_of(&d).split);
            st.sessions.set_team_mode(sid, &super::crew_set::own_pick(mode, "auto", desk))
        }) {
            return Err("that session is gone".into());
        }
        self.changed();
        Ok(())
    }

    /// What happens to a crew member's work once its review is clean: "clean" commits it on a branch of its own,
    /// "wait" leaves Commit to you.
    pub fn set_crew_commit(&self, sid: &str, mode: &str) -> Result<(), String> {
        // "auto": Cue handles each review itself (the default; "clean", its old name, too); "wait": ask you every time.
        if !matches!(mode, "auto" | "clean" | "wait") {
            return Err(format!("“{mode}” isn't a teammates setting"));
        }
        if !self.write(|st| {
            let desk = super::crew_set::desk_of(st, sid).map(|d| crate::desk::lands::crew_of(&d).back);
            st.sessions.set_crew_commit(sid, &super::crew_set::own_pick(mode, "auto", desk))
        }) {
            return Err("that session is gone".into());
        }
        self.changed();
        Ok(())
    }

    /// Which finished crew members Cue reviews by itself: "always", "code" (the default: only one whose files Cue
    /// sees changed in a git repository), "never" (Review by hand), or "commit" (none: committed as it finishes).
    pub fn set_crew_review(&self, sid: &str, mode: &str) -> Result<(), String> {
        if !matches!(mode, "always" | "code" | "never" | "commit") {
            return Err(format!("“{mode}” isn't a review setting"));
        }
        if !self.write(|st| {
            let desk = super::crew_set::desk_of(st, sid).map(|d| crate::desk::lands::crew_of(&d).review);
            st.sessions.set_crew_review(sid, &super::crew_set::own_pick(mode, "code", desk))
        }) {
            return Err("that session is gone".into());
        }
        self.changed();
        Ok(())
    }

    /// A message you typed in a session's box: to a hosted Claude lead with its Team switch's words (`with_team`).
    pub fn send_yours(&self, sid: &str, text: &str, images: &[crate::model::Upload], now: bool) -> Result<String, String> {
        let sent = self.send_to_session(sid, &self.team_words(sid, text), images, now)?;
        // What it asked you on its items is answered (#475).
        self.desk_you_answered(sid);
        Ok(sent)
    }

    /// What you typed to `sid`, from its box or its reply box: with its Team switch's words when it's a hosted Claude
    /// lead (`with_team`), else as typed. A Desk lead has no crew, so its messages go as typed.
    pub(crate) fn team_words(&self, sid: &str, text: &str) -> String {
        let lead = self.read(|st| st.sessions.origin(sid).filter(|o| o.hosted && leads_crew(&o.harness) && st.desk.lead_of(sid).is_none()));
        match lead {
            Some(_) => {
                // Its own Crew switch, else its Desk's (hub/team/crew_set.rs).
                let now = self.read(|st| super::crew_set::crew_now(st, sid));
                with_team(text, &now.mode, now.at_once)
            }
            None => text.to_string(),
        }
    }

    /// Before a dragged task goes to lead `sid` as a new teammate: the files it names, each with who touches it now
    /// (a teammate still in the lead's team, or a running loop in its folder; "" when it's free), and whether any is
    /// taken.
    pub fn hand_out_preview(&self, sid: &str, task: &str) -> Result<Value, String> {
        let (origin, team) = self.read(|st| (st.sessions.origin(sid), st.sessions.team(sid)));
        let origin = origin.filter(|o| o.hosted && leads_crew(&o.harness)).ok_or("only a session in Cue takes a crew member")?;
        let mut touched: Vec<(String, String)> = team.iter().filter(|t| t.in_team()).flat_map(|t| t.files.iter().map(move |f| (f.clone(), format!("{} is changing it", t.name)))).collect();
        touched.extend(self.loops_touching(&origin.cwd));
        let files: Vec<Value> = paths_named(task)
            .into_iter()
            .map(|p| {
                let by = touched.iter().find(|(f, _)| same_file(&p, f)).map(|(_, who)| who.clone()).unwrap_or_default();
                json!({ "path": p, "by": by })
            })
            .collect();
        let overlap = files.iter().any(|f| f["by"].as_str().is_some_and(|b| !b.is_empty()));
        Ok(json!({ "lead": self.session_name(sid), "files": files, "overlap": overlap }))
    }

    /// A dragged task sent to lead `sid` to hand out as a new teammate (queued while it works, as anything you send).
    pub fn hand_out(&self, sid: &str, task: &str) -> Result<String, String> {
        if task.trim().is_empty() {
            return Err("nothing to hand out".into());
        }
        let origin = self.read(|st| st.sessions.origin(sid)).filter(|o| o.hosted && leads_crew(&o.harness)).ok_or("only a session in Cue takes a crew member")?;
        let text = if origin.harness == "claude" { hand_out_text(task) } else { hand_out_line(task) };
        self.tell(sid, &text, crate::sessions::Kind::Crew)?;
        Ok(format!("Handed to {}'s crew", self.session_name(sid)))
    }

    /// A handoff: the lead `to` that carries on from `from` takes its team (sessions/team.rs `carried`) and is told
    /// who is in it, after its first message. Nothing when `from` had no team.
    pub(crate) fn carry_team(&self, from: &str, to: &str) {
        let took = self.write(|st| st.sessions.carry_team(from, to));
        if took.is_empty() {
            return;
        }
        self.changed();
        if let Err(e) = self.tell(to, &carried_note(&took), crate::sessions::Kind::Crew) {
            eprintln!("cue: couldn't tell {to} about the team it carries on with: {e}");
        }
    }
}

/// Two folders are one when equal, trailing slashes aside.
pub(in crate::hub) fn same_folder(a: &str, b: &str) -> bool {
    !a.is_empty() && a.trim_end_matches('/') == b.trim_end_matches('/')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_team_switch_adds_its_words_and_slash_team_is_on_for_one_message() {
        assert_eq!(with_team("fix it", "", None), "fix it", "auto: as typed");
        assert_eq!(with_team("fix it", "on", None), format!("fix it\n\n{TEAM_ON}"));
        assert_eq!(with_team("fix it", "off", None), format!("fix it\n\n{TEAM_OFF}"));
        assert_eq!(with_team("/crew fix a and b", "", None), format!("fix a and b\n\n{TEAM_ON}"));
        assert_eq!(with_team("/crew fix a and b", "off", None), format!("fix a and b\n\n{TEAM_ON}"), "/crew wins over the switch");
        assert_eq!(with_team("/compact", "on", None), "/compact", "a command goes as typed");
        assert_eq!(with_team("! ls", "on", None), "! ls");
        assert_eq!(with_team("/crews", "on", None), "/crews", "another command");
        assert_eq!(with_team("/team fix it", "off", None), "/team fix it", "not ours any more: as typed");
    }

    #[test]
    fn a_desks_crew_at_once_is_in_the_on_words_and_the_skill() {
        use super::super::crew_set::CrewNow;
        let on = with_team("fix a and b", "on", Some(2));
        assert_eq!(on, "fix a and b\n\n(Crew: on. Split this into its independent parts and hand each to its own named background teammate, as your team instructions say. At most 2 teammates at once.)");
        assert_eq!(with_team("fix it", "off", Some(2)), format!("fix it\n\n{TEAM_OFF}"), "off: no crew, nothing of how many");
        assert_eq!(with_team("fix it", "", Some(2)), "fix it\n\n(Crew: at most 2 teammates at once.)", "auto with a Desk: its number with each message");
        assert_eq!(with_team("fix it", "auto", Some(1)), "fix it\n\n(Crew: at most 1 teammate at once.)");
        assert_eq!(with_team("/compact", "", Some(2)), "/compact", "a command goes as typed");
        let now = |mode: &str, at_once| CrewNow { mode: mode.into(), commit: String::new(), review: String::new(), rounds: 1, at_once };
        assert_eq!(crew_rule(&now("", Some(4))), "- Run at most 4 teammates at once; start the next when one finishes.");
        assert_eq!(crew_rule(&now("on", Some(1))), "- Run at most 1 teammate at once; start the next when one finishes.");
        assert!(crew_rule(&now("off", Some(4))).starts_with("- Crew is off for this session"), "off: no teammates");
        assert_eq!(crew_rule(&now("", None)), "", "no Desk: the skill as it was");
        assert_eq!(crew_rule(&now("off", None)), "", "no Desk, Off picked: no new line either");
    }

    #[test]
    fn the_skill_is_appended_once_merged_after_a_prompt_you_append_yourself() {
        use crate::hosted::Agent;
        let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let flag = "--append-system-prompt";
        assert_eq!(with_skill(Agent::Claude, &v(&["--verbose"]), TEAM_SKILL), v(&["--verbose", flag, TEAM_SKILL]));
        let mine = format!("Be terse.\n\n{TEAM_SKILL}");
        assert_eq!(with_skill(Agent::Claude, &v(&[flag, "Be terse.", "--verbose"]), TEAM_SKILL), v(&[flag, &mine, "--verbose"]), "merged into yours, one option");
        assert_eq!(with_skill(Agent::Claude, &v(&["--append-system-prompt=Be terse."]), TEAM_SKILL), v(&[&format!("--append-system-prompt=Be terse.\n\n{TEAM_SKILL}")]));
        assert_eq!(with_skill(Agent::Claude, &v(&[flag]), TEAM_SKILL), v(&[flag, TEAM_SKILL]), "the option with no text yet");
        assert_eq!(with_skill(Agent::Claude, &v(&["--append-system-prompt-file", "p.md"]), TEAM_SKILL), v(&["--append-system-prompt-file", "p.md"]), "a file: left as yours");
        // Codex (#1711): its developer instructions, as a TOML string; one of yours is kept.
        assert_eq!(with_skill(Agent::Codex, &v(&["-x"]), "Use \"CREW:\".\nOk"), v(&["-x", "-c", "developer_instructions=\"Use \\\"CREW:\\\".\\nOk\""]));
        assert_eq!(with_skill(Agent::Codex, &v(&["-c", "developer_instructions=\"mine\""]), PI_SKILL), v(&["-c", "developer_instructions=\"mine\""]), "yours kept");
        assert_eq!(with_skill(Agent::Codex, &v(&["-x"]), ""), v(&["-x"]), "nothing to add");
    }

    #[test]
    fn the_lead_says_its_judgment_calls_and_asks_first_before_what_its_project_counts_one_way() {
        // When to write DECIDED:, and when not; in the form Cue reads (sessions/crew_log.rs calls_in).
        assert!(TEAM_SKILL.contains("`DECIDED: what you chose — why`") && TEAM_SKILL.contains("Not for routine steps"), "{TEAM_SKILL}");
        // A task that gives its own form for calls (a loop's asks for `DECISION:` lines): that form only, never both.
        assert!(TEAM_SKILL.contains("(as `DECISION:` lines), write them only that way, never as DECIDED: too."), "{TEAM_SKILL}");
        let example = TEAM_SKILL.split('`').find(|s| s.starts_with("DECIDED:")).unwrap();
        assert!(crate::sessions::crew_log::calls_in(example).is_empty(), "the instructions' own example, said back, isn't a call");
        assert_eq!(crate::sessions::crew_log::calls_in(&example.replace("what you chose", "kept the cache")).len(), 1, "in the form Cue reads");
        // Its project's Ask me before after the skill: the default asks before a push to main.
        let default = skill_for(crate::desk::one_way::DEFAULT);
        assert!(default.starts_with(TEAM_SKILL) && default.ends_with("ask the user first, and end your turn, before a push to main or master."), "{default}");
        assert!(skill_for(&["deploy"]).ends_with("before a deploy."));
        assert_eq!(skill_for(&[]), TEAM_SKILL, "nothing one-way there: the skill alone");
    }

    #[test]
    fn the_skills_example_name_is_one_claude_code_takes_and_each_teammate_has_a_worktree() {
        // Claude Code refuses an Agent `name` outside ^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$ (an InputValidationError).
        let takes = |n: &str| n.len() <= 64 && n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let example = TEAM_SKILL.split("like \"").nth(1).and_then(|s| s.split('"').next()).unwrap();
        assert_eq!(example, "parser-tests");
        assert!(takes(example) && !takes("parser tests"));
        assert!(TEAM_SKILL.contains("no spaces"));
        // Each teammate in a worktree of its own.
        assert!(TEAM_SKILL.contains("`run_in_background: true` and `isolation: \"worktree\"`"));
    }

    #[test]
    fn a_tasks_files_are_the_paths_it_names() {
        assert_eq!(paths_named("Fix the typo in a.txt and add a line to `b.txt`."), ["a.txt", "b.txt"]);
        assert_eq!(paths_named("see ui/board.js:40 and (src-tauri/src/hub/team/mod.rs), ./README.md"), ["ui/board.js", "src-tauri/src/hub/team/mod.rs", "README.md"]);
        assert!(paths_named("bump 0.1.22 to 1.2, see https://example.com/a.html, e.g. this. Done.").is_empty());
        assert!(same_file("board.js", "ui/board.js") && !same_file("oard.js", "ui/board.js"));
    }
}
