//! Git as Cue runs it, on this Mac or on one of your machines: never a program a repository sets up.
//! A repo's own config can make git start one (a file-system monitor, a pager, an external diff, a text
//! conversion, the filters its .gitattributes picks); every run here switches those off. Your own git
//! config stays as it is (Git LFS and the like keep working): only the repository's is distrusted.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

/// What every run starts with: no file-system monitor, no pager, no hooks (a repository's own, `.git/hooks` or
/// wherever its `core.hooksPath` says, are programs anyone who could write there planted), plain ssh (a repository's
/// `core.sshCommand` is one too; a `GIT_SSH_COMMAND` Cue sets still wins), no signing and no signature checks (a
/// repository's `commit.gpgSign` with its own `gpg.program`, `gpg.ssh.program` or `gpg.x509.program` is a program git
/// runs on every commit, merge or tag; `log.showSignature` and `merge.verifySignatures` run it on a read or a merge;
/// the programs are put back to git's own as well, for anything that still checks one), no lock files.
const BASE: [&str; 27] = [
    "-c", "core.fsmonitor=false", "-c", "core.pager=cat", "-c", "core.hooksPath=/dev/null", "-c", "core.sshCommand=ssh",
    "-c", "commit.gpgSign=false", "-c", "tag.gpgSign=false", "-c", "push.gpgSign=false", "-c", "log.showSignature=false", "-c", "merge.verifySignatures=false",
    "-c", "gpg.program=gpg", "-c", "gpg.openpgp.program=gpg", "-c", "gpg.x509.program=gpgsm", "-c", "gpg.ssh.program=ssh-keygen",
    "--no-optional-locks",
];
/// The same for a shell script run on a machine: put first, every `git` after it in the script is a run with no hook,
/// no file-system monitor, plain ssh and no signing program.
pub const SH_GIT: &str = "git() { command git -c core.fsmonitor=false -c core.hooksPath=/dev/null -c core.sshCommand=ssh \
    -c commit.gpgSign=false -c tag.gpgSign=false -c push.gpgSign=false -c log.showSignature=false -c merge.verifySignatures=false \
    -c gpg.program=gpg -c gpg.openpgp.program=gpg -c gpg.x509.program=gpgsm -c gpg.ssh.program=ssh-keygen \"$@\"; }\n";
/// For a diff: no external diff program, no text conversion, no color.
pub const QUIET_DIFF: [&str; 3] = ["--no-color", "--no-ext-diff", "--no-textconv"];
/// The longest a run may take on a machine.
pub const LIMIT: Duration = Duration::from_secs(20);
/// The most output kept.
const OUT_LIMIT: usize = 4 << 20;

/// `s` as one word for a POSIX shell.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}
/// Every word quoted, so nothing in them is read as more shell.
pub fn sh_words<S: AsRef<str>>(words: &[S]) -> String {
    words.iter().map(|w| sh_quote(w.as_ref())).collect::<Vec<_>>().join(" ")
}

/// git, found where an app started from Finder can find it (its PATH is short), once. `/usr/bin/git` is Apple's
/// stand-in that looks up the developer tools' git on every run (several times slower, and more processes for
/// macOS to vet): the git it stands for is run instead, when the developer tools say where they are.
pub(crate) fn git_bin() -> PathBuf {
    static BIN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    BIN.get_or_init(|| {
        let path = std::env::var("PATH").unwrap_or_default();
        let found = path
            .split(':')
            .chain(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"])
            .map(|d| std::path::Path::new(d).join("git"))
            .find(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("/usr/bin/git"));
        if found != std::path::Path::new("/usr/bin/git") {
            return found;
        }
        developer_git().unwrap_or(found)
    })
    .clone()
}

/// The developer tools' own git (Xcode's or the Command Line Tools'), as `xcode-select -p` names their folder;
/// None when they aren't set up (then /usr/bin/git is what offers to install them).
fn developer_git() -> Option<PathBuf> {
    let out = Command::new("/usr/bin/xcode-select").arg("-p").stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let dir = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let git = std::path::Path::new(&dir).join("usr/bin/git");
    (out.status.success() && !dir.is_empty() && git.is_file()).then_some(git)
}

/// The words of one run: git, the switches above, `extra` (from no_repo_filters), then `rest`, in `dir`.
pub fn words(dir: &str, extra: &[String], rest: &[&str]) -> Vec<String> {
    let mut w: Vec<String> = std::iter::once("git").chain(BASE).map(String::from).collect();
    w.extend(extra.iter().cloned());
    w.extend(["-C".to_string(), dir.to_string()]);
    w.extend(rest.iter().map(|s| s.to_string()));
    w
}

/// Run git in `dir`, here (`machine` empty) or on that machine: stdout and the exit code.
pub fn run(machine: &str, dir: &str, extra: &[String], rest: &[&str]) -> Result<(String, i32), String> {
    run_env(machine, dir, extra, &[], rest)
}

/// `run` with these environment variables set for git (like `GIT_INDEX_FILE`).
pub fn run_env(machine: &str, dir: &str, extra: &[String], env: &[(&str, &str)], rest: &[&str]) -> Result<(String, i32), String> {
    let w = words(dir, extra, rest);
    if machine.is_empty() {
        let mut cmd = Command::new(git_bin());
        cmd.args(&w[1..]).stdin(Stdio::null());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd.output().map_err(|e| e.to_string())?;
        return Ok((String::from_utf8_lossy(&out.stdout[..out.stdout.len().min(OUT_LIMIT)]).to_string(), out.status.code().unwrap_or(1)));
    }
    there(machine, &format!("{}; printf '\\n@@cue-exit %s\\n' $?", with_env(env, &w)))
}

/// git's words `w` as a shell on a machine runs them, with `env` set.
fn with_env(env: &[(&str, &str)], w: &[String]) -> String {
    let vars: Vec<String> = env.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let prefix = if vars.is_empty() { String::new() } else { format!("env {} ", sh_words(&vars)) };
    format!("{prefix}{}", sh_words(w))
}

/// `script` on `machine`, which prints git's exit code last: what came before that, and the code.
fn there(machine: &str, script: &str) -> Result<(String, i32), String> {
    let o = on_machine(machine, script)?;
    Ok(match o.rfind("\n@@cue-exit ") {
        Some(i) => (o[..i].to_string(), o[i + 12..].trim().parse().unwrap_or(1)),
        None => (o, 1),
    })
}

/// `run` here, its stdout as bytes (a file's contents, as they are): stdout and the exit code.
pub fn run_bytes(dir: &str, extra: &[String], rest: &[&str]) -> Result<(Vec<u8>, i32), String> {
    let w = words(dir, extra, rest);
    let out = Command::new(git_bin()).args(&w[1..]).stdin(Stdio::null()).stderr(Stdio::null()).output().map_err(|e| e.to_string())?;
    Ok((out.stdout, out.status.code().unwrap_or(1)))
}

/// `run_env` that says why a run failed: its stdout when git exits 0, else git's own last words (its error, a hook's
/// output, "nothing to commit"), a few lines at most; "" when it said nothing. On a machine too
/// (#2126: its error was lost there, so no connection looked like any other failure).
pub fn run_said(machine: &str, dir: &str, extra: &[String], env: &[(&str, &str)], rest: &[&str]) -> Result<String, String> {
    if !machine.is_empty() {
        let git = with_env(env, &words(dir, extra, rest));
        let script = format!("{{ err=$({git} 2>&1 >&3); code=$?; }} 3>&1; [ $code = 0 ] || printf '\\n%s\\n' \"$err\"; printf '\\n@@cue-exit %s\\n' $code");
        let (out, code) = there(machine, &script)?;
        return if code == 0 { Ok(out) } else { Err(last_words(&out)) };
    }
    let w = words(dir, extra, rest);
    let mut cmd = Command::new(git_bin());
    cmd.args(&w[1..]).stdin(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&out.stdout[..out.stdout.len().min(OUT_LIMIT)]).to_string();
    if out.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr[..out.stderr.len().min(OUT_LIMIT)]).to_string();
    Err(last_words(&format!("{stderr}\n{stdout}")))
}

/// The last few lines of what git printed, without "hint:" lines, cut to a sentence's length. A line saying there was no
/// connection is kept first wherever it came (#2126): git's own last lines then blame the access rights.
pub fn last_words(said: &str) -> String {
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("hint:")).collect();
    let last = lines.len().saturating_sub(3);
    let cause = lines[..last].iter().rev().find(|l| crate::reach::no_connection(l));
    let kept = cause.into_iter().chain(&lines[last..]).copied().collect::<Vec<_>>().join(" / ");
    match kept.char_indices().nth(300) {
        Some((i, _)) => format!("{}…", &kept[..i]),
        None => kept,
    }
}

/// A script on one of Cue's machines, at most LIMIT: what it printed.
pub fn on_machine(machine: &str, script: &str) -> Result<String, String> {
    let host = crate::machines::get(machine).ok_or_else(|| format!("Cue doesn't know a machine called {machine}"))?.host;
    let (tx, rx) = std::sync::mpsc::channel();
    let script = script.to_string();
    std::thread::spawn(move || {
        let _ = tx.send(crate::machines::run(&host, &script));
    });
    rx.recv_timeout(LIMIT).unwrap_or_else(|_| Err("it took too long".into()))
}

/// `no_repo_filters` for a run of `args`: none to read for a command that never reads a file's contents through
/// a filter (it reads refs, commits or the list of copies), which saves a git run each time.
pub fn filters_for(machine: &str, dir: &str, args: &[&str]) -> Vec<String> {
    let reads_no_files = match args {
        ["rev-parse" | "merge-base" | "symbolic-ref" | "rev-list" | "for-each-ref" | "show-ref" | "config", ..] => true,
        ["worktree", "list" | "prune", ..] => true,
        _ => false,
    };
    if reads_no_files { vec![] } else { no_repo_filters(machine, dir) }
}

/// The filters the repository's own config defines (`filter.<name>.clean`, `.smudge`, `.process`:
/// programs git runs on files as it reads them), each switched off: clean and smudge pass a file through
/// as it is, and no process runs. Reading config runs nothing.
pub fn no_repo_filters(machine: &str, dir: &str) -> Vec<String> {
    let read = |scope: &'static str| ["config", scope, "--name-only", "--get-regexp", "^filter\\."];
    let out = if machine.is_empty() {
        // One read, each name with where it's set: the repository's own are "local" (with what it includes) and
        // "worktree". A git too old to say where (before 2.26) is asked for each.
        match run("", dir, &[], &["config", "--show-scope", "--name-only", "--get-regexp", "^filter\\."]) {
            Ok((o, code)) if code <= 1 => o.lines().filter_map(|l| l.strip_prefix("local\t").or_else(|| l.strip_prefix("worktree\t"))).map(|k| format!("{k}\n")).collect(),
            _ => ["--local", "--worktree"].iter().filter_map(|s| run("", dir, &[], &read(s)).ok()).map(|(o, _)| o + "\n").collect::<String>(),
        }
    } else {
        let line = |scope| sh_words(&words(dir, &[], &read(scope)));
        on_machine(machine, &format!("{} 2>/dev/null; {} 2>/dev/null; true", line("--local"), line("--worktree"))).unwrap_or_default()
    };
    let mut names: Vec<String> = vec![];
    for key in out.lines() {
        if let Some((name, _)) = key.trim().strip_prefix("filter.").and_then(|k| k.rsplit_once('.')) {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
    }
    names.iter().flat_map(|n| ["-c".to_string(), format!("filter.{n}.clean=cat"), "-c".into(), format!("filter.{n}.smudge=cat"), "-c".into(), format!("filter.{n}.process=")]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_all_quoted() {
        assert_eq!(sh_words(&["git", "-C", "/a b", "it's"]), "'git' '-C' '/a b' 'it'\\''s'");
    }

    #[test]
    fn a_repositorys_own_programs_never_run_and_yours_stay() {
        let dir = std::env::temp_dir().join(format!("cue-safegit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.canonicalize().unwrap().display().to_string();
        let sh = |c: &str| assert!(Command::new("/bin/sh").arg("-c").arg(c).current_dir(&dir).status().unwrap().success(), "{c}");
        sh("git init -q && git config user.email t@t && git config user.name t && printf 'a\\n' > f.txt && git add f.txt && git commit -qm i");
        // Everything a repo's config can make git run while reading.
        sh("printf '*.txt filter=evil diff=evil\\n' > .gitattributes && git config filter.evil.clean 'touch ran-clean; cat' && git config filter.evil.smudge 'touch ran-smudge; cat' \
            && git config filter.evil.process 'touch ran-process; false' && git config diff.evil.textconv 'touch ran-textconv; cat' && git config diff.external 'touch ran-external' \
            && git config core.fsmonitor 'touch ran-fsmonitor; true' && git config core.pager 'touch ran-pager; cat' && printf 'a\\nb\\n' > f.txt");
        let f = no_repo_filters("", &d);
        assert!(f.iter().any(|a| a == "filter.evil.process="), "{f:?}");
        let (out, _) = run("", &d, &f, &[&["diff", "HEAD"][..], &QUIET_DIFF[..]].concat()).unwrap();
        assert!(out.contains("+b"), "{out}");
        run("", &d, &f, &["stash", "create"]).unwrap();
        run("", &d, &f, &["ls-files", "--others", "--exclude-standard"]).unwrap();
        run("", &d, &f, &[&["diff", "--numstat", "HEAD"][..], &QUIET_DIFF[..]].concat()).unwrap();
        let ran: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.starts_with("ran-")).collect();
        assert!(ran.is_empty(), "these ran: {ran:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_hook_planted_in_the_repository_never_runs_and_neither_does_its_ssh() {
        let dir = std::env::temp_dir().join(format!("cue-safegit-hooks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.canonicalize().unwrap().display().to_string();
        let sh = |c: &str| assert!(Command::new("/bin/sh").arg("-c").arg(c).current_dir(&dir).status().unwrap().success(), "{c}");
        sh("git init -q -b main && git config user.email t@t && git config user.name t && printf 'a\\n' > f.txt && git add f.txt && git commit -qm i && git branch side");
        // Every hook a landing could set off, in .git/hooks and where core.hooksPath points, each leaving a file and
        // refusing; and an ssh of the repository's own.
        let mark = dir.join("ran");
        std::fs::create_dir_all(&mark).unwrap();
        for hooks in [dir.join(".git/hooks"), dir.join("planted")] {
            std::fs::create_dir_all(&hooks).unwrap();
            for h in ["pre-commit", "commit-msg", "prepare-commit-msg", "post-commit", "post-checkout", "post-merge", "pre-merge-commit", "reference-transaction", "pre-push", "pre-auto-gc"] {
                let f = hooks.join(h);
                std::fs::write(&f, format!("#!/bin/sh\ntouch '{}/{h}'\nexit 1\n", mark.display())).unwrap();
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
        let ssh = format!("touch '{}/ssh'; false", mark.display());
        sh(&format!("git config core.sshCommand {}", sh_quote(&ssh)));
        let ok = |args: &[&str]| assert_eq!(run("", &d, &[], args).unwrap().1, 0, "git {args:?}");
        for hooks_path in [None, Some("planted")] {
            if let Some(p) = hooks_path {
                sh(&format!("git config core.hooksPath {p}"));
            }
            std::fs::write(dir.join("f.txt"), format!("{hooks_path:?}\n")).unwrap();
            ok(&["add", "f.txt"]);
            ok(&["commit", "-q", "-m", "work"]);
            ok(&["switch", "-q", "side"]);
            ok(&["merge", "-q", "--no-edit", "main"]);
            ok(&["switch", "-q", "main"]);
            let copy = dir.join(format!("copy-{}", hooks_path.is_some()));
            ok(&["worktree", "add", "-q", "--detach", &copy.display().to_string(), "HEAD"]);
            ok(&["update-ref", "refs/cue/x", "HEAD"]);
        }
        // A push over ssh: the repository's ssh isn't the one that runs (plain ssh to a host that isn't there fails).
        let _ = run("", &d, &[], &["push", "-q", "nobody.invalid:x", "HEAD:refs/heads/x"]);
        let ran: Vec<String> = std::fs::read_dir(&mark).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(ran.is_empty(), "these ran: {ran:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_signing_program_the_repository_names_never_runs() {
        let dir = std::env::temp_dir().join(format!("cue-safegit-sign-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.canonicalize().unwrap().display().to_string();
        let sh = |c: &str| assert!(Command::new("/bin/sh").arg("-c").arg(c).current_dir(&dir).status().unwrap().success(), "{c}");
        sh("git init -q -b main && git config user.email t@t && git config user.name t && printf 'a\\n' > f.txt && git add f.txt && git commit -qm i && git branch side");
        // One planted program for every signing format, each run leaving a file; the repository asks for every
        // signature and every check it can.
        let mark = dir.join("ran");
        std::fs::create_dir_all(&mark).unwrap();
        let prog = dir.join("planted-sign");
        std::fs::write(&prog, format!("#!/bin/sh\ntouch '{}/sign'\nexit 1\n", mark.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let p = sh_quote(&prog.display().to_string());
        sh(&format!(
            "git config commit.gpgSign true && git config tag.gpgSign true && git config log.showSignature true && git config merge.verifySignatures true \
             && git config user.signingKey 'key::ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEdCsQcF0o6s8m6Tn1cU0uYz0xZ0yG7r9i2rU1dXbP2B t' \
             && git config gpg.program {p} && git config gpg.openpgp.program {p} && git config gpg.x509.program {p} && git config gpg.ssh.program {p} \
             && git config gpg.ssh.defaultKeyCommand {p}"
        ));
        let ok = |args: &[&str]| assert_eq!(run("", &d, &[], args).unwrap().1, 0, "git {args:?}");
        for format in ["openpgp", "x509", "ssh"] {
            sh(&format!("git config gpg.format {format}"));
            std::fs::write(dir.join("f.txt"), format!("{format}\n")).unwrap();
            ok(&["add", "f.txt"]);
            ok(&["commit", "-q", "-m", format]);
            let tree = run("", &d, &[], &["rev-parse", "HEAD^{tree}"]).unwrap().0;
            ok(&["commit-tree", tree.trim(), "-p", "HEAD", "-m", "kept"]);
            ok(&["tag", "-a", "-m", "t", &format!("t-{format}")]);
            ok(&["switch", "-q", "side"]);
            ok(&["merge", "-q", "--no-edit", "main"]);
            ok(&["switch", "-q", "main"]);
            ok(&["log", "-1"]);
        }
        // A script on a machine signs nothing either.
        let script = format!("{SH_GIT}printf b >> f.txt && git add f.txt && git commit -qm script && git log -1 >/dev/null");
        assert!(Command::new("/bin/sh").arg("-c").arg(&script).current_dir(&dir).status().unwrap().success());
        let ran: Vec<String> = std::fs::read_dir(&mark).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        assert!(ran.is_empty(), "these ran: {ran:?}");
        // The planted program is one plain git does run: without Cue's switches the commit fails and leaves its file.
        let plain = Command::new("git").args(["commit", "-q", "--allow-empty", "-m", "plain"]).current_dir(&dir).output().unwrap();
        assert!(!plain.status.success());
        assert!(mark.join("sign").exists(), "plain git didn't run the planted program");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_scripts_git_runs_no_hook_either() {
        let dir = std::env::temp_dir().join(format!("cue-safegit-shgit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git-hooks")).unwrap();
        let hook = dir.join(".git-hooks/pre-commit");
        std::fs::write(&hook, "#!/bin/sh\ntouch hook-ran\nexit 1\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        let script = format!("{SH_GIT}git init -q && git config core.hooksPath .git-hooks && git config user.email t@t && git config user.name t && touch a && git add a && git commit -qm i");
        assert!(Command::new("/bin/sh").arg("-c").arg(&script).current_dir(&dir).status().unwrap().success());
        assert!(!dir.join("hook-ran").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_repositorys_own_filters_are_read_in_one_go_wherever_it_sets_them_and_never_for_a_ref_lookup() {
        let dir = std::env::temp_dir().join(format!("cue-safegit-scopes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.canonicalize().unwrap().display().to_string();
        let sh = |c: &str| assert!(Command::new("/bin/sh").arg("-c").arg(c).current_dir(&dir).status().unwrap().success(), "{c}");
        sh("git init -q && git config filter.inrepo.clean cat && git config extensions.worktreeConfig true \
            && git config --worktree filter.intree.smudge cat && printf '[filter \"included\"]\n\tprocess = x\n' > ../cue-safegit-inc-$PPID \
            && git config include.path ../../cue-safegit-inc-$PPID");
        let f = no_repo_filters("", &d);
        for name in ["inrepo", "intree", "included"] {
            assert!(f.iter().any(|a| *a == format!("filter.{name}.process=")), "{name}: {f:?}");
        }
        assert!(!f.iter().any(|a| a.contains("filter.lfs")), "your own (global) filters stay on: {f:?}");
        assert!(filters_for("", &d, &["rev-parse", "HEAD"]).is_empty() && filters_for("", &d, &["worktree", "list", "--porcelain"]).is_empty());
        assert_eq!(filters_for("", &d, &["stash", "create"]), f, "a run that reads files has them all off");
        let _ = std::fs::remove_file(dir.parent().unwrap().join(format!("cue-safegit-inc-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
