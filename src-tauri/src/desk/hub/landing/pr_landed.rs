//! A pull-request item's work counts as landed on its Desk's own line (#1841), not only on main. A Desk set to send
//! finished work to a branch of its own has its items' pull requests opened into that branch (pr_line.rs, and
//! remote_item.rs `remote_branch_by` for a holder on another machine), and:
//!
//! - at DONE, a pull request of the item's branch already merged into that line with the very commit Cue would send
//!   (its session opened and merged it itself) is taken as its pull request: no second one is opened;
//! - a pull request of Cue's closed without merging doesn't fail the item when its work is on its line anyway: merged
//!   there by another pull request of its branch, or its commit in that line's history (here or as the remote has it).
//!   It lands then as any merged pull request does. Only work found nowhere goes back to its holder as before.

use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, Finish, ItemTree};

/// The repository a pull request's link names, as gh takes it with `--repo` ("host/owner/name"), or None.
pub(crate) fn repo_of_link(url: &str) -> Option<String> {
    let rest = url.trim().split_once("://").map(|(_, r)| r)?;
    let (repo, _) = rest.split_once("/pull/")?;
    (repo.split('/').filter(|p| !p.is_empty()).count() == 3).then(|| repo.to_string())
}

impl Hub {
    /// The link of a pull request of `branch` merged into `onto` whose head was `head` (the commit Cue would send), or
    /// None. `repo` names the repository (None: the one of folder `dir`).
    pub(crate) fn merged_pr_into(&self, dir: &str, repo: Option<&str>, branch: &str, onto: &str, head: &str) -> Option<String> {
        if branch.is_empty() || onto.is_empty() {
            return None;
        }
        let mut args = vec!["pr", "list", "--head", branch, "--base", onto, "--state", "merged", "--json", "url,headRefOid,baseRefName"];
        if let Some(r) = repo {
            args.splice(2..2, ["--repo", r]);
        }
        let said: Value = serde_json::from_str(&self.gh(dir, &args).ok()?).ok()?;
        said.as_array()?
            .iter()
            .find(|p| p["baseRefName"].as_str().is_none_or(|b| b == onto) && (head.is_empty() || p["headRefOid"].as_str().is_some_and(|h| !h.is_empty() && (h.starts_with(head) || head.starts_with(h)))))
            .and_then(|p| p["url"].as_str())
            .filter(|u| !u.is_empty())
            .map(str::to_string)
    }

    /// Item `it`'s pull request (`f`, from copy `t`) closed without merging: landed all the same when its work is on
    /// one of its lines (its Desk's branch for finished work, the line its pull request went into). True when it was
    /// taken as landed (or as in review of the pull request that merged it); false: nothing of it found there.
    pub(crate) fn pr_closed_landed(&self, it: &DeskItem, f: &Finish, t: &ItemTree) -> bool {
        let mine = crate::desk::hub::landing::unlanded::item_lines(it);
        let lines = crate::desk::hub::landing::unlanded::lines_of(mine.iter().map(String::as_str).chain([f.base.as_str()]));
        let repo = repo_of_link(&f.pr);
        // Merged by another pull request of its branch (its session's own): that one is its pull request now.
        if let Some((url, line)) = lines.iter().find_map(|l| self.merged_pr_into(&t.repo, repo.as_deref(), &t.branch, l, &f.commit).map(|u| (u, l.clone()))) {
            self.finish_fin(&it.id, |x| (x.pr, x.base) = (url, line));
            self.desk_pr_look(&it.id);
            return true;
        }
        // Its commit on a line already (as the remote has it, read now): landed there.
        let Some(line) = (!t.repo.is_empty() && !f.commit.is_empty()).then(|| lines.iter().find(|l| self.has_on_line(&t.repo, l, &f.commit)).cloned()).flatten() else { return false };
        let f = Finish { base: line.clone(), ..f.clone() };
        self.finish_fin(&it.id, |x| x.base = line);
        let v = json!({ "state": "MERGED", "mergeCommit": { "oid": f.commit } });
        if f.queue.is_empty() {
            self.pr_merged(&it.id, &f, t, &v);
        } else {
            self.queue_merged(it, &f, &v);
        }
        true
    }

    /// Whether `line` of `repo` holds commit `sha`: the branch here, or as its remote has it (fetched now).
    fn has_on_line(&self, repo: &str, line: &str, sha: &str) -> bool {
        let has = |of: &str| matches!(crate::safe_git::run("", repo, &[], &["merge-base", "--is-ancestor", sha, of]), Ok((_, 0)));
        if has(&format!("refs/heads/{line}")) {
            return true;
        }
        let Some(remote) = crate::desk::hub::landing::remote_item::remote_of("", repo, line) else { return false };
        self.fetch_line(repo, line);
        has(&format!("refs/remotes/{remote}/{line}"))
    }
}

#[cfg(test)]
mod tests {
    use super::repo_of_link;

    #[test]
    fn a_pull_requests_link_names_its_repository() {
        assert_eq!(repo_of_link("https://example.test/acme/widgets/pull/7").as_deref(), Some("example.test/acme/widgets"));
        assert_eq!(repo_of_link("https://example.test/o/r/pull/12/files").as_deref(), Some("example.test/o/r"));
        assert_eq!(repo_of_link("https://example.test/widgets/pull/7"), None, "no owner");
        assert_eq!(repo_of_link(""), None);
    }
}
