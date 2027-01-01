//! Items on another machine in a Desk that lands by pull request (#1542, step 5 of work/github-merge-queue-plan.md):
//! "A pull request" or "GitHub's merge queue". The holder there works on `desk/<id>` made from the remote's main,
//! fetched there (nothing is sent to it from here). At its DONE, after the steps every remote item takes
//! (remote_item.rs: the machine answers, its branch is there with everything committed, its own commits word-checked
//! there), Cue:
//!
//! 1. checks what its pull request will say (its branch's name, title and text) for words that must not go public;
//! 2. pushes the branch from that machine to the remote it was made from (only ever `desk/<id>`, never main);
//! 3. opens its pull request from here by the repository's name, read from that remote's address there, so no copy
//!    of the project is needed on this Mac; or finds the one open for that branch already (a fix pushed after a
//!    failed check or a clash);
//! 4. puts the item in review, as any pull-request item (pr.rs): through the merge queue it joins the queue
//!    (pr_queue.rs). Nothing is fetched, put in a copy or landed here.
//!
//! A failed check, a clash or the queue taking it out goes back to the session on the machine; its next DONE pushes the
//! fix to the same pull request. Merged, it's done; with no folder of the project here, at once.

use crate::desk::hub::landing::git::{because, git, git_said};
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::landing::remote_item::NOT_ANSWERING;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, RemoteWork};

/// The repository the remote address `url` names, as gh takes it with `--repo`: "host/owner/name". None for a
/// folder or any address that doesn't name an owner and a repository on a host.
pub(crate) fn repo_name(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/');
    let rest = match u.split_once("://") {
        Some((_, r)) => r.to_string(),
        // user@host:owner/name
        None => {
            let (host, path) = u.split_once(':')?;
            if host.contains('/') || host.is_empty() {
                return None;
            }
            format!("{host}/{path}")
        }
    };
    let rest = rest.split_once('@').filter(|(user, _)| !user.contains('/')).map_or(rest.as_str(), |(_, r)| r);
    // A host first: "file:///path" names none.
    let (host, path) = rest.split_once('/')?;
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let [owner, name] = parts.as_slice() else { return None };
    let host = host.split(':').next().unwrap_or_default();
    let name = name.strip_suffix(".git").unwrap_or(name);
    if host.is_empty() || name.is_empty() {
        return None;
    }
    Some(format!("{host}/{owner}/{name}"))
}

impl Hub {
    /// Item `it`'s DONE on another machine (`r`, word-checked there; `there`: its remote on that machine), in a Desk
    /// that lands by pull request: its branch pushed from there and its pull request opened from here, in review then.
    /// Or waiting (a push or gh failing, tried again each minute), or stopped saying why.
    pub(super) fn remote_pr(&self, it: &DeskItem, r: &RemoteWork, there: &str) {
        let (m, dir, branch, id) = (r.machine.as_str(), r.folder.as_str(), r.branch.as_str(), it.id.as_str());
        let shown = if m.is_empty() { "this Mac".to_string() } else { crate::machines::display_name(m) };
        let Some(sha) = git(m, dir, &[], &["rev-parse", &format!("refs/heads/{branch}")]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else {
            return self.remote_wait(id, NOT_ANSWERING);
        };
        // Into its Desk's line as its answer at DONE says, not the one kept from its start (#1887).
        let onto = pr_line_of(it, r);
        if onto != r.onto {
            self.remote_set(id, |x| x.onto = onto.clone());
        }
        // Only ever an item's own branch.
        if !branch.starts_with("desk/") || branch == onto {
            return self.finish_ask(id, "remote", &format!("Its branch is {branch}, not one of the Desk's own, so nothing was pushed"), "");
        }
        let title = format!("{} (#{id})", it.title);
        let body = crate::desk::hub::landing::pr::pr_body(it);
        let project = self.read(|st| it.in_repo.as_ref().map_or_else(|| st.desk.project_of(&it.project).to_string(), |x| x.project.clone()));
        if let Err(e) = crate::desk::hub::landing::pr_checks::pr_text_allowed(&project, branch, &title, &body) {
            return self.finish_ask(id, "remote", &e, "");
        }
        // Its repository by name, from the address its remote has there (as written, not as git rewrites it).
        let url = git(m, dir, &[], &["config", &format!("remote.{there}.url")]).map(|s| s.trim().to_string()).unwrap_or_default();
        let Some(name) = repo_name(&url) else {
            return self.finish_ask(id, "remote", &format!("Cue can't tell which repository {there} on {shown} is, so it can't open a pull request for it"), "");
        };
        let env = [("GIT_TERMINAL_PROMPT", "0"), ("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")];
        // gh runs in the project's folder here when there is one, else in none: the repository is named.
        let here = it.in_repo.as_ref().map(|x| x.repo.clone()).or_else(|| self.desk_folder(&it.project)).and_then(|l| main_checkout(&l)).map(|(f, _)| f).unwrap_or_default();
        // Its work on its line already (a pull request of its branch merged by hand while it was at work, #1887):
        // landed there, nothing pushed and no second pull request.
        if let Some(tip) = landed_there((m, dir), there, (&onto, &r.onto), &sha) {
            let merged = self.merged_pr_into(&here, Some(&name), branch, &onto, "");
            return self.remote_landed(it, (&here, &onto), (&sha, &tip), merged);
        }
        if let Err(e) = git_said(m, dir, &env, &["push", "-q", there, &format!("+refs/heads/{branch}:refs/heads/{branch}")]) {
            return self.remote_stuck(id, &because(format!("Its branch couldn't be pushed from {shown} to {there}"), &e));
        }
        let url = match self.remote_pr_open(&here, &name, (branch, &sha), &onto, &title, &body) {
            Ok(u) => u,
            Err(e) => return self.remote_stuck(id, &e),
        };
        let now = now_ms();
        self.remote_set(id, |x| (x.wait, x.fails, x.sha, x.pushed_at) = (String::new(), 0, sha.clone(), now));
        self.finish_set(id, |i| {
            i.updated = crate::desk::hub::core::desk::secs(now);
            if let Some(f) = i.finish.as_mut() {
                (f.step, f.at, f.pr, f.base, f.commit, f.repo, f.wait, f.wait_from, f.question, f.you, f.told, f.updated, f.auto_off) = ("review".into(), now, url, onto, sha, here, String::new(), 0, String::new(), false, false, String::new(), false);
            }
        });
        self.write(|st| {
            st.desk.run.pr_looked.insert(id.to_string(), now);
            st.desk.run.pr_misses.remove(id);
        });
        if self.remote_by_queue(it) {
            self.queue_opened(id);
        } else if self.lands_auto(it, "") {
            self.auto_opened(id);
        }
    }

    /// The pull request of `branch` onto `onto` in repository `name`, opened now with `title` and `body`, or the one
    /// open for that branch already: its link. gh run in `here` ("" for no folder of the project).
    fn remote_pr_open(&self, here: &str, name: &str, (branch, sha): (&str, &str), onto: &str, title: &str, body: &str) -> Result<String, String> {
        let open = self.gh(here, &["pr", "list", "--repo", name, "--head", branch, "--state", "open", "--json", "url"]).map_err(|e| because("Cue couldn't look for its pull request".into(), &e))?;
        let found = serde_json::from_str::<Value>(&open).ok().and_then(|v| v.pointer("/0/url").and_then(Value::as_str).map(str::to_string)).filter(|u| !u.is_empty());
        // Merged into its line already with this very commit (its session's own pull request, #1841): that one.
        if let Some(url) = found.or_else(|| self.merged_pr_into(here, Some(name), branch, onto, sha)) {
            return Ok(url);
        }
        let out = self.gh(here, &["pr", "create", "--repo", name, "--head", branch, "--base", onto, "--title", title, "--body", body]).map_err(|e| because("The pull request couldn't be opened".into(), &e))?;
        crate::desk::hub::landing::pr::link_in(&out).ok_or_else(|| "GitHub opened no pull request that Cue could see".to_string())
    }

    /// Whether item `it` (on another machine) lands through GitHub's merge queue, as its answer at DONE says.
    fn remote_by_queue(&self, it: &DeskItem) -> bool {
        self.remote_lands(&it.project, it.in_repo.as_ref(), Some(&it.id)).is_some_and(|(_, l)| l.how == "merge_queue")
    }

    /// Item `it`'s work (`sha`) found on line `onto` (at `tip`, as the remote has it) before anything was pushed: done as
    /// a merged pull request is (pr_queue.rs `queue_merged`), with `merged`'s link when a pull request of its branch
    /// was merged there. `here`: the project's folder on this Mac ("" for none).
    fn remote_landed(&self, it: &DeskItem, (here, onto): (&str, &str), (sha, tip): (&str, &str), merged: Option<String>) {
        let (id, now) = (it.id.as_str(), now_ms());
        eprintln!("cue: desk: #{id}'s work is on {onto} already: no pull request opened");
        self.remote_set(id, |x| (x.wait, x.fails, x.sha) = (String::new(), 0, sha.to_string()));
        let (pr, base, commit, repo) = (merged.unwrap_or_default(), onto.to_string(), sha.to_string(), here.to_string());
        self.finish_set(id, |i| {
            i.updated = crate::desk::hub::core::desk::secs(now);
            if let Some(f) = i.finish.as_mut() {
                (f.step, f.at, f.pr, f.base, f.commit, f.repo, f.wait, f.wait_from, f.question) = ("review".into(), now, pr, base, commit, repo, String::new(), 0, String::new());
            }
        });
        let Some((it, f)) = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone().map(|f| (i.clone(), f)))) else { return };
        self.queue_merged(&it, &f, &json!({ "state": "MERGED", "mergeCommit": { "oid": tip } }));
    }
}

/// The line item `it`'s pull request goes into (#1887): its Desk's branch for finished work, as its answer at DONE says
/// (with none, as its Desk is set now); else the line its holder started from (`r.onto`). An item started before its
/// Desk sent pull requests to a branch of its own (#1841) kept `main` there, and its pull request went into main.
pub(crate) fn pr_line_of(it: &DeskItem, r: &RemoteWork) -> String {
    let line = crate::desk::hub::answer::onto_in(it);
    if line.is_empty() {
        r.onto.clone()
    } else {
        line
    }
}

/// Whether commit `sha` in folder `dir` on `machine` is on line `onto` as its remote `there` has it (fetched there
/// now): in its history, or merging it changes nothing (squashed or merged by hand). Measured from where it meets
/// `from` too (the line it started from) when that's another: only its own commits count. The line's tip, or None.
pub(crate) fn landed_there((machine, dir): (&str, &str), there: &str, (onto, from): (&str, &str), sha: &str) -> Option<String> {
    let theirs = format!("refs/remotes/{there}/{onto}");
    let env = [("GIT_TERMINAL_PROMPT", "0"), ("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")];
    git_said(machine, dir, &env, &["fetch", "-q", "--no-tags", there, &format!("+refs/heads/{onto}:{theirs}")]).ok()?;
    let rev = |what: &str| git(machine, dir, &[], &["rev-parse", "-q", "--verify", what]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let tip = rev(&format!("{theirs}^{{commit}}"))?;
    if matches!(crate::safe_git::run(machine, dir, &[], &["merge-base", "--is-ancestor", sha, &tip]), Ok((_, 0))) {
        return Some(tip);
    }
    let tree = rev(&format!("{tip}^{{tree}}"))?;
    let filters = crate::safe_git::no_repo_filters(machine, dir);
    let same = |extra: &[&str]| {
        let args: Vec<&str> = ["merge-tree", "--write-tree"].into_iter().chain(extra.iter().copied()).chain([tip.as_str(), sha]).collect();
        matches!(crate::safe_git::run(machine, dir, &filters, &args), Ok((out, 0)) if out.lines().next().map(str::trim) == Some(tree.as_str()))
    };
    if same(&[]) {
        return Some(tip);
    }
    let start = (!from.is_empty() && from != onto).then(|| rev(&format!("refs/remotes/{there}/{from}^{{commit}}"))).flatten();
    let meet = start.and_then(|s| git(machine, dir, &[], &["merge-base", sha, &s]).map(|m| m.trim().to_string()).filter(|m| !m.is_empty()));
    meet.filter(|m| same(&["--merge-base", m])).map(|_| tip)
}

#[cfg(test)]
mod tests {
    use super::repo_name;

    #[test]
    fn a_remotes_address_names_its_repository() {
        let want = Some("example.test/acme/widgets".to_string());
        assert_eq!(repo_name("https://example.test/acme/widgets.git"), want);
        assert_eq!(repo_name("https://example.test/acme/widgets/"), want);
        assert_eq!(repo_name("https://someone@example.test/acme/widgets"), want);
        assert_eq!(repo_name("git@example.test:acme/widgets.git"), want);
        assert_eq!(repo_name("ssh://git@example.test:22/acme/widgets.git"), want);
        assert_eq!(repo_name("/srv/git/widgets.git"), None, "a folder");
        assert_eq!(repo_name("file:///srv/git/widgets.git"), None);
        assert_eq!(repo_name("https://example.test/widgets"), None, "no owner");
        assert_eq!(repo_name(""), None);
    }
}
