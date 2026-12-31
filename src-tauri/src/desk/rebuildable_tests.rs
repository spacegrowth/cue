use super::*;

/// A git checkout in a scratch folder with `files` in it (`.gitignore` ignoring `target/`, `node_modules/` and
/// `dist/`), `tracked` committed.
fn repo(name: &str, files: &[&str], tracked: &[&str]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cue-rebuildable-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&d).args(args).output().unwrap().status.success(), "{args:?}");
    git(&["init", "-q"]);
    std::fs::write(d.join(".gitignore"), "target/\nnode_modules/\ndist/\n").unwrap();
    for f in files {
        let p = d.join(f);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "x").unwrap();
    }
    for t in tracked {
        git(&["add", "-f", t]);
    }
    git(&["add", ".gitignore"]);
    git(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
    std::fs::canonicalize(&d).unwrap()
}

fn s(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

#[test]
fn an_ignored_build_folder_with_nothing_tracked_can_be_rebuilt() {
    let d = repo("plain", &["target/debug/app", "node_modules/x/index.js", "app/target/a"], &[]);
    let top = s(&d);
    for p in ["target", "target/", "./target", "target/debug", "node_modules"] {
        assert!(can_rebuild(p, &top, &top, &[]), "{p}");
    }
    assert!(can_rebuild(&format!("{top}/target"), "/", &top, &[]), "a full path");
    assert!(can_rebuild("target", &s(&d.join("app")), &top, &[]), "from a subfolder, its own target");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn anything_it_cant_be_sure_of_still_asks() {
    let d = repo("unsure", &["target/a", "src/main.rs", "dist/keep.txt", "notes/x", "out/y"], &["dist/keep.txt"]);
    let top = s(&d);
    for p in ["src", "src/main.rs", "notes", "missing", "$T", "target*", "~/target", "../target", "-rf", ".", ".git", "dist"] {
        assert!(!can_rebuild(p, &top, &top, &[]), "{p}");
    }
    // Ignored but not a build folder: work you keep there.
    std::fs::write(d.join(".gitignore"), "target/\nnode_modules/\ndist/\nout/\n").unwrap();
    assert!(!can_rebuild("out", &top, &top, &[]), "not a build folder by name");
    assert!(can_rebuild("out", &top, &top, &["out".into()]), "named in the Desk's build folders");
    // A link to a build folder: what it points at isn't the copy's.
    std::os::unix::fs::symlink(d.join("target"), d.join("node_modules")).unwrap();
    assert!(!can_rebuild("node_modules", &top, &top, &[]), "a link");
    // Another repository's build folder.
    let other = repo("other", &["target/a"], &[]);
    assert!(!can_rebuild(&format!("{}/target", s(&other)), &top, &top, &[]), "not this project");
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn an_items_copy_of_the_project_counts_as_the_project() {
    let d = repo("copy", &[], &[]);
    let copy = d.with_file_name(format!("{}-item", d.file_name().unwrap().to_string_lossy()));
    let _ = std::fs::remove_dir_all(&copy);
    assert!(std::process::Command::new("git").arg("-C").arg(&d).args(["worktree", "add", "-q", &s(&copy)]).output().unwrap().status.success());
    std::fs::create_dir_all(copy.join("target/debug")).unwrap();
    assert!(can_rebuild("target", &s(&copy), &s(&d), &[]));
    let _ = std::fs::remove_dir_all(&copy);
    let _ = std::fs::remove_dir_all(&d);
}
