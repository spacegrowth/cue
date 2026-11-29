//! A Desk's Tests setting kept, not just asked for (#942). Each item's brief says how much to test (desk/mod.rs
//! `tests_rule`), and sessions still ran every test. So the agent's PreToolUse hook (hook.rs `guard`) sends a shell
//! command that runs tests to Cue, and Cue stops one the setting of the Desk whose item the session holds rules out
//! (hub/guard.rs): with None, any test run; with Only what changed, a run of a whole suite (one that names no test file
//! and no filter). Its words say why, and the session carries on without it. A session not holding a Desk item, and
//! Cue's own runs (its check before landing and its full run after it, which never go through a session's hook), are
//! never stopped.
//!
//! Test runners are read by their words, for any project: cargo test and nextest, npm/pnpm/yarn/bun test and a
//! package's test scripts, playwright, jest, vitest, mocha, node --test, pytest, go test, deno, swift, rspec, mvn,
//! gradle, dotnet, make test, and test scripts (tests/run.sh, run-tests.sh and the like).

/// One test run in a shell command: its words as typed, and whether it runs a whole suite (names no test file and no
/// filter).
#[derive(Debug, PartialEq)]
pub struct Run {
    pub what: String,
    pub full: bool,
}

/// Programs that run the command after them (`time cargo test`, `env X=1 npx jest`); with how many of their own
/// words come before it (`timeout 600 …`).
const WRAPPERS: &[(&str, usize)] = &[("time", 0), ("nice", 0), ("env", 0), ("command", 0), ("exec", 0), ("caffeinate", 0), ("timeout", 1), ("gtimeout", 1)];

/// `command`'s parts (split at unquoted `&&`, `||`, `;`, `|`, new lines, brackets and backticks), each as its words
/// with quotes taken off. A quoted `;` stays in its word, so a commit message saying "cargo test" is no test run.
fn parts(command: &str) -> Vec<Vec<String>> {
    let mut out = vec![];
    let (mut words, mut word, mut quote, mut has) = (Vec::<String>::new(), String::new(), None::<char>, false);
    let end_word = |words: &mut Vec<String>, word: &mut String, has: &mut bool| {
        if *has {
            words.push(std::mem::take(word));
        }
        *has = false;
    };
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => {
                if let Some(n) = chars.next() {
                    word.push(n);
                }
            }
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                has = true;
            }
            (None, '\\') => {
                // A backslash before a new line joins the lines; before anything else it's that character.
                match chars.next() {
                    Some('\n') | None => {}
                    Some(n) => {
                        word.push(n);
                        has = true;
                    }
                }
            }
            (None, '&' | '|' | ';' | '\n' | '(' | ')' | '`') => {
                end_word(&mut words, &mut word, &mut has);
                if !words.is_empty() {
                    out.push(std::mem::take(&mut words));
                }
            }
            (None, c) if c.is_whitespace() => end_word(&mut words, &mut word, &mut has),
            (None, c) => {
                word.push(c);
                has = true;
            }
        }
    }
    end_word(&mut words, &mut word, &mut has);
    if !words.is_empty() {
        out.push(words);
    }
    out
}

/// The program a part runs and its words after it: env settings (`CUE_FULL_RUN=1`), wrappers (`time`, `timeout 600`)
/// and a shell running a script (`bash tests/run.sh`) taken off the front.
fn program(words: &[String]) -> &[String] {
    let mut w = words;
    loop {
        match w.first().map(String::as_str) {
            Some(first) if first.contains('=') && !first.starts_with('-') && !first.starts_with('/') && !first.starts_with('.') => w = &w[1..],
            Some(first) if WRAPPERS.iter().any(|(n, _)| *n == base(first)) => {
                let skip = WRAPPERS.iter().find(|(n, _)| *n == base(first)).map_or(0, |(_, k)| *k);
                // Their own flags too (`env -i`, `nice -n 5`, `caffeinate -i`).
                let mut i = 1;
                while w.get(i).is_some_and(|a| a.starts_with('-')) {
                    i += 1;
                }
                w = w.get(i + skip..).unwrap_or(&[]);
            }
            Some("sh" | "bash" | "zsh") if w.get(1).is_some_and(|a| !a.starts_with('-')) => w = &w[1..],
            _ => return w,
        }
    }
}

/// The programs shell `command` starts (#1021, desk/hub/landing/fit.rs): each part's first word past settings and
/// wrappers (`X=1`, `time`, `sh`), the shell's own words left out. A script by its path, as written (`tests/run.sh`).
pub fn programs(command: &str) -> Vec<String> {
    const SHELL: &[&str] = &["cd", "export", "set", "unset", "true", "false", "echo", "printf", "test", "[", "[[", "exit", "source", ".", ":", "if", "then", "else", "elif", "fi", "for", "do", "done", "while", "until", "case", "esac", "read", "shift", "local", "return", "eval", "{", "}", "!", "pushd", "popd", "wait", "trap", "umask", "ulimit", "type", "alias"];
    let mut out: Vec<String> = Vec::new();
    for p in parts(command) {
        if let Some(first) = program(&p).first().filter(|f| !SHELL.contains(&f.as_str()) && !f.is_empty()) {
            if !out.contains(first) {
                out.push(first.clone());
            }
        }
    }
    out
}

/// A path's last part.
fn base(w: &str) -> &str {
    w.rsplit('/').next().unwrap_or(w)
}

/// Whether word `w` names a test file (or one test in it, `file::test`, `file:12`) rather than a folder.
fn names_file(w: &str) -> bool {
    if w.starts_with('-') {
        return false;
    }
    let w = w.split("::").next().unwrap_or(w);
    let w = w.split_once(':').map_or(w, |(f, line)| if line.chars().all(|c| c.is_ascii_digit()) { f } else { w });
    let name = base(w.trim_end_matches('/'));
    name.contains('.') && !name.starts_with('.') && !name.ends_with("...") && name.rsplit('.').next().is_some_and(|ext| ext.chars().all(|c| c.is_ascii_alphanumeric()) && !ext.is_empty())
}

/// The words of `args` that aren't flags or a flag's value (`flags_with_value`: the flags that take the word after
/// them), up to `--` (with `stop`).
fn positional<'a>(args: &'a [String], flags_with_value: &[&str], stop: bool) -> Vec<&'a str> {
    let mut out = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--" {
            if stop {
                break;
            }
        } else if a.starts_with('-') {
            if !a.contains('=') && flags_with_value.contains(&a) {
                i += 1;
            }
        } else {
            out.push(a);
        }
        i += 1;
    }
    out
}

/// Whether any of `flags` is among `args` (as `-k x` or `-k=x` / `--grep=x`).
fn has_flag(args: &[String], flags: &[&str]) -> bool {
    args.iter().any(|a| flags.iter().any(|f| a == f || a.starts_with(&format!("{f}="))))
}

/// The words after `--`.
fn after_dashes(args: &[String]) -> &[String] {
    args.iter().position(|a| a == "--").map_or(&[], |i| &args[i + 1..])
}

/// cargo's flags that take a value.
const CARGO_VALUE: &[&str] = &["-p", "--package", "--features", "-F", "--manifest-path", "-j", "--jobs", "--target", "--target-dir", "--profile", "--exclude", "--color", "--config", "-Z", "--message-format", "--bin", "--example", "--bench"];

/// A JS test runner's flags that pick tests: a name filter or a project, file or shard of the suite.
const JS_FILTERS: &[&str] = &["-t", "--testNamePattern", "-g", "--grep", "--testPathPattern", "--testPathPatterns", "--project", "--spec", "--findRelatedTests", "--onlyChanged", "-o", "--changed", "--related"];

/// Whether a JS runner's words name a test file or filter (a folder alone is the suite under it).
fn js_targeted(args: &[String]) -> bool {
    has_flag(args, JS_FILTERS) || args.iter().any(|a| names_file(a))
}

/// The test run part `w` (a program and its words) is, if it runs tests.
fn run_of(w: &[String]) -> Option<bool> {
    let first = w.first()?.as_str();
    let rest = &w[1..];
    match base(first) {
        "cargo" => cargo_run(rest),
        "npm" | "pnpm" | "yarn" | "bun" => package_run(rest),
        "npx" | "bunx" | "pnpx" => run_of(program(&rest.iter().skip_while(|a| a.starts_with('-')).cloned().collect::<Vec<_>>())),
        "python" | "python3" | "uv" | "poetry" | "pipenv" => python_run(rest),
        _ => Some(!targeted_by_words(first, rest)?),
    }
}

/// `cargo test` and `cargo nextest run`, if `rest` (cargo's words) is one.
fn cargo_run(rest: &[String]) -> Option<bool> {
    let sub = rest.first().map(String::as_str).unwrap_or("");
    let targeted = match sub {
        "test" | "t" => {
            let args = &rest[1..];
            if has_flag(args, &["--no-run"]) {
                return None;
            }
            // A name filter, a test file (`--test name`), one target's tests, or a filter after `--`.
            !positional(args, CARGO_VALUE, true).is_empty()
                || has_flag(args, &["--test", "--doc"])
                || after_dashes(args).iter().any(|a| !a.starts_with('-'))
        }
        // `cargo nextest run [filters]` (its other verbs, `list` and `archive`, run nothing).
        "nextest" => {
            if rest.get(1).map(String::as_str) != Some("run") {
                return None;
            }
            let args = &rest[2..];
            has_flag(args, &["-E", "--filter-expr", "--filterset", "--test"]) || !positional(args, CARGO_VALUE, true).is_empty() || after_dashes(args).iter().any(|a| !a.starts_with('-'))
        }
        _ => return None,
    };
    Some(!targeted)
}

/// A package's test script through npm, pnpm, yarn or bun, if `rest` (their words) runs one.
fn package_run(rest: &[String]) -> Option<bool> {
    let sub = rest.first().map(String::as_str).unwrap_or("");
    // `npm test`, `npm t`, `npm run test`, `npm run test:ui`, `yarn test`, `bun test`, `pnpm vitest`.
    let (script, args) = match sub {
        "run" | "run-script" => (rest.get(1).map(String::as_str).unwrap_or(""), rest.get(2..).unwrap_or(&[])),
        s => (s, rest.get(1..).unwrap_or(&[])),
    };
    match script {
        "test" | "t" | "tst" => {}
        s if s.starts_with("test:") || s.starts_with("test-") || matches!(s, "jest" | "vitest" | "mocha" | "playwright") => {}
        "exec" | "dlx" | "x" => return run_of(args),
        _ => return None,
    }
    // A playwright run through it: `pnpm playwright test`.
    if script == "playwright" && args.first().is_none_or(|a| a != "test") {
        return None;
    }
    Some(!js_targeted(args))
}

/// pytest, unittest or tox through python, uv, poetry or pipenv, if `rest` (their words) runs one.
fn python_run(rest: &[String]) -> Option<bool> {
    let i = rest.iter().position(|a| a == "pytest" || a == "unittest" || a == "tox")?;
    // `python -m pytest`, `uv run pytest`, `poetry run pytest`: only with `-m` or `run` before it.
    if i == 0 || !matches!(rest[i - 1].as_str(), "-m" | "run") {
        return None;
    }
    let args = &rest[i + 1..];
    Some(!(has_flag(args, &["-k"]) || args.iter().any(|a| names_file(a) || (rest[i] == "unittest" && a.contains('.') && !a.starts_with('-')))))
}

/// For the other runners, whether `first rest` runs only some tests (names a test file or filter); None when it runs
/// none.
fn targeted_by_words(first: &str, rest: &[String]) -> Option<bool> {
    let sub = rest.first().map(String::as_str).unwrap_or("");
    let targeted = match base(first) {
        "playwright" => {
            if sub != "test" {
                return None;
            }
            js_targeted(&rest[1..])
        }
        "jest" | "vitest" | "mocha" | "ava" | "tap" | "karma" => {
            if base(first) == "vitest" && matches!(sub, "bench" | "init" | "list") {
                return None;
            }
            js_targeted(rest)
        }
        "node" => node_targeted(rest)?,
        "deno" if sub == "test" => has_flag(&rest[1..], &["--filter"]) || rest[1..].iter().any(|a| names_file(a)),
        "pytest" | "py.test" => has_flag(rest, &["-k"]) || rest.iter().any(|a| names_file(a)),
        "tox" | "nox" => has_flag(rest, &["-e", "-s", "--"]),
        "go" if sub == "test" => {
            let args = &rest[1..];
            let pkgs = positional(args, &["-run", "-skip", "-tags", "-count", "-timeout", "-p", "-parallel", "-coverprofile", "-bench", "-o"], true);
            has_flag(args, &["-run"]) || (!pkgs.is_empty() && pkgs.iter().all(|p| !p.ends_with("...")))
        }
        "swift" if sub == "test" => has_flag(rest, &["--filter"]),
        "xcodebuild" if rest.iter().any(|a| a == "test" || a == "test-without-building") => has_flag(rest, &["-only-testing"]),
        "rspec" | "phpunit" => has_flag(rest, &["-e", "--example", "--filter"]) || rest.iter().any(|a| names_file(a)),
        "rails" if sub == "test" => rest[1..].iter().any(|a| names_file(a)),
        "mvn" | "mvnw" if rest.iter().any(|a| a == "test" || a == "verify") => rest.iter().any(|a| a.starts_with("-Dtest=")),
        "gradle" | "gradlew" if rest.iter().any(|a| a == "test" || a.ends_with(":test")) => has_flag(rest, &["--tests"]),
        "dotnet" if sub == "test" => has_flag(rest, &["--filter"]),
        "make" | "just" | "task" if rest.iter().any(|a| matches!(a.as_str(), "test" | "tests" | "check") || a.starts_with("test-")) => false,
        // A project's own test script: tests/run.sh, run-tests.sh, scripts/test.sh, … ("card" runs the tests for what
        // changed, by tests/card-tests.map; files named run only theirs).
        _ if test_script(first) => sub == "card" || rest.iter().any(|a| names_file(a)),
        _ => return None,
    };
    Some(targeted)
}

/// Whether node's words `rest` run only some tests: `node --test` with a name pattern or a file, or a test file run
/// straight by node; None when they run no tests.
fn node_targeted(rest: &[String]) -> Option<bool> {
    if has_flag(rest, &["--test"]) {
        return Some(has_flag(rest, &["--test-name-pattern"]) || rest.iter().any(|a| names_file(a)));
    }
    // A test file run straight by node: one file's tests.
    let file = rest.iter().find(|a| !a.starts_with('-'))?;
    if !test_file(file) {
        return None;
    }
    Some(true)
}

/// Whether `w` names a test file (`*.test.js`, `test_x.py`, `foo_test.go`, `x.spec.mjs`).
fn test_file(w: &str) -> bool {
    let name = base(w);
    let stem = name.split('.').next().unwrap_or("");
    names_file(w) && (name.contains(".test.") || name.contains(".spec.") || stem.starts_with("test_") || stem.ends_with("_test") || stem.ends_with("_spec"))
}

/// Whether `w` is a script that runs a project's tests: `tests/run.sh`, `run-tests.sh`, `scripts/test.sh`,
/// `test-runner.sh` and the like.
fn test_script(w: &str) -> bool {
    let name = base(w);
    let dir = w.rsplit_once('/').map_or("", |(d, _)| base(d));
    let stem = name.strip_suffix(".sh").or_else(|| name.strip_suffix(".bash")).unwrap_or(name);
    if stem == name && !w.contains('/') {
        return false;
    }
    let stem = stem.to_ascii_lowercase();
    matches!(stem.as_str(), "test" | "tests" | "run-tests" | "run_tests" | "runtests" | "test-runner" | "test_runner" | "run-test" | "run_test" | "test-all" | "test_all")
        || (matches!(dir, "tests" | "test") && matches!(stem.as_str(), "run" | "all" | "run-all" | "run_all"))
}

/// The test runs in shell `command` (here-documents' text left out: a file's contents or another language's script).
pub fn runs(command: &str) -> Vec<Run> {
    let command = crate::desk::one_way::without_written_text(command);
    parts(&command)
        .iter()
        .flat_map(|words| {
            let w = program(words);
            // A shell given its script (`bash -lc "cargo test"`): the script's runs.
            if let [sh, flag, script, ..] = w {
                if matches!(base(sh), "sh" | "bash" | "zsh") && flag.starts_with('-') && flag.ends_with('c') {
                    return runs(script);
                }
            }
            run_of(w).map(|full| Run { what: w.join(" "), full }).into_iter().collect()
        })
        .collect()
}

/// The shell command a tool call runs (`command`: Claude Code's Bash a string, Codex's shell an argument list,
/// `bash -lc <script>` read as its script); None for a call that runs none.
pub fn command_of(tool_input: &serde_json::Value) -> Option<String> {
    match tool_input.get("command")? {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(a) => {
            let args: Vec<&str> = a.iter().filter_map(serde_json::Value::as_str).collect();
            Some(match args.as_slice() {
                [sh, flag, script] if matches!(base(sh), "sh" | "bash" | "zsh") && flag.starts_with('-') && flag.ends_with('c') => script.to_string(),
                _ => args.iter().map(|a| if a.contains(char::is_whitespace) { format!("'{a}'") } else { a.to_string() }).collect::<Vec<_>>().join(" "),
            })
        }
        _ => None,
    }
}

/// Whether shell `command` may run tests at all: the hook's quick look, before it asks Cue.
pub fn looks_like_tests(command: &str) -> bool {
    !runs(command).is_empty()
}

/// Why shell `command` is stopped on a Desk whose Tests setting is `tests` ("none", "changed", "changed_full", "all"),
/// said to the session; None: it runs. `card`: the project is Cue's own source, whose tests for what changed run by
/// `tests/run.sh card`.
pub fn stopped(command: &str, tests: &str, card: bool) -> Option<String> {
    let runs = runs(command);
    match tests {
        "none" => {
            let r = runs.first()?;
            Some(format!(
                "Cue stopped this: tests are off on this Desk (its Tests setting is None), so \"{}\" didn't run. Don't run tests for this item; carry on with the rest of it.",
                short(&r.what)
            ))
        }
        "changed" => {
            let r = runs.iter().find(|r| r.full)?;
            let how = if card { "Run tests/run.sh card (the tests for what you changed), or name the test files or a filter" } else { "Run only the tests for what you changed: name their test files or a filter" };
            Some(format!(
                "Cue stopped this: this Desk runs only the tests for what changed (its Tests setting), and \"{}\" runs a whole suite. {how}, then carry on.",
                short(&r.what)
            ))
        }
        _ => None,
    }
}

/// A command shortened for the words that name it.
fn short(what: &str) -> String {
    let mut s: String = what.chars().take(80).collect();
    if s.len() < what.len() {
        s.push('…');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full(c: &str) -> Option<bool> {
        let r = runs(c);
        assert!(r.len() <= 1, "{c}: {r:?}");
        r.first().map(|r| r.full)
    }

    #[test]
    fn whole_suites_are_told_from_runs_that_name_tests() {
        for c in [
            "cargo test",
            "cd src-tauri && cargo test -q --workspace",
            "cargo test -p cue --features ext",
            "cargo nextest run",
            "npm test",
            "npm run test",
            "pnpm test",
            "yarn test",
            "npm run test:ui",
            "npx playwright test",
            "npx jest",
            "vitest run",
            "pytest",
            "pytest tests/",
            "python -m pytest -q",
            "go test ./...",
            "tests/run.sh",
            "./tests/run.sh unit",
            "CUE_FULL_RUN=1 tests/run.sh",
            "bash tests/run.sh all",
            "timeout 900 cargo test",
            "bash -lc 'cd src-tauri && cargo test'",
            "make test",
            "scripts/test-runner.sh",
            "./run-tests.sh",
            "swift test",
            "dotnet test",
        ] {
            assert_eq!(full(c), Some(true), "{c}");
        }
        for c in [
            "cargo test desk::test_runs",
            "cargo test -p cue --lib hook::tests -- --nocapture",
            "cargo test --test protocol",
            "cargo test -- --exact desk::lands_tests::x",
            "cargo nextest run -E 'test(lands)'",
            "npm test -- tests/ui/specs/desk-tests-setting.spec.mjs",
            "npx playwright test tests/ui/specs/board.spec.mjs",
            "npx playwright test -g 'Tests row'",
            "npx jest src/a.test.ts",
            "vitest run src/x.spec.ts",
            "node --test tests/codex-silent.test.js",
            "node tests/codex-silent.test.js",
            "pytest tests/test_api.py::test_one",
            "pytest -k lines",
            "python3 -m pytest tests/test_x.py",
            "go test ./pkg/lines -run TestFind",
            "go test ./pkg/lines",
            "tests/run.sh card",
            "tests/run.sh card src-tauri/src/desk/lands.rs",
            "swift test --filter Speak",
        ] {
            assert_eq!(full(c), Some(false), "{c}");
        }
    }

    #[test]
    fn what_only_mentions_tests_or_builds_them_is_no_run() {
        for c in [
            "cargo build --features ext",
            "cargo test --no-run",
            "git commit -m \"fix; cargo test passes\"",
            "echo 'run cargo test later'",
            "grep -rn 'npm test' docs",
            "cat tests/run.sh",
            "ls tests",
            "npm install",
            "npm run build",
            "node scripts/build.js",
            "go build ./...",
            "cat > notes.md <<'EOF'\ncargo test\nEOF",
            "vim tests/run.sh",
            "python3 -c 'print(1)'",
        ] {
            assert_eq!(full(c), None, "{c}");
        }
    }

    #[test]
    fn a_codex_shell_call_is_read_as_its_script() {
        let c = command_of(&serde_json::json!({ "command": ["bash", "-lc", "cd app && npm test"] })).unwrap();
        assert_eq!(full(&c), Some(true));
        let c = command_of(&serde_json::json!({ "command": ["cargo", "test", "lands"] })).unwrap();
        assert_eq!(full(&c), Some(false));
        assert_eq!(command_of(&serde_json::json!({ "file_path": "a.rs" })), None);
    }

    #[test]
    fn each_setting_stops_what_it_rules_out() {
        assert!(stopped("cargo test", "none", false).unwrap().contains("tests are off on this Desk"));
        assert!(stopped("tests/run.sh card", "none", true).is_some(), "None: no tests at all");
        assert!(stopped("cargo build && ls", "none", false).is_none());
        let why = stopped("cargo build && cargo test", "changed", true).unwrap();
        assert!(why.contains("runs a whole suite") && why.contains("tests/run.sh card"), "{why}");
        assert!(!stopped("npm test", "changed", false).unwrap().contains("tests/run.sh"), "another project isn't told Cue's script");
        assert!(stopped("cargo test lands_tests", "changed", false).is_none());
        assert!(stopped("tests/run.sh card", "changed", true).is_none());
        for t in ["all", "changed_full"] {
            assert!(stopped("cargo test", t, false).is_none(), "{t}");
        }
    }
}
