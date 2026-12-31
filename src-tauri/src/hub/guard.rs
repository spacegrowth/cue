//! Ask me before (desk/one_way.rs), checked before each tool call runs (from its command's words): a tool call that is one of the steps a project's Desk asks first
//! about (a push to main, a release, deleting files) waits on your yes. The agent's hook (hook.rs `guard`) or Pi's
//! extension sends it here before it runs; on any session of a project with a Desk lead it becomes a one-way card,
//! answered with a click. Elsewhere (no Desk on the project, or a step not ticked) it passes, but for a push to main
//! from another machine, which always waits on your yes.
//!
//! And your answer to the question: saved, and every session on the project's Desks told the new rule.

use super::*;

impl Hub {
    /// A tool call checked before it runs. `hits`: the kinds its sender saw (empty: read here from `tool_input`, with
    /// `branch` for a plain push). Its card and the receiver its connection waits on, or None: it passes.
    /// `checked`: its sender read the kinds itself, so none (`hits` empty) means none. Before that, an item's holder
    /// leaving the copy Cue gave it is stopped, saying why (desk/hub/landing/copy_guard.rs, #483).
    pub fn guard(&self, origin: Origin, tool_name: String, tool_input: Value, hits: &[String], branch: &str, agent_id: String, checked: bool) -> Option<(String, oneshot::Receiver<Reply>)> {
        if let Some(stop) = self.stopped_call(&origin, &tool_name, &tool_input) {
            return Some(stop);
        }
        if checked && hits.is_empty() {
            // A new folder or branch in an item's own copy runs without a prompt (#1224).
            let (tool, input) = claude_names(&tool_name, &tool_input);
            if self.own_copy_allows(&origin, &tool, &input) {
                return Some((format!("copy-{}", now_ms()), crate::desk::hub::away::away_holds::given("allow", None)));
            }
            return None;
        }
        let (origin, kinds) = self.guarded(origin, &tool_input, hits, branch)?;
        if let Some(held) = self.held_guard(&origin, &tool_name, &tool_input, &kinds) {
            return Some(held);
        }
        let ask = NewAsk { kind: "permission".into(), tool_name, tool_input, suggestions: json!([]), context: vec![], agent_id };
        self.add_guard_ask(origin, None, ask)
    }

    /// A tool call stopped at once, with why (said to the session): it leaves its item's copy, or runs tests its
    /// Desk's Tests setting rules out. Claude's, Codex's and Pi's alike, terminal or hosted (#1679).
    /// First of all, a Desk lead's or its crew's call that changes the project (desk/hub/lead/lead_guard.rs, #1864):
    /// before any yes you passed on or any rule that lets a call through, here or on another machine.
    fn stopped_call(&self, origin: &Origin, tool_name: &str, tool_input: &Value) -> Option<(String, oneshot::Receiver<Reply>)> {
        let (tool, input) = claude_names(tool_name, tool_input);
        let patched: Vec<String> = if tool_name == "apply_patch" { patch_paths(tool_input).into_iter().map(|p| whole_path(&origin.cwd, &p)).collect() } else { vec![] };
        if let Some(why) = self.lead_guard(origin, &tool, &input, &patched) {
            return Some((format!("lead-{}", now_ms()), crate::desk::hub::away::away_holds::given("deny", Some(&why))));
        }
        // Codex's patch: each file it writes checked as an edit of its own.
        if tool_name == "apply_patch" {
            let why = patch_paths(tool_input).into_iter().find_map(|p| self.copy_guard(origin, "Write", &json!({ "file_path": whole_path(&origin.cwd, &p) })))?;
            return Some((format!("copy-{}", now_ms()), crate::desk::hub::away::away_holds::given("deny", Some(&why))));
        }
        if let Some(why) = self.copy_guard(origin, &tool, &input) {
            return Some((format!("copy-{}", now_ms()), crate::desk::hub::away::away_holds::given("deny", Some(&why))));
        }
        let why = self.tests_guard(origin, &input)?;
        Some((format!("tests-{}", now_ms()), crate::desk::hub::away::away_holds::given("deny", Some(&why))))
    }

    /// Why session `origin`'s shell command is stopped for running tests its Desk's Tests setting rules out (#942,
    /// desk/test_runs.rs), or None: it runs. Only a session holding a Desk item at work (a crew member's lead's item
    /// too), on this Mac; the setting of that item's Desk.
    fn tests_guard(&self, origin: &Origin, input: &Value) -> Option<String> {
        // Any tool that runs a shell command: Claude Code's Bash, Codex's shell.
        if !origin.machine.is_empty() {
            return None;
        }
        let command = crate::desk::test_runs::command_of(input)?;
        let command = command.as_str();
        if !crate::desk::test_runs::looks_like_tests(command) {
            return None;
        }
        let sid = origin.session_id.as_str();
        let it = self.read(|st| {
            st.desk
                .items
                .iter()
                .find(|i| i.state == "working" && i.holder.as_ref().is_some_and(|h| h.sid == sid || crate::desk::hub::core::desk::crew_parts(h).is_some_and(|(lead, _)| lead == sid)))
                .map(|i| (i.id.clone(), i.project.clone(), i.tree.clone()))
        })?;
        let (id, project, tree) = it;
        let (folder, card) = tree.as_ref().map_or((origin.cwd.clone(), false), |t| (t.repo.clone(), t.card_tests));
        let tests = crate::desk::lands::tests_of(&project, &folder, card);
        let cue = card || crate::desk::lands::place_of(&folder) == crate::desk::lands::Place::Cue;
        let why = crate::desk::test_runs::stopped(command, tests, cue)?;
        // Your yes, passed on by the lead, lets this run through once (#1568); else it's kept, for your yes to name.
        self.write(|st| crate::desk::hub::away::tests_yes::stopped_or_allowed(st, &id, command, why))
    }

    /// The origin its card goes under (a session Cue hosts as it's kept here: its hook doesn't say it's hosted),
    /// and the kinds it is, when it's asked first about; None when it isn't.
    fn guarded(&self, origin: Origin, tool_input: &Value, hits: &[String], branch: &str) -> Option<(Origin, Vec<String>)> {
        let origin = self.read(|st| st.sessions.get(&origin.session_id).map(|s| s.origin.clone()).filter(|o| o.hosted)).unwrap_or(origin);
        let project = self.guard_project(&origin);
        // On another machine a push to main always waits on your yes, Desk or not, ticked or not: only Cue pushes
        // there, after its check (desk/hub/landing/push_check.rs).
        let on_machine = !origin.machine.is_empty();
        let desk = self.read(|st| has_desk(st, &project));
        if !desk && !on_machine {
            return None;
        }
        let hits: Vec<&str> = if hits.is_empty() {
            let b = (!branch.is_empty()).then(|| branch.to_string());
            crate::desk::one_way::call_hits(tool_input, &|_| b.clone())
        } else {
            hits.iter().map(String::as_str).collect()
        };
        let mut kinds = if desk { crate::desk::one_way::kinds(&project) } else { vec![] };
        if on_machine && !kinds.contains(&"main") {
            kinds.push("main");
        }
        // Deleting files, except what can be rebuilt (#2097): read again with this Mac's folders looked at. On another
        // machine Cue can't look, so it asks.
        let hits = if !on_machine && hits.contains(&"data") && kinds.contains(&crate::desk::one_way::REBUILT) { self.rebuilt_hits(&origin, &project, tool_input, branch, hits) } else { hits };
        asked_about(&kinds, &hits).then(|| (origin, hits.iter().filter(|h| kinds.contains(h)).map(|h| h.to_string()).collect()))
    }

    /// `hits` without a delete when everything the call deletes is a build folder that can be rebuilt (#2097,
    /// desk/rebuildable.rs): in the project's folder or a copy of it, read from the session's folder on this Mac.
    fn rebuilt_hits<'a>(&self, origin: &Origin, project: &str, input: &Value, branch: &str, hits: Vec<&'a str>) -> Vec<&'a str> {
        let sid = origin.session_id.as_str();
        let desk = self.read(|st| {
            let held = || st.desk.items.iter().find(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.project.clone());
            let d = st.desk.lead_of(sid).or_else(held).or_else(|| st.desk.lead.keys().find(|d| st.desk.project_of(d) == project).cloned())?;
            Some((d.clone(), crate::desk::hub::core::view::desk_folder(st, &d)))
        });
        let Some((desk, folder)) = desk else { return hits };
        let Some((top, _)) = crate::desk::hub::landing::main_line::main_checkout(&folder) else { return hits };
        let (b, _) = crate::desk::build_files::now(&desk, &top);
        let named: Vec<String> = b.clear.into_iter().chain(b.trim).collect();
        let cwd = origin.cwd.clone();
        let b = (!branch.is_empty()).then(|| branch.to_string());
        let again = crate::desk::one_way::call_hits_with(input, &|_| b.clone(), &|p| crate::desk::one_way::rebuildable::can_rebuild(p, &cwd, &top, &named));
        if again.contains(&"data") { hits } else { hits.into_iter().filter(|h| *h != "data").collect() }
    }

    /// The project whose Ask me before a session's tool call is checked by (#1270): the Desk's it leads, or the Desk's
    /// of the item it holds, as its instructions say, even when the item was routed to another repository (its folder
    /// that repository's, whose own setting may ask about more); a session on no Desk, its folder's project.
    fn guard_project(&self, origin: &Origin) -> String {
        let sid = origin.session_id.as_str();
        let desk = self.read(|st| {
            let held = || st.desk.items.iter().find(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.project.clone());
            st.desk.lead_of(sid).or_else(held).map(|d| st.desk.project_of(&d).to_string())
        });
        desk.unwrap_or_else(|| super::crew_log::project_shown_for(origin))
    }

    /// The same for a hosted Pi's ask (its extension can't count on reaching Cue's socket), keyed by its request:
    /// None when it passes; Some(None) when its card is already open (the same lines read again).
    pub(super) fn hosted_guard(&self, origin: Origin, request_id: &str, tool_name: String, tool_input: Value, branch: &str) -> Option<Option<(String, oneshot::Receiver<Reply>)>> {
        // Its copy and its tests, as for every other session (#1679).
        if let Some(stop) = self.stopped_call(&origin, &tool_name, &tool_input) {
            return Some(Some(stop));
        }
        let (origin, kinds) = self.guarded(origin, &tool_input, &[], branch)?;
        if let Some(held) = self.held_guard(&origin, &tool_name, &tool_input, &kinds) {
            return Some(Some(held));
        }
        let ask = NewAsk { kind: "permission".into(), tool_name, tool_input, suggestions: json!([]), context: vec![], agent_id: String::new() };
        Some(self.add_guard_ask(origin, Some(request_id), ask))
    }

    /// A new Desk's usual ticks for `project` (New Desk's Start): saved only for a project never asked. One you
    /// already answered keeps your answer, and nobody is told anything: a second Desk started on a project once put
    /// its usual ticks over your own, and every session on the project's other Desks was told a rule had changed.
    pub(crate) fn ask_before_start(&self, project: &str, kinds: &[String]) -> Result<Vec<&'static str>, String> {
        if crate::desk::one_way::asked_in(&crate::config::load(), project) {
            return Ok(crate::desk::one_way::kinds(project));
        }
        self.ask_before_set(project, Some(kinds))
    }

    /// Your answer to Ask me before for `project`: saved (asked from then on), and when it changed, every session on
    /// the project's Desks told the new rule (it replaces what their instructions said). `kinds` None: not now (the
    /// setting kept as it is, never asked again). Returns the kinds as saved.
    pub(crate) fn ask_before_set(&self, project: &str, kinds: Option<&[String]>) -> Result<Vec<&'static str>, String> {
        let before = crate::desk::one_way::kinds(project);
        let Some(kinds) = kinds else {
            crate::desk::one_way::mark_asked(project)?;
            self.changed();
            return Ok(before);
        };
        let saved = crate::desk::one_way::answer(project, kinds)?;
        if saved != before {
            let words = crate::desk::one_way::changed_words(&saved);
            // A paused hosted session isn't woken for it: it starts with the setting as it is then (hosted_skill).
            // Waking every one (over a hundred on a long-lived Desk) held your next message behind all their starts.
            let resting = |sid: &str| self.hosted_origin(sid).is_some() && !self.hosted_for(sid).running(sid);
            for sid in self.read(|st| desk_sessions(st, project)).into_iter().filter(|sid| !resting(sid)) {
                if let Err(e) = self.tell(&sid, &words, crate::sessions::Kind::Desk) {
                    eprintln!("cue: couldn't tell {sid} the new Ask me before: {e}");
                }
            }
        }
        self.changed();
        Ok(saved)
    }
}

/// A tool call as Claude Code names it, for the checks written for Claude's (#1679): Pi's `bash`, `edit` and `write`,
/// an edit's `path` (a whole path, pi/cue.ts) as Claude's `file_path`. Anything else as it is.
fn claude_names(tool: &str, input: &Value) -> (String, Value) {
    match tool {
        "bash" => ("Bash".into(), input.clone()),
        "edit" => ("Edit".into(), json!({ "file_path": input["path"] })),
        "write" => ("Write".into(), json!({ "file_path": input["path"] })),
        _ => (tool.to_string(), input.clone()),
    }
}

/// Every file a Codex edit (`apply_patch`) writes, each once: its patch's file lines (`command`, or `input`), and the
/// ones it names outright, `file_path` and `files` (paths, or `{ "path": … }` each), as a hosted Codex's file change
/// may say them.
pub(in crate::hub) fn patch_paths(input: &Value) -> Vec<String> {
    let patch = input.get("command").or_else(|| input.get("input")).and_then(Value::as_str).unwrap_or_default();
    let mut out = crate::hook::patch::paths(patch);
    let files = input["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().or_else(|| f["path"].as_str()));
    for p in input["file_path"].as_str().into_iter().chain(files).map(str::trim).filter(|p| !p.is_empty()) {
        if !out.iter().any(|o| o == p) {
            out.push(p.to_string());
        }
    }
    out
}

/// A path a patch names, whole: one written relative to the session's folder `cwd` (as Codex's model often does) joined
/// to it. No folder known: left relative, which the copy guard takes as outside the copy (copy_guard.rs `leaves`),
/// never read against Cue's own folder.
fn whole_path(cwd: &str, path: &str) -> String {
    if path.starts_with('/') || cwd.is_empty() { path.to_string() } else { format!("{}/{path}", cwd.trim_end_matches('/')) }
}

/// Whether `project` has a Desk run by a lead (any of its Desks: two on one project share the setting).
fn has_desk(st: &Store, project: &str) -> bool {
    !project.is_empty() && st.desk.lead.keys().any(|id| st.desk.project_of(id) == project)
}

/// Every live session on `project`'s Desks (each Desk's sessions, its lead among them), once each.
fn desk_sessions(st: &Store, project: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let desks: Vec<&String> = st.desk.lead.keys().filter(|id| st.desk.project_of(id) == project).collect();
    for id in desks {
        for s in crate::desk::hub::core::desk::routable(st, id) {
            if !out.contains(&s.origin.session_id) {
                out.push(s.origin.session_id.clone());
            }
        }
    }
    out
}

/// Whether any of `hits` is asked first about in a project with `kinds`: only a kind Cue checks (a push to main is a
/// push too, so a project asking before any push stops it).
fn asked_about(kinds: &[&str], hits: &[&str]) -> bool {
    crate::desk::one_way::KINDS.iter().any(|k| k.offered && kinds.contains(&k.key) && hits.contains(&k.key))
}

#[cfg(test)]
mod tests {
    use super::asked_about;

    #[test]
    fn only_what_is_ticked_is_asked_about() {
        assert!(asked_about(&["main", "release", "data"], &["main", "push"]));
        assert!(asked_about(&["push"], &["main", "push"]), "any push: main too");
        assert!(!asked_about(&["main"], &["push"]), "a crew branch pushed: not main");
        assert!(!asked_about(&["deploy", "outside"], &["data"]));
        assert!(!asked_about(&["main", "release"], &["data"]), "deleting not ticked");
    }
}
