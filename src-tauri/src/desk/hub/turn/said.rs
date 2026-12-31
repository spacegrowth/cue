//! What the Desk reads from its lead at a turn's end (desk/hub/core/desk.rs): the lead's lines (ITEM, ROUTE, DONE, TITLE,
//! SPLIT, CUT, MERGE, KEEP…), and `desk_turn_ended`, which reads every turn's lines.

use crate::desk::hub::prelude::*;
use crate::desk::parse::{self, Line};
use crate::desk::DeskItem;
use crate::desk::hub::core::desk::{Effects, resolve, secs, shown_name};
use crate::desk::hub::turn::route::{By, decide, decide_call, note, route, waits_on};
use crate::desk::hub::turn::once;
use crate::desk::hub::turn::heard::{desk_line_start, holder_said, kind_of, new_item, replied, session_items};

use crate::desk::one_cause;

mod cause_first;
mod codex_list;
mod context_keep;
use context_keep::keep;
mod one_cause_said;
use one_cause_said::{from_loop_run, loop_run};
mod item_said;
pub(crate) use item_said::{item_said, reused_answer};
mod new_ids;
mod routing;
mod show;
mod rename_said;
mod stop_said;
mod talk_said;
use new_ids::{new_or_canon, with_new};
use routing::{copy_line, route_line};
use show::{rules_said, show_said};

/// The first "#id" in `text` that's an item of `project`.
fn item_named(st: &Store, project: &str, text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '#')).filter_map(|w| w.strip_prefix('#')).map(str::to_ascii_lowercase).find(|id| st.desk.item(id).is_some_and(|i| i.project == project))
}

/// What the `loops` read keeps a `loop:` run under, beside the LOOP lines' folders.
fn run_key(said: &str) -> String {
    format!("run:\n{}", said.trim().trim_matches(['`', '*', '#']).trim())
}

/// The lead filed item `id` to carry on from item `from` of `project` (`ITEM: … | from: #<from> | picked: <option>`,
/// #606), as when you picked an option in its chat and it closes the mocks item itself: each links to the other, as
/// a Pick does (`builds` / `built_as`), so the finished item says which item builds your pick and that one where it
/// came from. `picked` (may be empty: a follow-on that isn't a pick) is kept on both. A link already there to an
/// item still on the Desk is kept.
pub(crate) fn follow_on(st: &mut Store, project: &str, id: &str, from: &str, picked: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let from = st.desk.canon(from);
    if from == id {
        return Err(format!("Refused: from: #{from} on #{id}: an item can't follow itself."));
    }
    match st.desk.item(&from) {
        None => return Err(format!("Refused: from: #{from} on #{id}: there's no #{from}.")),
        Some(f) if f.project != project => return Err(format!("Refused: from: #{from} on #{id}: #{from} is on another Desk.")),
        _ => {}
    }
    let picked = if picked.is_empty() { String::new() } else { crate::desk::hub::turn::act::letter_of(picked).unwrap_or_else(|| picked.trim().to_string()) };
    let kept = st.desk.item(&from).map(|f| f.built_as.clone()).filter(|b| !b.is_empty() && b != id && st.desk.item(b).is_some());
    let f = st.desk.item_mut(&from).ok_or("no such item")?;
    if kept.is_none() {
        f.built_as = id.to_string();
    }
    if f.picked.is_empty() && !picked.is_empty() {
        f.picked = picked.clone();
    }
    let option = f.picked.clone();
    let repo = f.in_repo.clone();
    f.updated = secs(now);
    let b = st.desk.item_mut(id).ok_or("no such item")?;
    // It works where the item it follows did (#1886), unless it has a repository already or has started.
    if b.in_repo.is_none() && b.holder.is_none() && b.tree.is_none() {
        b.in_repo = repo;
    }
    if b.builds.is_empty() {
        b.builds = from.clone();
        b.from_pick = if picked.is_empty() { option } else { picked.clone() };
    }
    fx.items.push(from.clone());
    fx.items.push(id.to_string());
    // Your pick in its chat closes the item it picks on, as a Pick on its page does (#667), even while its holder
    // still has it: never left to its holder's DONE, which would take it to your check.
    if !picked.is_empty() && st.desk.item(&from).is_some_and(|f| f.built_as == id) {
        crate::desk::hub::turn::pick::picked_in_chat(st, &from, id, &picked, now, fx);
    }
    Ok(())
}

/// Read before the store was taken: the repositories COPY lines name, the projects LOOP lines name with their folders,
/// the model names a route's model: is matched against when the turn says one (routing::ModelNames: the lead's own agent's,
/// Claude Code's or Pi's, and Codex's from Codex itself, desk/model_pick.rs), and the repositories ROUTE
/// lines name with repo: (desk/hub/landing/other_repo.rs).
type Read<'a> = (&'a [(String, Result<(String, String), String>)], &'a [(String, Option<String>)], &'a routing::ModelNames, &'a crate::desk::hub::landing::other_repo::Found);

/// Lead `lsid` of `project` said `text` at its turn's end: its ITEM, ROUTE, ASK and DECIDED lines.
/// `repos`: the repositories its COPY lines name, found before the store was taken (desk/hub/landing/named_copy.rs).
/// `loops`: each LOOP line's project and folder said (`loop_key`), with the folder on this Mac Cue found for it
/// (Hub::loop_folder).
#[allow(clippy::too_many_arguments)]
fn lead_said(st: &mut Store, project: &str, lsid: &str, text: &str, read: Read<'_>, changes: &crate::desk::hold_check::Changes, now: u64, fx: &mut Effects) {
    let name = st.sessions.get(lsid).map(shown_name).or_else(|| st.desk.lead.get(project).map(|l| l.name.clone())).unwrap_or_default();
    // While you're away its ASKs go back to it (#471), except in its reply to a message you just wrote (#1401): you're
    // plainly here, so that reply shows in full, its question with it; nor while you wrote it in the last few minutes
    // (#1624: a question was decided for you while you were typing).
    let away = crate::desk::hub::away::away::away_in_force(st, project)
        && crate::desk::hub::stall::unstick::yours_answered(st, lsid).is_none()
        && !crate::desk::hub::turn::for_you::wrote_lately(st, lsid, now);
    let mut r = Reading { project, lsid, name: &name, last_new: None, answers: Vec::new(), away, back: Vec::new(), items: Vec::new(), now };
    for line in once::lead_lines(st, lsid, text) {
        // "#new" means the reply's last ITEM in every line (#1397): resolved here, once, before any line is read.
        let line = match with_new(line, r.last_new.as_deref()) {
            Ok(line) => line,
            Err(no) => {
                r.answers.push(no);
                continue;
            }
        };
        // To a session you wrote to after the lead's last block (#2069): it goes, and the lead is told once, with your words.
        let mark = talk_said::before(st, project, &line, now, fx);
        if let Some(line) = item_line_said(st, &mut r, line, read.1, fx) {
            work_line_said(st, &mut r, line, read, changes, fx);
        }
        talk_said::after(st, mark, fx, &mut r.answers);
    }
    started_after_queued(st, &mut r.answers, fx);
    r.answers.extend(crate::desk::hub::lead::inbox::when_said(st, project, lsid, text, now, fx));
    r.answers.extend(crate::desk::hub::lead::notify::reply_said(st, project, lsid, &r.items, text, now, fx));
    let by = r.by();
    lead_said_end(st, project, &by, text, (r.answers, r.back), now, fx);
}

/// What reading a lead's lines carries from one line to the next: who said them, the item its latest ITEM line named
/// (what a later line without an id means), what it's told of its lines in one message once they're read (#248),
/// and the questions sent back while you're away.
struct Reading<'a> {
    project: &'a str,
    lsid: &'a str,
    name: &'a str,
    last_new: Option<String>,
    answers: Vec<String>,
    away: bool,
    back: Vec<(String, Option<String>)>,
    /// The items this reading's ITEM lines came to (`reused_answer`).
    items: Vec<String>,
    now: u64,
}

impl<'a> Reading<'a> {
    /// The lead, as the lines it said name it.
    fn by(&self) -> By<'a> {
        By { name: self.name, sid: self.lsid }
    }
}

/// A lead's line about the Desk's items (ITEM, DONE, TITLE, SEE, SPLIT, CUT, MERGE, NOTE, FEATURE, WAY, SHOW…), read;
/// any other line is given back, for work_line_said.
fn item_line_said(st: &mut Store, r: &mut Reading<'_>, line: Line, loops: &[(String, Option<String>)], fx: &mut Effects) -> Option<Line> {
    let (project, now, by) = (r.project, r.now, r.by());
    match line {
        Line::Item { kind, title, see, done_when, follows, picked, way, from_loop, checks, .. } => new_item_said(st, r, (&kind, &title, &see, &done_when), (&follows, &picked, &way), (&from_loop, &checks, loops), fx),
        Line::Done { ids } => lead_done(st, project, &by, &ids, now, fx),
        Line::Title { id, title } => r.answers.extend(retitle(st, project, &by, &id, &title, now, fx)),
        Line::See { id, see, done_when } => {
            let id = st.desk.canon(&id);
            r.answers.extend(see_said(st, project, &by, &id, &see, &done_when, now, fx).err());
        }
        Line::Split { id, titles } => split(st, project, &by, &id, &titles, now, fx, &mut r.answers),
        Line::Cut { id, on, why } => cut(st, project, &by, &id, &on, &why, now, fx, &mut r.answers),
        Line::Merge { id, into, why } => merge(st, project, &by, &id, &into, &why, now, fx, &mut r.answers),
        // Sent once from a turn (#1172): the same turn read again doesn't send it again.
        Line::Note { id, text } => {
            let id = st.desk.canon(&id);
            if crate::desk::hub::turn::once::sent_once(st, r.lsid, &format!("note|{id}|{}", text.trim())) {
                allow_on_your_word(st, project, &by, &id, (&text, false), now, fx);
                // A note written while answering you: its holder's answer comes back to your chat (#1624).
                match note(st, project, &by, &id, &text, now, fx) {
                    Ok(()) => crate::desk::hub::turn::for_you::note_asked(st, r.lsid, &id, now),
                    Err(no) => r.answers.push(no),
                }
            }
        }
        Line::Unstick { what, id, commit, why } => r.answers.extend(unstick_line(st, project, &by, (&what, &id, &commit, &why), r.last_new.as_deref(), now, fx)),
        Line::Feature { id, name, pieces } => r.answers.extend(crate::desk::hub::turn::features::feature_said(st, project, &by, id, &name, &pieces, r.last_new.as_deref(), now, fx).err()),
        Line::Way { id, way } => {
            let id = new_or_canon(st, &id, r.last_new.as_deref());
            match crate::desk::hub::turn::way::set_way(st, Some(project), &id, &way, now) {
                Ok(_) => fx.items.push(id),
                Err(no) => r.answers.push(format!("WAY: #{id} -> {way} wasn't done: {no}.")),
            }
        }
        Line::Show { ids, desk } => show_said(st, project, r.lsid, &ids, desk, now, fx, &mut r.answers),
        Line::Rules { names } => r.answers.push(rules_said(&names)),
        other => return Some(other),
    }
    None
}

/// An ITEM: line of the lead's: the item it names (item_said), with the way it lands by and the item it carries on
/// from when the line said them; the item a later line without an id means.
fn new_item_said(st: &mut Store, r: &mut Reading<'_>, (kind, title, see, done_when): (&str, &str, &str, &str), (follows, picked, way): (&str, &str, &str), (from_loop, checks, loops): (&str, &str, &[(String, Option<String>)]), fx: &mut Effects) {
    let (project, now) = (r.project, r.now);
    let run = if from_loop.is_empty() { None } else { loops.iter().find(|(k, _)| *k == run_key(from_loop)).and_then(|(_, f)| f.as_deref()).and_then(loop_run) };
    // From a loop's problem (#1403): it starts as "find the cause", since the tester only saw the fault.
    let from_run = run.is_some();
    let (title, done_when) = if from_run { (cause_first::title(title), cause_first::done_when(done_when)) } else { (title.to_string(), done_when.to_string()) };
    let (title, done_when) = (title.as_str(), done_when.as_str());
    // One cause, one item (#1404): a check an open item holds already goes onto that item, never a second.
    let checks = one_cause_said::checks(checks, run.as_ref(), title);
    if one_cause_said::joined(st, r, title, &checks, run.as_ref(), fx) {
        return;
    }
    let (id, fresh) = item_said(st, project, kind, title, see, done_when, r.name, now, fx);
    r.answers.extend(reused_answer(st, r.lsid, &id, title, fresh, &mut r.items));
    // Filed answering a message of yours (#1634): that message goes with it.
    if fresh {
        item_said::link_your_message(st, r.lsid, &id, now);
    }
    if let Some(it) = st.desk.item_mut(&id).filter(|_| !checks.is_empty()) {
        one_cause::add_checks(it, &checks);
    }
    // Filed from a loop's findings (#994): it links back to that run.
    from_loop_said(st, r, &id, title, from_loop, loops, fx);
    // The way it lands by, when the lead named one (desk/ways.rs).
    if !way.is_empty() {
        match crate::desk::hub::turn::way::set_way(st, Some(project), &id, way, now) {
            Ok(_) => fx.items.push(id.clone()),
            Err(no) => r.answers.push(format!("ITEM: {} | way: {way} wasn't set: {no}. It lands by the Desk's default.", title.trim())),
        }
    }
    if !follows.is_empty() {
        r.answers.extend(follow_on(st, project, &id, follows, picked, now, fx).err());
    }
    // Filed because you asked for a release (#1305): your yes stands for its push and publish, whoever takes it.
    if let Some(said) = crate::desk::hub::away::yes_by_lead::release_asked_for(st, r.lsid, title) {
        release_yes_on_item(st, project, r.name, r.lsid, &id, &said, now, fx);
    }
    r.last_new = Some(id);
}

/// An ITEM line filed from a loop's findings (`loop: <run id>`, #994): item `id` links back to that run, found in
/// `loops` before the store was taken; the lead is told when there's no such run.
fn from_loop_said(st: &mut Store, r: &mut Reading<'_>, id: &str, title: &str, from_loop: &str, loops: &[(String, Option<String>)], fx: &mut Effects) {
    if from_loop.is_empty() {
        return;
    }
    match loops.iter().find(|(k, _)| *k == run_key(from_loop)).and_then(|(_, f)| f.as_deref()).and_then(loop_run).map(|r| (r.id, r.name)) {
        Some((run, loop_name)) => {
            if let Some(it) = st.desk.item_mut(id).filter(|it| it.from_loop.is_empty()) {
                it.from_loop = run.to_string();
                it.from_loop_name = loop_name.to_string();
                fx.items.push(id.to_string());
            }
        }
        None => r.answers.push(format!("ITEM: {} | loop: {from_loop}: there's no loop run {from_loop}, so it doesn't link to one.", title.trim())),
    }
}

/// A lead's line about the work and its sessions (ROUTE, ASK, CONTEXT keep, COPY, HOLD, TELL, ANSWER, LANDS, LOOP,
/// MOVE…), read; the lines any session may say are read elsewhere (any_session_said).
fn work_line_said(st: &mut Store, r: &mut Reading<'_>, line: Line, (repos, loops, model_names, routed): Read<'_>, changes: &crate::desk::hold_check::Changes, fx: &mut Effects) {
    let (project, lsid, name, now, by) = (r.project, r.lsid, r.name, r.now, r.by());
    match line {
        route @ Line::Route { .. } => route_line(st, project, &by, route, (r.last_new.as_deref(), model_names, routed), now, fx, &mut r.answers),
        Line::Ask { question, choices, item } => ask_said(st, project, lsid, (question, choices, item), r.away.then_some(&mut r.back), fx),
        Line::Context { who, what, why } if what == "keep" => r.answers.extend(keep(st, project, &by, &who, &why, now, fx)),
        Line::Context { who, what, .. } => r.answers.push(format!("Refused: CONTEXT: {who} -> {what}: keep is the only thing CONTEXT does (CONTEXT: <session or me> -> keep | why: …).")),
        Line::Copy { id, repo, branch, why } => copy_line(st, project, &by, (new_or_canon(st, &id, r.last_new.as_deref()), repo, branch, why), repos, now, fx, &mut r.answers),
        Line::Hold { id, area, till, why } => {
            let id = new_or_canon(st, &id, r.last_new.as_deref());
            r.answers.push(crate::desk::holds::hold_said(st, project, &by, &id, area, till, why, changes, now, fx));
        }
        Line::Unhold { id } => {
            let id = st.desk.canon(&id);
            r.answers.push(crate::desk::holds::unhold_said(st, project, &id, fx));
        }
        // Sent once from a turn (#1172), as a NOTE is.
        Line::Tell { to, item, text } => {
            if crate::desk::hub::turn::once::sent_once(st, lsid, &format!("tell|{}|{}", to.as_deref().unwrap_or("*"), text.trim())) {
                r.answers.push(crate::desk::tell::tell_said(st, project, name, lsid, to, item, &text, now, fx));
            }
        }
        Line::Finding { aim, text } => r.answers.push(crate::desk::tell::finding_said(st, project, name, lsid, &aim, &text, now, fx)),
        Line::Disagree { to, item, text } => r.answers.push(crate::desk::escalate::disagree_said(st, project, name, lsid, &to, item, &text, now, fx)),
        Line::Answer { id, text } => {
            let canon = st.desk.canon(&id);
            if allow_on_your_word(st, project, &by, &canon, (&text, true), now, fx) {
                // Your yes was what it answered: no "nothing to answer" for it when no other question waits.
                let mut told = Vec::new();
                cleanup_said(st, project, &by, &id, Some(text), now, fx, &mut told);
                r.answers.extend(told.into_iter().filter(|t| !t.starts_with("No question from")));
            } else {
                cleanup_said(st, project, &by, &id, Some(text), now, fx, &mut r.answers);
            }
        }
        // With your message it answers (#1641): a machine named there may be added to the Desk.
        Line::Lands { part, to, steps, why } => {
            let yours = crate::desk::hub::stall::unstick::yours_answered(st, lsid);
            fx.lands.push(crate::desk::hub::lead::lands::Proposal { lsid: lsid.to_string(), desk: project.to_string(), part, to, steps, why, way: None, tap: false, yours });
        }
        Line::LandsWay { change, why } => fx.lands.push(crate::desk::hub::lead::lands::Proposal { lsid: lsid.to_string(), desk: project.to_string(), part: format!("way {}", change.name), to: change.what.clone(), steps: vec![], why, way: Some(change), tap: false, yours: None }),
        l @ (Line::Install | Line::RunAgain { .. }) => fx.install.push((project.to_string(), if let Line::RunAgain { id } = l { st.desk.canon(&id) } else { String::new() })),
        Line::Pause { on, why } => fx.pause.push((project.to_string(), on, name.to_string(), lsid.to_string(), why)),
        Line::Pass { id, .. } => cleanup_said(st, project, &by, &id, None, now, fx, &mut r.answers),
        Line::Loop(d) => loop_said(st, project, &by, d, loops, now, fx, &mut r.answers),
        Line::Move { id, to, why } => {
            let id = new_or_canon(st, &id, r.last_new.as_deref());
            r.answers.push(crate::desk::move_desk::move_said(st, project, name, lsid, &id, &to, &why, now, fx));
        }
        Line::Rename { who, name } => r.answers.extend(rename_said::rename_said(st, project, lsid, &who, &name, fx)),
        Line::Stop { id } => r.answers.extend(stop_said::stop_said(st, project, &id, fx)),
        Line::PutBack { id, files, drop } => r.answers.extend(crate::desk::hub::landing::put_back::said(st, project, name, lsid, &id, files, drop, fx)),
        // Read for any session (any_session_said), or a holder's (heard.rs).
        Line::Designs { .. } | Line::Preview { .. } | Line::IfPicked { .. } | Line::Picked { .. } | Line::ToLead { .. } | Line::Check { .. } | Line::NotDone { .. } | Line::PeerAsk { .. } | Line::PeerReply { .. } | Line::PeerChoice { .. } => {}
        // Read already (item_line_said).
        Line::Item { .. } | Line::Done { .. } | Line::Title { .. } | Line::See { .. } | Line::Split { .. } | Line::Cut { .. } | Line::Merge { .. } | Line::Note { .. } | Line::Unstick { .. } | Line::Feature { .. } | Line::Way { .. } | Line::Show { .. } | Line::Rules { .. } => {}
    }
}

/// A route's "Queued: #id is next for …" answer for an item a later line of the same turn sent to a new session (its
/// START, with the session it was next for still busy): said as it ended up (#656). Told it was queued, the lead took
/// its route as not taken and routed it to new again.
fn started_after_queued(st: &Store, answers: &mut [String], fx: &Effects) {
    for a in answers.iter_mut() {
        let Some(id) = a.strip_prefix("Queued: #").and_then(|r| r.split([' ', ',']).next()).map(str::to_string) else { continue };
        if fx.starts.iter().any(|s| s.id == id) && st.desk.item(&id).is_some_and(|i| i.next_for.is_none()) {
            *a = format!("Taken: #{id} to a new session now, as your START said (the session it was next for is busy); Cue is starting it.");
        }
    }
}

/// What the lead is told once its lines are read: `answers` to them, any route it wrote that couldn't be read, and
/// the questions sent `back` while you're away; then its calls on the Desk's list.
fn lead_said_end(st: &mut Store, project: &str, by: &By, text: &str, (mut answers, back): (Vec<String>, Vec<(String, Option<String>)>), now: u64, fx: &mut Effects) {
    for line in once::untold(st, by.sid, "route", parse::unread_routes(text)) {
        answers.push(format!("Couldn't read this line as a route: {line}\nWrite it as ROUTE: #<id> -> <session> | why: <reason> ({}).", parse::route_fix(&line)));
    }
    // Any other Desk line Cue couldn't read (#1397): did nothing, and the lead is told so.
    for line in once::untold(st, by.sid, "unread", parse::unread_lines(text)) {
        answers.push(format!("Couldn't read this line, so it did nothing: {line}\nWrite it in the form your Desk rules give (SHOW: rules <name> shows them)."));
    }
    // One written out in full in a code block or a > quote (#1597): skipped, and the lead is told so.
    for line in once::untold(st, by.sid, "blocked", parse::blocked_lines(text)) {
        answers.push(format!("Skipped this line, so it did nothing: {line}\nIt's inside a code block or a > quote, which Cue reads as an example. To act on it, write it again on a line of its own, outside any block or quote."));
    }
    if !back.is_empty() {
        answers.push(crate::desk::hub::away::away::sent_back_words(&back));
    }
    crate::desk::hub::turn::for_you::route_answers(st, project, by.sid, answers, fx);
    lead_calls(st, project, by, text, back, now, fx);
}

/// The lead's PARK, LAND FIRST or other unstick line: what the lead is told when it's refused. PARK: #new parks the
/// reply's last ITEM (#385); LAND FIRST may name another Desk's item on the same code (#540).
fn unstick_line(st: &mut Store, project: &str, by: &By, (what, id, commit, why): (&str, &str, &str, &str), last_new: Option<&str>, now: u64, fx: &mut Effects) -> Option<String> {
    let id = if what == "land_first" && id != "new" {
        match crate::desk::across::named(st, project, id) {
            Ok(id) => id,
            Err(no) => {
                let id = crate::desk::across::split(id).1;
                return Some(format!("Refused: LAND FIRST #{id}: #{id} {no}. You can move up an item on this repository, or ask the user (ASK: #{id} | …)."));
            }
        }
    } else {
        new_or_canon(st, id, last_new)
    };
    crate::desk::hub::stall::unstick::unstick(st, project, by, what, &id, commit, why, now, fx).err()
}

/// What a turn's lines need that was found before the store was taken (Hub::turn_heard): each item's work not yet
/// committed, feature pieces on disk, the repositories COPY and ROUTE lines name, the folders LOOP lines name, the files HOLD
/// lines' copies changed, the model names its routes' model: go by (the lead's agent's, and Codex's own), and the time.
struct Heard {
    loose: Vec<(String, Vec<String>)>,
    from_disk: Vec<DeskItem>,
    repos: Vec<(String, Result<(String, String), String>)>,
    routed: crate::desk::hub::landing::other_repo::Found,
    loops: Vec<(String, Option<String>)>,
    changes: crate::desk::hold_check::Changes,
    model_names: routing::ModelNames,
    /// The prompt that began the turn (hub/turn_once.rs `turn_key`).
    key: String,
    now: u64,
}

/// Session `sid`'s turn, saying `text`, acted on under the store's lock with what was `heard` before it was taken:
/// a held DONE goes ahead, its reply goes to its items, its lines are read, and an item it ended on is asked about.
fn turn_said(st: &mut Store, sid: &str, text: &str, turn: &[crate::model::TurnPart], said: bool, heard: Heard) -> Effects {
    let Heard { loose, from_disk, repos, routed, loops, changes, model_names, key, now } = heard;
    crate::desk::hub::turn::features::bring_back(st, from_disk);
    let mut fx = Effects::default();
    // The turn its messages go from (#1172): read again, it sends none of them twice.
    once::turn_read(st, sid, text, &key);
    // A DONE it said while its crew or agents worked: they're done now, so it goes ahead (#393).
    crate::desk::hub::turn::heard::held_done(st, sid, now, &mut fx);
    for (id, files) in &loose {
        if let Some(it) = st.desk.item_mut(id) {
            it.loose = files.clone();
        }
    }
    // What it was at work on as its turn ended: what this turn's DONE lines don't close stalled there.
    // Its reply goes only to the items it's tagged with (#176): the one the message it answers names, and
    // those its DONE lines name; untagged, to none. A turn that ends untagged with one item at work still
    // stalls there: Cue's ask names the item, so the answer to it is tagged.
    let held = crate::desk::hub::stall::stall::at_work_with(st, sid);
    let mut on = crate::desk::hub::stall::stall::about(st, text, &held, crate::desk::hub::stall::stall::now_on(st, sid).as_deref());
    replied(st, sid, text, turn, &crate::desk::hub::turn::heard::answered_on(st, sid, text, &on), now, &mut fx);
    crate::desk::hub::turn::asked::answered(st, sid, text, &loose, now, &mut fx);
    // NOT DONE on an item to check (#627), after its question settled: back at work.
    crate::desk::hub::turn::asked::not_done(st, sid, text, now, &mut fx);
    if on.is_empty() && held.len() == 1 {
        on = held;
    }
    if !said {
        crate::desk::hub::stall::stall::stalls_asked(st, sid, text, &on, now, &mut fx);
        return fx;
    }
    crate::desk::hub::turn::heard::any_session_said(st, sid, text, now, &mut fx);
    let lead = st.desk.lead_of(sid);
    match &lead {
        Some(project) => lead_said(st, project, sid, text, (&repos, &loops, &model_names, &routed), &changes, now, &mut fx),
        None => session_items(st, sid, text, now, &mut fx),
    }
    if st.desk.items.iter().any(|i| i.holder.as_ref().is_some_and(|h| h.is(sid))) {
        holder_said(st, sid, text, lead.is_none(), now, &mut fx);
    }
    crate::desk::hub::stall::stall::stalls_asked(st, sid, text, &on, now, &mut fx);
    fx
}

/// The lead's LOOP line (#583): a loop drafted for project `d.project`, kept on the Desk as one of the lead's moves
/// with the draft a loop card reads, in that project's folder (`loops`). Nothing starts: you press Start loop on its
/// card. One with no folder Cue knows, or no goal or done when, is refused and the lead is told why.
#[allow(clippy::too_many_arguments)]
fn loop_said(st: &mut Store, project: &str, by: &By, d: crate::desk::parse::LoopDraft, loops: &[(String, Option<String>)], now: u64, fx: &mut Effects, answers: &mut Vec<String>) {
    let Some(folder) = loops.iter().find(|(k, _)| *k == loop_key(&d)).and_then(|(_, f)| f.clone()) else {
        let no = if d.folder.is_empty() {
            format!("Cue knows no folder of a project by that name on this Mac. You can add its folder to the line (folder: ~/development/{}), or ask the user where it is.", d.project)
        } else {
            format!("{} is no folder on this Mac. You can write its full path after folder:, or ask the user where it is.", d.folder)
        };
        answers.push(format!("Refused: LOOP: {}: {no}", d.project));
        return;
    };
    if d.goal.is_empty() || d.done_when.is_empty() {
        answers.push(format!("Refused: LOOP: {}: a loop needs goal: and done when:. Write the line again with both.", d.project));
        return;
    }
    let mut draft = json!({ "name": d.name, "project": d.project, "folder": folder, "goal": d.goal, "done_when": d.done_when, "check": d.check,
        "decisions": if d.decisions.is_empty() { "one-way" } else { d.decisions.as_str() } });
    for (k, v) in [("rounds", d.rounds.map(Value::from)), ("time_min", d.time_min.map(Value::from)), ("spend_usd", d.spend_usd.map(Value::from))] {
        if let Some(v) = v {
            draft[k] = v;
        }
    }
    // One that only tests and tells the Desk lead what fails (#971): as a chat's cue-loop block says it.
    if d.report {
        draft["report"] = Value::Bool(true);
        // The Desk whose lead drafted it, which hears what it finds (#994): a project can have several Desks.
        draft["desk"] = Value::from(project);
        // Its checks page: each problem it finds comes under a check's name (#1402).
        if !d.checks.is_empty() {
            draft["checks"] = Value::from(d.checks.as_str());
        }
    }
    // Said again in a later reply: the card is there already.
    if st.desk.decisions.iter().any(|x| x.project == project && x.act == "loop" && x.draft.as_ref() == Some(&draft)) {
        return;
    }
    let name = if d.name.is_empty() { "a loop".to_string() } else { format!("\"{}\"", d.name) };
    decide(st, project, None, by.name, by.sid, &format!("Drafted {name} for {}, for you to start", d.project), "", now, fx);
    if let Some(x) = st.desk.decisions.last_mut() {
        x.act = "loop".into();
        x.undo = "none".into();
        x.draft = Some(draft);
    }
}

/// What a LOOP line's folder is found by: its project and the folder it names.
fn loop_key(d: &crate::desk::parse::LoopDraft) -> String {
    format!("{}\n{}", d.project, d.folder)
}

/// Lead `lsid`'s ASK line: a card asking you, or, while the owner is away (`back`: Some), kept to send back to it to
/// decide itself (#471). About an item of this Desk's: it shows on that item as waiting on you (`shown`).
type Ask = (String, Vec<String>, Option<String>);
fn ask_said(st: &Store, project: &str, lsid: &str, (question, choices, item): Ask, back: Option<&mut Vec<(String, Option<String>)>>, fx: &mut Effects) {
    let item = item.map(|i| st.desk.canon(&i)).filter(|i| st.desk.item(i).is_some_and(|x| x.project == project));
    match back {
        Some(back) => back.push((question, item)),
        None => fx.asks.push((lsid.to_string(), project.to_string(), question, choices, item)),
    }
}

/// Lead `by`'s DECIDED lines in `text`, each a call on the Desk. Those made in place of ASKs sent back before this
/// turn are marked with them; this turn's ASKs sent back (`back`, #471) wait for its next calls.
fn lead_calls(st: &mut Store, project: &str, by: &By, text: &str, back: Vec<(String, Option<String>)>, now: u64, fx: &mut Effects) {
    let first = st.desk.decisions.len();
    for (what, why, minor) in once::calls(st, by.sid, text) {
        let item = item_named(st, project, &what).or_else(|| item_named(st, project, &why));
        decide_call(st, project, item, by.name, by.sid, (&what, &why, minor), true, now, fx);
    }
    crate::desk::hub::away::away::answered_by_calls(st, by.sid, first, fx);
    if !back.is_empty() {
        st.desk.run.away_asked.entry(by.sid.to_string()).or_default().extend(back);
    }
}

/// Your yes (`said`) to release item `id`, kept on it (#1305): its holder, now or once it's routed, runs its push and
/// publish without asking you again (hub/said_yes.rs `stands`); a step on the item quoting you.
#[allow(clippy::too_many_arguments)]
fn release_yes_on_item(st: &mut Store, project: &str, name: &str, lsid: &str, id: &str, said: &str, now: u64, fx: &mut Effects) {
    let Some(it) = st.desk.item_mut(id) else { return };
    it.release_yes_ms = now;
    fx.items.push(id.to_string());
    let what = format!("#{id} may release on your word, its push and publish not asked again while it's at work on it: {}", crate::desk::hub::stall::unstick::quoted(said));
    decide(st, project, Some(id.to_string()), name, lsid, &what, "", now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
        d.act = "allow".into();
    }
}

/// The lead passed your message on to item `id` (ANSWER or NOTE): its holder's steps your words say yes to go ahead, quoted
/// on the item: Ask me before (#1293), release (#1296), a test run (#1568), any prompt on an `answer` quoting you (#1582), a step not tried yet (#2009).
#[allow(clippy::too_many_arguments)]
fn allow_on_your_word(st: &mut Store, project: &str, by: &By, id: &str, (passed, answer): (&str, bool), now: u64, fx: &mut Effects) -> bool {
    if st.desk.item(id).is_none_or(|i| i.project != project) {
        return false;
    }
    let tests = crate::desk::hub::away::tests_yes::on_your_word(st, project, by, id, passed, now, fx);
    let Some(a) = crate::desk::hub::away::yes_by_lead::allowed_by_you(st, by.sid, id, passed, answer) else { return crate::desk::hub::away::yes_by_lead::keep_ahead(st, project, by.name, by.sid, id, passed, now, fx) || tests };
    let quoted = crate::desk::hub::stall::unstick::quoted(&a.said);
    for sid in &a.release {
        crate::hub::said_yes::stand(st, sid);
    }
    if a.releasing {
        if let Some(it) = st.desk.item_mut(id) {
            it.release_yes_ms = now;
        }
    }
    let what = if a.cards.is_empty() && a.held.is_empty() {
        format!("#{id} may release on your word, its push and publish not asked again while it's at work on it: {quoted}")
    } else {
        format!("Allowed #{id}'s held step on your word: {quoted}")
    };
    decide(st, project, Some(id.to_string()), by.name, by.sid, &what, "", now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
        d.act = "allow".into();
    }
    fx.items.push(id.to_string());
    fx.allowed.push((a.cards, a.held));
    true
}

/// The lead's ANSWER (Some) or PASS (None) on item `id`'s landing clean-up question (desk/hub/lead/cleanup.rs); told when
/// none waits on it.
#[allow(clippy::too_many_arguments)]
fn cleanup_said(st: &mut Store, project: &str, by: &By, id: &str, answer: Option<String>, now: u64, fx: &mut Effects, told: &mut Vec<String>) {
    let id = st.desk.canon(id);
    match crate::desk::hub::lead::cleanup::card_for(st, project, &id) {
        Some(card) => {
            // Answered, it's one of the things the lead did on its own (#360): a step on the item.
            if let Some(a) = &answer {
                decide(st, project, Some(id.clone()), by.name, by.sid, &format!("Answered #{id}'s session: {a}"), "", now, fx);
                if let Some(d) = st.desk.decisions.last_mut() {
                    d.undo = "none".into();
                    d.act = "answer".into();
                }
            }
            fx.cleanup.push((card, answer));
            // It answers what its holder asked you too, if it asked (#559).
            if st.desk.item_mut(&id).and_then(|i| i.asks.take()).is_some() {
                fx.items.push(id.clone());
            }
        }
        // No card, but its holder asked the user something (#559): the lead's answer goes to it, as a note would,
        // and the item no longer waits on the user.
        None if answer.is_some() && st.desk.item(&id).is_some_and(|i| i.asks.is_some()) => {
            if let Err(no) = note(st, project, by, &id, &format!("Answer to your question: {}", answer.unwrap_or_default()), now, fx) {
                told.push(no);
            }
        }
        None => told.push(format!("No question from #{id} waits on you: nothing to answer or pass.")),
    }
}

/// The lead cut a link in a circle (CUT:): item `id` no longer waits on item `on` (desk/hub/core/waits.rs). Its commit, when
/// that's what waited, lands at the next finishing tick. Noted as its decision; the lead told when there's no such
/// link.
#[allow(clippy::too_many_arguments)]
fn cut(st: &mut Store, project: &str, by: &By, id: &str, on: &str, why: &str, now: u64, fx: &mut Effects, told: &mut Vec<String>) {
    let id = st.desk.canon(id);
    if !st.desk.item(&id).is_some_and(|i| i.project == project) {
        told.push(format!("#{id} not cut: this Desk has no item #{id}"));
        return;
    }
    match crate::desk::hub::core::waits::cut_in(st, &id, on, now) {
        Ok(done) => {
            fx.items.extend(done.items);
            fx.sends.extend(done.sends);
            fx.news.extend(done.news);
            decide(st, project, Some(id.clone()), by.name, by.sid, &format!("Cut its wait on #{}", st.desk.canon(on)), why, now, fx);
        }
        Err(e) => told.push(format!("Not cut: {e}")),
    }
}

/// The lead folded item `id`, a repeat of item `into`, into it (MERGE:): its words and pictures are added to `into`'s
/// (its holder, at work on it, told them), anything queued after it waits on `into` instead, and it leaves the list.
/// Only one not begun: no session is started for it (one at work on it, or to check, stays; the lead is told why).
#[allow(clippy::too_many_arguments)]
fn merge(st: &mut Store, project: &str, by: &By, id: &str, into: &str, why: &str, now: u64, fx: &mut Effects, told: &mut Vec<String>) {
    let (id, into) = (st.desk.canon(id), st.desk.canon(into));
    let note = |told: &mut Vec<String>, why: String| told.push(format!("#{id} not merged: {why}"));
    if id == into {
        return note(told, "it's the same item; name the item it repeats".into());
    }
    let Some(copy) = st.desk.item(&id).filter(|i| i.project == project).cloned() else { return note(told, format!("this Desk has no item #{id}")) };
    let Some(target) = st.desk.item(&into).filter(|i| i.project == project).cloned() else { return note(told, format!("this Desk has no item #{into}")) };
    if !matches!(copy.state.as_str(), "new" | "queued") {
        let who = copy.holder.as_ref().map(|h| h.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "a session".into());
        if copy.state == "done" {
            return note(told, "it's done already".into());
        }
        // A started item has work in it (#1397): one session holding both keeps it, where a merge would throw it away.
        return note(told, format!("{who} has begun it already, and a merge would lose that work. Instead, route #{into} to {who} so one session holds both (ROUTE: #{into} -> {who} | why: …)"));
    }
    if target.state == "done" {
        return note(told, format!("#{into} is done; route #{id} instead"));
    }
    if waits_on(st, &into, &id) {
        return note(told, format!("#{into} waits on it; CUT that wait first"));
    }
    let said = if copy.words.is_empty() { copy.title.clone() } else { copy.words.clone() };
    let added: Vec<String> = copy.images.iter().filter(|p| !target.images.contains(p)).cloned().collect();
    if let Some(t) = st.desk.item_mut(&into) {
        if t.words.is_empty() {
            t.words = t.title.clone();
        }
        t.words = format!("{}\n\nFrom #{id}: {said}", t.words.trim_end());
        t.images.extend(added.iter().cloned());
        // Its loop checks and their failures go with it (#1404): one cause, one item, whichever was filed first.
        one_cause::add_checks(t, &copy.loop_checks);
        for f in &copy.failed_again {
            if !t.failed_again.iter().any(|g| g.run == f.run && g.check == f.check) {
                t.failed_again.push(f.clone());
            }
        }
        if t.from_loop.is_empty() {
            (t.from_loop, t.from_loop_name) = (copy.from_loop.clone(), copy.from_loop_name.clone());
        }
        t.updated = secs(now);
    }
    // Its holder at work on it hears what came with the repeat.
    if let Some(h) = target.holder.as_ref().filter(|_| target.state == "working") {
        let pics = added.iter().map(|p| format!(" `{p}`")).collect::<String>();
        fx.sends.push(crate::desk::hub::core::desk::kinded((h.to().to_string(), format!("Desk item #{id} was folded into #{into}, which you have. It said: {said}{}", if pics.is_empty() { String::new() } else { format!("\nPictures:{pics}") })), crate::sessions::Kind::Note));
    }
    for it in st.desk.items.iter_mut().filter(|i| i.after.as_deref() == Some(id.as_str())) {
        it.after = Some(into.clone());
        it.updated = secs(now);
        fx.items.push(it.id.clone());
    }
    st.desk.items.retain(|i| i.id != id);
    fx.dropped.push(id.clone());
    fx.items.push(into.clone());
    decide(st, project, Some(into.clone()), by.name, by.sid, &format!("Folded #{id} into it"), why, now, fx);
    if let Some(d) = st.desk.decisions.last_mut() {
        d.undo = "none".into();
    }
}

/// The lead gave item `id` a short plain title (TITLE:): the words it was added with are kept (`words`), shown on its
/// page. Not for a done item.
/// Refused (#1397): what the lead is told.
fn retitle(st: &mut Store, project: &str, by: &By, id: &str, title: &str, now: u64, fx: &mut Effects) -> Option<String> {
    let id = st.desk.canon(id);
    let refused = |why: &str| Some(format!("Refused: TITLE #{id}: {why}."));
    if title.trim().is_empty() {
        return refused("it gives no title. You can write TITLE: #<id> | <short plain title>");
    }
    let Some(it) = st.desk.item_mut(&id).filter(|i| i.project == project) else { return refused(&format!("this Desk has no item #{id}")) };
    if it.state == "done" {
        return refused("it's done, so its title stays as it was");
    }
    if it.title == title.trim() {
        return None;
    }
    if it.words.is_empty() {
        it.words = it.title.clone();
    }
    it.title = title.trim().to_string();
    it.updated = secs(now);
    fx.items.push(id.clone());
    decide(st, project, Some(id), by.name, by.sid, &format!("Named it \"{}\"", title.trim()), "", now, fx);
    None
}

/// The lead gave item `id` its two lines (SEE:, #382): what you'll see when it's done, and the check its session runs.
/// Either may be left out to keep what it has. Told when there's no such item. A done when it has already is yours
/// (#1401, turn/done_when.rs).
#[allow(clippy::too_many_arguments)]
fn see_said(st: &mut Store, project: &str, by: &By, id: &str, see: &str, done_when: &str, now: u64, fx: &mut Effects) -> Result<(), String> {
    let it = st.desk.item_mut(id).filter(|i| i.project == project).ok_or_else(|| format!("Refused: SEE #{id}: this Desk has no item #{id}."))?;
    let (see, done_when) = (see.trim(), done_when.trim());
    if !see.is_empty() && it.see != see {
        it.see = see.into();
        it.updated = secs(now);
        fx.items.push(id.to_string());
    }
    if done_when.is_empty() || it.done_when == done_when {
        return Ok(());
    }
    crate::desk::hub::turn::done_when::done_when_said(st, project, by, id, done_when, now, fx)
}

/// The lead split item `id` (SPLIT:): it takes the first title, and each of the rest becomes a new item of the same
/// kind, with the same words and pictures, from whoever added it; the lead is told their numbers to route them. Only
/// one not given out yet: work begun on it stays one item (the lead is told why).
#[allow(clippy::too_many_arguments)]
fn split(st: &mut Store, project: &str, by: &By, id: &str, titles: &[String], now: u64, fx: &mut Effects, told: &mut Vec<String>) {
    let id = st.desk.canon(id);
    let Some(it) = st.desk.item(&id).filter(|i| i.project == project).cloned() else {
        told.push(format!("#{id} not split: this Desk has no item #{id}"));
        return;
    };
    if it.holder.is_some() || it.state != "new" {
        let who = it.holder.as_ref().map(|h| h.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "a session".into());
        let why = if it.state == "done" { "it's done already".to_string() } else { format!("{who} has it already; add the other part as an ITEM") };
        told.push(format!("#{id} not split: {why}"));
        return;
    }
    let words = if it.words.is_empty() { it.title.clone() } else { it.words.clone() };
    let mut ids = vec![];
    for t in &titles[1..] {
        let mut n = new_item(st, project, &it.kind, t, "", &it.from, now);
        n.words = words.clone();
        n.images = it.images.clone();
        n.filed_from = it.filed_from.clone();
        n.split_from = id.clone();
        ids.push(n.id.clone());
        fx.items.push(n.id.clone());
        fx.news.push((project.to_string(), n.id.clone()));
        st.desk.items.push(n);
    }
    retitle(st, project, by, &id, &titles[0], now, fx);
    if let Some(o) = st.desk.item_mut(&id) {
        o.words = words;
        // Told again with its new title (with the new ones), to route it with them.
        fx.news.push((project.to_string(), id.clone()));
    }
    let list = ids.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ");
    decide(st, project, Some(id.clone()), by.name, by.sid, &format!("Split off {list}"), "", now, fx);
    for n in &ids {
        decide(st, project, Some(n.clone()), by.name, by.sid, &format!("Split from #{id}"), "", now, fx);
    }
}

/// The lead said DONE on `ids`. Its DONE sends to check what it holds itself at work (holder_said), and closes for
/// you, as Looks right would, an item finishing or to check (#337: you told it it's done): at once when it's to check,
/// else once its finishing brings it there, its commit and install still made. For any other item Cue tells it, in
/// one short message shown in its chat, why the item stays as it is ("#69 not closed: Ann has it"), so nothing it
/// says is dropped without a word. Once while the item stays as it is.
fn lead_done(st: &mut Store, project: &str, by: &By, ids: &[String], now: u64, fx: &mut Effects) {
    let mut notes = Vec::new();
    for id in ids {
        let id = st.desk.canon(id);
        notes.extend(done_one(st, project, by, id, now, fx));
    }
    if !notes.is_empty() {
        notes.push(DONE_NOTE_FOR_LEAD.to_string());
        // Cue's answer to the reply's DONE lines: it serves that reply's requests of yours (#1534).
        let (text, reqs) = (notes.join("\n"), st.sessions.reply_reqs(by.sid));
        st.sessions.tag_words(&text, &reqs);
        fx.sends.push(crate::desk::hub::core::desk::kinded((by.sid.to_string(), text), crate::sessions::Kind::Answer));
    }
}

/// The lead's DONE on item `id`: what it does to the item, and the note it's told when the item stays as it is.
fn done_one(st: &mut Store, project: &str, by: &By, id: String, now: u64, fx: &mut Effects) -> Option<String> {
    let Some(it) = st.desk.item(&id).filter(|i| i.project == project) else {
        return Some(format!("#{id} not closed: this Desk has no item #{id}"));
    };
    let mine = it.holder.as_ref().is_some_and(|h| h.is(by.sid));
    if mine && matches!(it.state.as_str(), "working" | "queued") {
        return None;
    }
    // Done by your pick: nothing to close, nothing to tell (#667).
    if it.state == "done" && !it.picked.is_empty() {
        return None;
    }
    // An item of options its holder still has (#667): never refused; it closes once its holder's DONE brings it
    // to your check, as one finishing does.
    if crate::desk::hub::turn::pick::has_options(it) && matches!(it.state.as_str(), "working" | "queued") {
        if let Some(it) = st.desk.item_mut(&id) {
            it.close_on_check = true;
        }
        fx.items.push(id);
        return None;
    }
    // Its session stopped on it with no DONE (#1244): closed as CLOSE closes one, once Cue finds its work committed
    // (its commit, or one naming it since it went to work); else the lead is told how to settle it.
    if crate::desk::hub::stall::unstick::stopped_holder(st, &id) {
        fx.on_main.extend(crate::desk::hub::stall::unstick::stopped_close(st, project, by, &id, "", "you said it's done"));
        return None;
    }
    if matches!(it.state.as_str(), "to_check" | "finishing") {
        let first = !it.close_on_check;
        closed_by_lead(st, project, by, id, first, now, fx);
        return None;
    }
    done_refused(st, &id)
}

/// Item `id`, finishing or to check, closed on the lead's DONE: at once, or once its finishing brings it to check.
/// `first`: it wasn't to close so already.
fn closed_by_lead(st: &mut Store, project: &str, by: &By, id: String, first: bool, now: u64, fx: &mut Effects) {
    if let Some(it) = st.desk.item_mut(&id) {
        it.close_on_check = true;
    }
    // On your word (#957): its page quotes the message of yours this turn answers.
    if let Some(said) = crate::desk::hub::stall::unstick::yours_answered(st, by.sid).filter(|_| first) {
        let text = format!("Closed #{id} on your word: {}", crate::desk::hub::stall::unstick::quoted(&said));
        decide(st, project, Some(id.clone()), by.name, by.sid, &text, "", now, fx);
        if let Some(d) = st.desk.decisions.last_mut() {
            d.undo = "none".into();
            d.act = "close".into();
        }
    }
    fx.items.push(id.clone());
    fx.closes.push(id);
}

/// Why the lead's DONE left item `id` as it is, in one line for it; told once while the item stays as it is: a change
/// to it (its state, a check, a route) lets the next DONE be told.
fn done_refused(st: &mut Store, id: &str) -> Option<String> {
    let it = st.desk.item(id)?;
    let seen = format!("{}@{}", it.state, it.updated);
    if st.desk.run.done_told.get(id) == Some(&seen) {
        return None;
    }
    let holder = it.holder.as_ref().map(|h| h.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "a session".into());
    let why = match it.state.as_str() {
        "done" => "it's done already".to_string(),
        "working" | "queued" => format!("{holder} has it; its own DONE sends it to your check"),
        _ => "no one has worked on it yet".to_string(),
    };
    st.desk.run.done_told.insert(id.to_string(), seen);
    Some(format!("#{id} not closed: {why}"))
}

/// The last line of Cue's note on a lead's DONE it couldn't act on: for the lead, not shown in its chat
/// (ui/desk/lead.js deskDoneNotes).
const DONE_NOTE_FOR_LEAD: &str = "Say DONE for an item only once it's finishing or waiting on the user's check. Don't say DONE for these again.";

impl Hub {
    /// Session `sid`'s turn ended, saying `text`: a lead's lines (ITEM, ROUTE, ASK, DECIDED, and DONE for what it
    /// keeps), any session's ITEM lines, and a holder's (DONE, DECIDED) acted on; an item it ended on with no DONE
    /// is asked about once (desk/hub/stall/stall.rs). A lead's Desk changes sent before it are heard (desk/feed.rs).
    /// `turn`: its parts, so a reply keeps what a Stop hook made it write apart from its answer.
    /// A turn just ended, so a holder may have stopped: when each holder last wrote is looked at first (off the store's
    /// lock), so its item reads as still at work or to resume at once, not a second later (view.rs wrote_just_now).
    pub(crate) fn desk_turn_ended(&self, sid: &str, text: &str, turn: &[crate::model::TurnPart]) {
        self.look_at_holder_logs(now_ms());
        // Its work on another machine pushed at this stop (#598, desk/hub/landing/remote_item.rs).
        self.desk_remote_stops(sid, text);
        self.desk_turn_ended_said(sid, text, turn);
    }

    /// `desk_turn_ended`'s work: the turn's lines acted on.
    fn desk_turn_ended_said(&self, sid: &str, text: &str, turn: &[crate::model::TurnPart]) {
        self.keep_from_now(sid);
        self.asked_holder_turn_ended(sid, text);
        // Its turn is over: the lead's notes to it may go again (#1147, route.rs `note`).
        let mine = format!("{sid}|");
        if self.read(|st| st.desk.run.notes_sent.keys().any(|k| k.starts_with(&mine))) {
            self.write(|st| st.desk.run.notes_sent.retain(|k, _| !k.starts_with(&mine)));
        }
        // A session Cue started for an item has ended its first turn: a route of the item to new moves it on (#656).
        if self.read(|st| st.desk.run.started_for.values().any(|(s, _)| s == sid)) {
            self.write(|st| st.desk.run.started_for.retain(|_, (s, _)| s != sid));
        }
        self.desk_feed_turn_ended(sid);
        // Away mode ends by itself (its end time, its budget): noticed as a Desk session's turn ends.
        self.desk_away_check(sid);
        // Most turns say none of the Desk's lines and end on no item at work: then the store is only read.
        // A route in the wrong form counts too: the lead is told it couldn't be read (#248).
        // So does a lead's INBOX line, which may wait on an item (#1523, desk/hub/lead/inbox.rs).
        // And a lead's line in a form Cue skips (`## ITEM:`, `Item:`, #1583; in a code block or quote, #1597): it's told so.
        let lead = || self.read(|st| st.desk.lead_of(sid).is_some());
        let skipped = || !parse::unread_lines(text).is_empty() || !parse::blocked_lines(text).is_empty();
        // And a lead's reply to your "tell me when it lands" that named no item (#1761): the reply settles which.
        let notify = || self.read(|st| st.desk.run.notify_wait.contains_key(sid));
        let said = text.lines().any(|l| desk_line_start(l) || parse::route_like(l)) || ((text.contains("INBOX:") || skipped() || notify()) && lead());
        let (held, done_held) = self.read(|st| (crate::desk::hub::stall::stall::at_work_with(st, sid), st.desk.run.done_held.contains_key(sid)));
        // Items it was answering your question on (#475): settled as its turn ends (desk/hub/turn/asked.rs).
        let asked: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.asked.is_some() && i.holder.as_ref().is_some_and(|h| h.is(sid))).map(|i| i.id.clone()).collect());
        if !said && held.is_empty() && !done_held && asked.is_empty() {
            return;
        }
        // A closed holder its lines send back to or write to: resumed first, its own conversation (#1715).
        self.desk_wake_for_lines(sid, text);
        let heard = self.turn_heard(sid, text, said, &held, &asked);
        let fx = self.write(|st| turn_said(st, sid, text, turn, said, heard));
        // Before anything of it goes: cut off here, Cue never sends it twice (#2073).
        self.turns_said_save(sid);
        self.desk_done(fx);
    }

    /// What a turn's lines need from git, disk and this Mac, found with the store let go: the items at work with
    /// `sid` (`held`, and those it was `asked` on), and, when it `said` Desk lines, what they name.
    fn turn_heard(&self, sid: &str, text: &str, said: bool, held: &[String], asked: &[String]) -> Heard {
        // Each item at work with it: its work git says isn't committed yet, asked with the store let go (#213).
        let loose: Vec<(String, Vec<String>)> = held.iter().chain(asked.iter().filter(|a| !held.contains(a))).map(|id| (id.clone(), self.desk_uncommitted(id))).collect();
        let from_disk = self.feature_pieces_on_disk(text);
        let from = self.read(|st| st.sessions.get(sid).filter(|s| s.origin.machine.is_empty()).map(|s| s.origin.cwd.clone())).unwrap_or_default();
        let (repos, routed) = (crate::desk::hub::landing::named_copy::repos_said(text, &from), if said { self.repos_routed(text) } else { Default::default() });
        // The folder of each project a LOOP line names (#583), found before the store is taken.
        let mut loops: Vec<(String, Option<String>)> = if said {
            parse::lines(text).into_iter().filter_map(|l| if let Line::Loop(d) = l { Some(d) } else { None }).map(|d| (loop_key(&d), self.loop_folder(&d.project, &d.folder))).collect()
        } else {
            Vec::new()
        };
        // Each loop run an ITEM line's `loop:` names (#994), with its loop's name: found in Cue's database here.
        if said {
            for l in parse::lines(text) {
                if let Line::Item { from_loop, .. } = l {
                    if !from_loop.is_empty() {
                        loops.push((run_key(&from_loop), from_loop_run(&from_loop)));
                    }
                }
            }
        }
        // A HOLD lists the items whose copies already changed a held file (#540): their changes read off disk here.
        let changes = if said && parse::lines(text).iter().any(|l| matches!(l, Line::Hold { .. })) {
            crate::desk::hold_check::copies_changed(self.read(crate::desk::hold_check::open_copies))
        } else {
            Vec::new()
        };
        // The models a route's `model:` is matched against: Pi's for a Pi lead (its holders are Pi too, #1680), Claude
        // Code's for a Claude lead; and Codex's own (#1713) for a Codex lead or a route with `agent: codex`.
        let model_names = if !(said && text.contains("model:")) {
            routing::ModelNames::default()
        } else {
            let origin = self.session_origin(sid);
            let harness = origin.as_ref().map(|o| o.harness.as_str()).unwrap_or("");
            let lead = match &origin {
                Some(o) if o.harness == "pi" => crate::desk::model_pick::listed_pi(&o.machine),
                Some(o) if o.harness == "codex" => None,
                _ => crate::desk::model_pick::listed(),
            };
            // Each machine a route to a new Codex with model: names (its on:, "" for none: it starts on this Mac), read
            // once each and from no Codex twice: the lead is asked only for the machine it runs on.
            let lead_codex = origin.as_ref().filter(|o| o.harness == "codex").map(|o| (sid, o.machine.as_str()));
            let mut codex = std::collections::HashMap::new();
            for l in parse::lines(text) {
                if let Line::Route { agent, model: Some(_), on, .. } = l {
                    let to_codex = agent.as_deref().map_or(harness == "codex", |a| a == "codex");
                    let machine = on.unwrap_or_default();
                    if to_codex && !codex.contains_key(&machine) {
                        let names = self.codex_names(lead_codex, &machine);
                        codex.insert(machine, names);
                    }
                }
            }
            routing::ModelNames { lead, codex }
        };
        let now = now_ms();
        Heard { loose, from_disk, repos, routed, loops, changes, model_names, key: self.turn_key(sid), now }
    }

    /// Session `sid`'s background agents have finished and it's at its prompt: a DONE it said while they worked goes
    /// ahead now (#393). Only read unless there's one.
    pub(crate) fn desk_helpers_done(&self, sid: &str) {
        if !self.read(|st| st.desk.run.done_held.contains_key(sid)) {
            return;
        }
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = Effects::default();
            crate::desk::hub::turn::heard::held_done(st, sid, now, &mut fx);
            fx
        });
        self.desk_done(fx);
    }

    /// Session `sid`'s turn ended: a keep the lead said while it worked holds from now, for the idle stretch this
    /// starts (until its next reply). Only read unless there's one.
    fn keep_from_now(&self, sid: &str) {
        if !self.read(|st| st.desk.run.keep.get(sid).is_some_and(|k| k.2)) {
            return;
        }
        let now = now_ms();
        self.write(|st| {
            if let Some(k) = st.desk.run.keep.get_mut(sid).filter(|k| k.2) {
                (k.0, k.2) = (now, false);
            }
        });
    }
}
