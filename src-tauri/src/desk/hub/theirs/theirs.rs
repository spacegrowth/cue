//! Other sessions' changes in an item's files, kept out of its commit. A file the item changed that another session
//! (here, not the item's holder) has changed too since it was last committed is committed with only the item's part:
//! the other session's edits, read from its log, taken back out of what's committed (newest first), while the file
//! itself stays as it is, so their edits stay there uncommitted. When their part can't be told apart (they wrote the
//! whole file, a shell command wrote it, or their text isn't found once and only once), the commit waits for it.
//! The item's own sessions (its holder, its former holders, their crews) aren't others. Logs are read from Claude Code,
//! Codex and Pi alike, and from sessions that ended (#248). A wait names a session only when its log shows the change
//! by its text or as a whole-file write; a write read from a shell command is a guess, said as "someone else" (#250).

use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use crate::desk::hub::landing::commit::SOMEONE_ELSE as SOMEONE;
use crate::desk::hub::theirs::by_hunk::{sent_by, Sent};
use crate::desk::hub::theirs::theirs_log::{read_edits, so_far_kept};

/// One change a session made to a file: when, who (as the Desk shows it), and what. `old`/`new` are an Edit's
/// strings (`all`: its replace_all); `blind` is a change whose text isn't known (Write, NotebookEdit, a shell command).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TheirEdit {
    pub(crate) at: u64,
    pub(crate) by: String,
    pub(crate) old: String,
    pub(crate) new: String,
    pub(crate) all: bool,
    pub(crate) blind: bool,
    /// Read from a shell command, not named by an edit: whose it is is a guess, so it's never named (#250).
    pub(crate) guess: bool,
}

impl TheirEdit {
    /// Who made it, as a wait says it: its session's name, or "someone else" when that's a guess.
    fn who(&self) -> String {
        if self.guess { SOMEONE.to_string() } else { self.by.clone() }
    }
}

/// Other sessions' changes read from their logs, by file (absolute): not the item's own sessions'.
#[derive(Default)]
pub(crate) struct Theirs {
    edits: Vec<(String, TheirEdit)>,
    /// The item they're others' to: its own commits ("… (#id)") aren't a file's last commit (`own_part`).
    id: String,
    /// The logs (agent logs too) of the item's own sessions, and of each other session by the files it changed
    /// (absolute): a file's change told hunk by hunk by them (desk/hub/theirs/by_hunk.rs, #658).
    pub(crate) mine_logs: Vec<String>,
    changed_by: Vec<(String, String)>,
}

impl Theirs {
    /// The logs of the other sessions that changed `file` (absolute).
    pub(crate) fn logs_of(&self, file: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, l) in self.changed_by.iter().filter(|(f, _)| f == file) {
            if !out.contains(l) {
                out.push(l.clone());
            }
        }
        out
    }

    /// The sessions these changes are named to (never a guess), once each.
    pub(crate) fn named(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, e) in self.edits.iter().filter(|(_, e)| !e.guess) {
            if !out.contains(&e.by) {
                out.push(e.by.clone());
            }
        }
        out
    }
}

/// What of one file is the item's to commit.
#[derive(Debug, PartialEq)]
pub(crate) enum Own {
    /// No other session's change is in it: the file as it is.
    Whole,
    /// The file with others' changes taken out.
    Part(Vec<u8>),
    /// Only others' changes: nothing of the item's.
    Nothing,
    /// Others' changes that can't be told apart from the item's: who made them.
    Mixed(String),
}

/// A file committed with only the item's part: its folder, its path there, and what's committed.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    pub folder: String,
    pub path: String,
    pub content: Vec<u8>,
}

/// How long an ended session's log still counts (its saved record read back): a change older than that is in a
/// commit by now, or nobody's to take out (#248).
const ENDED_KEPT_MS: u64 = 3 * 24 * 3600 * 1000;
/// At most this many ended sessions read back.
const ENDED_KEPT_MAX: usize = 100;
/// The saved ended sessions are read back at most this often: each waiting item is checked every 10 s (#248).
const ENDED_READ_EVERY_MS: u64 = 60_000;

/// A session Cue knows of: id, log, folder, name as the Desk shows it, whether it's here, and its agent logs when
/// they were listed already.
#[derive(Clone)]
struct Known {
    id: String,
    log: String,
    cwd: String,
    name: String,
    here: bool,
    agents: Option<Vec<String>>,
}

fn known_of(s: &crate::sessions::Session) -> Known {
    let o = &s.origin;
    Known { id: o.session_id.clone(), log: o.transcript_path.clone(), cwd: o.cwd.clone(), name: crate::desk::hub::core::desk::shown_name(s), here: o.machine.is_empty(), agents: None }
}

/// The agent logs of `log`, as paths.
pub(crate) fn agents_of(log: &str) -> Vec<String> {
    crate::logs::steps::agent_logs(log).into_iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

/// Sessions that ended within ENDED_KEPT_MS as saved (at most ENDED_KEPT_MAX), with their agent logs: read back at
/// most every ENDED_READ_EVERY_MS. In tests each World has a store of its own, so it's read each time there.
fn ended_saved() -> Vec<Known> {
    static SAVED: std::sync::OnceLock<std::sync::Mutex<Option<(u64, Vec<Known>)>>> = std::sync::OnceLock::new();
    let saved = SAVED.get_or_init(Default::default);
    let now = crate::clock::now_mono_ms();
    if !cfg!(test) {
        let kept = crate::locking::lock(saved, "ended sessions read for their edits");
        if let Some((at, list)) = kept.as_ref().filter(|(at, _)| now.saturating_sub(*at) < ENDED_READ_EVERY_MS) {
            let _ = at;
            return list.clone();
        }
    }
    let list: Vec<Known> = crate::db::closed(now_ms().saturating_sub(ENDED_KEPT_MS), ENDED_KEPT_MAX)
        .iter()
        .map(|(_, s)| Known { agents: Some(agents_of(&s.origin.transcript_path)), ..known_of(s) })
        .collect();
    let mut kept = crate::locking::lock(saved, "ended sessions read for their edits");
    *kept = Some((now, list.clone()));
    list
}

impl Hub {
    /// The changes sessions here made to files, read from their logs (and their background agents'), for `wanted`
    /// (absolute paths): none of a file not in it. Those of `it`'s own sessions (its holder, its former holders and
    /// their crews) are its own; everyone else's are others'. Claude Code's logs, Codex's rollouts and Pi's alike, and
    /// a session that has ended still owns what it changed: parked, ended while Cue ran, or ended within
    /// ENDED_KEPT_MS as saved (#248).
    /// SHORTCUT: the holder's whole session counts as the item's, so its other teammates' edits (not on this item) in
    /// the same file count as the item's; fine while one lead's crew splits work by file (as Cue tells it to).
    /// Upgrade: read those teammates' own logs and take their edits out too.
    pub(crate) fn theirs(&self, it: &DeskItem, wanted: &[String]) -> Theirs {
        if wanted.is_empty() {
            return Theirs::default();
        }
        let mine_ids = mine_ids(it);
        // Live first, then ended.
        let mut known: Vec<Known> = self.read(|st| {
            st.sessions.iter().map(known_of)
                .chain(st.parked.iter().map(|p| known_of(&p.session)))
                .chain(st.ended.iter().map(|(_, s)| known_of(s)))
                .collect()
        });
        known.extend(ended_saved());
        // One of the item's own sessions that ended longer ago is looked up by itself.
        let missing: Vec<String> = mine_ids.iter().filter(|i| !known.iter().any(|k| k.id == **i)).cloned().collect();
        known.extend(missing.iter().filter_map(|i| crate::db::ended_session(i)).map(|(_, s)| known_of(&s)));
        let mut seen = std::collections::HashSet::new();
        known.retain(|k| k.here && !k.log.is_empty() && seen.insert(k.id.clone()));
        let all: Vec<String> = known.iter().map(|k| k.log.trim_end_matches(".jsonl").to_string()).collect();
        let mut out = Theirs { id: it.id.clone(), ..Theirs::default() };
        for k in known.iter().filter(|k| mine_ids.contains(&k.id)) {
            out.mine_logs.push(k.log.clone());
            out.mine_logs.extend(k.agents.clone().unwrap_or_else(|| agents_of(&k.log)));
        }
        for k in known.into_iter().filter(|k| !mine_ids.contains(&k.id)) {
            let agents = k.agents.clone().unwrap_or_else(|| agents_of(&k.log));
            for path in std::iter::once(k.log.clone()).chain(agents) {
                let (edits, _) = read_edits(&path, &k.cwd, wanted);
                for (f, _) in &edits {
                    out.changed_by.push((f.clone(), path.clone()));
                }
                out.edits.extend(edits.into_iter().map(|(f, e)| (f, TheirEdit { by: k.name.clone(), ..e })));
            }
        }
        // A log (or agent log) of a session gone from Cue isn't kept.
        let mut so_far = so_far_kept();
        so_far.retain(|path, _| all.iter().any(|a| path.starts_with(a.as_str())));
        out
    }

    /// Of `todo` (each folder's changed files), what's the item's to commit: the files to commit (their part in
    /// `parts` when others' changes are taken out of them; one with only others' changes left out), and the files
    /// whose others' changes can't be told apart ("<who> also changed <path>").
    pub(crate) fn own_of(&self, it: &DeskItem, todo: Vec<(String, Vec<String>)>) -> (Vec<(String, Vec<String>)>, Vec<Part>, Vec<(String, String)>) {
        let abs = |folder: &str, p: &str| format!("{}/{p}", folder.trim_end_matches('/'));
        let wanted: Vec<String> = todo.iter().flat_map(|(f, ps)| ps.iter().map(|p| abs(f, p)).collect::<Vec<_>>()).collect();
        let theirs = self.theirs(it, &wanted);
        let mut keep: Vec<(String, Vec<String>)> = Vec::new();
        let mut parts: Vec<Part> = Vec::new();
        let mut mixed: Vec<(String, String)> = Vec::new();
        for (folder, paths) in todo {
            let mut left: Vec<String> = Vec::new();
            for p in paths {
                match own_part(&theirs, &folder, &p) {
                    Own::Whole => left.push(p),
                    Own::Part(content) => {
                        parts.push(Part { folder: folder.clone(), path: p.clone(), content });
                        left.push(p);
                    }
                    Own::Nothing => {}
                    // Theirs can't be taken out by its text: told apart hunk by hunk when it can be (#658).
                    Own::Mixed(by) => match crate::desk::hub::theirs::by_hunk::own_by_hunk(&theirs, &folder, &p, hunk_since(&theirs, &folder, &p)) {
                        Some(Own::Whole) => left.push(p),
                        Some(Own::Part(content)) => {
                            parts.push(Part { folder: folder.clone(), path: p.clone(), content });
                            left.push(p);
                        }
                        Some(_) => {}
                        None => mixed.push((p, if by.is_empty() { SOMEONE.to_string() } else { by })),
                    },
                }
            }
            if !left.is_empty() {
                keep.push((folder, left));
            }
        }
        (keep, parts, mixed)
    }
}

/// The ids of `it`'s own sessions: its holder (and the lead of a crew member holding it) and its former holders.
pub(crate) fn mine_ids(it: &DeskItem) -> Vec<String> {
    let mut ids: Vec<String> = it.former_holders.clone();
    ids.extend(it.held_before.iter().map(|(sid, _, _)| sid.clone()));
    if let Some(h) = it.holder.as_ref() {
        ids.push(h.sid.clone());
        ids.push(h.to().to_string());
    }
    ids.retain(|i| !i.is_empty());
    ids.dedup();
    ids
}

/// Whether `path` in `folder` still has a change of the sessions that sent `their` (#1253), the item's own sessions
/// having sent `mine` (`by_hunk::theirs_left`): a file they only read (`sed -n`, `git show`, a script that names it), or
/// changed and undid, has none. None when git can't say (no repository).
pub(crate) fn change_left(folder: &str, path: &str, their: &Sent, mine: &Sent) -> Option<bool> {
    let git = |args: &[&str]| crate::desk::hub::landing::git::git("", folder, &[], args);
    let diff = git(&["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", "HEAD", "--", path])?;
    if diff.trim().is_empty() {
        return Some(false);
    }
    let rel = path.trim_start_matches("./");
    let head = git(&["show", &format!("HEAD:./{rel}")]).unwrap_or_default();
    let now = std::fs::read_to_string(format!("{}/{rel}", folder.trim_end_matches('/'))).unwrap_or_default();
    Some(crate::desk::hub::theirs::by_hunk::theirs_left(&head, &now, &diff, mine, their))
}

/// Whether a change of theirs Cue only guessed (from a shell command's words) is surely not in `path` (#1253): the
/// item's own words (`mine`) hold every part of the file's change since HEAD, and theirs hold none of it that the
/// item's sessions didn't send after them. A file they only read, or changed and put back, then isn't theirs. When
/// their words can't be read or the change can't be told by its lines, it stays theirs.
pub(crate) fn not_theirs(folder: &str, path: &str, their: &Sent, mine: &Sent) -> bool {
    let git = |args: &[&str]| crate::desk::hub::landing::git::git("", folder, &[], args);
    let Some(diff) = git(&["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", "HEAD", "--", path]) else { return false };
    if diff.trim().is_empty() {
        return true;
    }
    let rel = path.trim_start_matches("./");
    let head = git(&["show", &format!("HEAD:./{rel}")]).unwrap_or_default();
    let Ok(now) = std::fs::read_to_string(format!("{}/{rel}", folder.trim_end_matches('/'))) else { return false };
    let by_hunk = crate::desk::hub::theirs::by_hunk::theirs_left;
    crate::desk::hub::theirs::by_hunk::holds_every_hunk(&head, &now, &diff, mine) && !by_hunk(&head, &now, &diff, mine, their)
}

/// Whether `path` in `folder`, named only by the text of a script the item's session ran (`How::Guess`), has a change
/// since HEAD the item's own words (`mine`) hold some of (#1271): a path the script only names, as a string in test
/// code it wrote elsewhere or a file it read, isn't the item's. A new file: a line of it in their words. Where git
/// can't say (no repository), it counts.
pub(crate) fn script_changed(folder: &str, path: &str, mine: &Sent) -> bool {
    let git = |args: &[&str]| crate::desk::hub::landing::git::git("", folder, &[], args);
    let rel = path.trim_start_matches("./");
    let Ok(now) = std::fs::read_to_string(format!("{}/{rel}", folder.trim_end_matches('/'))) else { return true };
    let Some(diff) = git(&["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", "HEAD", "--", rel]) else { return true };
    match git(&["show", &format!("HEAD:./{rel}")]) {
        Some(head) => crate::desk::hub::theirs::by_hunk::holds_a_hunk(&head, &now, &diff, mine),
        None => now.lines().map(str::trim).filter(|l| crate::desk::hub::theirs::by_hunk::telling(l)).any(|l| mine.holds(l)),
    }
}

impl Hub {
    /// Of `files` (relative to `folder`), those another session (not `it`'s own) has a change in now: (path, who), who
    /// "someone else" when Cue only guesses it. Read under each spelling of `folder` a session uses (a link like /var
    /// for /private/var kept: logs name files as their session's folder is spelled, #659).
    pub(crate) fn others_in(&self, it: &DeskItem, folder: &str, files: &[String]) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for f in self.spellings_of(folder) {
            for (p, who) in self.others_in_spelled(it, &f, files) {
                if !out.iter().any(|(q, _)| *q == p) {
                    out.push((p, who));
                }
            }
        }
        out
    }

    /// `others_in` for one spelling of `folder`.
    fn others_in_spelled(&self, it: &DeskItem, folder: &str, files: &[String]) -> Vec<(String, String)> {
        let abs = |p: &str| format!("{}/{p}", folder.trim_end_matches('/'));
        let wanted: Vec<String> = files.iter().map(|p| abs(p)).collect();
        let theirs = self.theirs(it, &wanted);
        let mut out = Vec::new();
        for p in files {
            let who = match own_part(&theirs, folder, p) {
                Own::Whole => continue,
                Own::Mixed(by) if !by.is_empty() => by,
                _ => {
                    let a = abs(p);
                    theirs.edits.iter().filter(|(f, _)| *f == a).max_by_key(|(_, e)| e.at).map(|(_, e)| e.who()).unwrap_or_else(|| SOMEONE.to_string())
                }
            };
            out.push((p.clone(), who));
        }
        out
    }
}

/// Of `path` in `folder`, the item's part: its text now with others' changes taken out, newest first. An Edit of
/// theirs counts while its new text is in the file more often than in HEAD (else it's committed already, or undone);
/// a change whose text isn't known counts when made since the file's last commit.
pub(crate) fn own_part(theirs: &Theirs, folder: &str, path: &str) -> Own {
    let abs = format!("{}/{path}", folder.trim_end_matches('/'));
    let mut edits: Vec<&TheirEdit> = theirs.edits.iter().filter(|(f, _)| *f == abs).map(|(_, e)| e).collect();
    if edits.is_empty() {
        return Own::Whole;
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.at));
    let git = |args: &[&str]| crate::desk::hub::landing::git::git("", folder, &[], args);
    let committed = last_commit(theirs, folder, path);
    let head = git(&["show", &format!("HEAD:./{path}")]).unwrap_or_default();
    let Ok(now) = std::fs::read_to_string(&abs) else {
        // Gone, or not text: theirs can't be taken out of it. Only a change since its last commit is named (#248).
        return match edits.iter().find(|e| e.at >= committed) {
            Some(e) => Own::Mixed(e.who()),
            None => Own::Whole,
        };
    };
    // A change of theirs whose text isn't known, made before that commit, isn't in it for that: a commit in a shared
    // folder takes only some hunks (#791's 0f58036 left other items' out). Still in effect while the commands that
    // made it hold a line the file has changed since HEAD: told hunk by hunk then (#807).
    if let Some(e) = edits.iter().filter(|e| e.blind && e.at < committed).min_by_key(|e| e.at) {
        if their_lines_left(theirs, folder, path, e.at) {
            return Own::Mixed(e.who());
        }
    }
    match take_out(&now, &head, &edits, committed) {
        Err(by) => Own::Mixed(by),
        Ok(None) => Own::Whole,
        Ok(Some(rest)) if rest == head => Own::Nothing,
        Ok(Some(rest)) => Own::Part(rest.into_bytes()),
    }
}

/// When `path` in `folder` was last committed (ms), not counting the item's own commits: a commit its holder made of
/// only its own part of the file (#650's of trees.rs) says nothing of others' changes made before it, still there
/// uncommitted (#653, e7361cace).
pub(crate) fn last_commit(theirs: &Theirs, folder: &str, path: &str) -> u64 {
    let own = format!("(#{})", theirs.id);
    crate::desk::hub::landing::git::git("", folder, &[], &["log", "-50", "--format=%ct %s", "--", path])
        .and_then(|t| t.lines().find(|l| theirs.id.is_empty() || !l.contains(&own)).and_then(|l| l.split(' ').next()?.parse::<u64>().ok()))
        .map_or(0, |s| s * 1000)
}

/// From when `path`'s change is told hunk by hunk: its last commit (`last_commit`), or the first change of theirs
/// whose text isn't known, when that came before it (#807).
pub(crate) fn hunk_since(theirs: &Theirs, folder: &str, path: &str) -> u64 {
    let abs = format!("{}/{path}", folder.trim_end_matches('/'));
    let blind = theirs.edits.iter().filter(|(f, e)| *f == abs && e.blind).map(|(_, e)| e.at).min();
    let committed = last_commit(theirs, folder, path);
    blind.map_or(committed, |b| b.min(committed))
}

/// Whether what the other sessions that changed `path` sent from `since` on holds a line (one worth telling by) of
/// its change since HEAD that the item's own sessions didn't send after them (`change_left`).
fn their_lines_left(theirs: &Theirs, folder: &str, path: &str, since: u64) -> bool {
    let abs = format!("{}/{path}", folder.trim_end_matches('/'));
    let their = sent_by(&theirs.logs_of(&abs), since);
    change_left(folder, path, &their, &sent_by(&theirs.mine_logs, since)).unwrap_or(false)
}

/// `now` with `edits` (newest first) taken out: None when none of them is in it, Err(who) when one can't be.
fn take_out(now: &str, head: &str, edits: &[&TheirEdit], committed: u64) -> Result<Option<String>, String> {
    let mut text = now.to_string();
    let mut took = false;
    for e in edits {
        if e.blind {
            if e.at >= committed {
                return Err(e.who());
            }
            continue;
        }
        if e.new.is_empty() {
            // A cut: where it was can't be found again. Still in effect when its old text is in HEAD more often.
            if !e.old.is_empty() && head.matches(e.old.as_str()).count() > text.matches(e.old.as_str()).count() {
                return Err(e.who());
            }
            continue;
        }
        let (here, before) = (text.matches(e.new.as_str()).count(), head.matches(e.new.as_str()).count());
        if here <= before {
            continue;
        }
        if e.all && before == 0 {
            text = text.replace(e.new.as_str(), &e.old);
        } else if here == 1 {
            text = text.replacen(e.new.as_str(), &e.old, 1);
        } else {
            return Err(e.who());
        }
        took = true;
    }
    Ok(took.then_some(text))
}

#[cfg(test)]
mod tests {
    use super::{take_out, TheirEdit};

    fn edit(at: u64, old: &str, new: &str) -> TheirEdit {
        TheirEdit { at, by: "tidier".into(), old: old.into(), new: new.into(), all: false, blind: false, guess: false }
    }

    #[test]
    fn their_edit_is_taken_out_and_the_items_stays() {
        let head = "one\ntwo\nthree\n";
        let now = "ONE\ntwo\nthree!\n";
        let theirs = edit(1, "three\n", "three!\n");
        assert_eq!(take_out(now, head, &[&theirs], 0), Ok(Some("ONE\ntwo\nthree\n".into())));
    }

    #[test]
    fn chained_edits_come_out_newest_first_and_a_committed_one_is_left() {
        let head = "a\nb\n";
        let now = "a\nb3\n";
        let (first, second) = (edit(1, "b\n", "b2\n"), edit(2, "b2\n", "b3\n"));
        assert_eq!(take_out(now, head, &[&second, &first], 0), Ok(Some(head.into())));
        assert_eq!(take_out("a\nb\n", head, &[&edit(1, "x", "a\n")], 0), Ok(None), "its text is in HEAD: committed");
    }

    #[test]
    fn text_found_twice_or_a_write_since_the_commit_cant_be_told_apart() {
        let twice = edit(1, "x", "y");
        assert_eq!(take_out("y y", "", &[&twice], 0), Err("tidier".into()));
        let write = TheirEdit { blind: true, ..edit(5, "", "") };
        assert_eq!(take_out("z", "", &[&write], 1), Err("tidier".into()));
        assert_eq!(take_out("z", "", &[&write], 9), Ok(None), "written before its last commit");
    }

    /// A Claude Code log of shell commands, each (time, command), in `dir`.
    fn log_of(dir: &std::path::Path, name: &str, cmds: &[(&str, &str)]) -> String {
        let lines: Vec<String> = cmds.iter().map(|(at, c)| serde_json::json!({
            "type": "assistant",
            "timestamp": at,
            "message": { "role": "assistant", "content": [{ "type": "tool_use", "name": "Bash", "input": { "command": c } }] },
        }).to_string()).collect();
        let path = dir.join(name);
        std::fs::write(&path, lines.join("\n") + "\n").unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Another session's claim on a file counts only while a change of theirs is still in it (#1253: #1251's commit
    /// left out four of its files): not when they only read it, nor when they changed it and undid that and the
    /// item's session wrote the same lines after; a change of theirs still there does count.
    #[test]
    fn only_a_change_still_there_is_another_sessions() {
        let dir = std::env::temp_dir().join(format!("cue-theirs-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| assert!(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(args).output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["config", "user.name", "T"]);
        std::fs::write(dir.join("a.rs"), "fn a() {\n    one();\n}\n\nfn b() {\n    two();\n}\n").unwrap();
        git(&["add", "a.rs"]);
        git(&["commit", "-q", "-m", "a"]);
        let folder = dir.to_string_lossy().into_owned();
        let sent = |log: &str| super::sent_by(&[log.to_string()], 0);
        let (t1, t1b, t2, t3) = ("2026-12-01T10:00:00Z", "2026-12-01T10:00:01Z", "2026-12-01T10:01:00Z", "2026-12-01T10:02:00Z");
        // The item's session adds a line to fn a.
        std::fs::write(dir.join("a.rs"), "fn a() {\n    one();\n    pipe_made_closed();\n}\n\nfn b() {\n    two();\n}\n").unwrap();
        let mine = log_of(&dir, "mine.jsonl", &[(t2, "python3 - <<'E'\np='a.rs'; s=open(p).read()\nopen(p,'w').write(s.replace('one();\\n', 'one();\\n    pipe_made_closed();\\n'))\nE")]);
        let left = |theirs: &str| Some(!super::not_theirs(&folder, "a.rs", &sent(theirs), &sent(&mine)));
        // Only read: sed -n, git show, cat.
        let reader = log_of(&dir, "reader.jsonl", &[(t1, "sed -n 1,20p a.rs"), (t1, "git show HEAD:a.rs | grep one"), (t3, "cat a.rs")]);
        assert_eq!(left(&reader), Some(false), "a file only read isn't theirs");
        // Wrote the same line first, then put the file back; the item's session wrote it after.
        let undone = log_of(&dir, "undone.jsonl", &[(t1, "python3 - <<'E'\np='a.rs'; s=open(p).read()\nopen(p,'w').write(s.replace('one();\\n', 'one();\\n    pipe_made_closed();\\n'))\nE"), (t1b, "git show HEAD:a.rs > a.rs")]);
        assert_eq!(left(&undone), Some(false), "a change undone and written again by the item's session isn't theirs");
        // A change of theirs still there: fn b's line.
        std::fs::write(dir.join("a.rs"), "fn a() {\n    one();\n    pipe_made_closed();\n}\n\nfn b() {\n    two_by_them();\n}\n").unwrap();
        let other = log_of(&dir, "other.jsonl", &[(t3, "sed -i '' 's/two();/two_by_them();/' a.rs")]);
        assert_eq!(left(&other), Some(true), "their change is still in it");
        // Back as it was committed: nobody's change is in it.
        git(&["checkout", "-q", "--", "a.rs"]);
        assert_eq!(left(&other), Some(false), "unchanged since HEAD");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// #1263's case (334b9ea left out core/view.rs and main stopped building): another session's shell change made
    /// before the file's last commit, its words holding a line the item's session wrote again after, isn't still in
    /// the file: the file is the item's. Had the item's session never sent that line, it would still count.
    #[test]
    fn an_older_change_whose_lines_the_items_session_wrote_after_isnt_theirs() {
        let dir = std::env::temp_dir().join(format!("cue-theirs-older-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| assert!(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(args)
            .env("GIT_COMMITTER_DATE", "@2000 +0000").env("GIT_AUTHOR_DATE", "@2000 +0000").output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["config", "user.name", "T"]);
        std::fs::write(dir.join("view.rs"), "fn view() {\n    rows();\n}\n").unwrap();
        git(&["add", "view.rs"]);
        git(&["commit", "-q", "-m", "view"]);
        std::fs::write(dir.join("view.rs"), "fn view() {\n    rows();\n    settings_as_questions();\n}\n").unwrap();
        let folder = dir.to_string_lossy().into_owned();
        let script = "python3 - <<'E'\np='view.rs'; s=open(p).read()\nopen(p,'w').write(s.replace('rows();\\n', 'rows();\\n    settings_as_questions();\\n'))\nE";
        // Theirs at 00:25 (before the commit at 00:33:20), the item's at 00:50.
        let their = log_of(&dir, "their.jsonl", &[("1970-01-01T00:25:00Z", script)]);
        let mine = log_of(&dir, "mine.jsonl", &[("1970-01-01T00:50:00Z", script)]);
        let theirs = |mine_logs: Vec<String>| super::Theirs {
            edits: vec![(format!("{folder}/view.rs"), TheirEdit { blind: true, guess: true, ..edit(1_500_000, "", "") })],
            changed_by: vec![(format!("{folder}/view.rs"), their.clone())],
            mine_logs,
            ..Default::default()
        };
        assert_eq!(super::own_part(&theirs(vec![mine.clone()]), &folder, "view.rs"), super::Own::Whole, "the item's session wrote it after");
        let silent = log_of(&dir, "silent.jsonl", &[("1970-01-01T00:50:00Z", "cargo build")]);
        assert!(matches!(super::own_part(&theirs(vec![silent]), &folder, "view.rs"), super::Own::Mixed(_)), "only theirs hold it: still theirs");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file gone (or not text) names only a change made since its last commit: an older edit of theirs isn't
    /// shown as the reason it waits (#248).
    #[test]
    fn a_gone_file_names_only_a_change_since_its_last_commit() {
        let dir = std::env::temp_dir().join(format!("cue-theirs-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| assert!(std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(&dir).args(args)
            .env("GIT_COMMITTER_DATE", "@2000 +0000").env("GIT_AUTHOR_DATE", "@2000 +0000").output().unwrap().status.success(), "{args:?}");
        git(&["init", "-q"]);
        git(&["config", "user.email", "t@example.com"]);
        git(&["config", "user.name", "T"]);
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "a"]);
        std::fs::remove_file(dir.join("a.txt")).unwrap();
        let folder = dir.to_string_lossy().into_owned();
        let theirs = |at: u64| super::Theirs { edits: vec![(format!("{folder}/a.txt"), edit(at, "a\n", "b\n"))], ..Default::default() };
        assert_eq!(super::own_part(&theirs(1_000_000), &folder, "a.txt"), super::Own::Whole, "made before its commit");
        assert_eq!(super::own_part(&theirs(3_000_000), &folder, "a.txt"), super::Own::Mixed("tidier".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
