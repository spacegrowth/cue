//! PUT BACK (#2016): your yes puts back files an item's session left changed in the project's shared folder. An item
//! that works in its own copy had left early edits in three files of the shared folder (its main checkout); you said
//! yes on an ASK naming them, the lead passed it on in a NOTE, and the copy guard (copy_guard.rs) still refused the
//! session's `git restore` there, with nothing the lead could do instead. Now the lead writes
//! `PUT BACK: #<id> | <file>, <file>` on your yes, and Cue itself puts just those files back to main's version
//! (index and file both), never by the session: the guard stays as it was.
//!
//! Only on your own words: the lead's turn must answer a message of yours that says yes or says to put them back.
//! Nothing is changed when any named file is refused, each with why: not on main (an untracked file), not changed by
//! this item's own session there (another session's edits), or holding lines that are neither in the item's copy nor
//! on its branch: those would be lost, so they go only when your words say to drop them and the line ends `| drop`.
//! No other file in the folder is ever touched.

use crate::desk::hub::core::desk::{kinded, Effects};
use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::prelude::*;

/// A PUT BACK the lead wrote, checked under the store's lock; done a moment later, off it.
pub(crate) struct PutBack {
    pub(crate) project: String,
    pub(crate) id: String,
    pub(crate) lead: String,
    pub(crate) lsid: String,
    pub(crate) files: Vec<String>,
    pub(crate) drop: bool,
    pub(crate) said: String,
}

/// Your words that ask for files to be put back.
const BACK: &[&str] = &["put back", "put them back", "put it back", "put those back", "restore", "revert", "undo", "roll back", "roll them back"];

/// Your words that let lines not in the item's work go with them.
const DROP: &[&str] = &["drop", "discard", "lose", "throw away", "throw them away", "overwrite"];

fn has_any(said: &str, of: &[&str]) -> bool {
    let lower = said.to_lowercase().replace('’', "'");
    of.iter().any(|w| lower.contains(w))
}

/// Whether your words `said` let files be put back: a yes, or asking for it, with no "no" in them.
pub(crate) fn says_put_back(said: &str) -> bool {
    use crate::desk::hub::away::yes_by_lead::{allows, NO};
    let lower = said.to_lowercase().replace('’', "'");
    let refuses = lower.split(|c: char| !(c.is_alphanumeric() || c == '\'')).any(|w| NO.contains(&w));
    !refuses && (allows(said).is_some() || has_any(said, BACK))
}

/// `PUT BACK: #<id> | <file>, <file> | drop`: (id, files, drop). None without an item or a file.
pub(crate) fn parse(body: &str) -> Option<(String, Vec<String>, bool)> {
    let ps: Vec<&str> = body.split('|').map(str::trim).filter(|p| !p.is_empty()).collect();
    let head = ps.first()?.trim_matches(['`', '*']);
    let id = head.strip_prefix('#').filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_alphanumeric()))?.to_ascii_lowercase();
    let mut files: Vec<String> = Vec::new();
    let mut drop = false;
    for p in &ps[1..] {
        let p = p.strip_prefix("files:").unwrap_or(p).trim();
        if p.eq_ignore_ascii_case("drop") || p.to_ascii_lowercase().starts_with("drop ") {
            drop = true;
            continue;
        }
        if p.to_ascii_lowercase().starts_with("why:") {
            continue;
        }
        files.extend(p.split(',').map(|f| f.trim().trim_matches(['`', '"', '“', '”', '\'']).to_string()).filter(|f| !f.is_empty()));
    }
    (!files.is_empty()).then_some((id, files, drop))
}

/// The lead's PUT BACK on item `id`, read under the store's lock: queued in `fx` to be done, or why it's refused.
#[allow(clippy::too_many_arguments)]
pub(crate) fn said(st: &Store, project: &str, lead: &str, lsid: &str, id: &str, files: Vec<String>, drop: bool, fx: &mut Effects) -> Option<String> {
    let id = st.desk.canon(id);
    let no = |why: String| Some(format!("Refused: PUT BACK: #{id}: {why} Nothing was changed."));
    let Some(it) = st.desk.item(&id).filter(|i| i.project == project) else { return no(format!("this Desk has no item #{id}.")) };
    let Some(t) = it.tree.as_ref().filter(|t| !t.in_place && it.remote.is_none()) else {
        return no(format!("#{id} works in no copy of its own here, so its changes in the shared folder are its work, not ones to put back."));
    };
    let Some(yours) = crate::desk::hub::stall::unstick::yours_answered(st, lsid).filter(|s| says_put_back(s)) else {
        return no("files go back only on the user's yes, in the message this turn answers. Ask them first (ASK naming the item and the files), then write PUT BACK on their yes.".into());
    };
    if drop && !has_any(&yours, DROP) {
        return no(format!("\"| drop\" loses lines that aren't in #{id}'s work, and the user's words don't say to drop them: {}. Ask them, naming what would be lost.", crate::desk::hub::stall::unstick::quoted(&yours)));
    }
    let mut rels: Vec<String> = Vec::new();
    for f in &files {
        match rel_of(f, &t.repo) {
            Some(r) if !rels.contains(&r) => rels.push(r),
            Some(_) => {}
            None => return no(format!("{f} isn't a file of the shared folder {} (name it as a path in that folder).", t.repo)),
        }
    }
    fx.put_back.push(PutBack { project: project.to_string(), id: id.clone(), lead: lead.to_string(), lsid: lsid.to_string(), files: rels, drop, said: yours });
    None
}

/// `f` as a path in the shared folder `repo`: relative as given, or absolute inside it; never one climbing out of it,
/// into git's own folder, or into the copies Cue keeps in it. From its words alone: read under the store's lock.
fn rel_of(f: &str, repo: &str) -> Option<String> {
    let rel = if f.starts_with('/') { f.strip_prefix(&format!("{}/", repo.trim_end_matches('/')))?.to_string() } else { f.trim_start_matches("./").to_string() };
    let parts: Vec<&str> = rel.split('/').collect();
    let bad = rel.is_empty() || parts.iter().any(|p| p.is_empty() || *p == ".." || *p == ".") || parts[0] == ".git" || rel.starts_with(crate::desk::hub::landing::trees::TREES);
    (!bad).then_some(rel)
}

/// The lines `text` adds to main's version of `rel` (git's diff, from the shared folder `top`).
fn added_lines(top: &str, main: &str, rel: &str) -> Vec<String> {
    let diff = git("", top, &[], &["diff", "--no-color", "--no-ext-diff", "-U0", main, "--", rel]).unwrap_or_default();
    diff.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).map(|l| l[1..].trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// Why file `rel` of the shared folder `top` may not go back to `main`'s version for an item with copy `t`, if it
/// may not. `wrote`: the files its own session wrote there. `drop`: lines not in its work may go.
fn refused(top: &str, main: &str, t: &crate::desk::ItemTree, rel: &str, wrote: &[String], drop: bool) -> Option<String> {
    if git("", top, &[], &["cat-file", "-e", &format!("{main}:{rel}")]).is_none() {
        return Some(format!("{rel} isn't on {main} (an untracked or new file): Cue never removes one"));
    }
    if !wrote.iter().any(|w| w == rel) {
        return Some(format!("{rel} wasn't changed there by this item's own session: another session's edits are never touched"));
    }
    if drop {
        return None;
    }
    let copy = std::fs::read_to_string(std::path::Path::new(&t.path).join(rel)).unwrap_or_default();
    let branch = git("", top, &[], &["show", &format!("{}:{rel}", t.branch)]).unwrap_or_default();
    let kept: std::collections::HashSet<&str> = copy.lines().chain(branch.lines()).map(str::trim).collect();
    let lost: Vec<String> = added_lines(top, main, rel).into_iter().filter(|l| !kept.contains(l.as_str())).collect();
    let first = lost.first()?;
    let more = if lost.len() > 1 { format!(" and {} more", lost.len() - 1) } else { String::new() };
    Some(format!("{rel} holds lines that are neither in its copy nor on its branch {} (\"{first}\"{more}): putting it back would lose them", t.branch))
}

/// The files the session of `own` wrote with its own edits, as paths in the shared folder `repo` (not in its copy).
fn wrote_in_shared(own: &crate::desk::hub::landing::commit::OwnLog, repo: &str, copy: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in crate::logs::steps::writes_between(&own.log, own.from, own.until) {
        let abs = if w.file.starts_with('/') { w.file.clone() } else { format!("{}/{}", own.folder.trim_end_matches('/'), w.file.trim_start_matches("./")) };
        if crate::desk::hub::landing::copy_guard::inside(&abs, copy) {
            continue;
        }
        if let Some(rel) = crate::desk::hub::landing::own_work::rel_in(&abs, repo).filter(|r| !out.contains(r)) {
            out.push(rel);
        }
    }
    out
}

impl Hub {
    /// `desk_done`'s PUT BACK lines, each done a moment later, off the store's lock.
    pub(crate) fn desk_put_backs(&self, all: Vec<PutBack>) {
        for p in all {
            self.later(0, move |h| h.desk_put_back(p));
        }
    }

    /// Lead's PUT BACK `p`: its files put back to main's version in the shared folder, or none when any is refused;
    /// a step on the item, its lead told how it went, and its holder told what was put back.
    pub(crate) fn desk_put_back(&self, p: PutBack) {
        let got = self.read(|st| st.desk.item(&p.id).and_then(|i| Some((i.tree.clone()?, crate::desk::hub::landing::commit::own_log(st, i)))));
        let outcome = match got {
            None => Err(format!("#{} has no copy now, so nothing in the shared folder is its to put back", p.id)),
            Some((t, own)) => put_back_files(&t, own.as_ref(), &p.files, p.drop),
        };
        let quoted = crate::desk::hub::stall::unstick::quoted(&p.said);
        let mut fx = Effects::default();
        self.write(|st| {
            let Some(it) = st.desk.item(&p.id) else { return };
            let (repo, path) = it.tree.as_ref().map(|t| (t.repo.clone(), t.path.clone())).unwrap_or_default();
            let holder = it.holder.as_ref().map(|h| h.sid.clone()).filter(|s| !s.is_empty());
            let now = now_ms();
            let to_lead = match &outcome {
                Ok((back, already)) => {
                    let what = format!("Put back #{}'s files in the shared folder {repo} to main's version on your word {quoted}: {}", p.id, list(back, already));
                    crate::desk::hub::turn::route::decide(st, &p.project, Some(p.id.clone()), &p.lead, &p.lsid, &what, "your yes", now, &mut fx);
                    if let Some(d) = st.desk.decisions.last_mut() {
                        (d.undo, d.act) = ("none".into(), "allow".into());
                    }
                    if let (Some(sid), false) = (holder, back.is_empty()) {
                        let words = format!("Cue put back these files you had changed in the shared folder ({repo}) to main's version, on the user's word: {}. Nothing else there was touched. Keep working only in your copy, {path}.", back.join(", "));
                        fx.sends.push(kinded((sid, words), crate::sessions::Kind::Answer));
                    }
                    format!("PUT BACK: #{}: done. {}. Nothing else in that folder was touched.", p.id, list(back, already))
                }
                Err(why) => format!(
                    "Refused: PUT BACK: #{}: {why}. Nothing was changed. Move lines that are this item's into its copy ({path}) first; any that aren't its, leave; or, when the user says to drop them, write PUT BACK: #{} | {} | drop.",
                    p.id,
                    p.id,
                    p.files.join(", ")
                ),
            };
            fx.sends.push(kinded((p.lsid.clone(), to_lead), crate::sessions::Kind::Answer));
            fx.items.push(p.id.clone());
        });
        self.desk_done(fx);
    }
}

/// What was put back, and what was already as main has it.
fn list(back: &[String], already: &[String]) -> String {
    match (back.is_empty(), already.is_empty()) {
        (false, true) => back.join(", "),
        (false, false) => format!("{} ({} already as main has it)", back.join(", "), already.join(", ")),
        _ => format!("nothing to do, {} already as main has it", already.join(", ")),
    }
}

/// Files `rels` of the shared folder of copy `t` put back to its main line's version, all or none: (put back, already
/// as main has them), or why not. `own`: the item's own session's log, whose edits there are the only ones it touches.
fn put_back_files(t: &crate::desk::ItemTree, own: Option<&crate::desk::hub::landing::commit::OwnLog>, rels: &[String], drop: bool) -> Result<(Vec<String>, Vec<String>), String> {
    let Some((top, main)) = crate::desk::hub::landing::main_line::main_checkout(&t.repo).filter(|(_, m)| !m.is_empty()) else {
        return Err(format!("the shared folder {} is on no branch, so there's no main version to put back", t.repo));
    };
    let wrote = own.map(|o| wrote_in_shared(o, &top, &t.path)).unwrap_or_default();
    let mut back: Vec<String> = Vec::new();
    let mut already: Vec<String> = Vec::new();
    for rel in rels {
        let changed = git("", &top, &[], &["status", "--porcelain", "--", rel]).unwrap_or_default();
        if changed.trim().is_empty() {
            if git("", &top, &[], &["cat-file", "-e", &format!("{main}:{rel}")]).is_none() {
                return Err(format!("{rel} isn't a file on {main}"));
            }
            already.push(rel.clone());
            continue;
        }
        if let Some(why) = refused(&top, &main, t, rel, &wrote, drop) {
            return Err(why);
        }
        back.push(rel.clone());
    }
    if !back.is_empty() {
        let mut args: Vec<&str> = vec!["restore", "--source", &main, "--staged", "--worktree", "--"];
        args.extend(back.iter().map(String::as_str));
        git_said("", &top, &[], &args).map_err(|e| crate::desk::hub::landing::git::because("git couldn't put them back".into(), e.trim()))?;
    }
    Ok((back, already))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_put_back_line_names_its_item_and_files() {
        assert_eq!(parse("#12 | src/a.rs, `ui/b.js`"), Some(("12".into(), vec!["src/a.rs".into(), "ui/b.js".into()], false)));
        assert_eq!(parse("#12 | a.txt | drop"), Some(("12".into(), vec!["a.txt".into()], true)));
        assert_eq!(parse("#12 | files: a.txt | why: the user said put them back"), Some(("12".into(), vec!["a.txt".into()], false)));
        assert_eq!(parse("#12"), None, "no file");
        assert_eq!(parse("12 | a.txt"), None, "no item");
    }

    #[test]
    fn your_words_put_files_back_only_when_they_say_so() {
        assert!(says_put_back("Put them back"));
        assert!(says_put_back("yes"));
        assert!(says_put_back("restore those three"));
        assert!(!says_put_back("don't put them back"));
        assert!(!says_put_back("what are those files?"));
        assert!(has_any("Put them back, drop the rest", DROP));
        assert!(!has_any("Put them back", DROP));
    }

    #[test]
    fn a_file_outside_the_shared_folder_is_never_one() {
        assert_eq!(rel_of("src/a.rs", "/r").as_deref(), Some("src/a.rs"));
        assert_eq!(rel_of("../x", "/r"), None);
        assert_eq!(rel_of(".git/config", "/r"), None);
        assert_eq!(rel_of(".claude/worktrees/desk-1/a.rs", "/r"), None, "a copy's files aren't the shared folder's");
        assert_eq!(rel_of("/elsewhere/a.rs", "/no-such-cue-dir"), None);
    }
}
