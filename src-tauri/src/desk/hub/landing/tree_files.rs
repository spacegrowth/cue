//! An item's copy on disk (split from desk/hub/landing/trees.rs): made from its branch, linked to the shared build folder, its
//! check run on a clean copy, and removed; the leftovers of a crash cleared at start.

use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::main_line::{main_checkout, same_dir};
use crate::desk::hub::landing::trees::TREES;
use crate::desk::hub::prelude::*;
use crate::desk::{DeskItem, ItemTree, KeptTree};

/// The build folder Cue's copies share, under `TREES`.
pub(crate) const SHARED_TARGET: &str = "desk-target";

/// The main checkout `folder` is, when an item worked from it gets a copy: a repository's main checkout (not one of
/// its worktrees), on a branch with a commit.
pub(crate) fn tree_repo(folder: &str) -> Option<String> {
    let top = git("", folder, &[], &["rev-parse", "--show-toplevel"])?.trim().to_string();
    let (main, onto) = main_checkout(&top)?;
    (same_dir(&top, &main) && !onto.is_empty() && rev(&main, &onto).is_some()).then_some(main)
}

/// Where copy `path`'s branch meets the main line `onto` now, when that's not the commit it was made from (`base`):
/// its branch moved onto a rewritten main line (`base` gone from its history), or main was merged into it or it was
/// rebased onto main (the meeting point is past `base`; measured from `base`, main's own changes since would clash
/// with its copies of them, #358). None while they meet at `base`.
pub(crate) fn moved_base_of(repo: &str, path: &str, onto: &str, base: &str) -> Option<String> {
    let head = rev(path, "HEAD")?;
    let main = rev(repo, onto)?;
    let meet = git("", repo, &[], &["merge-base", &head, &main]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())?;
    (meet != base).then_some(meet)
}

/// Where item `id`'s copy `t` is landed from, onto main line `onto`: the commit it started from. Its copy moved onto a
/// main line whose history was rewritten (its branch rebased, the commit it started from gone from it): measured from
/// there, main's own changes would read as its, and clash, so where its branch meets the main line now is where it
/// starts. A copy of work fetched from another machine keeps the base set from that machine's main line (#691).
pub(crate) fn land_base(t: &crate::desk::ItemTree, id: &str, onto: &str) -> Option<String> {
    let base = if t.base.is_empty() { rev(&t.repo, onto)? } else { t.base.clone() };
    // Its Desk's branch changed after its copy was made (#1221): where it meets the new line isn't where it started, and
    // measured from there the old line's own changes would land as its.
    // Cut from the branch as its remote has it (#1222): the branch here may have gone its own way since.
    if crate::desk::hub::landing::remote_item::is_remote_copy(t, id) {
        return Some(base);
    }
    // Unless its copy was brought up to the line since (#1245): where they meet now is past where it started, and
    // measured from the start, the line's later work it merged in reads as its own and clashes again and again.
    if (t.line_changed || t.from_remote) && !t.base.is_empty() {
        return Some(moved_base_of(&t.repo, &t.path, onto, &base).filter(|meet| past(&t.repo, &base, meet)).unwrap_or(base));
    }
    Some(moved_base_of(&t.repo, &t.path, onto, &base).unwrap_or(base))
}

/// Commit `meet` is past `base` in `repo`: `base` is in its history.
fn past(repo: &str, base: &str, meet: &str) -> bool {
    matches!(crate::safe_git::run("", repo, &[], &["merge-base", "--is-ancestor", base, meet]), Ok((_, 0)))
}

/// The full commit `what` names in `repo`.
pub(crate) fn rev(repo: &str, what: &str) -> Option<String> {
    git("", repo, &[], &["rev-parse", "-q", "--verify", what]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Copy `t` made (or made again) for item `id` from the main line's tip, on its own branch: the commit it starts
/// from, and its folder. Anything already at `t.path` (a copy left by a Cue that stopped, a stray folder git reads as
/// the main checkout) is never touched: this copy goes in the first free folder beside it (`free_path`, #1134).
pub(crate) fn prepare(t: &mut ItemTree, id: &str) -> Result<(String, String), String> {
    if t.keep {
        return crate::desk::hub::landing::named_copy::prepare_named(t, id);
    }
    if t.in_place {
        return crate::desk::hub::landing::in_place::prepare_in_place(t);
    }
    let (_, main) = main_checkout(&t.repo).ok_or("no main checkout")?;
    // Its Desk's finished work goes on another branch (#1190): cut from that branch (made from main if new), as its
    // remote has it when the branch here is behind it or holds unpushed work that isn't this Desk's (#1222).
    // A Desk landing by pull request: from its line as the remote has it (#1540, pr_line.rs).
    let base = if !t.start.is_empty() {
        t.start.clone()
    } else if t.onto.is_empty() {
        rev(&t.repo, &main).ok_or("no main line")?
    } else {
        crate::desk::hub::landing::item_branch::onto_ready(&t.repo, &t.onto, &main)?;
        let (start, theirs) = crate::desk::hub::landing::item_branch::line_start(&t.repo, &t.onto).ok_or("no main line")?;
        t.from_remote = theirs;
        start
    };
    exclude_trees(&t.repo);
    let _ = git("", &t.repo, &[], &["worktree", "prune"]);
    // Its own copy left by a Cue that stopped (a copy git lists, on its branch): used again as it is, its work kept,
    // starting where its branch left the main line.
    if is_copy_on(&t.repo, &t.path, &t.branch) {
        let from = git("", &t.repo, &[], &["merge-base", &t.branch, &base]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or(base);
        if crate::desk::hub::lead::checks::builds_this_cue(&t.repo) {
            link_shared(&t.repo, &t.path);
        }
        return Ok((from, t.path.clone()));
    }
    let path = free_path(&t.repo, &t.path, id);
    if path != t.path {
        eprintln!("cue: desk: {} is there already: left as it is, #{id}'s copy goes in {path}", t.path);
    }
    if let Some(parent) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    // Its branch still has work main doesn't (a round that never landed, #448): the copy starts from it, not over it,
    // so that work lands with this round's.
    let base = if crate::desk::hub::landing::unlanded::left_on(&t.repo, &t.branch, &crate::desk::hub::landing::unlanded::lines_of([t.onto.as_str()])) > 0 {
        git_said("", &t.repo, &[], &["worktree", "add", "-q", &path, &t.branch]).map_err(|e| crate::desk::hub::landing::git::because("git worktree add failed".into(), &e))?;
        git("", &t.repo, &[], &["merge-base", &t.branch, &base]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or(base)
    } else {
        git_said("", &t.repo, &[], &["worktree", "add", "-q", "-B", &t.branch, &path, &base]).map_err(|e| crate::desk::hub::landing::git::because("git worktree add failed".into(), &e))?;
        base
    };
    if crate::desk::hub::lead::checks::builds_this_cue(&t.repo) {
        link_shared(&t.repo, &path);
    }
    Ok((base, path))
}

/// Kept copy `k` (#608) moved back into working slot `t` for its item, its branch and work (committed or not) as they
/// were: the commit it started from, and its folder. A leftover at the slot is cleared as `prepare` clears one.
pub(crate) fn from_kept(t: &ItemTree, k: &KeptTree) -> Result<(String, String), String> {
    let _ = git("", &t.repo, &[], &["worktree", "prune"]);
    if !std::path::Path::new(&k.path).join(".git").exists() {
        return Err(format!("its kept copy at {} is gone", k.path));
    }
    // Whatever is at its slot already stays as it is; it goes in the first free folder beside it (#1134).
    let path = free_path(&t.repo, &t.path, &k.id);
    git_said("", &t.repo, &[], &["worktree", "move", &k.path, &path]).map_err(|e| crate::desk::hub::landing::git::because("git worktree move failed".into(), &e))?;
    if crate::desk::hub::lead::checks::builds_this_cue(&t.repo) {
        link_shared(&t.repo, &path);
    }
    Ok((kept_base(k), path))
}

/// Where kept copy `k`'s work starts: as saved, else where its branch left the main line (one kept before #608).
pub(crate) fn kept_base(k: &KeptTree) -> String {
    if !k.base.is_empty() {
        return k.base.clone();
    }
    let onto = main_checkout(&k.repo).map(|(_, b)| b).filter(|b| !b.is_empty()).or_else(|| crate::desk::hub::landing::main_line::main_ref(&k.repo)).unwrap_or_default();
    git("", &k.repo, &[], &["merge-base", &k.branch, &onto]).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// What kept copy `k` changed (#608): everything in it, committed or not, new files too, against where it started.
/// "" when it can't be read (its folder gone, say).
pub(crate) fn kept_diff(k: &KeptTree) -> String {
    let Some(work) = snapshot(&k.path) else { return String::new() };
    let base = kept_base(k);
    if base.is_empty() {
        return String::new();
    }
    git("", &k.repo, &[], &["diff", "--no-color", "--no-ext-diff", "--no-textconv", &base, &work]).unwrap_or_default()
}

/// Whether `path` is a copy of `repo` git lists (a `.git` of its own: a stray folder without one reads as the main
/// checkout), on `branch`.
pub(crate) fn is_copy_on(repo: &str, path: &str, branch: &str) -> bool {
    !branch.is_empty()
        && !same_dir(path, repo)
        && std::path::Path::new(path).join(".git").is_file()
        && git("", path, &[], &["branch", "--show-current"]).is_some_and(|b| b.trim() == branch)
}

/// Where a new copy for item `id` goes: `want`, else the first of `want-<id>`, `want-<id>-2`, … that's free (#1134).
/// Free means nothing on disk there (a folder of any kind, a file, a link) and no copy git lists there; whatever is in
/// the way is left as it is, never cleared or removed.
pub(crate) fn free_path(repo: &str, want: &str, id: &str) -> String {
    // A path as git lists it: canonical where it exists (a temp folder's /private, say), else its folder's.
    let canon = |p: &str| {
        let at = std::path::Path::new(p.trim_end_matches('/'));
        std::fs::canonicalize(at).ok().or_else(|| Some(std::fs::canonicalize(at.parent()?).ok()?.join(at.file_name()?))).unwrap_or_else(|| at.to_path_buf())
    };
    let listed: Vec<std::path::PathBuf> = git("", repo, &[], &["worktree", "list", "--porcelain"])
        .map(|s| s.lines().filter_map(|l| l.strip_prefix("worktree ")).map(canon).collect())
        .unwrap_or_default();
    let taken = |p: &str| std::fs::symlink_metadata(p).is_ok() || listed.contains(&canon(p));
    if !taken(want) {
        return want.to_string();
    }
    (1..).map(|n| if n == 1 { format!("{want}-{id}") } else { format!("{want}-{id}-{n}") }).find(|p| !taken(p)).unwrap_or_default()
}

/// Whether item `it` is still finishing in the landing line in its copy at `path`.
pub(crate) fn still_landing(it: Option<&DeskItem>, path: &str) -> bool {
    it.is_some_and(|i| i.state == "finishing" && i.tree.as_ref().is_some_and(|t| t.path == path) && i.finish.as_ref().is_some_and(|f| matches!(f.step.as_str(), "checking" | "line")))
}

/// Whether message `text` is about Desk item `id` ("Desk item #12" is not #1's).
pub(crate) fn names_item(text: &str, id: &str) -> bool {
    let at = format!("Desk item #{id}");
    text.match_indices(&at).any(|(i, _)| !text[i + at.len()..].starts_with(|c: char| c.is_ascii_alphanumeric()))
}

/// Your own check's `steps` run on `commit` of `repo` (main plus the item): in a
/// detached copy of it in Cue's folder, removed after; `seen` told each step as it begins. Err says which step and what
/// it said. No lock is held here.
pub(crate) fn check_steps_on(repo: &str, commit: &str, steps: &[String], seen: &dyn Fn(&str)) -> Result<(), crate::desk::lands::StepFailed> {
    static RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = crate::server::cue_dir().join("checks").join(format!("{}-{run}", std::process::id()));
    let path = dir.to_string_lossy().to_string();
    let _ = std::fs::remove_dir_all(&dir);
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent).map_err(|e| crate::desk::lands::StepFailed { step: "Make a clean copy".into(), why: "failed".into(), said: e.to_string(), ..Default::default() })?;
    }
    // A check cut off by a crash left its copy registered: forgotten first, so its place can be taken.
    let _ = git("", repo, &[], &["worktree", "prune"]);
    git_said("", repo, &[], &["worktree", "add", "-q", "--detach", &path, commit])
        .map_err(|e| crate::desk::lands::StepFailed { step: "Make a clean copy".into(), why: "failed".into(), said: crate::desk::hub::landing::git::because("git couldn't make a copy of main plus the item to check".into(), &e), cmd: "git worktree add".into(), at: 0 })?;
    if crate::desk::hub::lead::checks::builds_this_cue(repo) {
        link_shared(repo, &path);
        // The window as the running app has it (its check, lands.rs APP_CHECK): with the add-on's part when it's there.
        link_addon(repo, &path);
    }
    // A temporary folder of its own: a check at an item's DONE (code_first.rs) runs beside the landing line's, and a
    // step's fixed "$TMPDIR/<name>" must never be the other's.
    let tmp = format!("{path}.tmp");
    let _ = std::fs::create_dir_all(&tmp);
    let swift = shared_swift_home();
    let ran = crate::desk::lands::run_steps_env(&path, steps, seen, &[("TMPDIR", tmp.as_str()), ("CUE_SWIFT_HOME", swift.as_str())]);
    let _ = std::fs::remove_dir_all(&tmp);
    remove(&ItemTree { repo: repo.to_string(), path, branch: String::new(), ..Default::default() });
    ran
}

/// Where Cue's build keeps the Swift helpers it built (build.rs `swift_home`), shared by every checkout: Cue's own
/// temp folder's, not a check's (#1491). A check's temp folder is new each time, so with it every check built both
/// voice helpers from nothing, 20+ minutes on "checking".
pub(crate) fn shared_swift_home() -> String {
    std::env::temp_dir().join("cue-swift").to_string_lossy().to_string()
}

/// The copies under `checks` (`<Cue folder>/checks`) that a check cut off by a crash or a quit left behind, removed:
/// each `<pid>-<n>` (and its `.tmp` folder) whose Cue isn't running any more. Only Cue's own scratch copies are ever
/// there; nothing else is touched. Their registration in the repository goes at the next check's `git worktree prune`.
/// Run at start-up.
pub(crate) fn clear_old_checks(checks: &std::path::Path) {
    for e in std::fs::read_dir(checks).into_iter().flatten().flatten() {
        let full = e.file_name().to_string_lossy().to_string();
        let name = full.strip_suffix(".tmp").unwrap_or(&full);
        let Some(pid) = name.split_once('-').and_then(|(p, n)| n.parse::<u64>().ok().and(p.parse::<i32>().ok())) else { continue };
        // SAFETY: kill with signal 0 sends nothing: it only asks whether that process is there.
        let running = pid == std::process::id() as i32 || unsafe { libc::kill(pid, 0) } == 0;
        if !running && e.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// The build folders of Cue's item copies, one each, under `TREES` (#1352).
pub(crate) const COPY_TARGETS: &str = "desk-targets";

/// The build folder copy `path` of `repo` builds into: one of its own, named after its folder (`desk-3`), so cargo
/// never takes another copy's build of its half-done sources as up to date for this one's (#1352: one shared folder
/// did, since cargo tells a rebuild by file times, not by which copy built). A check's copy (`checks/<pid>-<n>`, a
/// new folder each time) uses the shared one instead, so each check isn't a build from nothing. Downloads stay
/// shared either way (cargo's own cache, not here).
pub(crate) fn copy_target(repo: &str, path: &str) -> std::path::PathBuf {
    let trees = std::path::Path::new(repo).join(TREES);
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let item_copy = std::path::Path::new(path).parent().is_some_and(|p| same_dir(&p.to_string_lossy(), &trees.to_string_lossy()));
    if item_copy && !name.is_empty() {
        trees.join(COPY_TARGETS).join(name)
    } else {
        trees.join(SHARED_TARGET)
    }
}

/// Whether copy folder name `name` is a working slot's (`desk-<n>`): the next item in that slot builds on what this
/// one built, so its build folder stays when the copy goes. Any other copy's (`desk-3-1352`, `kept-12`) goes with it.
fn slot_name(name: &str) -> bool {
    name.strip_prefix("desk-").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The links a copy of Cue's repository shares: its main checkout's `node_modules`, and its build folder
/// (`copy_target`). A build link left pointing at another folder (the one build folder all copies shared before
/// #1352) is pointed at its own. And cue-host's program, which git ignores and the build needs (`bring_host`).
pub(crate) fn link_shared(repo: &str, path: &str) {
    bring_host(repo, path);
    let modules = std::path::Path::new(repo).join("node_modules");
    let target = copy_target(repo, path);
    let _ = std::fs::create_dir_all(&target);
    let build_link = std::path::Path::new(path).join("src-tauri/target");
    if std::fs::read_link(&build_link).is_ok_and(|was| was != target) {
        let _ = std::fs::remove_file(&build_link);
    }
    let links = [(modules, std::path::Path::new(path).join("node_modules")), (target, build_link)];
    for (from, at) in links {
        if from.exists() && std::fs::symlink_metadata(&at).is_err() {
            #[cfg(unix)]
            if let Err(e) = std::os::unix::fs::symlink(&from, &at) {
                eprintln!("cue: desk: couldn't link {}: {e}", at.display());
            }
        }
    }
}

/// cue-host's program (`src-tauri/binaries/cue-host-<triple>`, git-ignored, made by scripts/build-host.sh) put in copy
/// `path` when it has none, so `cargo build` there finds what tauri.conf.json's externalBin names (#1355): from the
/// main checkout `repo`, else from the first other copy git lists that has one. Copied, not linked: build-host.sh in
/// the copy then writes its own, never into another checkout's. A copy's own is never replaced.
pub(crate) fn bring_host(repo: &str, path: &str) {
    let host_files = |dir: &std::path::Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(dir.join("src-tauri/binaries")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("cue-host-") && e.path().is_file()).map(|e| e.path()).collect()
    };
    let to = std::path::Path::new(path).join("src-tauri/binaries");
    if same_dir(repo, path) || !host_files(std::path::Path::new(path)).is_empty() || !std::path::Path::new(path).join("src-tauri").is_dir() {
        return;
    }
    let others = git("", repo, &[], &["worktree", "list", "--porcelain"]).unwrap_or_default();
    let from = std::iter::once(repo)
        .chain(others.lines().filter_map(|l| l.strip_prefix("worktree ")))
        .filter(|d| !same_dir(d, path))
        .map(|d| host_files(std::path::Path::new(d)))
        .find(|files| !files.is_empty());
    let Some(files) = from else { return };
    if let Err(e) = std::fs::create_dir_all(&to) {
        eprintln!("cue: desk: couldn't make {}: {e}", to.display());
        return;
    }
    for f in files {
        let Some(name) = f.file_name() else { continue };
        if let Err(e) = std::fs::copy(&f, to.join(name)) {
            eprintln!("cue: desk: couldn't copy {} into {}: {e}", f.display(), to.display());
        }
    }
}

/// Every build folder of `repo`'s copies tidied as an item lands: a copy's own (`COPY_TARGETS/<name>`) whose copy is
/// gone and isn't a slot's removed (a copy moved aside or cut off by a crash left it), and in the rest what builds
/// left that no build reads again (`clear_build_leftovers`).
pub(crate) fn clear_build_folders(repo: &str) {
    let trees = std::path::Path::new(repo).join(TREES);
    for e in std::fs::read_dir(trees.join(COPY_TARGETS)).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !slot_name(&name) && std::fs::symlink_metadata(trees.join(&name)).is_err() {
            let _ = std::fs::remove_dir_all(e.path());
        } else {
            clear_build_leftovers(&e.path());
        }
    }
    clear_build_leftovers(&trees.join(SHARED_TARGET));
}

/// What builds left in shared build folder `target` that no build reads again, cleared as an item lands (#377): the
/// object files in each profile's `deps` (`<target>/debug`, `<target>/<triple>/release`, …). A build of Cue no longer
/// leaves them (Cargo.toml, split-debuginfo), but one from before did, a set per rebuild, never removed: 87 GB in a
/// week. A program built before only loses its file and line numbers. A profile folder cargo holds locked (a build
/// under way) is left for the next landing; one cleared is held locked meanwhile, so a build waits for it.
pub(crate) fn clear_build_leftovers(target: &std::path::Path) {
    let mut profiles = Vec::new();
    for e in std::fs::read_dir(target).into_iter().flatten().flatten() {
        profiles.push(e.path());
        profiles.extend(std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|e| e.path()));
    }
    for dir in profiles.into_iter().filter(|d| d.join("deps").is_dir()) {
        let locks: Vec<std::fs::File> = [".cargo-lock", ".cargo-build-lock"].iter().filter_map(|n| std::fs::File::open(dir.join(n)).ok()).collect();
        if locks.iter().any(|l| std::fs::File::try_lock(l).is_err()) {
            continue;
        }
        for e in std::fs::read_dir(dir.join("deps")).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().ends_with(".rcgu.o") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// The app's optional add-on (`src-tauri/ext`, a link git ignores) linked into check copy `path` of `repo`, when `repo`
/// has it. Only a check's copy: an item's copy never gets it.
fn link_addon(repo: &str, path: &str) {
    let (Ok(from), at) = (std::fs::canonicalize(std::path::Path::new(repo).join("src-tauri/ext")), std::path::Path::new(path).join("src-tauri/ext")) else { return };
    #[cfg(unix)]
    if std::fs::symlink_metadata(&at).is_err() {
        if let Err(e) = std::os::unix::fs::symlink(&from, &at) {
            eprintln!("cue: desk: couldn't link {}: {e}", at.display());
        }
    }
}

/// The shared links taken out of copy `path` (only links: what they point at stays).
pub(crate) fn unlink_shared(path: &str) {
    for rel in ["node_modules", "src-tauri/target", "src-tauri/ext"] {
        let at = std::path::Path::new(path).join(rel);
        if std::fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
            let _ = std::fs::remove_file(&at);
        }
    }
}

/// The copy at `path` of `repo` deleted, and git told it's gone. Moved out of its place in one step before anything in it
/// is deleted (#648): what reads it meanwhile (a landing's `snapshot`) finds it whole or gone, never half deleted.
pub(crate) fn take_away(repo: &str, path: &str) {
    // A lock (a copy git was told to keep) would keep git's record of it past the prune, and its branch with it.
    let _ = git("", repo, &[], &["worktree", "unlock", path]);
    let at = std::path::Path::new(path);
    let name = at.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let gone = at.with_file_name(format!(".gone-{name}-{}", now_ms()));
    let at = if std::fs::rename(at, &gone).is_ok() { gone.as_path() } else { at };
    if at.exists() {
        let _ = std::fs::remove_dir_all(at);
    }
    let _ = git("", repo, &[], &["worktree", "prune"]);
}

/// Copy `t` and its branch removed (a branch the lead named, `keep`, stays: it's where the work is, #557).
/// The project's own folder (an item on a branch there, or a record pointing at it) is never removed: it's switched
/// back onto its main line, the item's work kept on its branch when there's any.
pub(crate) fn remove(t: &ItemTree) {
    if t.in_place || same_dir(&t.path, &t.repo) {
        if t.in_place {
                let _ = crate::desk::hub::landing::in_place::leave(t, false, None);
        }
        return;
    }
    let build = std::fs::read_link(std::path::Path::new(&t.path).join("src-tauri/target")).ok();
    unlink_shared(&t.path);
    take_away(&t.repo, &t.path);
    // Its own build folder goes with it, unless it's a slot's the next item there builds on (#1352).
    if let Some(build) = build.filter(|b| b.parent().and_then(|p| p.file_name()).is_some_and(|n| n == COPY_TARGETS)) {
        if !build.file_name().is_some_and(|n| slot_name(&n.to_string_lossy())) {
            let _ = std::fs::remove_dir_all(&build);
        }
    }
    if !t.branch.is_empty() && !t.keep {
        let _ = git("", &t.repo, &[], &["branch", "-q", "-D", &t.branch]);
    }
    // A copy of work fetched from another machine (desk/hub/landing/remote_item.rs): what was fetched goes with it.
    if let Some(id) = std::path::Path::new(&t.path).file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("remote-")) {
        let _ = git("", &t.repo, &[], &["update-ref", "-d", &format!("refs/cue/remote/{id}")]);
    }
}

/// Whether copy `t` has work in it: a change not committed, or a commit past where it started.
pub(crate) fn has_work(t: &ItemTree) -> bool {
    let Some(work) = snapshot(&t.path) else { return std::path::Path::new(&t.path).exists() };
    let base = if t.base.is_empty() { None } else { rev(&t.repo, &format!("{}^{{tree}}", t.base)) };
    base.as_deref() != Some(work.as_str())
}

/// The tree of everything in copy `path` (committed or not, new files too, ignored ones and the shared links left
/// out), written with an index of its own so the copy's isn't touched.
/// None as well for a copy removed while it was read (#648): `remove` moves a copy away before deleting anything in
/// it, so a folder gone, or another in its place, by the end was being removed, and what was read may be missing half
/// its files. That's refused, never committed as if those files were deleted.
pub(crate) fn snapshot(path: &str) -> Option<String> {
    let was = folder_id(path)?;
    let dir = scratch("index");
    let index = dir.to_string_lossy().to_string();
    let env = [("GIT_INDEX_FILE", index.as_str())];
    let out = (|| {
        git("", path, &env, &["read-tree", "HEAD"])?;
        #[cfg(test)]
        mid_snapshot("read");
        // Everything, then the shared links put back as the copy's HEAD has them (left out). Not an exclude in the
        // add: git takes a path there as named on purpose, and fails when the repository ignores it or a folder
        // above it.
        git("", path, &env, &["add", "-A", "--", "."])?;
        #[cfg(test)]
        mid_snapshot("added");
        git("", path, &env, &["reset", "-q", "--", "node_modules", "src-tauri/target"])?;
        // Hand-off notes are local notes, never landed (#1138): any the copy has stay out, as HEAD has them.
        let _ = git("", path, &env, &["reset", "-q", "--", HANDOFF_NOTES]);
        git("", path, &env, &["write-tree"]).map(|t| t.trim().to_string())
    })();
    let _ = std::fs::remove_file(&dir);
    out.filter(|_| folder_id(path) == Some(was))
}

/// A temporary path of a landing's own: two at once (in the same millisecond) never share one, and one's cleanup never
/// takes the other's.
pub(crate) fn scratch(what: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("cue-land-{what}-{}-{}-{n}", std::process::id(), now_ms()))
}

/// Which folder `path` is (its device and inode), while it's a git checkout; None when it's gone or isn't one.
fn folder_id(path: &str) -> Option<(u64, u64)> {
    let at = std::path::Path::new(path);
    let m = std::fs::metadata(at).ok()?;
    if !at.join(".git").exists() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some((m.dev(), m.ino()))
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        Some((0, 0))
    }
}

#[cfg(test)]
thread_local! {
    /// Run once inside the next `snapshot` at its step (`read`: HEAD read; `added`: the copy's files read): a removal
    /// starting just then.
    static MID_SNAPSHOT: std::cell::RefCell<Option<(&'static str, Box<dyn FnOnce()>)>> = const { std::cell::RefCell::new(None) };
}
#[cfg(test)]
fn mid_snapshot(step: &str) {
    let due = MID_SNAPSHOT.with(|m| if m.borrow().as_ref().is_some_and(|(s, _)| *s == step) { m.borrow_mut().take() } else { None });
    if let Some((_, f)) = due {
        f();
    }
}

/// `.claude/worktrees/` left out of `repo`'s changes (this checkout's own exclude list), so its copies never show
/// as new files in the main checkout or go into a commit there.
pub(crate) fn exclude_trees(repo: &str) {
    exclude_line(repo, &format!("{TREES}/x"), &format!("/{TREES}/"));
    exclude_handoff_notes(repo);
}

/// Hand-off notes (HANDOFF-<id>.md, which Cue's hand-off asks a session to write at the project root, or any
/// HANDOFF*.md) kept out of git in `repo` and all its copies: its shared info/exclude ignores them (#1138). A note
/// someone committed on purpose stays tracked; this only keeps new ones from being added.
pub(crate) fn exclude_handoff_notes(repo: &str) {
    exclude_line(repo, "HANDOFF-x.md", "HANDOFF*.md");
}

/// The pathspec of every hand-off note anywhere in a folder (`is_handoff_file`): never in a commit Cue makes.
pub(crate) const HANDOFF_NOTES: &str = ":(glob,icase)**/handoff*.md";

/// Whether `path` is a hand-off note Cue never commits: a .md whose name starts "handoff", in any case, anywhere.
pub(crate) fn is_handoff_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or("").to_lowercase();
    name.starts_with("handoff") && name.ends_with(".md")
}

/// `line` added to `repo`'s shared info/exclude (its copies read it too), unless `probe` is ignored already.
fn exclude_line(repo: &str, probe: &str, line: &str) {
    if git("", repo, &[], &["check-ignore", "-q", "--no-index", probe]).is_some() {
        return;
    }
    let Some(common) = git("", repo, &[], &["rev-parse", "--git-common-dir"]).map(|c| c.trim().to_string()) else { return };
    let common = if std::path::Path::new(&common).is_absolute() { std::path::PathBuf::from(common) } else { std::path::Path::new(repo).join(common) };
    let file = common.join("info/exclude");
    let _ = std::fs::create_dir_all(common.join("info"));
    let mut text = std::fs::read_to_string(&file).unwrap_or_default();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("{line}\n"));
    let _ = std::fs::write(&file, text);
}

#[cfg(test)]
mod tests {
    use super::names_item;
    use crate::desk::ItemTree;
    use std::path::{Path, PathBuf};

    fn git(dir: &Path, args: &[&str]) -> String {
        let out = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A repository with 20 committed files and a copy of it (a worktree) on its own branch, as Cue makes for an item.
    fn repo_and_copy(tag: &str) -> (PathBuf, ItemTree) {
        let dir = std::env::temp_dir().join(format!("cue-test-snap-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let repo = dir.join("repo");
        std::fs::create_dir_all(repo.join("ui")).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        git(&repo, &["config", "user.email", "t@example.com"]);
        git(&repo, &["config", "user.name", "t"]);
        for n in 0..20 {
            std::fs::write(repo.join(format!("ui/f{n}.js")), format!("{n}\n")).unwrap();
        }
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "start"]);
        let copy = repo.join(".claude/worktrees/desk-1");
        git(&repo, &["worktree", "add", "-q", "-b", "desk/1", copy.to_str().unwrap()]);
        let t = ItemTree { repo: repo.to_string_lossy().into(), path: copy.to_string_lossy().into(), branch: "desk/1".into(), ..Default::default() };
        (dir, t)
    }

    /// #1134: a new copy's folder skips anything in the way (a stray folder, a file, a copy git lists that's gone
    /// from disk) and touches none of it.
    #[test]
    fn a_new_copy_goes_in_the_first_free_folder_and_leaves_whats_there() {
        let (dir, t) = repo_and_copy("free");
        let repo = t.repo.clone();
        let at = |p: &str| format!("{repo}/.claude/worktrees/{p}");
        assert_eq!(super::free_path(&repo, &at("desk-2"), "7"), at("desk-2"), "free: used as it is");
        assert_eq!(super::free_path(&repo, &t.path, "7"), at("desk-1-7"), "a copy git lists is skipped");
        std::fs::create_dir_all(at("desk-3")).unwrap();
        std::fs::write(at("desk-3-7"), "a file\n").unwrap();
        // A copy git still lists (locked, so no prune clears it) whose folder is gone.
        git(Path::new(&repo), &["worktree", "add", "-q", "-b", "gone", &at("desk-3-7-2")]);
        git(Path::new(&repo), &["worktree", "lock", &at("desk-3-7-2")]);
        std::fs::remove_dir_all(at("desk-3-7-2")).unwrap();
        let _ = git(Path::new(&repo), &["worktree", "prune"]);
        assert_eq!(super::free_path(&repo, &at("desk-3"), "7"), at("desk-3-7-3"));
        assert!(Path::new(&at("desk-3")).is_dir() && Path::new(&at("desk-3-7")).is_file(), "what's in the way stays");
        assert!(super::is_copy_on(&repo, &t.path, "desk/1") && !super::is_copy_on(&repo, &at("desk-3"), "main"), "a stray folder is no copy");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn during_snapshot(step: &'static str, f: impl FnOnce() + 'static) {
        super::MID_SNAPSHOT.with(|m| *m.borrow_mut() = Some((step, Box::new(f))));
    }

    /// Half of a copy's files deleted where it is, as a removal in place does.
    fn delete_half(copy: &Path) {
        for n in 0..10 {
            let _ = std::fs::remove_file(copy.join(format!("ui/f{n}.js")));
        }
    }

    /// A copy whole is read as it is: its change in, nothing else lost.
    #[test]
    fn a_whole_copy_is_read_with_its_changes() {
        let (dir, t) = repo_and_copy("whole");
        std::fs::write(Path::new(&t.path).join("ui/f3.js"), "changed\n").unwrap();
        let tree = super::snapshot(&t.path).expect("read");
        let files = git(Path::new(&t.repo), &["ls-tree", "-r", "--name-only", &tree]);
        assert_eq!(files.lines().count(), 20);
        assert_eq!(git(Path::new(&t.repo), &["show", &format!("{tree}:ui/f3.js")]), "changed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Hand-off notes (#1138): a copy's landing tree leaves them out, at its root and below, its change kept; and
    /// once Cue has set up the repository, `git add -A` in the copy never stages one.
    #[test]
    fn a_copys_hand_off_notes_are_never_in_its_landing_nor_staged() {
        let (dir, t) = repo_and_copy("handoff");
        let copy = Path::new(&t.path);
        std::fs::write(copy.join("ui/f3.js"), "changed\n").unwrap();
        std::fs::write(copy.join("HANDOFF-7a1a038b.md"), "# Hand-off\n").unwrap();
        std::fs::write(copy.join("ui/Handoff.md"), "# Hand-off\n").unwrap();
        let tree = super::snapshot(&t.path).expect("read");
        let files = git(Path::new(&t.repo), &["ls-tree", "-r", "--name-only", &tree]);
        assert_eq!(files.lines().count(), 20, "{files}");
        assert!(!files.to_lowercase().contains("handoff"), "{files}");
        assert_eq!(git(Path::new(&t.repo), &["show", &format!("{tree}:ui/f3.js")]), "changed");
        super::exclude_trees(&t.repo);
        super::exclude_trees(&t.repo);
        let exclude = std::fs::read_to_string(Path::new(&t.repo).join(".git/info/exclude")).unwrap();
        assert_eq!(exclude.matches("HANDOFF*.md").count(), 1, "added once: {exclude}");
        git(copy, &["add", "-A"]);
        let staged = git(copy, &["diff", "--cached", "--name-only"]);
        assert!(!staged.contains("HANDOFF-7a1a038b.md"), "{staged}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Hand-off notes (#1138): an item committed where its work was done takes its files, never a hand-off note,
    /// even one named in its list; the note stays in the folder.
    #[test]
    fn an_items_commit_in_place_leaves_hand_off_notes_out() {
        use crate::desk::hub::landing::commit::{changed_of, commit_each};
        let (dir, t) = repo_and_copy("handoff-in-place");
        let repo = Path::new(&t.repo);
        std::fs::write(repo.join("ui/f3.js"), "changed\n").unwrap();
        std::fs::write(repo.join("HANDOFF-7a1a038b.md"), "# Hand-off\n").unwrap();
        let folder = t.repo.clone();
        let paths = vec!["ui/f3.js".to_string(), "HANDOFF-7a1a038b.md".to_string()];
        assert_eq!(changed_of("", &folder, &paths).unwrap(), vec!["ui/f3.js".to_string()]);
        let (made, failed) = commit_each("", &[(folder.clone(), paths)], &[], "an item");
        assert!(failed.is_none(), "{failed:?}");
        assert_eq!(made.len(), 1);
        assert_eq!(git(repo, &["show", "--name-only", "--format=", "HEAD"]), "ui/f3.js");
        assert!(repo.join("HANDOFF-7a1a038b.md").exists());
        let (made, failed) = commit_each("", &[(folder, vec!["HANDOFF-7a1a038b.md".to_string()])], &[], "only a note");
        assert!(made.is_empty() && failed.is_none(), "a list of only a note commits nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The landing race (#648): a copy removed while a landing reads it is refused, never read as half its files
    /// deleted, whichever step the removal starts at, and whether the folder is gone or a new copy is in its place.
    #[test]
    fn a_copy_removed_while_it_is_read_is_refused_not_committed() {
        // Cue's own removal starting once HEAD is read: the copy moves away, its files go.
        let (dir, t) = repo_and_copy("removed");
        let t2 = t.clone();
        during_snapshot("read", move || super::remove(&t2));
        assert_eq!(super::snapshot(&t.path), None);
        assert!(!Path::new(&t.path).exists(), "the copy is removed");
        assert!(!git(Path::new(&t.repo), &["worktree", "list"]).contains("desk-1"), "git is told it's gone");
        let left: Vec<_> = std::fs::read_dir(Path::new(&t.path).parent().unwrap()).unwrap().collect();
        assert!(left.is_empty(), "nothing of it is left beside the copies");
        let _ = std::fs::remove_dir_all(&dir);

        // Its files read, then removed and a new copy made at the same path (another item's), before the tree is
        // written: not the folder it read.
        let (dir, t) = repo_and_copy("replaced");
        let (repo, path) = (t.repo.clone(), t.path.clone());
        let t2 = t.clone();
        during_snapshot("added", move || {
            super::remove(&t2);
            git(Path::new(&repo), &["worktree", "add", "-q", "-b", "desk/2", &path]);
        });
        assert_eq!(super::snapshot(&t.path), None);
        let _ = std::fs::remove_dir_all(&dir);

        // Half deleted in place and then gone, as a removal by git or by hand goes: refused.
        let (dir, t) = repo_and_copy("half");
        let path = t.path.clone();
        during_snapshot("read", move || {
            delete_half(Path::new(&path));
            std::fs::remove_dir_all(&path).unwrap();
        });
        assert_eq!(super::snapshot(&t.path), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A check cut off by a crash leaves its copy in `<Cue folder>/checks`: cleared at start-up, while a running Cue's
    /// copy and anything not named as a check's copy stay.
    #[test]
    fn desk_checks_left_by_a_crash_are_cleared_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("cue-test-checks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let gone = dir.join("999999-0");
        let mine = dir.join(format!("{}-3", std::process::id()));
        let other = dir.join("notes");
        for d in [&gone, &mine, &other] {
            std::fs::create_dir_all(d.join("src")).unwrap();
            std::fs::write(d.join("src/a.txt"), "1\n").unwrap();
        }
        super::clear_old_checks(&dir);
        assert!(!gone.exists(), "the crashed Cue's copy is cleared");
        assert!(mine.join("src/a.txt").exists(), "a running Cue's copy stays");
        assert!(other.join("src/a.txt").exists(), "nothing else is touched");
        super::clear_old_checks(&dir.join("missing"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A build under way holds its profile folder locked (cargo's `.cargo-lock`): nothing in it is cleared then (#377).
    #[test]
    fn a_build_folder_a_build_holds_locked_is_left_as_it_is() {
        let dir = std::env::temp_dir().join(format!("cue-test-leftovers-{}", std::process::id()));
        let deps = dir.join("debug/deps");
        std::fs::create_dir_all(&deps).unwrap();
        let left = deps.join("cue_lib-0123456789abcdef.0a1b2c.rcgu.o");
        std::fs::write(&left, "1\n").unwrap();
        let held = std::fs::File::create(dir.join("debug/.cargo-lock")).unwrap();
        held.lock().unwrap();
        super::clear_build_leftovers(&dir);
        assert!(left.exists(), "left while a build holds it");
        held.unlock().unwrap();
        super::clear_build_leftovers(&dir);
        assert!(!left.exists(), "cleared once it's free");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Each item copy builds in a folder of its own (#1352), a link to the old shared one is moved onto it, a check's
    /// copy uses the shared one, and a copy's own folder goes with it unless it's a slot's.
    #[test]
    fn each_copy_builds_in_its_own_folder_and_a_slots_stays_for_the_next_item() {
        let repo = std::env::temp_dir().join(format!("cue-test-targets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        let trees = repo.join(super::TREES);
        let r = repo.to_string_lossy().to_string();
        let copy = |name: &str| {
            let p = trees.join(name);
            std::fs::create_dir_all(p.join("src-tauri")).unwrap();
            p.to_string_lossy().to_string()
        };
        let (slot, other) = (copy("desk-3"), copy("desk-3-1352"));
        // desk-3 linked to the one folder every copy shared before.
        std::fs::create_dir_all(trees.join(super::SHARED_TARGET)).unwrap();
        std::os::unix::fs::symlink(trees.join(super::SHARED_TARGET), Path::new(&slot).join("src-tauri/target")).unwrap();
        for p in [&slot, &other] {
            super::link_shared(&r, p);
        }
        let own = |p: &str| std::fs::read_link(Path::new(p).join("src-tauri/target")).unwrap();
        assert_eq!(own(&slot), trees.join(super::COPY_TARGETS).join("desk-3"), "moved off the shared folder");
        assert_eq!(own(&other), trees.join(super::COPY_TARGETS).join("desk-3-1352"));
        assert!(own(&slot).is_dir() && own(&other).is_dir());
        assert_eq!(super::copy_target(&r, "/x/cue/checks/123-0"), trees.join(super::SHARED_TARGET), "a check's copy shares one");
        let (slot_build, other_build) = (own(&slot), own(&other));
        for p in [&slot, &other] {
            super::remove(&ItemTree { repo: r.clone(), path: p.clone(), ..Default::default() });
        }
        assert!(slot_build.is_dir(), "a slot's build folder stays for its next item");
        assert!(!other_build.exists(), "any other copy's goes with it");
        // One left by a copy that's gone (moved aside, a crash) is cleared as an item lands; a slot's stays.
        std::fs::create_dir_all(trees.join(super::COPY_TARGETS).join("kept-9")).unwrap();
        super::clear_build_folders(&r);
        assert!(!trees.join(super::COPY_TARGETS).join("kept-9").exists() && slot_build.is_dir());
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// #1355: a new copy gets cue-host's program (git-ignored) so it builds: the main checkout's, else another copy's
    /// when the main checkout has none; copied, not linked, and a copy's own is never replaced.
    #[test]
    fn a_new_copy_gets_cue_hosts_program_so_it_builds() {
        let (dir, t) = repo_and_copy("host");
        let (repo, copy) = (Path::new(&t.repo), Path::new(&t.path));
        let host = |at: &Path| at.join("src-tauri/binaries/cue-host-aarch64-apple-darwin");
        std::fs::create_dir_all(copy.join("src-tauri")).unwrap();
        // None anywhere: nothing made.
        super::bring_host(&t.repo, &t.path);
        assert!(!copy.join("src-tauri/binaries").exists());
        // The main checkout's, copied.
        std::fs::create_dir_all(repo.join("src-tauri/binaries")).unwrap();
        std::fs::write(host(repo), "main's").unwrap();
        std::fs::write(repo.join("src-tauri/binaries/cue-speak-aarch64-apple-darwin"), "voice").unwrap();
        super::bring_host(&t.repo, &t.path);
        assert_eq!(std::fs::read_to_string(host(copy)).unwrap(), "main's");
        assert!(!std::fs::symlink_metadata(host(copy)).unwrap().file_type().is_symlink(), "copied, not linked");
        assert!(!copy.join("src-tauri/binaries/cue-speak-aarch64-apple-darwin").exists(), "only cue-host's");
        // The copy's own stays as it is.
        std::fs::write(host(copy), "its own").unwrap();
        super::bring_host(&t.repo, &t.path);
        assert_eq!(std::fs::read_to_string(host(copy)).unwrap(), "its own");
        // The main checkout without one: another copy's is taken.
        std::fs::remove_file(host(repo)).unwrap();
        let second = repo.join(".claude/worktrees/desk-2");
        git(repo, &["worktree", "add", "-q", "-b", "desk/2", second.to_str().unwrap()]);
        std::fs::create_dir_all(second.join("src-tauri")).unwrap();
        super::bring_host(&t.repo, &second.to_string_lossy());
        assert_eq!(std::fs::read_to_string(host(&second)).unwrap(), "its own");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_items_message_is_told_by_its_whole_number() {
        assert!(names_item("Desk item #1: Header jumps", "1"));
        assert!(names_item("Desk item #1 (bug): Header jumps", "1"));
        assert!(!names_item("Desk item #12: Footer", "1"));
        assert!(!names_item("See #1 too", "1"));
        assert!(names_item("Desk item #12: x\nDesk item #1: y", "1"));
    }
}

/// Why folder `t.path`, on an item's record, isn't that item's to remove (#558): another item's copy is there now,
/// or the copy there is on another branch. None when it's the item's own (or gone).
/// `copies`: every other item's copy, (its id, its folder), read from the store with `other_copies`; this looks at
/// the disk, so it runs with the store let go.
pub(crate) fn not_its_own(copies: &[(String, String)], t: &ItemTree) -> Option<String> {
    if let Some((o, _)) = copies.iter().find(|(_, path)| same_dir(path, &t.path)) {
        return Some(format!("#{o}'s copy is there now"));
    }
    // Only a copy of its own says its branch (no `.git` there: git would read the main checkout around it).
    if t.branch.is_empty() || !std::path::Path::new(&t.path).join(".git").exists() {
        return None;
    }
    let on = git("", &t.path, &[], &["symbolic-ref", "--short", "-q", "HEAD"]).map(|b| b.trim().to_string()).unwrap_or_default();
    (!on.is_empty() && on != t.branch).then(|| format!("the copy there is on {on}, not {}", t.branch))
}

/// Every item's copy but `id`'s: (its id, its folder), for `not_its_own`. Only read, no disk.
pub(crate) fn other_copies(items: &[DeskItem], id: &str) -> Vec<(String, String)> {
    items.iter().filter(|i| i.id != id).filter_map(|i| i.tree.as_ref().map(|t| (i.id.clone(), t.path.clone()))).collect()
}
