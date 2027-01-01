//! Landing through GitHub's merge queue (#1541, step 4 of work/github-merge-queue-plan.md): a Desk's "How does it get
//! onto main?" set to "GitHub's merge queue" (desk/lands.rs `how` = "merge_queue"). An item lands as by pull request
//! (pr.rs: its line fetched from the remote, its work squashed onto it, checked for private words, its branch pushed and
//! a pull request opened), with these differences, for any Desk and any GitHub repository:
//!
//! - Its pull request joins the queue as it opens (`gh pr merge --auto`: GitHub puts it in the queue once its own checks
//!   pass; the queue sets how it merges). One that couldn't join says why on its row and is tried again at each look.
//! - Its row says where it is on GitHub: testing, in the queue and its place there, or not in the queue and why
//!   (`Finish::queue`, read with `gh api graphql` once a minute with the pull request).
//! - Its copy is let go once its pull request is open (`queue_let_go`): a queue can take an hour, and a copy held for it
//!   would keep other items waiting for one. Its branch here is moved to the commit it sent; sent back (a failed check,
//!   a clash, taken out of the queue), it gets a copy again cut from that branch (tree_files.rs `prepare`, #448).
//! - The landing line doesn't run the Desk's check on it (land_check.rs): GitHub tests it before it merges. The check at
//!   DONE (code_first.rs) and the private-words check still run here.
//! - Merged, it's done at once (`queue_merged`): to check, with no step after landing and no install on this Mac, never
//!   waiting for this Mac's main folder. That folder is brought up to the merge when it can be: if not at once, tried
//!   again each minute, and the Desk's lead told at the fifth try what's in the way (catch_up.rs, #1581).
//! - Taken out of the queue (its tests on top of main failed there, or someone took it out): back to its holder, as a
//!   failed check is (pr_checks.rs); its next DONE pushes the fix to the same pull request, which joins again.
//!
//! An item on a branch in the project's own folder ("A branch") keeps that folder while its pull request is open, as by
//! pull request; only an own copy is let go.

use crate::desk::hub::landing::git::{because, git};
use crate::desk::hub::landing::main_line::same_dir;
use crate::desk::hub::landing::tree_files::{remove, snapshot};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish, ItemTree};

/// What GitHub is asked of a pull request in the merge queue: whether it's in it and its place, and whether it waits
/// to join once its checks pass (auto-merge on).
const QUEUE_QUERY: &str = "query($url: URI!) { resource(url: $url) { ... on PullRequest { isInMergeQueue mergeQueueEntry { position } autoMergeRequest { enabledAt } } } }";

/// What an item sent back says when the queue took its pull request out.
pub(crate) const QUEUE_DROPPED: &str = "GitHub's merge queue took its pull request out";

/// Where a pull request is, as GitHub's answer to `QUEUE_QUERY` says.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Place {
    /// In the merge queue, at this place (1 merges next; 0 when GitHub doesn't say).
    Queued(u64),
    /// Not in it yet: it joins once its checks pass.
    Testing,
    /// Neither.
    Out,
}

/// The place in GitHub's answer `v`; None when it doesn't describe a pull request.
pub(crate) fn place_of(v: &Value) -> Option<Place> {
    let pr = v.pointer("/data/resource").filter(|p| p.is_object())?;
    if pr["isInMergeQueue"].as_bool() == Some(true) || pr["mergeQueueEntry"].is_object() {
        return Some(Place::Queued(pr.pointer("/mergeQueueEntry/position").and_then(Value::as_u64).unwrap_or(0)));
    }
    Some(if pr["autoMergeRequest"].is_object() { Place::Testing } else { Place::Out })
}

/// Its place in the queue in a few words ("next to merge", "3rd in line"); "" when unknown.
pub(crate) fn place_words(n: u64) -> String {
    let th = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    match n {
        0 => String::new(),
        1 => "next to merge".into(),
        n => format!("{n}{th} in line"),
    }
}

impl Hub {
    /// Item `id`'s pull request open, in review: it joins GitHub's merge queue, and its copy is let go.
    pub(crate) fn queue_opened(&self, id: &str) {
        let Some(f) = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone())) else { return };
        self.queue_join(id, &f.repo, &f.pr);
        self.queue_let_go(id);
    }

    /// Item `id`'s pull request `pr` (in `repo`) put in GitHub's merge queue: testing then (it joins once its checks
    /// pass), or out, saying why in gh's words.
    fn queue_join(&self, id: &str, repo: &str, pr: &str) {
        let (queue, wait) = match self.gh(repo, &["pr", "merge", pr, "--auto"]) {
            Ok(_) => ("testing", String::new()),
            Err(e) => ("out", because("Cue couldn't put it in GitHub's merge queue (it tries again each minute)".into(), &e)),
        };
        self.finish_fin(id, |f| (f.queue, f.wait) = (queue.into(), wait));
    }

    /// Item `id`'s own copy let go while its pull request is on GitHub: its folder removed, its branch kept and moved to
    /// the commit it sent, so a copy made again if it comes back starts from what GitHub has. Kept (and tried again at
    /// the next look) while its session is at work in it or its files went on past what was sent. Whether it went.
    fn queue_let_go(&self, id: &str) -> bool {
        let held = self.read(|st| st.desk.item(id).and_then(|i| Some((i.tree.clone()?, i.finish.as_ref()?.commit.clone()))));
        let Some((t, sent)) = held else { return true };
        if t.in_place || t.keep || t.path.is_empty() || same_dir(&t.path, &t.repo) || t.landed_work.is_empty() {
            return false;
        }
        if self.desk_copy_in_use(id) || snapshot(&t.path).as_deref() != Some(t.landed_work.as_str()) {
            return false;
        }
        // `keep`: the folder goes, its branch stays.
        remove(&ItemTree { keep: true, ..t.clone() });
        if !sent.is_empty() {
            let _ = git("", &t.repo, &[], &["update-ref", "-m", "desk: sent to GitHub's merge queue", &format!("refs/heads/{}", t.branch), &sent]);
        }
        // Saved now: a restart must not bring back a copy that's gone.
        self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id)?;
                i.tree = None;
                Some(i.clone())
            });
            it.inspect(crate::db::desk_put_item);
        });
        let _ = self.desk_trees_free(&t.repo);
        true
    }

    /// Item `it`, in review (`f`), its pull request open with nothing wrong on it: its row says where it is on GitHub. Not
    /// in the queue when it had joined: taken out, back to its holder. Never joined: tried again.
    pub(crate) fn queue_look(&self, it: &DeskItem, f: &Finish) {
        if it.tree.is_some() {
            self.queue_let_go(&it.id);
        }
        let url = format!("url={}", f.pr);
        let query = format!("query={QUEUE_QUERY}");
        let read = self.gh(&f.repo, &["api", "graphql", "-f", &query, "-f", &url]);
        // Not read: as it was; the next look tries again.
        let Some(place) = read.ok().and_then(|o| serde_json::from_str::<Value>(&o).ok()).and_then(|v| place_of(&v)) else { return };
        match place {
            Place::Queued(n) => self.queue_says(&it.id, "queued", place_words(n)),
            Place::Testing => self.queue_says(&it.id, "testing", String::new()),
            Place::Out if f.queue == "out" => self.queue_join(&it.id, &f.repo, &f.pr),
            Place::Out => {
                self.write(|st| st.desk.run.pr_looked.remove(&it.id));
                let base = if f.base.is_empty() { crate::desk::hub::landing::main_line::main_ref(&f.repo).unwrap_or_default() } else { f.base.clone() };
                let q = format!(
                    "{QUEUE_DROPPED} ({}): its tests on top of {base} failed there, or someone took it out. See why on GitHub, fix it in its copy and say DONE again; its pull request stays open, gets the fix and joins the queue again",
                    f.pr
                );
                self.finish_back(it, &q, "check_failed", "", true);
            }
        }
    }

    /// Item `id`'s place on GitHub (`queue`, its words `wait`), saved only when it changed.
    fn queue_says(&self, id: &str, queue: &str, wait: String) {
        let same = self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).is_some_and(|f| f.queue == queue && f.wait == wait));
        if !same {
            self.finish_fin(id, |f| (f.queue, f.wait) = (queue.into(), wait));
        }
    }

    /// Item `it`'s pull request merged by the queue (`v`, gh's view of it): done now. Its copy, if it still has one, goes
    /// (kept aside when its session went on in it, as any landing's); else its branch here, once it holds only what was
    /// sent. No step after landing and no install run here, and this Mac's main folder is never waited on: it's
    /// brought up to the merge when it can be. Then to check.
    pub(crate) fn queue_merged(&self, it: &DeskItem, f: &Finish, v: &Value) {
        let id = it.id.as_str();
        // Its session mid-turn in a copy still held (#1369): finished once that turn ends, its copy never taken mid-edit.
        if it.tree.as_ref().is_some_and(|t| !t.path.is_empty()) && self.desk_copy_in_use(id) {
            return self.pr_wait(id, crate::desk::hub::landing::trees::AT_WORK);
        }
        let oid = v.pointer("/mergeCommit/oid").and_then(Value::as_str).unwrap_or("").to_string();
        let base = if f.base.is_empty() { crate::desk::hub::landing::main_line::main_ref(&f.repo).unwrap_or_default() } else { f.base.clone() };
        // No folder of the project here (an item on another machine, #1542): nothing here to bring up. Not brought
        // up now: tried again each minute, its lead told if it still can't be (catch_up.rs, #1581).
        if !f.repo.is_empty() {
            self.queue_bring_up(id, &f.repo, &base, &oid);
        }
        self.write(|st| st.desk.run.pr_looked.remove(id));
        match it.tree.clone() {
            Some(t) => {
                let kept = self.landed_copy_gone(id, &t);
                self.write(|st| {
                    if let Some(i) = st.desk.item_mut(id) {
                        i.tree = None;
                        if kept.is_some() {
                            i.kept_copy = kept;
                        }
                    }
                });
                let _ = self.desk_trees_free(&t.repo);
            }
            None if !f.repo.is_empty() && it.remote.is_none() => queue_branch_gone(&f.repo, id, &f.commit),
            None => {}
        }
        let short = (!f.repo.is_empty()).then(|| git("", &f.repo, &[], &["rev-parse", "--short", &oid])).flatten().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| oid.chars().take(7).collect());
        if !short.is_empty() {
            self.save_made(id, &[(f.repo.clone(), short)]);
        }
        self.finish_fin(id, |f| {
            (f.queue, f.wait) = ("merged".into(), String::new());
            if !oid.is_empty() {
                f.commit = oid.clone();
            }
        });
        self.finish_to_check(id);
    }
}

/// Item `id`'s branch here (its copy let go while it was in the queue) removed once its pull request merged: only while
/// it's at `sent`, what was sent, and no folder has it open.
fn queue_branch_gone(repo: &str, id: &str, sent: &str) {
    let branch = format!("desk/{id}");
    let at = git("", repo, &[], &["rev-parse", "-q", "--verify", &format!("refs/heads/{branch}")]).map(|s| s.trim().to_string()).unwrap_or_default();
    if !sent.is_empty() && at == sent && crate::desk::hub::landing::item_branch::open_in(repo, &branch).is_none() {
        let _ = git("", repo, &[], &["branch", "-q", "-D", &branch]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn githubs_answer_says_where_a_pull_request_is() {
        let pr = |p: Value| json!({ "data": { "resource": p } });
        assert_eq!(place_of(&pr(json!({ "isInMergeQueue": true, "mergeQueueEntry": { "position": 2 }, "autoMergeRequest": null }))), Some(Place::Queued(2)));
        assert_eq!(place_of(&pr(json!({ "isInMergeQueue": false, "mergeQueueEntry": null, "autoMergeRequest": { "enabledAt": "x" } }))), Some(Place::Testing));
        assert_eq!(place_of(&pr(json!({ "isInMergeQueue": false, "mergeQueueEntry": null, "autoMergeRequest": null }))), Some(Place::Out));
        assert_eq!(place_of(&json!({ "data": { "resource": null } })), None, "not a pull request");
        assert_eq!(place_of(&json!({ "errors": [] })), None);
    }

    #[test]
    fn a_place_in_line_reads_as_words() {
        assert_eq!((place_words(0), place_words(1), place_words(2), place_words(3), place_words(4)), (String::new(), "next to merge".into(), "2nd in line".into(), "3rd in line".into(), "4th in line".into()));
        assert_eq!((place_words(11), place_words(12), place_words(21), place_words(22)), ("11th in line".into(), "12th in line".into(), "21st in line".into(), "22nd in line".into()));
    }
}
