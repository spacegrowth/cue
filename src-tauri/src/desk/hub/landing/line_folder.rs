//! Where an item's steps after landing run when its Desk sends finished work to a branch of its own (#1746, the
//! "branch for finished work" setting, #1190). They run on that branch, as they run on main for any other Desk: in the
//! project's folder when it's on that branch, else in a folder Cue keeps for the branch inside the repository's git
//! folder (`cue-line-<branch>`), put at the branch's tip before each run, the project's own folder never touched.
//! Kept between runs, so what a build leaves there (its caches) is there next time. The same on a machine the Desk lands
//! on (`there_cd`).

use crate::desk::hub::landing::git::{git, git_said};
use crate::desk::hub::landing::main_line::main_checkout;

/// The name of the folder Cue keeps for branch `line`: its slashes made dashes.
fn folder_name(line: &str) -> String {
    let safe: String = line.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' }).collect();
    format!("cue-line-{safe}")
}

/// The folder `repo`'s steps after landing run in for work landed on `line` ("" for the main line: the project's own
/// folder, as ever). On a branch the project's folder isn't on, Cue's folder for it, at the branch's tip now. Err: why
/// it couldn't be made ready, in plain words with git's.
pub(crate) fn steps_folder(repo: &str, line: &str) -> Result<String, String> {
    if line.is_empty() {
        return Ok(repo.to_string());
    }
    let (top, on) = main_checkout(repo).ok_or("Cue can't read the project's folder")?;
    if on == line {
        return Ok(top);
    }
    let tip = crate::desk::hub::landing::in_place::line_head(&top, line).ok_or_else(|| format!("Cue can't read {line}"))?;
    let common = git("", &top, &[], &["rev-parse", "--git-common-dir"]).map(|s| s.trim().to_string()).ok_or("Cue can't read the project's git folder")?;
    let common = if std::path::Path::new(&common).is_absolute() { std::path::PathBuf::from(common) } else { std::path::Path::new(&top).join(common) };
    let folder = common.join(folder_name(line));
    let path = folder.to_string_lossy().to_string();
    let ready = if folder.join(".git").exists() {
        git_said("", &path, &[], &["checkout", "-q", "--detach", "--force", &tip])
    } else {
        let _ = git("", &top, &[], &["worktree", "prune"]);
        git_said("", &top, &[], &["worktree", "add", "-q", "--detach", &path, &tip])
    };
    ready.map(|_| path).map_err(|e| crate::desk::hub::landing::git::because(format!("Cue couldn't put a folder on {line} to run its steps in"), &e))
}

/// `steps` run in order in `repo`'s folder for `line` (`steps_folder`), `seen` told of each as it starts; a folder
/// that can't be put on `line` stops them before the first.
pub(crate) fn run_steps_on(repo: &str, line: &str, steps: &[String], seen: &dyn Fn(&str)) -> Result<(), crate::desk::lands::StepFailed> {
    match steps_folder(repo, line) {
        Ok(folder) => crate::desk::lands::run_steps_seen(&folder, steps, seen),
        Err(why) => Err(crate::desk::lands::StepFailed { step: steps.first().map(|s| crate::desk::lands::step_name(s).to_string()).unwrap_or_default(), why, ..Default::default() }),
    }
}

/// The shell lines that move a script run in the project's folder on a machine (`cd`'d there already) onto branch
/// `line` for its steps after landing, as `steps_folder` does here: nothing for "" or when the folder is on it.
/// Says "error" and why, and stops, when it can't.
pub(crate) fn there_cd(line: &str) -> String {
    if line.is_empty() {
        return String::new();
    }
    let q = crate::safe_git::sh_quote;
    format!(
        r#"if [ "$(git symbolic-ref -q --short HEAD)" != {b} ]; then
  lx=$(git rev-parse --git-common-dir); case "$lx" in /*) ;; *) lx="$(pwd)/$lx";; esac
  lf="$lx/{name}"
  if [ -e "$lf/.git" ]; then git -C "$lf" checkout -q --detach --force "refs/heads/"{b} >/dev/null 2>&1 </dev/null; else git worktree prune >/dev/null 2>&1; git worktree add -q --detach "$lf" "refs/heads/"{b} >/dev/null 2>&1 </dev/null; fi || {{ echo error; echo "Cue couldn't put a folder on "{b}" to run its steps in"; exit 0; }}
  cd "$lf"
fi
"#,
        b = q(line),
        name = folder_name(line),
    )
}

impl crate::hub::Hub {
    /// The Desk's branch item `id` landed on ("" for the main line): `Finish::line`.
    pub(crate) fn item_line(&self, id: &str) -> String {
        self.read(|st| st.desk.item(id).and_then(|i| i.finish.as_ref()).map(|f| f.line.clone())).unwrap_or_default()
    }

    /// The branch of `top` item `id`'s work landed on: its Desk's own (#1746), else the main line (`main_ref`).
    pub(crate) fn item_line_ref(&self, id: &str, top: &str) -> Option<String> {
        Some(self.item_line(id)).filter(|l| !l.is_empty()).or_else(|| crate::desk::hub::landing::main_line::main_ref(top))
    }

    /// The tip of `top`'s line item `id` landed on: its Desk's branch, else the main line's (`in_place::main_head`).
    pub(crate) fn item_line_head(&self, id: &str, top: &str) -> Option<String> {
        crate::desk::hub::landing::in_place::line_head(top, &self.item_line(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(dir: &std::path::Path, args: &[&str]) -> String {
        let out = std::process::Command::new(crate::safe_git::git_bin()).arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", "/dev/null").output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn steps_on_a_branch_the_folder_isnt_on_run_in_a_folder_at_its_tip_and_the_project_folder_stays() {
        let p = std::env::temp_dir().join(format!("cue-line-folder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        let p = std::fs::canonicalize(&p).unwrap();
        g(&p, &["init", "-q", "-b", "main"]);
        std::fs::write(p.join("a.txt"), "main\n").unwrap();
        g(&p, &["add", "a.txt"]);
        g(&p, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-q", "-m", "start"]);
        g(&p, &["branch", "ship"]);
        let repo = p.to_string_lossy().to_string();
        assert_eq!(steps_folder(&repo, "").unwrap(), repo, "the main line: the project's folder");
        let one = steps_folder(&repo, "ship").unwrap();
        assert_ne!(one, repo);
        assert_eq!(std::fs::read_to_string(std::path::Path::new(&one).join("a.txt")).unwrap(), "main\n");
        // The branch moves on (an item landed there): the next run's folder is at its new tip, the same folder.
        g(&p, &["switch", "-q", "ship"]);
        std::fs::write(p.join("a.txt"), "ship\n").unwrap();
        g(&p, &["-c", "user.email=t@example.com", "-c", "user.name=T", "commit", "-qam", "landed"]);
        g(&p, &["switch", "-q", "main"]);
        let two = steps_folder(&repo, "ship").unwrap();
        assert_eq!(two, one, "kept between runs");
        assert_eq!(std::fs::read_to_string(std::path::Path::new(&two).join("a.txt")).unwrap(), "ship\n", "at the branch's tip");
        assert_eq!(std::fs::read_to_string(p.join("a.txt")).unwrap(), "main\n", "the project's folder untouched");
        assert_eq!(g(&p, &["branch", "--show-current"]), "main");
        // On the branch itself: the project's folder.
        g(&p, &["switch", "-q", "-f", "ship"]);
        assert_eq!(steps_folder(&repo, "ship").unwrap(), repo);
        let _ = std::fs::remove_dir_all(&p);
    }
}
