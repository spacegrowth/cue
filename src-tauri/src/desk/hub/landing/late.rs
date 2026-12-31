//! A last change its session made after its item landed (#2103). #1890 was on main, waiting for its install, when its
//! session committed one more fix and said DONE naming it: the name was kept and nothing ever fetched that commit, so
//! the item came to check without it and the commit stayed on its branch.
//!
//! So a DONE naming a commit, or one said again after the item landed, is kept on the item (`Late`) and settled at the
//! first moment nothing of the item is under way: as its turn ends, on Cue's tick, and always before the item is to
//! check (finish.rs `finish_to_check`). Settled, it's one of:
//!
//! - in the project already, in its history or by content: nothing starts;
//! - not in it: another round of the item's landing (`late_round`), as its first: its check, one commit, its steps after
//!   landing, its install. Only what's new since it last landed is brought in, so a fix to the very lines that landed
//!   doesn't clash with them;
//! - on a closed item: its Desk's lead is told, with the commit. It never lands by itself then;
//! - not to be had (its machine doesn't answer, no such commit): the item's page says so (`Late::off`).
//!
//! On this Mac the change is in the copy Cue kept as its session went on in it (went_on.rs), on a branch of the item's,
//! or the commit named. On another machine it's on the item's branch there, fetched as any DONE's (remote_item.rs).

use crate::desk::hub::core::desk::{kinded, Effects};
use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::tree_files::{exclude_trees, rev, snapshot, take_away};
use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::landing::unlanded::{item_lines, own_branches, rev_left};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree, KeptTree};
use serde::{Deserialize, Serialize};

/// How often one whose machine doesn't answer is looked for again.
const RETRY_MS: u64 = 60_000;

/// The commit its session's DONE named last, till Cue knows it's in the project. Saved on the item.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Late {
    /// The commit and branch that DONE named ("" each when it named none: whatever its session went on with counts).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub commit: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub branch: String,
    /// The commit another round of its landing was begun for: begun once for each.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub round: String,
    /// What of it had landed before that round (its branch's commit): only what's past it is brought in.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    /// Why it isn't in the project, as its page says it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub off: String,
    /// When its machine, which didn't answer, is asked again (ms). 0: not waiting on one.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub again_at: u64,
}

impl Late {
    /// Not settled yet: nothing said of it, or its machine is to be asked again.
    fn due(&self, now: u64) -> bool {
        if self.again_at > 0 { self.again_at <= now } else { self.off.is_empty() }
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// Where a late change is.
enum Found {
    /// In the project already, or there's none.
    In,
    /// On its branch on another machine: fetched from there as its DONE's.
    There(String),
    /// Here: the commit, and what of it landed before ("": where it left the main line).
    Here { repo: String, sha: String, from: String, kept: Option<KeptTree> },
    /// In its own copy, still there (its pull request is open).
    InCopy(String),
    /// Not to be had: why, and whether asking again may help.
    Lost(String, bool),
}

/// A DONE for `it` in `text` (its id there `said`): the commit it names kept on it. One naming none counts once the
/// item is past work: its session went on after its first DONE.
pub(crate) fn heard(it: &mut DeskItem, text: &str, said: &str) {
    let (branch, commit) = crate::desk::parse::done_names(text, said).unwrap_or_default();
    let past = matches!(it.state.as_str(), "finishing" | "to_check" | "done");
    // Its lead was told of this very one already.
    if it.state == "done" && it.late.as_ref().is_some_and(|l| !l.off.is_empty() && !l.commit.is_empty() && l.commit == commit) {
        return;
    }
    // A round under way goes on from what landed before it.
    let was = it.late.take().filter(|_| past).unwrap_or_default();
    if past && crate::desk::hub::landing::no_code::said_land(text, said) {
        (it.no_code.land, it.no_code.names, it.mocks_only) = (true, Some((branch.clone(), commit.clone())), false);
    }
    it.late = (past || !commit.is_empty()).then_some(Late { commit, branch, round: was.round, from: was.from, ..Default::default() });
}

/// Whether nothing of item `i`'s landing is under way, so its late change can be settled: closed, to check, or landed
/// and waiting (for its install, its pull request, or on a step that failed).
fn settled(st: &Store, i: &DeskItem) -> bool {
    if st.desk.run.finish_claims.contains(&i.id) {
        return false;
    }
    let waits = |s: &str| matches!(s, "queued" | "review" | "failed" | "rolled_back" | "after_failed");
    matches!(i.state.as_str(), "to_check" | "done") || (i.state == "finishing" && i.finish.as_ref().is_some_and(|f| waits(&f.step)))
}

/// The first of a commit's characters, as it's shown.
fn short(sha: &str) -> &str {
    sha.get(..10).unwrap_or(sha)
}

/// "commit abc", or "a change" when none was named.
fn named(commit: &str) -> String {
    if commit.is_empty() { "a change".into() } else { format!("commit {}", short(commit)) }
}

fn ancestor(repo: &str, a: &str, b: &str) -> bool {
    git("", repo, &[], &["merge-base", "--is-ancestor", a, b]).is_some()
}

/// Where late work `sha` is landed from, onto `onto` in `repo`: `from`, what of it landed before, unless it has main's
/// later work merged in since; None then, or when `from` isn't in it (it's landed from where it meets the main line).
pub(crate) fn late_base(repo: &str, onto: &str, sha: &str, from: &str) -> Option<String> {
    if from.is_empty() || !ancestor(repo, from, sha) {
        return None;
    }
    let meet = git("", repo, &[], &["merge-base", sha, onto]).map(|m| m.trim().to_string()).filter(|m| !m.is_empty());
    meet.is_none_or(|m| ancestor(repo, &m, from)).then(|| rev(repo, &format!("{from}^{{commit}}"))).flatten()
}

/// Whether copy `path` is one made for item `id`'s late change (`late_copy`).
pub(crate) fn is_late_copy(path: &str, id: &str) -> bool {
    path.ends_with(&format!("/last-{id}"))
}

/// Everything in copy `path`, committed there or not, as one commit.
fn all_of(path: &str) -> Option<String> {
    let (work, head) = (snapshot(path)?, rev(path, "HEAD")?);
    if rev(path, "HEAD^{tree}").as_deref() == Some(work.as_str()) {
        return Some(head);
    }
    git("", path, &[], &["commit-tree", &work, "-p", &head, "-m", "desk work"]).map(|c| c.trim().to_string())
}

/// Copy `k`, kept as its session went on in it after it landed: what's in it past what landed.
/// `landed`: the item's last commit on the main line.
fn in_kept(k: &KeptTree, landed: &str, lines: &[String]) -> Option<Found> {
    let work = snapshot(&k.path)?;
    if k.landed.is_empty() || work == k.landed {
        return None;
    }
    let sha = all_of(&k.path)?;
    if rev_left(&k.repo, &sha, lines) == 0 {
        return None;
    }
    // The main line, what landed on it included, merged in there since: it's what's past that.
    if !landed.is_empty() && ancestor(&k.repo, landed, &sha) {
        return Some(Found::Here { repo: k.repo.clone(), sha, from: String::new(), kept: Some(k.clone()) });
    }
    // What landed, as a commit where its copy left the main line: its change is what's past that.
    let (_, onto) = crate::desk::hub::landing::main_line::main_checkout(&k.repo)?;
    let meet = git("", &k.repo, &[], &["merge-base", &sha, &onto])?.trim().to_string();
    let from = git("", &k.repo, &[], &["commit-tree", &k.landed, "-p", &meet, "-m", "landed"])?.trim().to_string();
    // The late work on top of it, so the one is in the other's history.
    let sha = git("", &k.repo, &[], &["commit-tree", &work, "-p", &from, "-p", &sha, "-m", "desk work"])?.trim().to_string();
    Some(Found::Here { repo: k.repo.clone(), sha, from, kept: Some(k.clone()) })
}

impl Hub {
    /// Item `id`'s late change settled, if it has one and nothing of its landing is under way. Run off the hub's thread
    /// as its session's turn ends.
    pub(crate) fn desk_late(&self, id: &str) {
        if self.read(|st| st.desk.item(id).is_some_and(|i| settled(st, i) && i.late.as_ref().is_some_and(|l| l.due(now_ms())))) {
            self.late_settle(id);
        }
    }

    /// Late changes not settled yet, tried by the finishing tick.
    pub(crate) fn late_tick(&self) {
        let now = now_ms();
        let ids: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.late.as_ref().is_some_and(|l| l.due(now)) && settled(st, i)).map(|i| i.id.clone()).collect());
        for id in ids {
            self.late_settle(&id);
        }
    }

    /// Item `id`'s late change (nothing else of its landing under way) looked for, and what's to be done with it done. True when another round of its landing
    /// began: it isn't to check yet.
    pub(crate) fn late_settle(&self, id: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return false };
        let Some(late) = it.late.clone() else { return false };
        let found = self.late_find(&it, &late);
        if let Found::In = found {
            self.late_set(id, &late, |i| i.late = None);
            return false;
        }
        if let Found::Lost(why, again) = &found {
            let again_at = if *again { now_ms() + RETRY_MS } else { 0 };
            let off = format!("Its last change ({}) isn't in the project: {why}", named(&late.commit));
            if it.state == "done" && !*again && !late.commit.is_empty() {
                self.late_to_lead(&it, &late, why);
            }
            self.late_set(id, &late, |i| i.late = Some(Late { off, again_at, ..late.clone() }));
            return false;
        }
        if it.state == "done" {
            let sha = match &found { Found::There(s) | Found::InCopy(s) => s.clone(), Found::Here { sha, .. } if late.commit.is_empty() => sha.clone(), _ => late.commit.clone() };
            self.late_to_lead(&it, &Late { commit: sha, ..late.clone() }, "it came after the item was closed");
            self.late_set(id, &late, |i| i.late = Some(Late { off: format!("A change made after it was closed ({}) isn't in the project; the Desk lead was told", named(&late.commit)), again_at: 0, ..late.clone() }));
            return false;
        }
        self.late_round(&it, &late, found)
    }

    /// `f` done to item `id`, saved, while its late change is still `late` (not named anew meanwhile). Whether it was.
    fn late_set(&self, id: &str, late: &Late, f: impl FnOnce(&mut DeskItem)) -> bool {
        let it = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id).filter(|i| i.late.as_ref() == Some(late))?;
                f(i);
                Some(i.clone())
            });
            it.inspect(crate::db::desk_put_item)
        });
        if it.is_some() {
            self.changed();
        }
        it.is_some()
    }

    /// Closed item `it`'s lead told of its late change, which doesn't land by itself.
    fn late_to_lead(&self, it: &DeskItem, late: &Late, why: &str) {
        let Some(lead) = self.read(|st| st.desk.lead_sid(&it.project).map(str::to_string)) else { return };
        let branch = if late.branch.is_empty() { String::new() } else { format!(" on {}", late.branch) };
        let on = it.remote.as_ref().filter(|r| !r.machine.is_empty()).map(|r| format!(" on {}", crate::machines::display_name(&r.machine))).unwrap_or_default();
        let by = it.holder.as_ref().map(|h| h.name.clone()).unwrap_or_default();
        let words = format!(
            "#{id} ({}) is closed, but {by} said DONE on it again with {}{branch}{on}. It isn't in the project: {why}. Cue hasn't landed it. If it's wanted, ask the user to reopen it (ASK: #{id} | …), or add a new ITEM for it naming that commit.",
            it.title,
            if late.commit.is_empty() { "a change".to_string() } else { format!("commit {}", late.commit) },
            id = it.id,
        );
        self.desk_done(Effects { sends: vec![kinded((lead, words), crate::sessions::Kind::Desk)], ..Default::default() });
    }

    /// Where item `it`'s late change is, looked for in git with no lock held.
    fn late_find(&self, it: &DeskItem, late: &Late) -> Found {
        // Its round is over, not sent back: it's in, whatever main did to those lines since.
        if !late.round.is_empty() && late.round == late.commit {
            return Found::In;
        }
        // Yours to commit, or on a branch the lead named: Cue puts none of it on main.
        if self.item_lands(it).how == "owner" || it.copy_on.is_some() {
            return Found::In;
        }
        if crate::desk::hub::landing::no_code::rules_out(it) {
            let on = late.commit.is_empty() || (it.remote.is_none() && matches!(self.late_here(it, late), Found::In));
            return if on { Found::In } else { Found::Lost("its done when says nothing in the project changes".into(), false) };
        }
        if it.remote.is_some() {
            return self.late_there(it, late);
        }
        // Worked there with no branch set up for it (no_code.rs): its DONE sets that up (remote_item.rs `remote_adopt`).
        let there = self.read(|st| it.holder.as_ref().and_then(|h| st.sessions.get(h.to())).is_some_and(|s| !s.origin.machine.is_empty()));
        if there {
            return if it.no_code.land && !late.commit.is_empty() { Found::There(late.commit.clone()) } else { Found::In };
        }
        self.late_here(it, late)
    }

    /// `late_find` for work on another machine: the commit named, else its branch's last one there.
    fn late_there(&self, it: &DeskItem, late: &Late) -> Found {
        let Some(r) = it.remote.as_ref() else { return Found::In };
        let shown = if r.machine.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(&r.machine) };
        let what = if late.commit.is_empty() { format!("refs/heads/{}", r.branch) } else { late.commit.clone() };
        // The very commit that landed: nothing to ask that machine.
        if !late.commit.is_empty() && r.sha.starts_with(&late.commit) {
            return Found::In;
        }
        let there = git(&r.machine, &r.folder, &[], &["rev-parse", "-q", "--verify", &format!("{what}^{{commit}}")]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let Some(sha) = there else {
            if !r.machine.is_empty() && crate::safe_git::on_machine(&r.machine, "echo ok").is_err() {
                return Found::Lost(format!("{shown} isn't answering. Cue looks again each minute"), true);
            }
            return if late.commit.is_empty() { Found::In } else { Found::Lost(format!("Cue can't find it on {shown}"), false) };
        };
        let landed_there = || !r.sha.is_empty() && git(&r.machine, &r.folder, &[], &["merge-base", "--is-ancestor", &sha, &r.sha]).is_some();
        if sha == r.sha || landed_there() || self.late_on_main(it, r, &sha) {
            return Found::In;
        }
        Found::There(sha)
    }

    /// Whether `sha`, on item `it`'s branch on another machine, is on its main line already, by content too.
    fn late_on_main(&self, it: &DeskItem, r: &crate::desk::RemoteWork, sha: &str) -> bool {
        // Landing on another machine: read there.
        if let Some(p) = self.item_landing_place(&it.id, &it.project).ok().filter(|p| it.in_repo.is_none() && !p.machine.is_empty()) {
            return git(&p.machine, &p.folder, &[], &["merge-base", "--is-ancestor", sha, &p.onto]).is_some();
        }
        let local = it.in_repo.as_ref().map(|x| x.repo.clone()).or_else(|| self.desk_folder(&it.project));
        let Some((repo, _)) = local.and_then(|l| crate::desk::hub::landing::main_line::main_checkout(&l)) else { return false };
        if let Err(e) = self.fetch_from_machine(&repo, &r.machine, &r.folder, &r.branch, &it.id) {
            eprintln!("cue: desk: #{}'s last change not fetched to look at: {e}", it.id);
            return false;
        }
        // Read by its content only when it came with the branch; one that didn't is its landing's to say.
        let on = rev(&repo, &format!("{sha}^{{commit}}")).is_some() && rev_left(&repo, sha, &item_lines(it)) == 0;
        let _ = git("", &repo, &[], &["update-ref", "-d", &crate::desk::hub::landing::remote_item::fetched_ref(&it.id)]);
        on
    }

    /// `late_find` for work on this Mac: its copy when it still has one, the copy kept as its session went on in it, the
    /// commit named, then its own branches.
    fn late_here(&self, it: &DeskItem, late: &Late) -> Found {
        let lines = item_lines(it);
        if let Some(t) = it.tree.as_ref() {
            // In review: whether its pull request has all of its copy.
            let sent = it.finish.as_ref().filter(|f| f.step == "review").map(|f| f.commit.clone()).unwrap_or_default();
            let Some(sha) = all_of(&t.path).filter(|_| !sent.is_empty()) else { return Found::In };
            let merged = git("", &t.repo, &[], &["merge-tree", "--write-tree", &sent, &sha]).and_then(|o| o.lines().next().map(|l| l.trim().to_string()));
            return if merged.is_some() && merged == rev(&t.repo, &format!("{sent}^{{tree}}")) { Found::In } else { Found::InCopy(sha) };
        }
        let kept = self.read(|st| st.desk.kept.iter().find(|k| k.id == it.id).cloned());
        let in_that = |k: &KeptTree| late.commit.is_empty() || rev(&k.path, "HEAD").is_some_and(|h| ancestor(&k.path, &late.commit, &h));
        if let Some(found) = kept.filter(|k| in_that(k)).and_then(|k| in_kept(&k, it.commit_in.last().map_or("", |(_, c)| c.as_str()), &lines)) {
            return found;
        }
        let mut repos = self.item_repos(it);
        repos.extend(it.finish.iter().map(|f| f.addon_repo.clone()).filter(|r| !r.is_empty()));
        if late.commit.is_empty() {
            let own = |r: &String| own_branches(&it.id).iter().find(|b| rev_left(r, &format!("refs/heads/{b}"), &lines) > 0).and_then(|b| rev(r, &format!("refs/heads/{b}^{{commit}}")));
            return repos.iter().find_map(|r| own(r).map(|sha| Found::Here { repo: r.clone(), sha, from: String::new(), kept: None })).unwrap_or(Found::In);
        }
        match repos.iter().find_map(|r| rev(r, &format!("{}^{{commit}}", late.commit)).map(|sha| (r.clone(), sha))) {
            Some((repo, sha)) if rev_left(&repo, &sha, &lines) > 0 => Found::Here { repo, sha, from: String::new(), kept: None },
            Some(_) => Found::In,
            None => Found::Lost("Cue can't find it on this Mac".into(), false),
        }
    }

    /// Another round of item `it`'s landing, for its late change: finishing again from its commit, with what its session
    /// said to check kept. True when it began.
    fn late_round(&self, it: &DeskItem, late: &Late, found: Found) -> bool {
        let (id, now) = (it.id.as_str(), now_ms());
        let (tree, from, sha) = match &found {
            Found::Here { repo, sha, from, kept } => match self.late_copy(it, repo, sha, from) {
                Ok(t) => {
                    if kept.is_some() {
                        self.late_kept_gone(id);
                    }
                    (Some(t), from.clone(), sha.clone())
                }
                Err(e) => {
                    let off = format!("Its last change ({}) isn't in the project: Cue couldn't make a copy to land it from: {e}", named(&late.commit));
                    self.late_set(id, late, |i| i.late = Some(Late { off, again_at: now + RETRY_MS, ..late.clone() }));
                    return false;
                }
            },
            Found::There(sha) => (None, it.remote.as_ref().map(|r| r.sha.clone()).unwrap_or_default(), sha.clone()),
            Found::InCopy(sha) => (it.tree.clone(), String::new(), sha.clone()),
            Found::In | Found::Lost(..) => return false,
        };
        let commit = if late.commit.is_empty() { sha } else { late.commit.clone() };
        let began = self.late_set(id, late, |i| {
            let (check, back) = (i.check.take(), i.check_back);
            let by = i.checks.last().map(|c| c.by.clone()).unwrap_or_default();
            crate::desk::hub::turn::heard::begin_finishing(i, by, now);
            (i.check, i.check_back, i.mocks_only) = (check, back, false);
            i.tree = tree;
            if let Some(r) = i.remote.as_mut() {
                (r.said_branch, r.said_commit, r.wait, r.fails, r.tried_at) = (late.branch.clone(), late.commit.clone(), String::new(), 0, 0);
            }
            i.late = Some(Late { commit: commit.clone(), branch: late.branch.clone(), round: commit, from, ..Default::default() });
        });
        if began {
            eprintln!("cue: desk: #{id}: its session's last change after it landed lands now");
            // How it lands, as at any DONE.
            self.write(|st| crate::desk::hub::answer::save_on(st, id, now));
            self.desk_done(Effects { items: vec![id.to_string()], checked: vec![id.to_string()], ..Default::default() });
        }
        began
    }

    /// Item `it`'s late change `sha` in a copy of its own in `repo` (`last-<id>`), from `from` (else where it left the
    /// main line), on a branch of the item's no other folder has.
    fn late_copy(&self, it: &DeskItem, repo: &str, sha: &str, from: &str) -> Result<ItemTree, String> {
        let (_, main) = crate::desk::hub::landing::main_line::main_checkout(repo).filter(|(_, b)| !b.is_empty()).ok_or("the main checkout isn't on a branch")?;
        let onto = crate::desk::hub::answer::onto_in(it);
        let line = if onto.is_empty() { main.as_str() } else { onto.as_str() };
        let base = late_base(repo, line, sha, from).or_else(|| git("", repo, &[], &["merge-base", sha, line]).map(|b| b.trim().to_string())).filter(|b| !b.is_empty()).ok_or("it shares no history with the main line")?;
        exclude_trees(repo);
        let _ = git("", repo, &[], &["worktree", "prune"]);
        let path = format!("{repo}/{TREES}/last-{}", it.id);
        if std::path::Path::new(&path).exists() {
            take_away(repo, &path);
        }
        let mut said = String::new();
        for branch in own_branches(&it.id) {
            crate::desk::hub::landing::went_on::free_from_kept(repo, &branch);
            match git_said("", repo, &[], &["worktree", "add", "-q", "-B", &branch, &path, sha]) {
                Ok(_) => {
                    let card_tests = crate::desk::hub::lead::checks::builds_this_cue(repo);
                    return Ok(ItemTree { repo: repo.to_string(), path, branch, base, card_tests, onto, ..Default::default() });
                }
                Err(e) => said = e,
            }
        }
        Err(said)
    }

    /// Item `id`'s kept copy removed: all of it is in the copy its late change lands from.
    fn late_kept_gone(&self, id: &str) {
        if let Err(e) = self.desk_kept_remove(id) {
            eprintln!("cue: desk: #{id}'s kept copy stays: {e}");
        }
        self.write(|st| {
            if let Some(i) = st.desk.item_mut(id) {
                i.kept_copy = None;
            }
        });
    }
}
