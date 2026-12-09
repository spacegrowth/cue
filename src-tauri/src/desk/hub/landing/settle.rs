//! A clash only in files a project rebuilds itself, settled as it lands (#1548). An item whose only clash with the
//! main line was in Cue's code inventory (regenerated as every item lands anyway) or a screenshot baseline went back
//! to its session, and waited an hour or a night for a merge nobody needed to think about.
//!
//! Which files those are is the project's own, in its `.gitattributes` on the main line (never the item's, so an item
//! can't excuse its own clash): `cue-settle=rebuilt` takes the main line's copy (the landing rebuilds it: Cue's
//! inventory, inventory.rs), `cue-settle=item` takes the item's (a baseline it re-recorded). A clash in any file
//! without one still goes back to its holder, as before.

use crate::desk::hub::landing::git::git;
use crate::desk::hub::landing::tree_files::scratch;

/// The attribute that says how a clash in a file is settled.
pub(crate) const ATTR: &str = "cue-settle";

/// Which side a settled file is taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    /// The main line's: the landing rebuilds it.
    Rebuilt,
    /// The item's own.
    Item,
}

/// How each of `files` is settled by the main line's `.gitattributes` (at commit `main` of `repo`); None when any of
/// them has no such attribute (that clash goes back).
pub(crate) fn sides(repo: &str, main: &str, files: &[&str]) -> Option<Vec<(String, Side)>> {
    if files.is_empty() {
        return None;
    }
    let mut args = vec!["check-attr".to_string(), "-z".into(), format!("--source={main}"), ATTR.into(), "--".into()];
    args.extend(files.iter().map(|f| f.to_string()));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = git("", repo, &[], &args)?;
    // -z: path, attribute, value, each ended by a NUL.
    let parts: Vec<&str> = said.split('\0').collect();
    let mut out = Vec::new();
    for f in files {
        let value = parts.chunks(3).find(|c| c.len() == 3 && c[0] == *f).map(|c| c[2])?;
        let side = match value {
            "rebuilt" => Side::Rebuilt,
            "item" => Side::Item,
            _ => return None,
        };
        out.push((f.to_string(), side));
    }
    Some(out)
}

/// The merge `tree` (git merge-tree's, conflict marks and all) of main line `main` and item commit `item` in `repo`,
/// its clashes in `files` settled: each taken from the side its attribute names (gone when that side has none). The
/// settled tree, and what was settled ("path (rebuilt)"); None when any clash can't be settled so.
pub(crate) fn settled(repo: &str, tree: &str, main: &str, item: &str, files: &[&str]) -> Option<(String, Vec<String>)> {
    let sides = sides(repo, main, files)?;
    if tree.is_empty() {
        return None;
    }
    let index = scratch("settle-index");
    let index_s = index.to_string_lossy().to_string();
    let env = [("GIT_INDEX_FILE", index_s.as_str())];
    let made = (|| {
        git("", repo, &env, &["read-tree", tree])?;
        for (path, side) in &sides {
            let from = if *side == Side::Rebuilt { main } else { item };
            let entry = git("", repo, &[], &["ls-tree", "-z", from, "--", path]).unwrap_or_default();
            // "<mode> blob <sha>\t<path>": only a file is taken (a folder or link in its place isn't settled here).
            let head = entry.split('\t').next().unwrap_or("");
            match head.split(' ').collect::<Vec<_>>()[..] {
                [mode, "blob", sha] => git("", repo, &env, &["update-index", "--add", "--cacheinfo", &format!("{mode},{sha},{path}")])?,
                [] | [""] => git("", repo, &env, &["update-index", "--force-remove", "--", path])?,
                _ => return None,
            };
        }
        git("", repo, &env, &["write-tree"]).map(|t| t.trim().to_string())
    })();
    let _ = std::fs::remove_file(&index);
    let said = sides.iter().map(|(p, s)| format!("{p} ({})", if *s == Side::Rebuilt { "rebuilt" } else { "the item's" })).collect();
    made.map(|t| (t, said))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn g(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").args(args).current_dir(dir).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn commit(dir: &Path, files: &[(&str, &str)], message: &str) -> String {
        for (f, text) in files {
            std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
            std::fs::write(dir.join(f), text).unwrap();
        }
        g(dir, &["add", "-A"]);
        g(dir, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", message]);
        g(dir, &["rev-parse", "HEAD"])
    }

    /// A repository whose `.gitattributes` settles an inventory (rebuilt) and baselines (the item's); main and an item
    /// each changed `changed` from the start. (repo, main, item).
    fn clashing(name: &str, changed: &[&str]) -> (std::path::PathBuf, String, String) {
        let dir = scratch(name);
        std::fs::create_dir_all(&dir).unwrap();
        g(&dir, &["init", "-q", "-b", "main"]);
        let attrs = "docs/inventory.md cue-settle=rebuilt\nbaseline/*.png cue-settle=item\n";
        let start: Vec<(&str, &str)> = vec![(".gitattributes", attrs), ("docs/inventory.md", "a\n"), ("baseline/x.png", "x0\n"), ("src/a.rs", "fn a() {}\n")];
        let base = commit(&dir, &start, "start");
        let main_side: Vec<(&str, &str)> = changed.iter().map(|f| (*f, "main's\n")).collect();
        let main = commit(&dir, &main_side, "main");
        g(&dir, &["checkout", "-q", "-b", "item", &base]);
        let item_side: Vec<(&str, &str)> = changed.iter().map(|f| (*f, "the item's\n")).collect();
        let item = commit(&dir, &item_side, "item");
        (dir, main, item)
    }

    /// git merge-tree on (main, item): its tree and clashing files, as trees.rs `land_merged` reads them.
    fn merge(dir: &Path, main: &str, item: &str) -> (String, Vec<String>) {
        let out = std::process::Command::new("git").args(["merge-tree", "--write-tree", "--name-only", main, item]).current_dir(dir).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "a clash");
        let out = String::from_utf8_lossy(&out.stdout).to_string();
        let files = out.lines().skip(1).take_while(|l| !l.is_empty()).map(str::to_string).collect();
        (out.lines().next().unwrap().to_string(), files)
    }

    fn show(dir: &Path, tree: &str, path: &str) -> String {
        g(dir, &["show", &format!("{tree}:{path}")])
    }

    #[test]
    fn a_clash_only_in_rebuilt_files_and_baselines_is_settled() {
        let (dir, main, item) = clashing("settle-ok", &["docs/inventory.md", "baseline/x.png"]);
        let (tree, files) = merge(&dir, &main, &item);
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        assert_eq!(files, vec!["baseline/x.png", "docs/inventory.md"]);
        let r = dir.to_string_lossy().to_string();
        let (settled, said) = settled(&r, &tree, &main, &item, &files).expect("settled");
        assert_eq!(show(&dir, &settled, "docs/inventory.md"), "main's", "rebuilt: the main line's, the landing makes it again");
        assert_eq!(show(&dir, &settled, "baseline/x.png"), "the item's", "a baseline: the item's");
        assert_eq!(show(&dir, &settled, "src/a.rs"), "fn a() {}");
        assert_eq!(said, vec!["baseline/x.png (the item's)", "docs/inventory.md (rebuilt)"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn any_other_clash_still_goes_back() {
        let (dir, main, item) = clashing("settle-back", &["docs/inventory.md", "src/a.rs"]);
        let (tree, files) = merge(&dir, &main, &item);
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let r = dir.to_string_lossy().to_string();
        assert!(settled(&r, &tree, &main, &item, &files).is_none(), "src/a.rs has no cue-settle: back to its holder");
        assert!(settled(&r, &tree, &main, &item, &[]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_main_lines_attributes_count_and_a_side_without_the_file_drops_it() {
        let dir = scratch("settle-own");
        std::fs::create_dir_all(&dir).unwrap();
        g(&dir, &["init", "-q", "-b", "main"]);
        let base = commit(&dir, &[("notes.md", "a\n"), ("baseline/y.png", "y0\n"), (".gitattributes", "baseline/*.png cue-settle=item\n")], "start");
        let main = commit(&dir, &[("notes.md", "main's\n"), ("baseline/y.png", "main's\n")], "main");
        g(&dir, &["checkout", "-q", "-b", "item", &base]);
        // The item marks its own clash as settled: not taken, main's attributes don't say so.
        commit(&dir, &[("notes.md", "the item's\n"), (".gitattributes", "baseline/*.png cue-settle=item\nnotes.md cue-settle=item\n")], "item");
        g(&dir, &["rm", "-q", "baseline/y.png"]);
        g(&dir, &["-c", "user.name=T", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false", "commit", "-q", "-m", "drops y"]);
        let item = g(&dir, &["rev-parse", "HEAD"]);
        let r = dir.to_string_lossy().to_string();
        assert!(sides(&r, &main, &["notes.md"]).is_none());
        assert_eq!(sides(&r, &main, &["baseline/y.png"]), Some(vec![("baseline/y.png".to_string(), Side::Item)]));
        // The item removed the baseline main changed: settled as the item has it, gone.
        let (tree, files) = merge(&dir, &main, &item);
        let only: Vec<&str> = files.iter().map(String::as_str).filter(|f| f.ends_with(".png")).collect();
        let (settled, _) = settled(&r, &tree, &main, &item, &only).unwrap();
        assert!(g(&dir, &["ls-tree", "--name-only", "-r", &settled]).lines().all(|l| l != "baseline/y.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
