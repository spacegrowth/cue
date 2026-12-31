//! What an item's DONE never lands (#2037). #2036 only reported: its "done when" said nothing in the repo changes, yet
//! at its DONE each file its helpers had left uncommitted in copies of their own (throwaway tests) was committed there
//! and merged into main, as its crew's work was.
//!
//! An item whose "done when" says the repository doesn't change (no_code.rs `rules_out`) lands nothing: nothing in
//! its own copy, its holder's folder or a helper's copy is committed or merged, and it goes to check with no commit
//! (`desk_report_done`). Its own copy, with something in it, is set aside as a kept copy.
//!
//! For any other item, a helper's uncommitted files are the holder's to take in: into its own folder, or committed in
//! that helper's copy (then merged as before). A DONE with some it didn't take goes back once, naming them
//! (`helpers_asked`); at the next it lands without them. One that landed from its own copy, which never took helpers'
//! files by itself, is only told (`helpers_told`). Each file is named once (`DeskItem::helpers_left`), and the copies
//! stay as they are.

use crate::desk::hub::core::desk::Effects;
use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::main_line::main_checkout;
use crate::desk::hub::landing::own_work::rel_in;
use crate::desk::hub::landing::tree_files::{has_work, is_handoff_file, not_its_own, other_copies, remove};
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree, KeptTree};

/// A helper's copy and the files left uncommitted in it, relative to it.
type Left = (String, Vec<String>);

/// How many files of one copy a message names.
const NAMED: usize = 5;

/// `folder`'s uncommitted files, relative to it: changed or new, but not ignored ones, hand-off notes, nor the links
/// Cue puts in a copy.
fn loose_in(folder: &str) -> Vec<String> {
    // A folder with no `.git` of its own isn't a copy: git would read the checkout around it.
    if !std::path::Path::new(folder).join(".git").exists() {
        return Vec::new();
    }
    let changed = git("", folder, &[], &["diff", "--name-only", "--relative", "-z", "HEAD", "--"]).unwrap_or_default();
    let fresh = git("", folder, &[], &["ls-files", "--others", "--exclude-standard", "-z", "--"]).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for f in changed.split('\0').chain(fresh.split('\0')).filter(|f| !f.is_empty()) {
        if !is_handoff_file(f) && !matches!(f, "node_modules" | "src-tauri/target") && !out.iter().any(|o| o == f) {
            out.push(f.to_string());
        }
    }
    out
}

/// `left` for a message: "<copy> (a.rs, b.rs and 3 more); <copy> (c.rs)".
fn left_words(left: &[Left]) -> String {
    let one = |(copy, files): &Left| {
        let more = if files.len() > NAMED { format!(" and {} more", files.len() - NAMED) } else { String::new() };
        format!("{copy} ({}{more})", files.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", "))
    };
    left.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// Whether item `it` only reports: nothing of it is ever committed or landed.
pub(crate) fn only_reports(it: &DeskItem) -> bool {
    crate::desk::hub::landing::no_code::rules_out(it)
}

impl Hub {
    /// Item `id` and where its own files were changed, as `desk_change_sources`, but not its helpers' own copies: what
    /// a commit for it may take.
    pub(crate) fn desk_own_sources(&self, id: &str) -> Result<(DeskItem, String, Vec<(String, Vec<String>)>), String> {
        let (it, machine, mut sources) = self.desk_change_sources(id)?;
        let copies = self.read(|st| crate::desk::hub::core::view::helper_copies(st, &it).1);
        sources.retain(|(folder, _)| !copies.contains(folder));
        Ok((it, machine, sources))
    }

    /// Each of item `it`'s helpers' copies on this Mac with files left uncommitted in it.
    fn helpers_loose(&self, it: &DeskItem) -> Vec<Left> {
        let (machine, copies) = self.read(|st| crate::desk::hub::core::view::helper_copies(st, it));
        if !machine.is_empty() {
            return Vec::new();
        }
        copies.into_iter().map(|c| (loose_in(&c), c)).filter(|(files, _)| !files.is_empty()).map(|(files, c)| (c, files)).collect()
    }

    /// Of `helpers_loose`, the files its holder didn't take in: not one of its own changed files nor in a commit of
    /// it, and not in its folder or on the main line as the helper has it.
    fn helpers_untaken(&self, it: &DeskItem) -> Vec<Left> {
        let mut left = self.helpers_loose(it);
        if left.is_empty() {
            return left;
        }
        let top_of = |folder: &str| git("", folder, &[], &["rev-parse", "--show-toplevel"]).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        let mut taken: Vec<String> = Vec::new();
        for (folder, paths) in self.desk_own_sources(&it.id).map(|(_, _, s)| s).unwrap_or_default() {
            let Some(top) = top_of(&folder) else { continue };
            taken.extend(paths.iter().filter_map(|p| rel_in(&format!("{}/{p}", folder.trim_end_matches('/')), &top)));
        }
        for (folder, sha) in &it.commit_in {
            let said = git("", folder, &[], &["show", "-m", "--first-parent", "--name-only", "--format=", "-z", sha]).unwrap_or_default();
            taken.extend(said.split('\0').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()));
        }
        let cwd = self.read(|st| it.holder.as_ref().and_then(|h| st.sessions.get(h.to())).map(|s| s.origin.cwd.clone()));
        let own = it.tree.as_ref().map(|t| t.path.clone()).or(cwd.and_then(|c| top_of(&c)));
        for (copy, files) in &mut left {
            let main = main_checkout(copy).and_then(|(m, _)| Some((crate::desk::hub::landing::in_place::main_head(&m)?, m)));
            files.retain(|p| {
                let theirs = std::fs::read(std::path::Path::new(copy.as_str()).join(p)).ok();
                let here = own.as_ref().is_some_and(|o| theirs.is_some() && std::fs::read(std::path::Path::new(o).join(p)).ok() == theirs);
                let on_main = || main.as_ref().is_some_and(|(head, m)| matches!(crate::safe_git::run("", m, &[], &["show", &format!("{head}:{p}")]), Ok((out, 0)) if theirs.as_deref() == Some(out.as_bytes())));
                !(taken.contains(p) || here || on_main())
            });
        }
        left.retain(|(_, files)| !files.is_empty());
        left
    }

    /// `left` with only what wasn't named to item `it`'s holder before, noted as named now.
    fn helpers_new(&self, it: &DeskItem, mut left: Vec<Left>) -> Vec<Left> {
        let key = |copy: &str, p: &str| format!("{}/{p}", copy.trim_end_matches('/'));
        for (copy, files) in &mut left {
            files.retain(|p| !it.helpers_left.contains(&key(copy, p)));
        }
        left.retain(|(_, files)| !files.is_empty());
        if !left.is_empty() {
            let named: Vec<String> = left.iter().flat_map(|(copy, files)| files.iter().map(|p| key(copy, p))).collect();
            self.finish_set(&it.id, |i| i.helpers_left.extend(named));
        }
        left
    }

    /// Item `it`'s holder is told `words`; nothing is asked of it.
    fn helpers_say(&self, it: &DeskItem, words: String) {
        let Some(to) = it.holder.as_ref().map(|h| h.to().to_string()) else { return };
        self.desk_done(Effects { sends: vec![(to, words, crate::sessions::Kind::Route)], ..Default::default() });
    }

    /// Item `it`, worked on in its holder's own folder, said DONE while its helpers' copies hold uncommitted files it
    /// didn't take in: back to its holder, naming them, once. True when so. Not when you said it's done.
    pub(super) fn helpers_asked(&self, it: &DeskItem) -> bool {
        if it.close_on_check {
            return false;
        }
        let left = self.helpers_new(it, self.helpers_untaken(it));
        if left.is_empty() {
            return false;
        }
        let words = format!(
            "Not landed yet: its helpers left files uncommitted in their own copies, and those never land by themselves: {}. Take what belongs to it into your own folder, or commit it in that copy, then say DONE. What is still uncommitted there at that DONE stays there, and it lands without it",
            left_words(&left)
        );
        self.finish_back(it, &words, "helpers_left", "", true);
        true
    }

    /// Item `id` landed: its holder told which of its helpers' copies hold uncommitted files that didn't land with it,
    /// when it wasn't told of them before.
    pub(super) fn helpers_told(&self, id: &str) {
        let Some(it) = self.read(|st| st.desk.item(id).cloned()) else { return };
        let left = self.helpers_new(&it, self.helpers_untaken(&it));
        if left.is_empty() {
            return;
        }
        self.helpers_say(&it, format!(
            "Desk item #{id} ({}) landed without files its helpers left uncommitted in their own copies: {}. Those copies are kept as they are. If any of it belongs to #{id}, say so; otherwise there is nothing to do.",
            it.title,
            left_words(&left)
        ));
    }

    /// Item `id`, said DONE, only reports (`only_reports`): back to its session once when that changed project files
    /// (no_code.rs), else to check with nothing committed, merged or fetched, from
    /// its own copy or a helper's, its holder told which copies hold files. False: not such an item. Run with the
    /// item's or the landing line's claim held; its copy is taken off it once, whichever gets here first.
    pub(crate) fn desk_report_done(&self, id: &str) -> bool {
        let Some(it) = self.read(|st| st.desk.item(id).filter(|i| i.state == "finishing" && only_reports(i)).cloned()) else { return false };
        // Its own session changed project files: asked first whether they land (#2101).
        if self.code_unread(&it) || self.code_asked(&it) {
            return true;
        }
        let copy = self.write(|st| st.desk.item_mut(id).and_then(|i| i.tree.take()));
        let kept = copy.as_ref().and_then(|t| self.report_copy_gone(&it, t));
        let mut left: Vec<Left> = kept.iter().map(|k| (k.path.clone(), loose_in(&k.path))).filter(|(_, files)| !files.is_empty()).collect();
        left.extend(self.helpers_loose(&it));
        let left = self.helpers_new(&it, left);
        // Landed by a DONE before this and since taken off its main line (#2036): no longer its commits.
        let on_main = |(folder, sha): &(String, String)| {
            let main = main_checkout(folder).and_then(|(m, _)| Some((crate::desk::hub::landing::in_place::main_head(&m)?, m)));
            main.is_none_or(|(head, m)| crate::self_install::is_ancestor(&m, sha, &head))
        };
        let commits: Vec<(String, String)> = it.commit_in.iter().filter(|c| on_main(c)).cloned().collect();
        self.finish_set(id, |i| {
            if commits.len() < i.commit_in.len() {
                i.commit = crate::desk::hub::landing::commit::shas_of(&commits);
                i.commit_in = commits;
            }
            i.mocks_only |= i.commit_in.is_empty() && i.commit.is_empty();
            (i.reopened, i.told_nothing_new) = (None, false);
            if kept.is_some() {
                i.kept_copy = kept.map(|k| KeptTree { item: None, ..k });
            }
            if let Some(f) = i.finish.as_mut() {
                f.mocks = true;
                (f.repo, f.commit) = (String::new(), String::new());
            }
        });
        if !left.is_empty() {
            self.helpers_say(&it, format!(
                "Desk item #{id} ({}) goes to check. Its \"done when\" says nothing in the repo changes, so nothing was committed or landed. Uncommitted files stay where they are, in these copies: {}. The copies are kept; there is nothing to do.",
                it.title,
                left_words(&left)
            ));
        }
        if let Some(t) = copy {
            let _ = self.desk_trees_free(&t.repo);
        }
        self.finish_checked(id);
        true
    }

    /// The copy `t` of item `it`, which only reports, let go of: set aside as a kept copy when there's anything in it
    /// (that copy), else removed. A branch in the project's own folder: the folder back on its main line.
    fn report_copy_gone(&self, it: &DeskItem, t: &ItemTree) -> Option<KeptTree> {
        if t.in_place {
            self.desk_in_place_let_go(&t.repo, &t.branch, Some(it));
            return None;
        }
        let copies = self.read(|st| other_copies(&st.desk.items, &it.id));
        if let Some(why) = not_its_own(&copies, t) {
            eprintln!("cue: desk: #{}'s copy record pointed at {}, left as it is: {why}", it.id, t.path);
            return None;
        }
        if has_work(t) {
            return Some(self.desk_keep_copy(it, t, &it.state));
        }
        remove(t);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_named_with_its_first_files_and_how_many_more() {
        let files: Vec<String> = (1..=7).map(|n| format!("t{n}.rs")).collect();
        assert_eq!(left_words(&[("/c/a".into(), files), ("/c/b".into(), vec!["x.js".into()])]), "/c/a (t1.rs, t2.rs, t3.rs, t4.rs, t5.rs and 2 more); /c/b (x.js)");
    }
}
