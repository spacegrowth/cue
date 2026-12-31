//! Whether an item changes nothing in the repository, and what keeps that from being taken for granted (#2101).
//!
//! An item whose "done when" plainly says so (mocks, a doc, a plan, a review) takes no copy and lands nothing at its
//! DONE (helper_files.rs `desk_report_done`). #2098, a bug, listed "an item with no code" among the cases to test and
//! was taken for one: no copy, and its fix left uncommitted as it went to check. So the words count only as a
//! statement of their own about the item (`rules_out_code`), and:
//!
//! - when its own session changed project files all the same, its DONE goes back once, naming them, and its Desk's
//!   lead is told (`code_asked`). "DONE: #<id> | land: yes" makes it an item with code (`NoCode::land`): its files land
//!   as any item's. A plain DONE leaves them where they are;
//! - its session reads the project as it is now (`desk_reads_main`): #2095 and #2098 both read a clone on another
//!   machine whose own main was a month old, held there by someone's uncommitted work. Main is sent there first, and
//!   the brief names the commit to read; that clone's files are left alone.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::tree_files::is_handoff_file;
use crate::desk::hub::landing::unlanded::{item_lines, line_tips, own_branches};
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use serde::{Deserialize, Serialize};

/// What an item that changes nothing in the repository was asked about files its session changed. Saved on it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct NoCode {
    /// The files its session was asked about, each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<String>,
    /// Its session said they land: an item with code from then on, whatever its "done when" says.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub land: bool,
    /// The branch and commit that DONE named, for work on another machine (remote_item.rs `remote_adopt`): the item's
    /// kept replies leave its DONE line out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<(String, String)>,
}

impl NoCode {
    /// Nothing asked, nothing said: not saved.
    pub(crate) fn none(&self) -> bool {
        *self == NoCode::default()
    }
}

/// How many files a message names.
const NAMED: usize = 8;

/// The statements that say the repository won't change, as a clause's words are compared (`said`).
const KEEPS_THE_REPO: [&str; 20] = [
    "no code",
    "no code changes",
    "no code change",
    "no code needed",
    "no commit",
    "no commits",
    "nothing in the repo changes",
    "nothing in the repo is changed",
    "nothing in the repo will change",
    "no repo changes",
    "no changes to the repo",
    "no change to the repo",
    "the repo is unchanged",
    "the repo stays unchanged",
    "repo unchanged",
    "it doesn t change the repo",
    "doesn t change the repo",
    "it does not change the repo",
    "does not change the repo",
    "nothing is committed",
];
/// Words a statement may begin with, and end with.
const BEFORE: [&str; 8] = ["and ", "but ", "so ", "also ", "with ", "research only ", "mocks only ", "this item "];
const AFTER: [&str; 4] = [" at all", " here", " for this item", " in this item"];
/// Words earlier in a statement that make what follows a case, an example or a condition, not the item itself.
const OF_SOMETHING_ELSE: [&str; 21] = [
    "test", "tests", "tested", "cover", "covers", "covering", "case", "cases", "example", "eg", "such", "like", "including", "if",
    "unless", "otherwise", "when", "whether", "whose", "where", "until",
];

/// A clause's words, in lower case with one space between: "The repository's" is "the repo s".
fn said(clause: &str) -> String {
    let plain: String = clause.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    plain.split_whitespace().map(|x| if x == "repository" { "repo" } else { x }).collect::<Vec<_>>().join(" ")
}

/// Whether clause `c` (as `said`) is one of `KEEPS_THE_REPO`, whole.
fn keeps_the_repo(c: &str) -> bool {
    let mut c = c;
    while let Some(rest) = BEFORE.iter().find_map(|b| c.strip_prefix(b)) {
        c = rest;
    }
    let c = AFTER.iter().find_map(|a| c.strip_suffix(a)).unwrap_or(c);
    KEEPS_THE_REPO.contains(&c)
}

/// `text` with each quoted part as one word, "e.g." and "i.e." as words, a full stop inside a word gone, and brackets
/// as commas (a semicolon in them too: "(a; b; no code)" is one list).
fn unquoted(text: &str) -> String {
    let text = text.replace("e.g.", "eg").replace("i.e.", "ie");
    let (mut out, mut depth, mut rest) = (String::new(), 0u32, text.as_str());
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        let close = match c {
            '"' => Some('"'),
            '“' => Some('”'),
            '‘' => Some('’'),
            '`' => Some('`'),
            _ => None,
        };
        // One never closed is left as it is.
        if let Some(end) = close.and_then(|q| rest.find(q).map(|at| at + q.len_utf8())) {
            out.push_str(" quoted ");
            rest = &rest[end..];
            continue;
        }
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        out.push(match c {
            '(' | ')' | '[' | ']' => ',',
            ';' if depth > 0 => ',',
            '.' if !rest.is_empty() && !rest.starts_with(char::is_whitespace) => ' ',
            c => c,
        });
    }
    out
}

/// Whether an item's "done when" plainly says it won't change the repository: "no code changes", "no commit", "nothing
/// in the repo changes", as a statement of its own. The lead says so for mocks, docs and plans, and for work done
/// elsewhere (another machine, a service): none of it takes or waits for a copy, and its DONE with no commit goes to you
/// to check. Not when it's a case the done when lists, a quote, an example, a condition or has an exception (#2101): in
/// doubt it's an item with code, which costs it only a copy.
pub(crate) fn rules_out_code(done_when: &str) -> bool {
    let has = |words: &[String], of: &[&str]| words.iter().any(|w| of.contains(&w.as_str()));
    unquoted(done_when).split(['.', '!', '?', '\n']).any(|sentence| {
        // Set by "these cases:", for the rest of its sentence.
        let mut list = false;
        sentence.split(';').any(|statement| {
            let mut before: Vec<String> = Vec::new();
            let mut parts = statement.split(':').peekable();
            while let Some(part) = parts.next() {
                for clause in part.split(',').map(said) {
                    if !list && !has(&before, &OF_SOMETHING_ELSE) && keeps_the_repo(&clause) {
                        return true;
                    }
                    before.extend(clause.split(' ').map(str::to_string));
                }
                if parts.peek().is_some() {
                    let last = &before[before.len().saturating_sub(3)..];
                    list |= has(last, &["test", "tests", "cover", "covers", "case", "cases", "say", "says"]);
                }
            }
            false
        })
    })
}

/// Whether item `it` changes nothing in the repository: its "done when" says so, and its session didn't say its files land.
pub(crate) fn rules_out(it: &DeskItem) -> bool {
    !it.no_code.land && rules_out_code(&it.done_when)
}

/// Whether a DONE line in `text` for item `id` says its files land: "DONE: #<id> | land: yes".
pub(crate) fn said_land(text: &str, id: &str) -> bool {
    use crate::desk::parse::done_names;
    let yes = |part: &str| part.split_once(':').is_some_and(|(l, v)| l.trim().eq_ignore_ascii_case("land") && v.trim().trim_matches(['*', '`']).to_ascii_lowercase().starts_with("yes"));
    done_names(text, id).is_some() && text.lines().any(|l| done_names(l, id).is_some() && l.split('|').skip(1).any(yes))
}

/// `files` for a message: the first few, and how many more.
fn named(files: &[String]) -> String {
    let more = if files.len() > NAMED { format!(" and {} more", files.len() - NAMED) } else { String::new() };
    format!("{}{more}", files.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", "))
}

/// Paths git printed, one a line, but hand-off notes.
fn paths(out: Option<String>) -> Vec<String> {
    out.unwrap_or_default().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !is_handoff_file(l)).collect()
}

/// `files` (absolute, on another machine: compared as words, never looked at here) inside `cwd`, by the checkout each
/// is in: a copy under it (`.claude/worktrees/<name>`), else `cwd` itself.
fn by_checkout(cwd: &str, files: Vec<String>) -> Vec<(String, Vec<String>)> {
    let cwd = cwd.trim_end_matches('/');
    let copies = format!("{}/", crate::desk::hub::landing::trees::TREES);
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for rel in files.iter().filter_map(|f| f.strip_prefix(cwd)?.strip_prefix('/')) {
        let (folder, path) = match rel.strip_prefix(&copies).and_then(|r| r.split_once('/')) {
            Some((name, path)) => (format!("{cwd}/{copies}{name}"), path),
            None => (cwd.to_string(), rel),
        };
        match out.iter_mut().find(|(f, _)| *f == folder) {
            Some((_, paths)) => paths.push(path.to_string()),
            None => out.push((folder, vec![path.to_string()])),
        }
    }
    out
}

/// The files of item `id`'s own branches in `folder` on `machine` that aren't on `main` as the branch has them.
fn on_its_branches(machine: &str, folder: &str, id: &str, main: &str) -> Vec<String> {
    let mut out = Vec::new();
    for b in own_branches(id).iter().map(|b| format!("refs/heads/{b}")) {
        let made = paths(git(machine, folder, &[], &["diff", "--name-only", &format!("{main}...{b}"), "--"]));
        if !made.is_empty() {
            let args: Vec<&str> = ["diff", "--name-only", main, b.as_str(), "--"].into_iter().chain(made.iter().map(String::as_str)).collect();
            out.extend(paths(git(machine, folder, &[], &args)));
        }
    }
    out
}

impl Hub {
    /// Where item `it`'s own session changed files: its machine, its folder, and the files by checkout. One on another
    /// machine is read from Cue's copy of its log here, which a landing leaves out (commit.rs `own_log`): #2098's edits
    /// were there and Cue saw none.
    fn own_edits(&self, it: &DeskItem) -> (String, String, Vec<(String, Vec<String>)>) {
        let Ok((_, machine, mut sources)) = self.desk_own_sources(&it.id) else { return Default::default() };
        let held = self.read(|st| {
            let s = st.sessions.get(it.holder.as_ref()?.to())?;
            Some((s.origin.cwd.clone(), s.origin.transcript_path.clone(), crate::desk::hub::core::desk::held_window(st, &s.origin.session_id, it)))
        });
        let Some((cwd, log, window)) = held else { return (machine, String::new(), sources) };
        if let Some((from, until)) = window.filter(|_| !machine.is_empty() && !log.is_empty()) {
            use crate::logs::steps::{edited_between_how, How};
            // Only what it wrote: a file a script only names isn't asked about.
            let wrote = edited_between_how(&log, from, until).into_iter().filter(|(_, how)| *how != How::Guess).map(|(f, _)| f).collect();
            sources.extend(by_checkout(&cwd, wrote));
        }
        (machine, cwd, sources)
    }

    /// The project files item `it`'s own session changed: tracked ones not committed (new files aren't: a throwaway
    /// test, notes), in its copy or where it works, and those committed on the item's branch but not on main. Its
    /// helpers' copies are left out (helper_files.rs).
    fn own_code(&self, it: &DeskItem) -> Vec<String> {
        let (machine, cwd, sources) = self.own_edits(it);
        let loose = |folder: &str, only: &[String]| {
            let args: Vec<&str> = ["diff", "--name-only", "--relative", "HEAD", "--"].into_iter().chain(only.iter().map(String::as_str)).collect();
            paths(git(&machine, folder, &[], &args))
        };
        // A copy of its own is all its; anywhere else, only what its session edited.
        let own = it.tree.as_ref().map(|t| t.path.clone()).or_else(|| crate::desk::hub::landing::remote_item::is_own_copy_there(&cwd, &it.id).then(|| cwd.clone()));
        let mut out = own.map(|o| loose(&o, &[])).unwrap_or_default();
        for (folder, edited) in sources.iter().filter(|(_, edited)| !edited.is_empty()) {
            out.extend(loose(folder, edited));
        }
        // Its commits, when none of them landed.
        if it.commit.is_empty() && it.commit_in.is_empty() {
            let repos = if machine.is_empty() { self.item_repos(it) } else { vec![cwd] };
            for repo in repos.iter().filter(|r| !r.is_empty()) {
                let main = if machine.is_empty() { line_tips(repo, &item_lines(it)).into_iter().next().map(|(_, tip)| tip) } else { self.main_there(it, &machine, repo) };
                out.extend(main.map(|m| on_its_branches(&machine, repo, &it.id, &m)).unwrap_or_default());
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Item `it`'s session changed files on another machine that doesn't answer now: Cue can't see whether they're the
    /// project's, so its DONE waits, tried again each minute. True when so. Not when you or the lead said it's done.
    pub(super) fn code_unread(&self, it: &DeskItem) -> bool {
        let (machine, cwd, sources) = self.own_edits(it);
        let edited = sources.iter().any(|(_, files)| !files.is_empty()) || crate::desk::hub::landing::remote_item::is_own_copy_there(&cwd, &it.id);
        if it.close_on_check || machine.is_empty() || !edited || crate::safe_git::on_machine(&machine, "echo ok").is_ok() {
            return false;
        }
        self.finish_fin(&it.id, |f| f.wait = crate::desk::hub::landing::remote_item::NOT_ANSWERING.to_string());
        self.later(60_000, |h| h.desk_finish_tick());
        true
    }

    /// The latest main in `folder` on `machine`: as Cue last sent it there, else as its remote has it.
    fn main_there(&self, it: &DeskItem, machine: &str, folder: &str) -> Option<String> {
        let onto = self.landing_place_for(&it.project, it.in_repo.as_ref()).ok()?.onto;
        let remote = crate::desk::hub::landing::remote_item::remote_of(machine, folder, &onto).unwrap_or_default();
        [crate::desk::hub::landing::lands_on::landed_ref(&onto), format!("refs/remotes/{remote}/{onto}")].iter().find_map(|r| commit_at(machine, folder, r))
    }

    /// Item `it`, said DONE, changes nothing in the repository, yet its own session changed project files: back to it
    /// once, naming them, its Desk's lead told. True when so. Not when you or the lead said it's done.
    pub(super) fn code_asked(&self, it: &DeskItem) -> bool {
        if it.close_on_check {
            return false;
        }
        let files: Vec<String> = self.own_code(it).into_iter().filter(|f| !it.no_code.asked.contains(f)).collect();
        if files.is_empty() {
            return false;
        }
        let id = it.id.as_str();
        self.finish_set(id, |i| i.no_code.asked.extend(files.iter().cloned()));
        let there = self.read(|st| it.holder.as_ref().and_then(|h| st.sessions.get(h.to())).is_some_and(|s| !s.origin.machine.is_empty()));
        // On another machine they land from the item's branch there, as any item's.
        let yes = if there {
            format!("commit them on the branch desk/{id} there, made from the latest main, and say DONE: #{id} | land: yes | branch: desk/{id} | commit: <its last commit in full>")
        } else {
            format!("say DONE: #{id} | land: yes")
        };
        let words = format!(
            "Its \"done when\" says nothing in the repo changes, so nothing of it would land, but you changed project files for it: {}. Should they go into the project? If they should, {yes}. If not, say DONE: #{id} again: they stay where they are and it goes to check without them",
            named(&files)
        );
        self.finish_back(it, &words, "land_or_not", "", true);
        let lead = self.read(|st| st.desk.lead_sid(&it.project).map(str::to_string));
        if let Some(lead) = lead {
            let words = format!(
                "#{id} ({}) said DONE. Its done when says nothing in the repo changes, but its session changed project files: {}. It was asked whether they should land; nothing is needed from you unless you know the answer.",
                it.title,
                named(&files)
            );
            self.desk_done(Effects { sends: vec![(lead, words, crate::sessions::Kind::Desk)], ..Default::default() });
        }
        true
    }

    /// Briefs in `fx` for items that take no copy and no branch of their own: each session reads the project as it is
    /// now. On this Mac the brief names the latest main when the session's folder is behind it; on another machine main
    /// is sent there first, off this thread, and the brief, held till then, names the commit.
    pub(super) fn desk_reads_main(&self, fx: &mut Effects) {
        for r in self.read(|st| readers(st, fx)) {
            let marker = crate::desk::brief_marker(&r.id);
            let Some(at) = fx.sends.iter().position(|(to, text, _)| *to == r.to && text.contains(&marker)) else { continue };
            let Ok(place) = self.landing_place_for(&r.project, r.repo.as_ref()) else { continue };
            if r.machine == place.machine {
                if let Some(line) = commit_at(&r.machine, &r.folder, &format!("refs/heads/{}", place.onto)).and_then(|sha| read_line(&r, &sha)) {
                    fx.sends[at].1.push_str(&format!("\n{line}"));
                }
                continue;
            }
            let (_, text, kind) = fx.sends.remove(at);
            self.later(0, move |h| {
                let line = match h.main_sent(&r) {
                    Ok(sha) => sha.and_then(|sha| read_line(&r, &sha)),
                    Err(e) => Some(format!("Note: the project's files there may be older than its latest main. {e}.")),
                };
                let still = h.read(|st| st.desk.item(&r.id).is_some_and(|i| i.state == "working" && i.holder.as_ref().is_some_and(|x| x.to() == r.to)));
                if !still {
                    return;
                }
                let text = line.map_or_else(|| text.clone(), |l| format!("{text}\n{l}"));
                if let Err(e) = h.tell(&r.to, &text, kind) {
                    eprintln!("cue: desk: couldn't send #{}'s start to its holder: {e}", r.id);
                }
            });
        }
    }

    /// The latest main brought to reader `r`'s machine: its commit there. None: its folder isn't one of this project,
    /// so nothing is sent.
    fn main_sent(&self, r: &Reader) -> Result<Option<String>, String> {
        let place = self.landing_place_for(&r.project, r.repo.as_ref())?;
        // A folder of another project is sent nothing: it holds this one's first commit, or it isn't its clone.
        let first = git(&place.machine, &place.folder, &[], &["rev-list", "--max-parents=0", &format!("refs/heads/{}", place.onto)]).unwrap_or_default();
        if !first.lines().any(|c| commit_at(&r.machine, &r.folder, c.trim()).is_some()) {
            return Ok(None);
        }
        // By pull request (#1542): the remote's main, fetched there; nothing is sent from here.
        if self.remote_by_pr(&r.project, r.repo.as_ref(), None) {
            let remote = crate::desk::hub::landing::remote_item::remote_of(&r.machine, &r.folder, &place.onto).ok_or("Its clone there has no remote")?;
            crate::desk::hub::landing::git::git_said(&r.machine, &r.folder, &[], &["fetch", "-q", &remote, &place.onto]).map_err(|e| format!("Cue couldn't fetch {} there: {e}", place.onto))?;
            return Ok(commit_at(&r.machine, &r.folder, &format!("refs/remotes/{remote}/{}", place.onto)));
        }
        let landed = self.sync_to(&r.project, r.repo.as_ref(), &r.machine, &r.folder)?;
        Ok(landed.and_then(|l| commit_at(&r.machine, &r.folder, &l)))
    }
}

/// The commit `rev` is in `folder` on `machine`, in full.
fn commit_at(machine: &str, folder: &str, rev: &str) -> Option<String> {
    git(machine, folder, &[], &["rev-parse", "-q", "--verify", &format!("{rev}^{{commit}}")]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// A session going to work on an item with no copy and no branch of its own.
struct Reader {
    id: String,
    project: String,
    repo: Option<crate::desk::InRepo>,
    machine: String,
    folder: String,
    to: String,
    /// It changes nothing in the repository: it only reads there.
    reads: bool,
}

/// The items in `fx` at work with no copy and no branch: those that change nothing, and on another machine those you
/// commit yourself too (nothing else brings main there for them).
fn readers(st: &Store, fx: &Effects) -> Vec<Reader> {
    let one = |id: &String| {
        let it = st.desk.item(id).filter(|i| i.state == "working" && i.tree.is_none() && i.remote.is_none() && i.copy_on.is_none())?;
        let to = it.holder.as_ref()?.to().to_string();
        let s = st.sessions.get(&to).filter(|s| !s.origin.cwd.is_empty())?;
        let (machine, folder) = (s.origin.machine.clone(), s.origin.cwd.clone());
        let reads = rules_out(it);
        let told = if machine.is_empty() { reads && it.in_repo.is_none() } else { true };
        told.then(|| Reader { id: id.clone(), project: it.project.clone(), repo: it.in_repo.clone(), machine, folder, to, reads })
    };
    fx.items.iter().filter_map(one).collect()
}

/// What reader `r` is told of the latest main, `sha`, there already. None when its folder is just that.
fn read_line(r: &Reader, sha: &str) -> Option<String> {
    let folder = &r.folder;
    let at = commit_at(&r.machine, folder, "HEAD")?;
    if !r.reads {
        return (at != sha).then(|| format!("The project's latest main is commit {sha}, there already; {folder} is at {}. Start from it: git merge {sha} into your branch before you change anything, and leave changes there that aren't yours alone.", at.get(..10).unwrap_or(&at)));
    }
    let loose = !paths(git(&r.machine, folder, &[], &["diff", "--name-only", "HEAD", "--"])).is_empty();
    let why = match (at == sha, loose) {
        // Work of others in this Mac's own project folder is there on any day: it's still the latest main.
        (true, true) if !r.machine.is_empty() => "hold changes that aren't committed".to_string(),
        (true, _) => return None,
        (false, true) => format!("are from another commit ({}) and hold changes that aren't committed", at.get(..10).unwrap_or(&at)),
        (false, false) => format!("are from another commit ({})", at.get(..10).unwrap_or(&at)),
    };
    Some(format!(
        "The project's latest main is commit {sha}, there already. Work from that, not from the files in {folder}: they {why}. Leave that \
         folder as it is (no pull, switch, reset or stash). git show {sha}:<path> prints a file, git grep <words> {sha} \
         searches, and git archive {sha} | tar -x -C <a folder of yours outside the project> gives you all of it to run."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_on_another_machine_are_told_apart_by_checkout_and_those_outside_left_out() {
        let f = ["/src/app/a.rs", "/src/app/.claude/worktrees/desk-7/b.rs", "/src/app/c/d.rs", "/src/apple/e.rs", "/tmp/f.rs"].map(String::from).to_vec();
        let of = |p: &str, files: &[&str]| (p.to_string(), files.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(by_checkout("/src/app/", f), vec![of("/src/app", &["a.rs", "c/d.rs"]), of("/src/app/.claude/worktrees/desk-7", &["b.rs"])]);
    }

    #[test]
    fn a_done_says_its_files_land_only_on_its_own_line() {
        assert!(said_land("Fixed.\nDONE: #7 | land: yes", "7"));
        assert!(said_land("DONE: #7 | branch: desk/7 | commit: abc | Land: Yes", "7"));
        for t in ["DONE: #7", "DONE: #7 | land: no", "DONE: #8 | land: yes\nDONE: #7", "say DONE: #7 | land: yes", "```\nDONE: #7 | land: yes\n```"] {
            assert!(!said_land(t, "7"), "{t}");
        }
    }
}
