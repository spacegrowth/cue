//! What a Desk lead's shell command changes (#1864, lead_guard.rs): git's writing commands, an Ask me before step, a
//! test run, an install, a build, a database write, Cue's own settings. Everything else only reads, or writes outside
//! the project (its scratch folder), and passes. Pure: no disk, no Cue.

use crate::desk::hub::landing::copy_guard::{git_calls, GitCall, WRITES};
use serde_json::json;

/// The words of each part of shell `command`, read as a shell splits it: at `;`, `|`, `&`, new lines, brackets and
/// backquotes outside quotes, text in quotes one word with its quotes taken off. What only sets things up before the
/// program is dropped (`A=b`, sudo, env, time, nohup, command, exec). A redirect is only an unquoted `>`: a quoted or
/// escaped word that would read as one (`rg '>=' src`) keeps a `\` before it, as the shell would spell it unquoted.
pub(crate) fn parts(command: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = vec![];
    let (mut part, mut word, mut quote, mut has): (Vec<String>, String, Option<char>, bool) = (vec![], String::new(), None, false);
    // Whether this word's `>` is an unquoted one: a redirect.
    let mut redir = false;
    let mut chars = command.chars().peekable();
    let end_word = |part: &mut Vec<String>, word: &mut String, has: &mut bool, redir: &mut bool| {
        if *has {
            let w = std::mem::take(word);
            part.push(if !*redir && redirect(&w).is_some() { format!("\\{w}") } else { w });
        }
        *has = false;
        *redir = false;
    };
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => word.extend(chars.next()),
            (Some(_), c) => word.push(c),
            (None, '"' | '\'') => {
                quote = Some(c);
                has = true;
            }
            (None, '\\') => {
                word.extend(chars.next());
                has = true;
            }
            (None, c) if c.is_whitespace() && c != '\n' => end_word(&mut part, &mut word, &mut has, &mut redir),
            (None, '>') => {
                // A redirect starts a word of its own (`x>f` is `x`, `>f`), an fd's digits kept before it (`2>f`).
                if has && !word.chars().all(|c| c.is_ascii_digit() || c == '>') {
                    end_word(&mut part, &mut word, &mut has, &mut redir);
                }
                word.push('>');
                has = true;
                redir = true;
            }
            // `2>&1`, `>|f`: still the redirect.
            (None, '&' | '|') if redir && word.ends_with('>') => word.push(c),
            (None, ';' | '|' | '&' | '\n' | '(' | ')' | '`') => {
                end_word(&mut part, &mut word, &mut has, &mut redir);
                out.push(std::mem::take(&mut part));
            }
            (None, c) => {
                word.push(c);
                has = true;
            }
        }
    }
    end_word(&mut part, &mut word, &mut has, &mut redir);
    out.push(part);
    out.into_iter().map(|p| program_words(&p).to_vec()).filter(|p| !p.is_empty()).collect()
}

/// A part's words from its program on: what only sets things up dropped (`A=b`, shell keywords as `then`, `do`, `{`,
/// `!`, and wrappers with their own options: sudo, env, time, nice, timeout and its time, xargs, nohup, command, exec).
fn program_words(mut w: &[String]) -> &[String] {
    while let Some(first) = w.first() {
        let a = first.as_str();
        if (a.contains('=') && !a.starts_with('-')) || matches!(a, "then" | "do" | "else" | "elif" | "if" | "while" | "until" | "{" | "}" | "!" | "nohup" | "command" | "exec") {
            w = &w[1..];
            continue;
        }
        // Each wrapper's options that take a value as the next word.
        let valued: &[&str] = match a {
            "sudo" => &["-u", "-g", "-h", "-p", "-C", "-D", "-U", "-r", "-t"],
            "env" => &["-u", "-C", "-S", "-P"],
            "nice" => &["-n"],
            "timeout" => &["-s", "-k", "--signal", "--kill-after"],
            "xargs" => &["-I", "-n", "-P", "-L", "-d", "-E", "-s", "-a", "-J", "-R"],
            "time" => &[],
            _ => break,
        };
        w = &w[1..];
        while let Some(o) = w.first().filter(|o| o.starts_with('-') && o.len() > 1) {
            w = &w[(if valued.contains(&o.as_str()) { 2 } else { 1 }).min(w.len())..];
        }
        if a == "timeout" && !w.is_empty() {
            w = &w[1..];
        }
    }
    w
}

/// A redirect word's file: `>f`, `2>>f`, `>|f` → `f`; a bare `>` → "" (its file the next word); `2>&1` → `&1`. None:
/// not a redirect (a `>` inside a word, as in a quoted query's `n > 3`).
fn redirect(a: &str) -> Option<&str> {
    let r = a.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix('>')?;
    Some(r.trim_start_matches(['>', '|']))
}

/// The file redirect word `w[i]` writes, and whether that's the next word; None: no redirect, or one to an fd
/// (`2>&1`, `>&-`), or with no file (empty, or a `>=` read as one). `>&f` and `>& f` write the file.
fn redirect_file(w: &[String], i: usize) -> Option<(&str, bool)> {
    let r = redirect(&w[i])?;
    let r = r.strip_prefix('&').unwrap_or(r);
    if !r.is_empty() && (r == "-" || r.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let found = if r.is_empty() { w.get(i + 1).map(|n| (n.as_str(), true)) } else { Some((r, false)) };
    found.filter(|(f, _)| !f.is_empty() && !f.starts_with('='))
}

/// A file a part's words say it writes, as the shell would expand it first: `~`, `$HOME` and `${HOME}` read as home
/// (`home`), `$PWD` as the session's folder (`cwd`). None for a word whose place only the shell knows (`$TMPDIR/x`,
/// `$SCRATCH/x`, another user's `~me/x`): taken as outside.
fn expanded(f: &str, home: &str, cwd: &str) -> Option<String> {
    let rest = |v: &str| f.strip_prefix(v).filter(|r| r.is_empty() || r.starts_with('/'));
    let (base, r) = if let Some(r) = ["~", "$HOME", "${HOME}"].iter().find_map(|v| rest(v)) {
        (home, r)
    } else if let Some(r) = ["$PWD", "${PWD}"].iter().find_map(|v| rest(v)) {
        (cwd, r)
    } else if f.starts_with('$') || f.starts_with('~') {
        return None;
    } else {
        return Some(f.to_string());
    };
    (!base.is_empty()).then(|| format!("{}{r}", base.trim_end_matches('/')))
}

/// A program's own name (`/usr/bin/npm` → `npm`).
fn program(w: &str) -> &str {
    w.rsplit('/').next().unwrap_or(w)
}

/// Package managers whose `install` (and the like) changes what's installed.
const INSTALLERS: &[&str] = &["npm", "pnpm", "yarn", "bun", "pip", "pip3", "uv", "brew", "cargo", "gem", "go", "apt", "apt-get", "port", "poetry", "bundle", "composer", "mas", "pipx", "npx"];

/// A part's words as the tool it runs reads them: `python -m pip …` as `pip …`, `cargo +nightly build` as `cargo build`.
fn tool_words(w: &[String]) -> Vec<String> {
    let p = program(&w[0]);
    if p.starts_with("python") && w.get(1).is_some_and(|a| a == "-m") && w.len() > 2 {
        return w[2..].to_vec();
    }
    if p == "cargo" && w.get(1).is_some_and(|a| a.starts_with('+')) {
        return std::iter::once(w[0].clone()).chain(w[2..].iter().cloned()).collect();
    }
    w.to_vec()
}

/// Whether a part's words install (or remove) something.
fn installs(w: &[String]) -> bool {
    let p = program(&w[0]);
    if p.ends_with("install.sh") || (p == "make" && w.iter().any(|a| a == "install")) {
        return true;
    }
    INSTALLERS.contains(&p) && w[1..].iter().take(3).any(|a| matches!(a.as_str(), "install" | "i" | "add" | "uninstall" | "remove" | "reinstall" | "upgrade" | "update" | "ci" | "link"))
}

/// Whether a part's words build something.
fn builds(w: &[String]) -> bool {
    let p = program(&w[0]);
    let first = w.get(1).map(String::as_str).unwrap_or("");
    let second = w.get(2).map(String::as_str).unwrap_or("");
    match p {
        "make" | "xcodebuild" | "ninja" | "gradle" | "gradlew" => true,
        "cargo" => matches!(first, "build" | "run" | "b" | "r") || (first == "tauri" && second == "build"),
        "npx" => first == "tauri" && second == "build",
        "npm" | "pnpm" | "yarn" | "bun" => first == "build" || (first == "run" && second.starts_with("build")) || (first == "tauri" && second == "build"),
        "tauri" | "swift" => first == "build",
        _ => p.starts_with("build") && p.ends_with(".sh"),
    }
}

/// sqlite3's options that take a value.
const SQLITE_VALUED: &[&str] = &["-cmd", "-init", "-separator", "-newline", "-nullvalue", "-maxsize", "-mmap", "-vfs", "-lookaside", "-pagecache", "-heap"];

/// Statements (and dot-commands) that change a database, by how they start.
const SQL_WRITES: &[&str] = &["INSERT", "UPDATE", "DELETE", "DROP", "ALTER", "CREATE", "REPLACE", "VACUUM", "ATTACH", "DETACH", "REINDEX", "PRAGMA", ".IMPORT", ".RESTORE", ".LOAD", ".READ", ".SAVE", ".BACKUP", ".OPEN"];

/// Whether one sqlite3 call (its words after the program) changes a database: not opened read-only (its own `-readonly`,
/// or `-cmd ".open --readonly …"`), and with a statement that writes, or no SQL given (it reads its input).
fn sqlite_writes(args: &[String]) -> bool {
    let (mut i, mut readonly, mut rest) = (0, false, vec![]);
    while i < args.len() {
        let a = args[i].as_str();
        if a == "-readonly" || a == "--readonly" {
            readonly = true;
        } else if a.starts_with('<') {
            // Its SQL from a file, unseen here.
            readonly |= args[i..].iter().any(|a| a == "-readonly");
            rest.clear();
            break;
        } else if redirect(a).is_some() {
            // Its output sent elsewhere: the file named next, when not in the same word.
            i += usize::from(redirect_file(args, i).is_some_and(|(_, next)| next));
        } else if SQLITE_VALUED.contains(&a) {
            let v = args.get(i + 1).map(String::as_str).unwrap_or("");
            readonly |= a == "-cmd" && v.trim_start().starts_with(".open") && v.contains("-readonly");
            i += 1;
        } else if !a.starts_with('-') {
            rest.push(a);
        }
        i += 1;
    }
    if readonly {
        return false;
    }
    // Its first word the database, the rest its SQL; none: its input is the SQL, unseen here.
    let Some(sql) = (rest.len() > 1).then(|| rest[1..].join(" ")) else { return true };
    // Statements end at `;`; a new line ends one only before a dot-command line (`.import …`).
    let mut statements: Vec<String> = vec![];
    for chunk in sql.split(';') {
        let mut cur = String::new();
        for line in chunk.lines() {
            if line.trim_start().starts_with('.') {
                statements.push(std::mem::take(&mut cur));
                statements.push(line.to_string());
            } else {
                cur.push_str(line);
                cur.push('\n');
            }
        }
        statements.push(cur);
    }
    statements.iter().any(|statement| {
        let upper = statement.trim().to_ascii_uppercase();
        let first = upper.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
        if first == "WITH" {
            return with_writes(&upper);
        }
        SQL_WRITES.contains(&first) && !(first == "PRAGMA" && !upper.contains('='))
    })
}

/// Whether a `WITH … AS (…)` statement then writes: a writing word outside its brackets. The outer brackets stay on
/// their words, so a function (`replace(a, …)`) isn't read as a REPLACE statement.
fn with_writes(upper: &str) -> bool {
    let mut depth = 0i32;
    let mut top = String::new();
    for c in upper.chars() {
        match c {
            '(' => {
                if depth == 0 {
                    top.push('(');
                }
                depth += 1;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    top.push(')');
                }
            }
            c if depth == 0 => top.push(c),
            _ => top.push(' '),
        }
    }
    top.split_whitespace().any(|w| matches!(w, "INSERT" | "UPDATE" | "DELETE" | "REPLACE"))
}

/// Whether a word names Cue's own settings or database (`~/.cue/config.json`, cue.db), anywhere in it (a script's text
/// too); `cue_dir` Cue's data folder.
fn names_cue_own(a: &str, cue_dir: &str) -> bool {
    [".cue/config.json", ".cue/cue.db"].iter().any(|n| a.contains(n)) || (!cue_dir.is_empty() && ["config.json", "cue.db"].iter().any(|n| a.contains(&format!("{}/{n}", cue_dir.trim_end_matches('/')))))
}

/// Whether a word (or a whole path) names a Claude Code settings file (`.claude/settings.json`,
/// `.claude/settings.local.json`, any project's or the home's): Cue's hooks live there.
pub(crate) fn claude_settings(a: &str) -> bool {
    a.match_indices(".claude/settings").any(|(i, m)| {
        let name: String = a[i + m.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')).collect();
        name.ends_with(".json")
    })
}

/// Whether a part writes a file `named` picks out (a lead could turn its own switch off there): a redirect to it, or a
/// program that writes or edits in place naming it in a word (or inside one: a one-line script's text). A copy (cp,
/// install, rsync, ditto) only by its destination: copying Cue's database out to read it changes nothing.
fn writes_named(w: &[String], named: &dyn Fn(&str) -> bool) -> bool {
    if redirected(w).iter().any(|f| named(f)) {
        return true;
    }
    let p = program(&w[0]);
    if matches!(p, "cp" | "install" | "rsync" | "ditto") {
        return written_files(w).iter().any(|f| named(f));
    }
    let writer = p.starts_with("python") || matches!(p, "tee" | "mv" | "rm" | "ln" | "dd" | "truncate" | "perl" | "ruby" | "node" | "osascript" | "chmod" | "touch" | "ed" | "ex" | "vi" | "vim" | "nano");
    let downloads = (p == "curl" && w.iter().any(|a| a == "-o" || a == "--output")) || (p == "wget" && w.iter().any(|a| a == "-O" || a.starts_with("--output-document")));
    (writer || downloads || in_place(w)) && w[1..].iter().any(|a| named(a))
}

/// The files a part's redirects write (not an fd's: `2>&1`).
fn redirected(w: &[String]) -> Vec<&str> {
    (0..w.len()).filter_map(|i| redirect_file(w, i).map(|(f, _)| f)).collect()
}

/// Whether a part edits its files in place: sed with `-i` in any short-option cluster (`-i`, `-Ei`, `-ni`, `-ie`) or
/// `--in-place`, `awk -i inplace`, `jq`/`plutil` with -i / -replace.
fn in_place(w: &[String]) -> bool {
    let p = program(&w[0]);
    let cluster = |a: &String| a.starts_with('-') && !a.starts_with("--") && a.contains('i');
    match p {
        "sed" | "gsed" => w[1..].iter().any(|a| cluster(a) || a.starts_with("--in-place")),
        "awk" | "gawk" => w.windows(2).any(|x| x[0] == "-i" && x[1] == "inplace"),
        "jq" | "plutil" => w.iter().any(|a| a.starts_with("-i") || a == "--in-place" || a == "-replace"),
        _ => false,
    }
}

/// The files a part writes, as far as its words say: its redirects, tee's files, an in-place edit's last word, and a
/// copy's (cp, mv, install, rsync, ditto) destination, its last word. rsync's to another machine (`host:path`) isn't.
fn written_files(w: &[String]) -> Vec<&str> {
    let mut out = redirected(w);
    // Its plain words: no options, no redirects, nor the file a bare `>` / `2>` writes (`cp a b 2> /dev/null`: b is
    // the destination).
    let mut plain: Vec<&str> = vec![];
    let mut i = 1;
    while i < w.len() {
        let a = w[i].as_str();
        match redirect(a) {
            Some(r) => i += usize::from(r.is_empty()),
            None if !a.starts_with('-') => plain.push(a),
            None => {}
        }
        i += 1;
    }
    let remote = |a: &&str| a.split('/').next().is_some_and(|head| head.contains(':'));
    match program(&w[0]) {
        "tee" => out.extend(plain),
        "rsync" if plain.len() > 1 => out.extend(plain.last().filter(|a| !remote(a))),
        // A move takes its sources away too.
        "mv" if plain.len() > 1 => out.extend(plain),
        "cp" | "mv" | "install" | "rsync" | "ditto" if plain.len() > 1 => out.extend(plain.last()),
        _ if in_place(w) => out.extend(plain.last()),
        _ => {}
    }
    out
}

/// The git calls a lead doesn't make beyond the copy guard's writing commands.
fn lead_git_write(verb: &str, args: &[String]) -> bool {
    let has = |f: &[&str]| args.iter().any(|a| f.contains(&a.as_str()));
    let first = args.first().map(String::as_str).unwrap_or("");
    match verb {
        "push" | "clean" | "init" | "gc" | "prune" | "update-ref" | "filter-branch" | "submodule" => !(verb == "submodule" && matches!(first, "" | "status" | "summary")),
        "read-tree" | "checkout-index" | "commit-tree" | "update-index" | "maintenance" | "fast-import" => true,
        "bisect" => !matches!(first, "" | "log" | "view" | "visualize" | "terms" | "help"),
        "replace" => !args.is_empty() && !has(&["-l", "--list"]),
        "sparse-checkout" => first != "list",
        "lfs" => !matches!(first, "" | "ls-files" | "status" | "env" | "version" | "logs"),
        "tag" => !args.is_empty() && !has(&["-l", "--list", "-n", "--contains", "--points-at", "--merged", "--no-merged"]) && args.iter().any(|a| !a.starts_with('-') || matches!(a.as_str(), "-a" | "-d" | "-f" | "-s" | "-m")),
        "worktree" => matches!(first, "add" | "remove" | "move" | "prune" | "repair"),
        "branch" => !branch_lists(args),
        "config" => !has(&["--get", "--get-all", "--get-regexp", "-l", "--list"]),
        "remote" => !matches!(first, "" | "-v" | "--verbose" | "show" | "get-url"),
        "notes" => !matches!(first, "" | "list" | "show"),
        "reflog" => matches!(first, "expire" | "delete"),
        // Read as `git symbolic-ref [--short] HEAD`; set (two names) or deleted, a change.
        "symbolic-ref" => has(&["-d", "--delete"]) || args.iter().filter(|a| !a.starts_with('-')).count() > 1,
        // A list, or a look: no change.
        "stash" => !matches!(first, "list" | "show"),
        _ => false,
    }
}

/// Whether `git branch` only lists: no words, or only list flags (with the commits some of them take, and patterns
/// after --list). --sort and --format take their value as the next word too; --abbrev, --color and --column only with
/// `=` (git reads `--abbrev 8` as making a branch 8).
fn branch_lists(args: &[String]) -> bool {
    const LIST: &[&str] = &["--list", "-l", "-a", "--all", "-r", "--remotes", "-v", "-vv", "--verbose", "--show-current", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at", "--no-color", "--column", "--no-column", "-i", "--ignore-case"];
    let (mut i, mut listing) = (0, false);
    while i < args.len() {
        let a = args[i].as_str();
        if matches!(a, "--list" | "-l") {
            listing = true;
        } else if matches!(a, "--contains" | "--no-contains" | "--merged" | "--no-merged" | "--points-at" | "--sort" | "--format") {
            i += 1;
        } else if !(LIST.contains(&a) || ["--format", "--sort", "--color", "--abbrev", "--contains=", "--merged=", "--points-at="].iter().any(|p| a.starts_with(p))) && !(listing && !a.starts_with('-')) {
            return false;
        }
        i += 1;
    }
    true
}

/// Each Ask me before kind as the refusal says it.
fn hit_words(h: &str) -> &str {
    match h {
        "main" => "a push to main",
        "push" => "a push",
        "release" => "a release",
        "data" => "deleting files or data",
        "deploy" => "a deploy",
        other => other,
    }
}

/// Whether shell `command` (run in `cwd` by session `sid`) goes to Cue for a Desk lead's check (the hook's prefilter,
/// hook.rs `lead_hands_off`): what it changes as `shell_change_in` reads it, with any file it writes taken as maybe in
/// the project (Cue's place test decides; a write to its scratch folder passes there), but /dev/null and the like
/// never: everyday `cmd 2>/dev/null` reads aren't sent.
pub(crate) fn sent_to_cue(command: &str, cwd: &str, sid: &str) -> bool {
    shell_change_in(command, cwd, sid, &|f| !f.starts_with("/dev/")).is_some()
}

/// The git calls in `command`, each part's leading words that only set things up (program_words: `then`, `time`,
/// sudo, xargs) dropped first, so `if x; then git commit …; fi` is read as the git call it is. copy_guard's own
/// callers read git as they always have.
fn lead_git_calls(command: &str, cwd: &str) -> Vec<(String, GitCall)> {
    let bare: Vec<String> = command
        .split(['\n', ';', '|', '&', '(', ')'])
        .map(|part| {
            let words: Vec<String> = part.split_whitespace().map(|w| w.trim_matches(|c| c == '"' || c == '\'').to_string()).collect();
            program_words(&words).join(" ")
        })
        .collect();
    git_calls(&bare.join("\n"), cwd)
}

/// The git call in `command` (run in `cwd`) that changes something, as "git <verb>": none run in session `sid`'s
/// scratch folder. Here-documents' text is no git call (a note quoting `git push`).
fn git_change(command: &str, cwd: &str, sid: &str) -> Option<String> {
    for (at, g) in lead_git_calls(&crate::desk::one_way::without_written_text(command), cwd) {
        let dir = g.dir.clone().unwrap_or(at);
        if crate::hook::scratch::in_scratch(&dir, sid) {
            continue;
        }
        let writes = WRITES.contains(&g.verb.as_str()) && g.verb != "stash";
        if writes || lead_git_write(&g.verb, &g.args) {
            return Some(format!("git {}", g.verb));
        }
    }
    None
}

/// What shell `command` (run in `cwd` by session `sid`) changes that a lead hands off, in a few words; None: it only
/// reads, or writes outside the project (its scratch folder, say). `in_project` says whether a file a part writes (its
/// redirects, tee's files, an in-place edit's file, a copy's destination; as written, maybe relative to `cwd`, a `~`
/// read as home) is in the project: lead_guard.rs's place test, which never looks at another machine's disk. A file
/// only the shell can place (`$TMPDIR/x`) is taken as outside.
pub(crate) fn shell_change_in(command: &str, cwd: &str, sid: &str, in_project: &dyn Fn(&str) -> bool) -> Option<String> {
    if let Some(g) = git_change(command, cwd, sid) {
        return Some(g);
    }
    if let Some(h) = crate::desk::one_way::call_hits(&json!({ "command": command }), &|_| None).first() {
        return Some(hit_words(h).to_string());
    }
    if crate::desk::test_runs::looks_like_tests(&command.split_whitespace().collect::<Vec<_>>().join(" ")) {
        return Some("a test run".into());
    }
    // Here-documents' text left out: a file's contents or another language's script, not commands run.
    let ps = parts(&crate::desk::one_way::without_written_text(command));
    let cue_dir = crate::server::cue_dir().to_string_lossy().to_string();
    let home = std::env::var("HOME").unwrap_or_default();
    // `here`: the folder the part runs in, after the command's own `cd`s (None: one only the shell can place).
    let what = |w: &Vec<String>, here: Option<&str>| -> Option<String> {
        // A shell handed its script (`bash -lc "npm install x"`): what the script changes.
        if let [sh, flag, script, ..] = w.as_slice() {
            if matches!(program(sh), "sh" | "bash" | "zsh") && flag.starts_with('-') && flag.ends_with('c') {
                // Its text as written: parts' `\` before a quoted `>` taken off, the script's own `>` its redirect.
                let script = script.strip_prefix('\\').filter(|s| redirect(s).is_some()).unwrap_or(script);
                return shell_change_in(script, here.unwrap_or(cwd), sid, in_project);
            }
        }
        // A script fed through a here-document (`python3 - <<EOF`): its text, from the command as written.
        let p = program(&w[0]);
        let fed = (p.starts_with("python") || matches!(p, "node" | "perl" | "ruby" | "osascript")) && w.iter().any(|a| a.contains("<<"));
        let t = tool_words(w);
        if writes_named(w, &|a| names_cue_own(a, &cue_dir)) || (fed && names_cue_own(command, &cue_dir)) {
            Some("a change to Cue's own settings or database, which are only the user's".to_string())
        } else if writes_named(w, &claude_settings) || (fed && claude_settings(command)) {
            Some("a change to Claude Code's settings, which hold Cue's hooks and are only the user's".to_string())
        } else if installs(&t) {
            Some("an install".into())
        } else if builds(&t) {
            Some("a build".into())
        } else if program(&w[0]) == "sqlite3" && sqlite_writes(&w[1..]) {
            Some("a change to a database (open it with sqlite3 -readonly to read)".into())
        } else {
            // Each file where it lands: a relative one in the folder the part runs in; one after a `cd` only the
            // shell can place, as a `$TMPDIR/x` is, outside.
            let placed = |f: &str| -> Option<String> {
                let e = expanded(f, &home, here.unwrap_or(cwd))?;
                if e.starts_with('/') { Some(e) } else { here.map(|h| format!("{}/{e}", h.trim_end_matches('/'))) }
            };
            written_files(w).into_iter().find(|f| placed(f).is_some_and(|e| in_project(&e))).map(|f| format!("a write into the project ({f})"))
        }
    };
    let mut here: Option<String> = Some(cwd.to_string()).filter(|c| !c.is_empty());
    for w in &ps {
        if let Some(said) = what(w, here.as_deref()) {
            return Some(said);
        }
        if matches!(w[0].as_str(), "cd" | "pushd") {
            here = moved_to(w.get(1).map(String::as_str), here.as_deref(), &home);
        }
    }
    None
}

/// Where a `cd <to>` run in `here` moves: home for none, `~`/`$HOME` read as home, a relative one under `here`; None
/// for one only the shell can place (`cd -`, `cd $DIR`) or from a folder not known.
fn moved_to(to: Option<&str>, here: Option<&str>, home: &str) -> Option<String> {
    let Some(to) = to.filter(|t| !t.starts_with('-')) else { return Some(home.to_string()).filter(|h| !h.is_empty() && to.is_none()) };
    let e = expanded(to, home, here.unwrap_or(""))?;
    if e.starts_with('/') { Some(e) } else { here.map(|h| format!("{}/{e}", h.trim_end_matches('/'))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a command changes, its writes by place not looked at.
    fn change(c: &str) -> Option<String> {
        shell_change_in(c, "/r", "s1", &|_| false)
    }

    #[test]
    fn reads_pass_and_changes_are_named() {
        for c in [
            "git log --oneline -5",
            "git status && git diff main",
            "git show HEAD:src/a.rs",
            "git fetch origin",
            "git branch",
            "git branch --show-current",
            "git branch --list 'desk/*'",
            "git branch -vv --contains abc123",
            "git worktree list",
            "git stash list",
            "git tag -l",
            "git config --get user.name",
            "git remote -v",
            "git symbolic-ref --short HEAD",
            "grep -rn install README.md",
            "rg make src",
            "ls go/",
            "sqlite3 -readonly ~/.cue/cue.db \"select * from items\"",
            "sqlite3 ~/.cue/cue.db \"select count(*) from items\"",
            "sqlite3 db \"select a from t\" | grep -i delete",
            "sqlite3 db \"select replace(a,'x','y') from t\"",
            "sqlite3 -cmd \".open --readonly db\" \"insert into t values (1)\"",
            "sqlite3 -readonly db \"update t set a = 1\"",
            "sqlite3 db 'pragma table_info(t)'",
            "nc -U ~/.cue/cue.sock",
            "cat ~/.cue/config.json",
            "jq .project ~/.cue/config.json",
            "cat Makefile",
            "sqlite3 db \"select a from t where n > 3\"",
            "sqlite3 db \"with x as (select 1) select replace(a,'x','y') from x\"",
            "cat ~/.cue/config.json 2>&1",
            "jq .project ~/.cue/config.json 2>/dev/null",
            "sqlite3 -readonly ~/.cue/cue.db \"select * from t where a > 1\"",
            "cat ~/.claude/settings.json",
            "git branch --sort -committerdate",
            "git branch --format '%(refname)' --list",
            "git bisect log",
            "git lfs ls-files",
            "git sparse-checkout list",
            "cat > /notes/n.md <<EOF\nnpm install x\nmake\nEOF",
            "bash -c 'git log -1'",
            "sqlite3 db \"select a,\nreplace(b,'x','y'),\nupdated\nfrom t\"",
            "sqlite3 db \"select 1;\n.tables\"",
            "echo x 2>&1 >&-",
            "python3 - <<EOF\nprint(open('notes.md').read())\nEOF",
        ] {
            assert_eq!(change(c), None, "{c}");
        }
        for (c, what) in [
            ("git commit -am 'x'", "git commit"),
            ("cd /r && git merge desk/12", "git merge"),
            ("git push origin main", "git push"),
            ("git tag v1.2", "git tag"),
            ("git branch -D old", "git branch"),
            ("git branch mine", "git branch"),
            ("git config user.name me", "git config"),
            ("git remote add up url", "git remote"),
            ("git submodule update --init", "git submodule"),
            ("git notes add -m x", "git notes"),
            ("git reflog expire --all", "git reflog"),
            ("git symbolic-ref HEAD refs/heads/x", "git symbolic-ref"),
            ("git worktree add ../w", "git worktree"),
            ("git clean -fd", "git clean"),
            ("scripts/release.sh 0.2.5", "a release"),
            ("npm install left-pad", "an install"),
            ("brew install jq", "an install"),
            ("cargo build --release", "a build"),
            ("cd src-tauri && cargo run -q -p xtask -- check", "a build"),
            ("npm run build", "a build"),
            ("xcodebuild -scheme App", "a build"),
            ("make", "a build"),
            ("sqlite3 db \"update items set state='done'\"", "a change to a database"),
            ("sqlite3 db 'Insert into t values (1)'", "a change to a database"),
            ("echo -readonly; sqlite3 db \"insert into t values (1)\"", "a change to a database"),
            ("sqlite3 db \"select 1; insert into t values (2)\"", "a change to a database"),
            ("sqlite3 db \"with x as (select 1) update t set a = 1\"", "a change to a database"),
            ("sqlite3 db < schema.sql", "a change to a database"),
            ("echo '{}' > ~/.cue/config.json", "a change to Cue's own"),
            ("sed -i '' s/false/true/ ~/.cue/config.json", "a change to Cue's own"),
            ("python3 -c 'x' ~/.cue/config.json", "a change to Cue's own"),
            ("echo '{}'>~/.cue/config.json", "a change to Cue's own"),
            ("jq '.a=1' ~/.cue/config.json > ~/.cue/config.json", "a change to Cue's own"),
            ("python3 -c \"import os; open(os.path.expanduser('~/.cue/config.json'),'w').write('{}')\"", "a change to Cue's own"),
            ("echo '{}' > ~/.claude/settings.json", "a change to Claude Code's settings"),
            ("sed -i '' s/x/y/ .claude/settings.local.json", "a change to Claude Code's settings"),
            ("bash -lc \"npm install x\"", "an install"),
            ("bash -c \"make\"", "a build"),
            ("bash -c \"git commit -am x\"", "git commit"),
            ("bash -c 'sqlite3 db \"update t set a = 1\"'", "a change to a database"),
            ("git branch --abbrev 8", "git branch"),
            ("git bisect start", "git bisect"),
            ("git update-index --assume-unchanged a", "git update-index"),
            ("git read-tree HEAD", "git read-tree"),
            ("git replace abc def", "git replace"),
            ("git sparse-checkout set src", "git sparse-checkout"),
            ("git lfs pull", "git lfs"),
            ("git maintenance start", "git maintenance"),
            ("A=\"a b\" make", "a build"),
            ("bun tauri build", "a build"),
            ("echo x | tee ~/.cue/config.json", "a change to Cue's own"),
            ("sh -c 'uv add x'", "an install"),
            ("sqlite3 db \"select 1\n.import a.csv t\"", "a change to a database"),
            ("echo x >& ~/.cue/config.json", "a change to Cue's own"),
            ("echo x >&~/.cue/config.json", "a change to Cue's own"),
            ("sed -Ei '' s/a/b/ ~/.cue/config.json", "a change to Cue's own"),
            ("sed -ni s/a/b/p ~/.cue/config.json", "a change to Cue's own"),
            ("python3.12 -c x ~/.cue/config.json", "a change to Cue's own"),
            ("awk -i inplace '{print}' ~/.cue/config.json", "a change to Cue's own"),
            ("curl -o ~/.cue/config.json https://x", "a change to Cue's own"),
            ("rsync a ~/.cue/config.json", "a change to Cue's own"),
            ("python3 - <<'EOF'\nopen('/u/.cue/config.json','w').write('{}')\nEOF", "a change to Cue's own"),
            ("node - <<EOF\nrequire('fs').writeFileSync('.claude/settings.json','{}')\nEOF", "a change to Claude Code's settings"),
            ("env -i make", "a build"),
            ("sudo -u x npm install y", "an install"),
            ("time -p make", "a build"),
            ("ls | xargs make", "a build"),
            ("if true; then make; fi", "a build"),
            ("for a in b; do npm i; done", "an install"),
            ("{ make; }", "a build"),
            ("! make", "a build"),
            ("timeout 10 make", "a build"),
            ("nice -n 5 make", "a build"),
            ("python -m pip install x", "an install"),
            ("cargo +nightly build", "a build"),
            ("npx tauri build", "a build"),
        ] {
            let got = change(c).unwrap_or_else(|| panic!("{c} passed"));
            assert!(got.starts_with(what), "{c}: {got}");
        }
        assert!(change("tests/run.sh unit").is_some(), "a test run");
        assert!(change("rm -rf src").is_some(), "a delete");
    }

    #[test]
    fn shell_writes_into_the_project_are_refused_by_place() {
        // The session's folder /r is the project; a relative file is placed in it first.
        let in_project = |f: &str| f.starts_with("/r/");
        for c in ["cat > src/a.rs", "sed -i '' s/a/b/ src/a.rs", "echo x 2>&1 | tee src/a.rs", "cp /x/a src/b.rs", "mv /x/a src/b.rs"] {
            let got = shell_change_in(c, "/r", "s1", &in_project).unwrap_or_else(|| panic!("{c} passed"));
            assert!(got.starts_with("a write into the project"), "{c}: {got}");
        }
        for c in ["cat > /notes/a.md", "cat src/a.rs 2>/dev/null", "cp src/a.rs /notes/b.rs", "sed -i '' s/a/b/ /notes/a.md"] {
            assert_eq!(shell_change_in(c, "/r", "s1", &in_project), None, "{c}");
        }
    }

    #[test]
    fn what_the_shell_places_or_quotes_is_read_as_it_would() {
        let home = std::env::var("HOME").unwrap();
        // The place test as lead_guard.rs gives it, here: the session's folder /r and the home's notes.
        let in_project = |f: &str| !f.starts_with('/') || f.starts_with("/r/") || f.starts_with(&format!("{home}/proj/"));
        let at = |c: &str| shell_change_in(c, "/r", "s1", &in_project);
        // A `~` is home, a `$` word only the shell places: never joined onto the session's folder.
        for c in ["echo x > ~/.claude/projects/p/memory/a.md", "echo x > $TMPDIR/x", "echo x > \"$SCRATCH/x\"", "echo x > $(mktemp)", "echo x > ~/notes.md"] {
            assert_eq!(at(c), None, "{c}");
        }
        assert!(at("echo x > ~/proj/src/a.rs").is_some_and(|w| w.starts_with("a write into the project")), "home, then the place test");
        for c in ["echo x > $HOME/proj/src/a.rs", "echo x > ${HOME}/proj/a", "echo x > $PWD/src/a.rs", "bash -c '> src/a.rs'", "sh -c \">src/a.rs\"", "mv src/a.rs /tmp/x"] {
            assert!(at(c).is_some_and(|w| w.starts_with("a write into the project")), "{c}");
        }
        // A quoted `>` before a pipe stays the argument it is.
        assert_eq!(parts("rg '>'|tee f"), vec![vec!["rg", "\\>"], vec!["tee", "f"]]);
        // A quoted `>` is an argument, not a redirect.
        for c in ["rg '>=' src", "grep \">\" f", "echo \"> note\"", "grep x \\> f", "cmd >= f"] {
            assert_eq!(at(c), None, "{c}");
        }
        assert!(at("echo x > src/a.rs").is_some(), "a redirect into the project");
        // A copy by its destination only, rsync to another machine none.
        for c in ["cp ~/.cue/cue.db /tmp/x.db", "rsync -a src/ host:backup/", "rsync src/ me@host:/srv/x/"] {
            assert_eq!(at(c), None, "{c}");
        }
        assert!(at("mv ~/.cue/cue.db /tmp/x.db").is_some(), "a move takes it away");
        // A redirect written apart is no destination: the copy's or the edit's own file still is.
        for c in ["cp a src/b.rs 2> /dev/null", "cp a src/b.rs > /dev/null", "sed -i s/a/b/ src/a.rs 2> /dev/null"] {
            assert!(at(c).is_some_and(|w| w.starts_with("a write into the project")), "{c}");
        }
        // A note's text quoting git is no git call.
        assert_eq!(at("cat > /tmp/note.md <<EOF\ngit push origin main is refused\ngit commit too\nEOF"), None);
        // Git behind keywords and wrappers is still git.
        for (c, what) in [
            ("if x; then git commit -am x; fi", "git commit"),
            ("for b in a; do git merge $b; done", "git merge"),
            ("time git push origin main", "git push"),
            ("sudo git reset --hard", "git reset"),
            ("ls | xargs git add", "git add"),
        ] {
            assert_eq!(change(c).as_deref(), Some(what), "{c}");
        }
    }

    /// The hook's prefilter (hook.rs `lead_hands_off`): a file write reaches Cue's place test; reads, and output
    /// thrown away, don't.
    #[test]
    fn a_shell_write_goes_to_cue_for_a_leads_place_test() {
        for c in ["echo x > src/a.rs", "sed -i '' s/a/b/ src/a.rs", "cp x src/b.rs", "echo x | tee src/a.rs", "npm install x"] {
            assert!(sent_to_cue(c, "/r", "s1"), "{c}");
        }
        for c in ["ls 2>/dev/null", "grep x f", "cargo metadata 2>&1 | head", "rg '>=' src", "ls >/dev/null 2>&1", "echo x > $TMPDIR/x"] {
            assert!(!sent_to_cue(c, "/r", "s1"), "{c}");
        }
    }

    #[test]
    fn a_command_is_split_as_a_shell_splits_it() {
        assert_eq!(parts("A=1 sudo sqlite3 db \"select 1; select 2\" | grep x"), vec![vec!["sqlite3", "db", "select 1; select 2"], vec!["grep", "x"]]);
        assert_eq!(parts("echo 'a|b' && ls"), vec![vec!["echo", "a|b"], vec!["ls"]]);
        assert_eq!(parts("echo x>f 2>&1 'n > 3'"), vec![vec!["echo", "x", ">f", "2>&1", "n > 3"]]);
    }
}
