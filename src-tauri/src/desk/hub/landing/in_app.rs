//! Whether the running Cue has an item's work, and how, kept on the item as it goes to check (#2067): installed, or
//! by its window's files alone, served in place with no install (window_served.rs), or not yet, and why. The app
//! file's date says none of that: it stays as it was when only the window reloaded, and a lead that went by it told
//! you a fix wasn't on this Mac and installed it again. An item's row, its lead's line (item_lines.rs) and the lead's
//! INSTALL: main (install_shown.rs) say it from here.

use crate::desk::hub::landing::install::stopped_install;
use crate::desk::hub::prelude::*;
use crate::desk::DeskItem;
use crate::install::live_ui::{current, plan, running, Plan};

/// `Finish::in_app`: an install brought it in.
pub(crate) const INSTALLED: &str = "installed";
/// `Finish::in_app`: its window's files are served in place; no install was needed.
pub(crate) const WINDOW: &str = "window";
/// `Finish::in_app`: the running Cue doesn't have it (`Finish::app_why`).
pub(crate) const MISSING: &str = "missing";

/// Item `it`'s place in its lead's line, once it's to check: "" for one the app doesn't run.
pub(crate) fn lead_words(it: &DeskItem) -> String {
    let Some(f) = it.finish.as_ref().filter(|_| it.state == "to_check") else { return String::new() };
    match f.in_app.as_str() {
        INSTALLED => " | in the running Cue: installed".into(),
        WINDOW => " | in the running Cue: its window reloaded with it, no install needed".into(),
        MISSING => format!(" | not in the running Cue yet: {}", f.app_why),
        _ => String::new(),
    }
}

/// Whether the window the running Cue serves in place is `commit` of `repo` as far as the app goes: only the window's
/// files changed since the Cue was built, and it reloaded with them.
pub(crate) fn window_has(repo: &str, commit: &str) -> bool {
    let Some(running) = running() else { return false };
    let Some(served) = current().filter(|c| c.base == running) else { return false };
    plan(repo, &running, Some(&served.commit), commit) == Plan::Nothing
}

impl Hub {
    /// How the running Cue has item `id`'s work, going to check: (`Finish::in_app`, `Finish::app_why`). Both "" when
    /// nothing of it goes into this app. Reads git: never under the store's lock.
    pub(crate) fn in_app_now(&self, id: &str) -> (String, String) {
        let none = (String::new(), String::new());
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return none };
        let Some(f) = it.finish.as_ref().filter(|f| self.goes_in_app(&it, f)) else { return none };
        if self.app_without(f) {
            let project = crate::desk::hub::landing::other_repo::lands_project(&it).to_string();
            let why = if stopped_install(&f.step) {
                "its install failed"
            } else if f.step == "after_failed" {
                "a step after landing stopped before its install"
            } else if !self.item_updates_app(id, &project, &it.way) {
                "this Desk doesn't install Cue after landing"
            } else {
                "it waits for an install"
            };
            return (MISSING.into(), why.into());
        }
        let inst = self.installer();
        let how = if inst.has(&f.repo, &f.commit) {
            INSTALLED
        } else if running().is_some_and(|r| current().is_some_and(|c| c.base == r)) {
            WINDOW
        } else {
            // Nothing the app runs differs at its commit.
            ""
        };
        (how.into(), String::new())
    }

    /// Items to check whose work wasn't in the running Cue: those it has by now (a later install, another item's
    /// window reload) say so. Cue's tick.
    pub(crate) fn missing_in_app_tick(&self) {
        let missing: Vec<String> = self.read(|st| st.desk.items.iter().filter(|i| i.state == "to_check" && i.finish.as_ref().is_some_and(|f| f.in_app == MISSING)).map(|i| i.id.clone()).collect());
        for id in missing {
            let (how, _) = self.in_app_now(&id);
            if how == INSTALLED || how == WINDOW {
                let saved = self.desk_saving(|| {
                    let it = self.write(|st| {
                        let i = st.desk.item_mut(&id).filter(|i| i.state == "to_check")?;
                        let f = i.finish.as_mut()?;
                        (f.in_app, f.app_why) = (how, String::new());
                        Some(i.clone())
                    });
                    it.inspect(crate::db::desk_put_item)
                });
                if saved.is_some() {
                    self.changed();
                }
            }
        }
    }
}
