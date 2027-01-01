//! #2113: a check's clean copy gets the packages installed in the project folder (a stand-in, real npm, a real Python
//! virtual environment), never changes them, and says in plain words which are missing and what to run.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(dir: &Path, prog: &str, args: &[&str]) -> String {
    let o = Command::new(prog).args(args).current_dir(dir).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
    assert!(o.status.success(), "{prog} {args:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn git(dir: &Path, args: &[&str]) -> String {
    run(dir, "git", args)
}

fn commit_all(repo: &Path, what: &str) -> String {
    git(repo, &["add", "-A"]);
    git(repo, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", what]);
    git(repo, &["rev-parse", "HEAD"])
}

fn write(at: &Path, text: &str) {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, text).unwrap();
}

/// A repository at `<root>/proj` with `files` committed, and where its checks go.
fn repo(tag: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("cue-test-pkgs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let repo = root.join("proj");
    std::fs::create_dir_all(&repo).unwrap();
    for (f, t) in files {
        write(&repo.join(f), t);
    }
    git(&repo, &["init", "-q", "-b", "trunk"]);
    commit_all(&repo, "one");
    (repo, root.join("checks"))
}

fn check(checks: &Path, repo: &Path, at: &str, steps: &[&str]) -> Result<(), String> {
    let steps: Vec<String> = steps.iter().map(|s| s.to_string()).collect();
    crate::desk::hub::landing::warm_check::check_in(checks, &repo.to_string_lossy(), at, &steps, &|_| {}).map_err(|e| format!("{} {}\n{}", e.step, e.why, e.said))
}

fn head(repo: &Path) -> String {
    git(repo, &["rev-parse", "HEAD"])
}

const PKG: &str = r#"{ "name": "web", "dependencies": { "leftpad": "1.0.0" } }"#;
const LOCK: &str = r#"{ "lockfileVersion": 3, "packages": { "node_modules/leftpad": { "version": "1.0.0" } } }"#;

/// Two web projects in one repository (at its top and in `site/`), their packages installed by hand (a stand-in for
/// npm): git ignores them, so a clean copy has none.
fn two_web_projects(tag: &str) -> (PathBuf, PathBuf) {
    let (repo, checks) = repo(tag, &[("package.json", PKG), ("package-lock.json", LOCK), ("site/package.json", PKG), ("site/package-lock.json", LOCK), (".gitignore", "node_modules/\n")]);
    for at in ["node_modules/leftpad/index.js", "site/node_modules/leftpad/index.js"] {
        write(&repo.join(at), "module.exports = 1;\n");
    }
    (repo, checks)
}

/// The bug: the check copy had none of the installed packages, so every check of a web project failed. Now both
/// projects' packages are there, and what a check does to them never reaches the project folder's.
#[test]
fn a_check_uses_the_packages_installed_in_the_project_folder_and_never_changes_them() {
    let (repo, checks) = two_web_projects("standin");
    let at = head(&repo);
    check(&checks, &repo, &at, &["test -f node_modules/leftpad/index.js", "test -f site/node_modules/leftpad/index.js"]).expect("the installed packages are in the check's copy");
    check(&checks, &repo, &at, &["rm -rf node_modules/leftpad", "echo changed > site/node_modules/leftpad/index.js"]).unwrap();
    assert_eq!(std::fs::read_to_string(repo.join("node_modules/leftpad/index.js")).unwrap(), "module.exports = 1;\n", "deleting them in the check deletes nothing here");
    assert_eq!(std::fs::read_to_string(repo.join("site/node_modules/leftpad/index.js")).unwrap(), "module.exports = 1;\n", "changing them in the check changes nothing here");
    // The next check has them whole again.
    check(&checks, &repo, &at, &["test -f node_modules/leftpad/index.js", "grep -q exports site/node_modules/leftpad/index.js"]).expect("a check that changed them leaves the next one whole");
    let _ = std::fs::remove_dir_all(checks.parent().unwrap());
}

/// Work that changes its lock file is checked against its own packages: the old ones aren't put in, and when the
/// check doesn't install them it says which project, why, and what to add.
#[test]
fn work_that_changes_its_lock_file_gets_no_old_packages_and_is_told_what_to_add() {
    let (repo, checks) = two_web_projects("changed");
    // The item's work on its own branch; the project folder stays on its main line, its packages as installed there.
    git(&repo, &["switch", "-q", "-c", "item"]);
    write(&repo.join("site/package-lock.json"), &LOCK.replace("1.0.0", "2.0.0"));
    let at = commit_all(&repo, "a newer leftpad");
    git(&repo, &["switch", "-q", "trunk"]);
    check(&checks, &repo, &at, &["test -f node_modules/leftpad/index.js", "test ! -e site/node_modules"]).expect("the top's still fit; site's old ones aren't put in");
    let e = check(&checks, &repo, &at, &["cd site && node -e 1 && test -d node_modules"]).unwrap_err();
    assert!(e.contains("Packages not found for site"), "{e}");
    assert!(e.contains("package-lock.json") && e.contains("cd site && npm ci"), "{e}");
    // With the install step it asks for, the check installs them itself and passes.
    check(&checks, &repo, &at, &["mkdir -p site/node_modules/leftpad", "test -d site/node_modules/leftpad"]).unwrap();
    let _ = std::fs::remove_dir_all(checks.parent().unwrap());
}

/// Packages that aren't installed anywhere: the check says so and what to run.
#[test]
fn packages_not_installed_in_the_project_folder_are_named_with_what_to_run() {
    let (repo, checks) = repo("none", &[("package.json", PKG), ("package-lock.json", LOCK), (".gitignore", "node_modules/\n")]);
    let e = check(&checks, &repo, &head(&repo), &["test -d node_modules"]).unwrap_err();
    assert!(e.contains("Packages not found for this project") && e.contains("aren't installed in the project folder") && e.contains("npm ci"), "{e}");
    // A project with nothing to install is never told it's missing anything.
    let (repo, checks) = self::repo("nodeps", &[("package.json", r#"{ "name": "x" }"#)]);
    let e = check(&checks, &repo, &head(&repo), &["false"]).unwrap_err();
    assert!(!e.contains("Packages"), "{e}");
    let _ = std::fs::remove_dir_all(checks.parent().unwrap());
}

/// A check that links its own packages (as Cue's own does) keeps its link, and what it points at is left alone.
#[test]
fn a_check_that_links_its_own_packages_keeps_its_link() {
    let (repo, checks) = two_web_projects("link");
    let own = checks.parent().unwrap().join("own_modules");
    std::fs::create_dir_all(own.join("mine")).unwrap();
    let at = head(&repo);
    let link = format!("rm -rf node_modules && ln -s {} node_modules", own.display());
    check(&checks, &repo, &at, &[&link, "test -L node_modules", "test -d node_modules/mine"]).expect("its own link works");
    assert!(own.join("mine").is_dir() && !own.join("leftpad").exists(), "nothing put into what it links");
    assert!(repo.join("node_modules/leftpad/index.js").is_file(), "the project folder's stay");
    check(&checks, &repo, &at, &["test -f node_modules/leftpad/index.js"]).expect("the next check has the installed ones again");
    let _ = std::fs::remove_dir_all(checks.parent().unwrap());
}

fn have(prog: &str) -> bool {
    Command::new(prog).arg("--version").output().is_ok_and(|o| o.status.success())
}

/// Real npm (offline: its one package is a file in the repository): installed in the project folder, `npm test`
/// passes in the check.
#[test]
fn real_npm_packages_installed_in_the_project_folder_pass_npm_test() {
    if !have("npm") {
        eprintln!("no npm here: skipped");
        return;
    }
    let (repo, checks) = repo("npm", &[("vendor/hello/package.json", r#"{ "name": "hello", "version": "1.0.0" }"#), ("vendor/hello/index.js", "module.exports = 'hi';\n"), (".gitignore", "node_modules/\n")]);
    run(&repo.join("vendor"), "npm", &["pack", "./hello", "--silent"]);
    write(&repo.join("package.json"), r#"{ "name": "web", "version": "1.0.0", "scripts": { "test": "node -e \"require('hello')\"" }, "dependencies": { "hello": "file:vendor/hello-1.0.0.tgz" } }"#);
    run(&repo, "npm", &["install", "--offline", "--no-audit", "--no-fund", "--silent"]);
    let at = commit_all(&repo, "web");
    assert!(repo.join("node_modules/hello/index.js").is_file());
    check(&checks, &repo, &at, &["npm test"]).expect("npm test passes on the packages installed here");
    let _ = std::fs::remove_dir_all(checks.parent().unwrap());
}

/// A real Python virtual environment in the project folder: the check's copy has one of its own that runs its own
/// Python (a command it installed too), and installing into it changes nothing here.
#[test]
fn a_python_venv_in_the_project_folder_is_the_checks_own() {
    if !have("python3") {
        eprintln!("no python3 here: skipped");
        return;
    }
    let (repo, checks) = repo("venv", &[("pyproject.toml", "[project]\nname = \"x\"\ndependencies = [\"hello\"]\n"), (".gitignore", ".venv/\n")]);
    run(&repo, "python3", &["-m", "venv", ".venv"]);
    let py = repo.join(".venv/bin/python");
    let site = run(&repo, py.to_str().unwrap(), &["-c", "import sysconfig; print(sysconfig.get_paths()['purelib'])"]);
    write(&Path::new(&site).join("hello.py"), "WHO = 'hello'\n");
    // A command as pip installs one: its first line names this environment's Python by its full path.
    write(&repo.join(".venv/bin/hello"), &format!("#!{}\nimport sys, hello\nprint(sys.prefix)\n", py.display()));
    run(&repo, "chmod", &["+x", ".venv/bin/hello"]);
    let at = head(&repo);
    check(&checks, &repo, &at, &[".venv/bin/python -c 'import hello'", r#"p=$(.venv/bin/hello) && case "$(cd "$p" && pwd -P)" in "$(pwd -P)"/*) ;; *) exit 4;; esac"#, "touch \"$(.venv/bin/python -c 'import sysconfig; print(sysconfig.get_paths()[\"purelib\"])')/added.py\""])
        .expect("the venv's packages are there, run by the copy's own Python");
    assert!(!Path::new(&site).join("added.py").exists(), "installing in the check's venv changes nothing here");
    let _ = std::fs::remove_dir_all(checks.parent().unwrap());
}
