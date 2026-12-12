//! An item on main that needs no install of the app (#1646): its work changed only what the app never runs (tests,
//! documents), or only the window's files, served in place of those built into Cue and the window reloaded. Each says
//! so in its Desk's Activity, as an install does ("Cue updated to …"): otherwise Cue in Applications keeps its earlier
//! build with nothing said, and a landing looks as if its install never ran.

use crate::desk::hub::landing::finish::WINDOW_BROKEN;
use crate::desk::hub::landing::install::installing;
use crate::desk::hub::prelude::*;

/// How an item's commit got into the running Cue without an install.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Served {
    /// Only the window's files changed: they're served from its commit and the window reloaded.
    Reloaded,
    /// Nothing the app shows changed since the running build.
    Nothing,
}

/// The Activity line for item `id` at `head` that went in without an install, `how`: (what, why).
pub(crate) fn served_words(id: &str, head: &str, how: Served) -> (String, String) {
    let at: String = head.chars().take(7).collect();
    match how {
        Served::Reloaded => (format!("Cue's window updated to {at} with #{id}, no install"), "only the window's files changed, so the window reloaded in place; the app itself keeps its earlier build".into()),
        Served::Nothing => (format!("#{id} needs no install"), "nothing the app runs changed since the build that's running".into()),
    }
}

/// The Activity line for item `id` whose own work changed only tests or documents.
pub(crate) fn runs_nothing_words(id: &str) -> (String, String) {
    (format!("#{id} needs no install"), "it changed only tests or documents, which the app doesn't run".into())
}

impl Hub {
    /// Item `id` on main at `top` (`head`), its work changing nothing the app runs, or only the window's files (`cue`:
    /// this Cue's source): to check with no install, said in its Desk's Activity, or back to its holder when its window
    /// doesn't load. True when so.
    pub(crate) fn finish_in_place(&self, id: &str, top: &str, head: &str, cue: bool) -> bool {
        // Its own work changed nothing the app runs (mocks, notes, plans, tests): to check now, no install, whatever
        // else on the main line waits for one (#408).
        if cue && (self.runs_nothing(id, top) || self.landed_only_documents(id, top)) {
            self.finish_set(id, |i| {
                if let Some(f) = i.finish.as_mut() {
                    (f.repo, f.commit, f.mocks) = (top.to_string(), head.to_string(), true);
                }
                // Kept past a reopen, so its next DONE isn't held for something new on main (#549).
                i.mocks_only = true;
            });
            self.no_install_said(id, runs_nothing_words(id));
            self.finish_checked(id);
            return true;
        }
        // Only the window's files changed since the running Cue's build: they're served in place, no install.
        let in_place = if cue { self.ui_in_place(top, head) } else { Ok(None) };
        if matches!(in_place, Ok(None)) {
            return false;
        }
        self.finish_set(id, |i| {
            if let Some(f) = i.finish.as_mut() {
                (f.repo, f.commit) = (top.to_string(), head.to_string());
            }
        });
        match in_place {
            // Its window doesn't load: back to its holder with what's wrong, as a failed install is.
            Err(said) => {
                if let Some(it) = self.read(|st| st.desk.item(id).cloned()) {
                    self.finish_failed(&it, WINDOW_BROKEN, "failed", &said);
                }
            }
            Ok(how) => {
                if let Some(how) = how {
                    self.no_install_said(id, served_words(id, head, how));
                }
                self.finish_checked(id);
            }
        }
        true
    }

    /// One line in item `id`'s Desk Activity, as Cue's own (an install's way): `(text, why)`.
    fn no_install_said(&self, id: &str, (text, why): (String, String)) {
        let now = now_ms();
        let fx = self.write(|st| {
            let mut fx = crate::desk::hub::core::desk::Effects::default();
            let Some(project) = st.desk.item(id).map(|i| i.project.clone()) else { return fx };
            crate::desk::hub::turn::route::decide(st, &project, Some(id.to_string()), "Cue", "", &text, &why, now, &mut fx);
            if let Some(d) = st.desk.decisions.last_mut() {
                (d.act, d.undo) = ("install".into(), "none".into());
            }
            fx
        });
        if !fx.decisions.is_empty() {
            self.desk_done(fx);
        }
    }

    /// Whether `head` of `repo` is in the running Cue without an install, and how: what changed since the commit it
    /// was built from is only the window's files (then served from `head`, and the window told to reload: "ui-reload")
    /// or nothing it shows. None: it needs an install. Not while an install is under way or queued: the main line then
    /// has more than the window's files, or it soon will be in the app anyway. Err: the window at `head` doesn't pass
    /// its check (live_ui::check), what's wrong said; nothing is served.
    fn ui_in_place(&self, repo: &str, head: &str) -> Result<Option<Served>, String> {
        let Some(running) = crate::install::live_ui::running() else { return Ok(None) };
        let busy = self.read(|st| st.desk.items.iter().any(|i| i.state == "finishing" && i.finish.as_ref().is_some_and(|f| !f.steps_wait && (f.step == "queued" || installing(&f.step)))));
        if busy {
            return Ok(None);
        }
        // A failed full run holds installs on the last commit that passed: its window's files aren't served either; it
        // waits for the install like any change to the app (#1158).
        if crate::desk::hub::landing::full_run::held(repo, now_ms()) {
            return Ok(None);
        }
        let served = crate::install::live_ui::current().filter(|c| c.base == running).map(|c| c.commit);
        match crate::install::live_ui::plan(repo, &running, served.as_deref(), head) {
            crate::install::live_ui::Plan::Install => Ok(None),
            crate::install::live_ui::Plan::Nothing => Ok(Some(Served::Nothing)),
            crate::install::live_ui::Plan::Reload => {
                crate::install::live_ui::check(repo, head)?;
                match crate::install::live_ui::take(repo, head, &running) {
                    Ok(()) => {
                        self.ports.window.tell("ui-reload", serde_json::json!({ "commit": head }));
                        Ok(Some(Served::Reloaded))
                    }
                    Err(e) => {
                        eprintln!("cue: desk: the window's files of {head} couldn't be served, installing instead: {e}");
                        Ok(None)
                    }
                }
            }
        }
    }
}
