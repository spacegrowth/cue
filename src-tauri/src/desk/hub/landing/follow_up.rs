//! A follow-up fix on an item that's to check (#1160): #1158's rule, an item is to check only once the app has its
//! commit, holds for every commit it lands, not just its first. Its newest landed commit decides: one on the main line
//! after the commit it was checked at, not in the running app, sends it back to waiting for the install, and the
//! install brings it to check again (install.rs `finish_tick_installs`, finish.rs `finish_checked`).

use std::collections::HashMap;
use std::sync::Mutex;

use crate::desk::hub::landing::finish::INSTALL_EVERY_MS;
use crate::desk::hub::landing::git::git;
use crate::desk::hub::prelude::*;

/// Each main line's tip the last scan saw, by repository: nothing landed since, nothing to look at.
static SEEN: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// How far back on a main line a follow-up of an item to check is looked for.
const LOOK_BACK: &str = "400";

/// Whether `subject` is one of item `id`'s own commits as Cue lands them: "<title> (#id)", or "(#id): the rest of its
/// work". An item merely named ("builds on #1158") isn't.
pub(crate) fn lands_for(subject: &str, id: &str) -> bool {
    [format!("(#{id})"), format!("(#{id},")].iter().any(|m| subject.contains(m.as_str()))
}

/// The newest of `log`'s commits ("<sha>\t<subject>" lines, newest first) that item `id` landed.
pub(crate) fn newest_for<'a>(log: &'a str, id: &str) -> Option<&'a str> {
    log.lines().filter_map(|l| l.split_once('\t')).find(|(_, s)| lands_for(s, id)).map(|(sha, _)| sha.trim())
}

impl Hub {
    /// Items to check whose newest landed commit came after the one they were checked at and isn't in the running app
    /// (`app_lacks`): back under Waiting to install, at that commit; to check again once an install has it. Looked at
    /// only when a main line moved. Run by Cue's tick before its finishing items are.
    pub(crate) fn follow_ups_tick(&self) {
        let items: Vec<(String, String, String)> = self.read(|st| {
            let on = |i: &&crate::desk::DeskItem| i.state == "to_check" && i.finish.as_ref().is_some_and(|f| !f.repo.is_empty() && !f.mocks) && !i.mocks_only;
            st.desk.items.iter().filter(on).filter_map(|i| i.finish.as_ref().map(|f| (i.id.clone(), f.repo.clone(), f.commit.clone()))).collect()
        });
        let mut repos: Vec<String> = items.iter().map(|(_, r, _)| r.clone()).collect();
        repos.sort();
        repos.dedup();
        for repo in repos {
            if !crate::desk::hub::lead::checks::builds_this_cue(&repo) {
                continue;
            }
            let Some(main) = crate::desk::hub::landing::main_line::main_ref(&repo) else { continue };
            let Some(tip) = git("", &repo, &[], &["rev-parse", "--verify", "-q", &main]).map(|s| s.trim().to_string()) else { continue };
            let moved = {
                let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
                let seen = seen.get_or_insert_with(HashMap::new);
                seen.insert(repo.clone(), tip.clone()).as_deref() != Some(tip.as_str())
            };
            if !moved {
                continue;
            }
            let log = git("", &repo, &[], &["log", "-n", LOOK_BACK, "--format=%H%x09%s", &tip]).unwrap_or_default();
            for (id, _, at) in items.iter().filter(|(_, r, _)| *r == repo) {
                let Some(newest) = newest_for(&log, id) else { continue };
                // Its newest is the one it was checked at, or in it already.
                if newest == at || (!at.is_empty() && crate::install::self_install::is_ancestor(&repo, newest, at)) {
                    continue;
                }
                self.follow_up_landed(id, newest);
            }
        }
    }

    /// Item `id`, to check, with `commit` landed for it since: back to waiting for the install at `commit` when the
    /// running app lacks it, saying what holds that install; left to check when the app has it already.
    fn follow_up_landed(&self, id: &str, commit: &str) {
        let now = now_ms();
        let was = self.read(|st| st.desk.item(id).and_then(|i| i.finish.clone()));
        let Some(was) = was else { return };
        let held = crate::desk::hub::landing::install_pick::held_wait(&was.repo, now);
        // Moved to its newest commit first, so the rule asks about that one.
        let moved = self.desk_saving(|| {
            let it = self.write(|st| {
                let i = st.desk.item_mut(id).filter(|i| i.state == "to_check")?;
                let f = i.finish.as_mut()?;
                f.commit = commit.to_string();
                i.state = "finishing".into();
                Some(i.clone())
            });
            it.inspect(crate::db::desk_put_item)
        });
        if moved.is_none() {
            return;
        }
        if !self.app_lacks(id) {
            // The app has it already (installed, or its window's files served): to check as it was, at that commit.
            self.finish_set(id, |i| i.state = "to_check".into());
            return;
        }
        self.finish_set(id, |i| {
            i.updated = crate::desk::hub::core::desk::secs(now);
            if let Some(f) = i.finish.as_mut() {
                (f.step, f.at, f.wait, f.wait_from, f.question, f.tag, f.now) = ("queued".into(), now, held, 0, String::new(), String::new(), false);
            }
        });
        self.later(INSTALL_EVERY_MS, |h| h.desk_finish_tick());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_its_own_landed_commits_count() {
        let log = "c3\tBuilds on #1158's rule (#1160)\nc2\tThe mark shows once (#1156)\nc1\tBuild: telling turns apart (#1156)\n";
        assert_eq!(newest_for(log, "1156"), Some("c2"));
        assert_eq!(newest_for(log, "1158"), None, "named, not its own");
        assert_eq!(newest_for(log, "115"), None);
        assert!(lands_for("Header (#12, not finished)", "12"));
    }
}
