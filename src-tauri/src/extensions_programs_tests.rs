//! An extension's program that misbehaves (stability plan §4, Extensions / actions): one that prints far
//! more than an answer carries, and one that never exits.

use super::*;

/// Extension `tools` switched on, allowed `programs`, in a Cue folder of its own while this lives.
struct Tools {
    dir: PathBuf,
    _g: std::sync::MutexGuard<'static, ()>,
}

impl Tools {
    fn on(programs: &[&str]) -> Self {
        let g = crate::db::test_turn();
        let dir = std::env::temp_dir().join(format!("cue-ext-faults-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("extensions/tools")).unwrap();
        std::env::set_var("CUE_HOME", &dir);
        let manifest = json!({"tab": "T", "capabilities": ["programs.run"], "programs": programs});
        std::fs::write(dir.join("extensions/tools/manifest.json"), manifest.to_string()).unwrap();
        enable("tools", true).unwrap();
        Tools { dir, _g: g }
    }

    fn run(&self, program: &str, args: &[&str]) -> Result<Value, String> {
        run_program("tools", program, &args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), None)
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        std::env::remove_var("CUE_HOME");
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// 10 MB printed: the page gets the first 4 MB and the exit code, not all of it.
#[test]
fn a_program_printing_10_mb_gives_back_its_first_4_mb() {
    let t = Tools::on(&["head"]);
    let out = t.run("head", &["-c", "10485760", "/dev/zero"]).unwrap();
    assert_eq!(out["code"], 0);
    assert_eq!(out["stdout"].as_str().unwrap().len(), 4 << 20);
}

/// A program that never exits is stopped at the limit and says so, in the answer and the log.
#[test]
fn a_program_that_never_exits_is_stopped_at_the_limit() {
    let t = Tools::on(&["sleep"]);
    let t0 = Instant::now();
    assert_eq!(t.run("sleep", &["600"]), Err("sleep took too long".into()));
    assert!(t0.elapsed() < PROGRAM_LIMIT + std::time::Duration::from_secs(2), "{:?}", t0.elapsed());
    assert!(activity("tools", 5).iter().any(|l| l.contains("ran sleep 600 -> stopped (took too long)")));
}

/// Programs are found only in the Mac's and Homebrew's folders, never through PATH, and run only from where they
/// were when you approved them.
#[test]
fn a_program_runs_only_from_where_it_was_when_approved() {
    // /bin/ls on a Mac; Linux has it in /usr/bin too, which comes first.
    let ls = installed("ls");
    assert!(ls == Some(PathBuf::from("/bin/ls")) || ls == Some(PathBuf::from("/usr/bin/ls")), "{ls:?}");
    let ls = ls.unwrap().to_string_lossy().to_string();
    // Something only a PATH folder has (the test's own build folder) is never found.
    let me = std::env::current_exe().unwrap();
    let mine = me.file_name().unwrap().to_str().unwrap();
    assert_eq!(installed(mine), None, "not looked for outside the fixed folders");

    let t = Tools::on(&["ls", "uname"]);
    let at = approval("tools")["paths"].clone();
    assert_eq!(at["ls"], json!(ls), "where it was, kept with the approval");
    assert!(t.run("ls", &[]).is_ok());
    // Found somewhere else now than when approved: refused until approved again.
    approve_with(|a| a["paths"]["ls"] = json!("/opt/homebrew/bin/ls"));
    assert!(t.run("ls", &[]).unwrap_err().contains("not the one you approved"));
    assert!(activity("tools", 5).iter().any(|l| l.contains(&format!("asked to run ls -> refused (now {ls}"))));
    assert!(t.run("uname", &[]).is_ok(), "the others still run");
    enable("tools", false).unwrap();
    enable("tools", true).unwrap();
    assert!(t.run("ls", &[]).is_ok(), "approved again where it is now");
    // An approval from before paths were kept runs what the fixed folders have.
    approve_with(|a| a["paths"] = Value::Null);
    assert!(t.run("ls", &[]).is_ok());
}

/// What you approved for `tools`, changed by `f`, as if saved so.
fn approve_with(f: impl FnOnce(&mut Value)) {
    crate::config::update_with("extensions.tools", |c| {
        let mut a = c["extensions"]["tools"].clone();
        f(&mut a);
        Ok((Some(a), ()))
    })
    .unwrap();
}
