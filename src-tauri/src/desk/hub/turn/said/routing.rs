//! The lead's ROUTE and COPY lines (said.rs reads a turn's lines): where an item's work starts, on which machine, in
//! which repository, on which model.

use super::*;
use crate::desk::OnMachine;
use crate::desk::hub::landing::other_repo::OldCopy;
use crate::desk::hub::turn::your_start;

/// The lead's ROUTE line (`#new`: the reply's last ITEM). On another machine (#500) only a new session starts there,
/// and only a route made (not refused, so not answered) says on its item where it starts. `as_new`: the lead wrote `#new`.
#[allow(clippy::too_many_arguments)]
pub(super) fn route_line(st: &mut Store, project: &str, by: &By, line: Line, read: (Option<&str>, &ModelNames, &crate::desk::hub::landing::other_repo::Found), as_new: bool, now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    let id = if let Line::Route { id, .. } = &line { read.0.filter(|_| id == "new").map_or_else(|| st.desk.canon(id), str::to_string) } else { String::new() };
    // Said again after you started the item yourself (#2197): your start stands.
    let ours = st.desk.item(&id).is_some_and(|i| i.project == project);
    if let Some(told) = ours.then(|| your_start::said_again(st, by, &id, &line, as_new, fx)).flatten() {
        return answers.extend(told);
    }
    let before = answers.len();
    route_made(st, project, by, line.clone(), read, now, fx, answers);
    if ours {
        your_start::routed(st, &id, &line, !answers[before..].iter().any(|a| a.starts_with("Refused:")));
    }
    // Routed while answering you: its holder's answer comes back to your chat (#2027), as a NOTE's does.
    if answers[before..].iter().all(|a| crate::desk::hub::turn::for_you::only_went_ahead(a)) && st.desk.item(&id).is_some() {
        crate::desk::hub::turn::for_you::route_asked(st, by.sid, &id, now);
    }
}

/// `route_line`'s route, made or refused.
#[allow(clippy::too_many_arguments)]
fn route_made(st: &mut Store, project: &str, by: &By, line: Line, (last_new, model_names, routed): (Option<&str>, &ModelNames, &crate::desk::hub::landing::other_repo::Found), now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    let Line::Route { id, to, after, why, kind, on, in_dir, model, repo, agent, .. } = line else { return };
    // As the line names it: what was looked up before the store was taken goes by it.
    let said_id = id.clone();
    let id = match last_new.filter(|_| id == "new") {
        Some(n) => n.to_string(),
        None => id,
    };
    let canon = st.desk.canon(&id);
    let (in_repo, old_copy) = match route_repo(st, &canon, &said_id, &to, repo.as_deref(), routed) {
        Err(no) => return answers.push(no),
        Ok(found) => found,
    };
    // The repository it works in (#1182): this route's, else the one an earlier route gave it.
    let works_in = in_repo.clone().or_else(|| st.desk.item(&canon).filter(|i| i.project == project).and_then(|i| i.in_repo.clone()));
    let (set, moved) = match route_place(st, project, &canon, &to, on.as_deref(), in_dir.as_deref(), works_in.as_ref()) {
        Err(no) => return answers.push(no),
        Ok(placed) => placed,
    };
    let fresh = to.eq_ignore_ascii_case("new");
    let set = repo_here(st, &canon, set, works_in.as_ref(), fresh, on.is_some());
    let agent = match route_agent(st, by, &canon, agent.as_deref(), fresh) {
        Err(no) => return answers.push(no),
        Ok(a) => a,
    };
    let (model, unchecked) = match route_model(st, by, &canon, model.as_deref(), fresh, model_names, agent.as_deref(), on.as_deref()) {
        Err(no) => return answers.push(no),
        Ok(m) => m,
    };
    // Another place than where its session runs (#1259): one just started for it in the wrong place moves.
    let elsewhere = fresh && crate::desk::hub::turn::route::names_elsewhere(st, &canon, set.as_ref().and_then(|s| s.as_ref()), works_in.as_ref().filter(|_| in_repo.is_some()));
    let before = answers.len();
    route_said(st, project, by, (id, to, after, why, kind), last_new, elsewhere, now, fx, answers);
    let made = answers.len() == before;
    if made && fresh {
        if let Some(it) = st.desk.item_mut(&canon).filter(|i| i.project == project) {
            it.model = model.unwrap_or_default();
            it.agent = agent.unwrap_or_default();
            fx.items.push(canon.clone());
        }
    }
    // Said after the rest: a line here would read as the route refused.
    let let_go = in_repo.filter(|_| made).and_then(|r| into_repo(st, project, &canon, r, old_copy.as_ref(), fx));
    routed_placed(st, &canon, set, (fresh, made), fx, answers);
    if let Some(w) = moved.filter(|_| answers.len() == before) {
        answers.push(w);
    }
    if let Some(w) = let_go {
        answers.push(w);
    }
    // Routed on a Codex model no list could be checked against (#1713): said, so the lead knows it wasn't.
    if let Some(w) = unchecked.filter(|_| made) {
        answers.push(w);
    }
}

/// Item `canon`, working in another repository (`works_in`), routed to new with no on: (#1126): its new session starts in
/// that repository's checkout here, never where the Desk spreads its new sessions (another machine's clone of the Desk's
/// own repository) nor where an earlier route sent it. With on: (`on`) a machine, in that repository's clone there
/// (#1182); with work on a machine in that same repository, back to it (#2194).
fn repo_here(st: &Store, canon: &str, set: Option<Option<OnMachine>>, works_in: Option<&crate::desk::InRepo>, fresh: bool, on: bool) -> Option<Option<OnMachine>> {
    let on_machine = matches!(&set, Some(Some(o)) if !o.machine.is_empty());
    let back = !on && st.desk.item(canon).is_some_and(|i| i.remote.is_some() && i.in_repo.as_ref() == works_in);
    if works_in.is_some() && fresh && !on_machine && !back { Some(Some(OnMachine::default())) } else { set }
}

/// Where a routed item's new session starts (`on`, `in_dir`), and why not where the lead said, if it was moved. Err:
/// the route refused.
fn route_place(st: &Store, project: &str, canon: &str, to: &str, on: Option<&str>, in_dir: Option<&str>, repo: Option<&crate::desk::InRepo>) -> Result<(Option<Option<OnMachine>>, Option<String>), String> {
    let set = crate::desk::hub::landing::remote_item::route_on(st, project, canon, to, on, in_dir, repo)?;
    // Another repository (#1182): only its clone there will do, so it stays where the route says.
    if repo.is_some() {
        return Ok((set, None));
    }
    // The lead's `on:` a machine that lacks what the item needs (#1021): it starts where the Desk's work lands.
    Ok(match set {
        Some(Some(o)) => match crate::desk::hub::landing::fit::on_instead(st, canon, &o) {
            Some((there, words)) => (Some(Some(there)), Some(words)),
            None => (Some(Some(o)), None),
        },
        set => (set, None),
    })
}

/// Another repository on this Mac the route names (#635), looked up before the store was taken: the item's repository
/// and its old copy, if any. Err: the route refused.
fn route_repo(st: &Store, canon: &str, said_id: &str, to: &str, repo: Option<&str>, routed: &crate::desk::hub::landing::other_repo::Found) -> Result<(Option<crate::desk::InRepo>, Option<OldCopy>), String> {
    let Some(r) = repo else { return Ok((None, None)) };
    let (r, old) = crate::desk::hub::landing::other_repo::route_repo(st, canon, said_id, to, r, routed)?;
    Ok((Some(r), old))
}

/// The agent a new session is (#1683, Codex #1713): only with -> new (`fresh`); "pi", "codex" or "claude", None when
/// it's the lead's own (so a Pi or Codex lead's new sessions stay so). Err: the route refused.
fn route_agent(st: &Store, by: &By, canon: &str, agent: Option<&str>, fresh: bool) -> Result<Option<String>, String> {
    let Some(a) = agent else { return Ok(None) };
    if !fresh {
        return Err(format!("Refused: agent: picks what a new session is, so it goes with -> new. #{canon} wasn't routed."));
    }
    let a = match a {
        "pi" => "pi",
        "codex" => "codex",
        "claude" | "claude code" | "claude-code" => "claude",
        _ => return Err(format!("Refused: agent: is claude, pi or codex, not {a}. #{canon} wasn't routed.")),
    };
    let lead = st.sessions.get(by.sid).map(|s| s.origin.harness.as_str()).unwrap_or("");
    Ok((a != lead && !(a == "claude" && lead.is_empty())).then(|| a.to_string()))
}

/// The models a turn's `model:` words are matched against, read before the store was taken (said.rs turn_heard):
/// the lead's own agent's, and Codex's (#1713) for each machine a route to a new Codex names (its on:, "" for none),
/// from Codex itself (said.rs codex_names). None: that list couldn't be read.
#[derive(Default)]
pub(super) struct ModelNames {
    pub lead: Option<Vec<(String, String)>>,
    pub codex: std::collections::HashMap<String, Option<Vec<(String, String)>>>,
}

impl ModelNames {
    /// Codex's models on machine `on` (as the route said it; "" none), None when they couldn't be read there.
    fn codex_on(&self, on: &str) -> Option<&[(String, String)]> {
        self.codex.get(on).and_then(|l| l.as_deref())
    }
}

/// The model a new session starts on (#620): only with -> new (`fresh`); named as Claude Code here names it, or for a
/// Pi session (a Pi lead's, or `agent` pi) as Pi names it (#1680), for a Codex session (a Codex lead's, or `agent`
/// codex) as Codex's own model list on the machine it's routed to (`on`) names it (#1713), never Claude's. Another
/// agent's session than the lead's takes a Claude or Pi name as said. Ok: the model, and for a Codex whose list
/// couldn't be read, words saying it wasn't checked. Err: the route refused, with why.
#[allow(clippy::too_many_arguments)]
fn route_model(st: &Store, by: &By, canon: &str, model: Option<&str>, fresh: bool, names: &ModelNames, agent: Option<&str>, on: Option<&str>) -> Result<(Option<String>, Option<String>), String> {
    match model {
        None => Ok((None, None)),
        Some(_) if !fresh => Err(format!("Refused: model: picks the model a new session starts on, so it goes with -> new. #{canon} wasn't routed.")),
        Some(m) => {
            let lead = st.sessions.get(by.sid).map(|s| s.origin.harness.as_str()).unwrap_or("");
            let (harness, model_names) = match agent {
                Some(a) => (a, None),
                None => (lead, names.lead.as_deref()),
            };
            let codex_list = names.codex_on(on.unwrap_or(""));
            let named = match harness {
                "" | "claude" => crate::desk::model_pick::named(m, model_names),
                "pi" => crate::desk::model_pick::named_pi(m, model_names),
                // Codex's own list whoever leads: a Claude lead's list is never a Codex's.
                "codex" => crate::desk::model_pick::named_codex(m, codex_list),
                _ => crate::desk::model_pick::named(m, None),
            };
            let named = named.map_err(|no| format!("Refused: {no} #{canon} wasn't routed. Route it again with one of them, or without model: for the Desk's default."))?;
            let unchecked = (harness == "codex" && codex_list.is_none() && named != crate::desk::model_pick::DEFAULT).then(|| {
                let place = on.filter(|o| !o.is_empty()).unwrap_or("this Mac");
                format!("#{canon} goes to a new Codex on {named}, but Cue couldn't read Codex's models on {place}, so {named} wasn't checked: if Codex there doesn't have it, the session won't start.")
            });
            Ok((Some(named), unchecked))
        }
    }
}

/// A routed item moved into repository `r`: its empty copy of the repository it was in (`old_copy`) goes (#1126): it
/// gets one of this one as its holder takes it, so where it starts, its copy and where it may edit are all this
/// repository. What the lead is told of the copy let go.
fn into_repo(st: &mut Store, project: &str, canon: &str, r: crate::desk::InRepo, old_copy: Option<&OldCopy>, fx: &mut Effects) -> Option<String> {
    let it = st.desk.item_mut(canon).filter(|i| i.project == project)?;
    let mut let_go = None;
    if let Some(c) = old_copy.filter(|c| it.tree.as_ref().is_some_and(|t| t.path == c.path)) {
        let gone = it.clone();
        (it.tree, it.copy_failed, it.no_copy_wait) = (None, false, false);
        fx.trees_gone.push(gone);
        let_go = Some(format!("#{canon}'s copy of {} ({}) had no work in it and was let go: it works in a copy of {} from now on.", c.repo, c.path, r.repo));
    }
    // Its work on a machine is in the repository it was in (#2194): it stays there, and it starts anew in this one.
    if let Some(was) = it.remote.take_if(|_| it.in_repo.as_ref() != Some(&r)) {
        if it.tree.as_ref().is_some_and(|t| crate::desk::hub::landing::remote_item::is_remote_copy(t, canon)) {
            fx.trees_gone.push(it.clone());
            it.tree = None;
        }
        if !was.machine.is_empty() {
            let_go = Some(format!("#{canon}'s work on {} stays there, in {}: it's in another repository, and #{canon} starts anew in {}.", crate::machines::display_name(&was.machine), was.folder, r.repo));
        }
    }
    it.in_repo = Some(r);
    fx.items.push(canon.to_string());
    let_go
}

/// Where a route made (`made`: nothing answered) starts its item's new session, `set`; a route to new (`fresh`) that
/// won't start where its Desk sends items, for want of something there (#1021), says why.
fn routed_placed(st: &mut Store, canon: &str, set: Option<Option<OnMachine>>, (fresh, made): (bool, bool), fx: &mut Effects, answers: &mut Vec<String>) {
    let unplaced = set.is_none() && fresh && made;
    if let (Some(set), true) = (set, made) {
        if let Some(it) = st.desk.item_mut(canon) {
            it.on_machine = set;
            fx.items.push(canon.to_string());
        }
    }
    if let Some(w) = unplaced.then(|| crate::desk::hub::landing::fit::route_words(st, canon)).flatten() {
        answers.push(w);
    }
}

/// The lead's COPY line (`id`, `repo`, `branch`, `why`), its repository looked up in `repos` before the store was
/// taken (desk/hub/landing/named_copy.rs); a refusal into `answers`.
#[allow(clippy::too_many_arguments)]
pub(super) fn copy_line(st: &mut Store, project: &str, by: &By, (id, repo, branch, why): (String, String, String, String), repos: &[(String, Result<(String, String), String>)], now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    let found = repos.iter().find(|(r, _)| *r == repo).map(|(_, f)| f.clone()).unwrap_or_else(|| Err("Cue didn't look it up".into()));
    match crate::desk::hub::landing::named_copy::copy_said(st, project, by, &id, found, &branch, &why, now, fx) {
        Ok(pending) | Err(pending) => answers.push(pending),
    }
}

/// The lead's ROUTE line (`id`, `to`, `after`, `why`, `kind`), `#new` naming the reply's last ITEM (`last_new`); what
/// it's told of it into `answers`.
#[allow(clippy::too_many_arguments)]
fn route_said(st: &mut Store, project: &str, by: &By, line: (String, String, Option<String>, String, Option<String>), last_new: Option<&str>, elsewhere: bool, now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    let (id, to, after, why, kind) = line;
    // An old tag ("#d7k2") names the item by its number from now.
    let id = if id == "new" { last_new.map(str::to_string) } else { Some(st.desk.canon(&id)) };
    let Some(id) = id else {
        answers.push("Refused: ROUTE #new has no ITEM line before it in this reply. You can add the ITEM: line first, or route the item by its number.".into());
        return;
    };
    // After another Desk's item (#540): only one on the same code (desk/across.rs).
    let after = match after.as_deref() {
        Some("new") => last_new.map(str::to_string),
        Some(a) => match crate::desk::across::named(st, project, a) {
            Ok(a) => Some(a),
            Err(why) => {
                let a = crate::desk::across::split(a).1;
                answers.push(format!("Refused: #{id} can't wait after #{a}: #{a} {why}. You can route #{id} without after:, or ask the user (ASK: #{id} | …)."));
                return;
            }
        },
        None => None,
    };
    // The lead says what it is as it routes it (before, so whoever takes it is told).
    if let (Some(k), Some(it)) = (kind, st.desk.item_mut(&id).filter(|i| i.project == project)) {
        it.kind = k;
        fx.items.push(id.clone());
    }
    // A route made isn't answered: the lead knows what it said, and each answer costs it a turn.
    if let Some(said) = crate::desk::hub::turn::route::route_placed(st, project, by, &id, &to, after, &why, elsewhere, now, fx).filter(|s| !s.starts_with("Taken:")) {
        answers.push(said);
    }
}
