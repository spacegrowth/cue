//! Ask me before: per project, the few kinds of step you want to say yes to first. Asked once, as a project's Desk
//! gets its first lead (the window's Ask me before dialog), and kept in config.json as `project.oneway`: project → its
//! kinds' keys; `project.asked` lists the projects whose answer was given. A project not in `project.oneway` has the
//! default, the rule from before there was a question: a push to main (or master).
//!
//! Not a policy engine: a short fixed list of known kinds. The ones Cue can see in a tool call (`offered`) are checked
//! from the command's own words (a step inside a script isn't seen) on every session of a project with a Desk: the agent's PreToolUse hook (hook.rs `guard`) and Pi's
//! extension stop the call and Cue asks you (hub/guard.rs). The others can't be told from a command's words, so they
//! aren't offered; one carried over from before still reaches the sessions as words. A crew commit on main is still
//! marked one-way on its crew log (sessions/crew_log.rs; its Undo says "Make a revert").

use super::shell_words::{tokens, without_redirects, Tok, Word};
use serde_json::{json, Value};

/// Changing when Cue asks you from chat (#2097): what your words say, the lines that change it, and the deletes of
/// build folders "except what can be rebuilt" lets through.
#[path = "asks_less.rs"]
pub(crate) mod asks_less;
#[path = "rebuildable.rs"]
pub(crate) mod rebuildable;
#[path = "settings_less.rs"]
pub(crate) mod settings_less;

/// One kind of step: its key in config, its words in the window, and as the sessions' instructions say it.
/// `offered`: Cue checks it before the call runs, so the window offers it; else `why` it can't.
pub struct Kind {
    pub key: &'static str,
    pub label: &'static str,
    pub ask: &'static str,
    pub offered: bool,
    pub why: &'static str,
}

/// The kinds, in the order the window shows them and the sessions are told them.
pub const KINDS: &[Kind] = &[
    Kind { key: "main", label: "Pushing to main", ask: "a push to main or master", offered: true, why: "" },
    Kind { key: "push", label: "Pushing any branch", ask: "a push of any branch", offered: true, why: "" },
    Kind { key: "release", label: "Releasing", ask: "a release (a release script, a tag, a package publish)", offered: true, why: "" },
    Kind { key: "deploy", label: "Deploying", ask: "a deploy", offered: false, why: "a deploy can be any command, so Cue can't tell one apart" },
    Kind { key: "data", label: "Deleting files", ask: "deleting files or data (rm, git rm, git clean, a dropped table)", offered: true, why: "" },
    Kind { key: "outside", label: "Files outside the project", ask: "changing files outside this project's folder", offered: false, why: "a command can write anywhere, so Cue can't see which files it changes" },
];

/// A project never set: a push to main.
pub const DEFAULT: &[&str] = &["main"];

/// What the question ticks for a project never set.
pub const ASK_DEFAULT: &[&str] = &["main", "release", "data"];

/// Deleting files's middle choice (#2097): with `data`, a delete asks except when everything it deletes is a build
/// folder that can be rebuilt (desk/rebuildable.rs). Kept in the kinds' list; never a kind of step of its own.
pub const REBUILT: &str = "rebuilt";

/// `keys` (KINDS's, in their order) with REBUILT after them when `list` has it and they ask before a delete.
fn with_rebuilt(mut keys: Vec<&'static str>, list: &[&str]) -> Vec<&'static str> {
    if keys.contains(&"data") && list.contains(&REBUILT) {
        keys.push(REBUILT);
    }
    keys
}

/// Project `project`'s kinds in config `c`: what you checked, else the default.
pub fn kinds_in(c: &Value, project: &str) -> Vec<&'static str> {
    match c.pointer("/project/oneway").and_then(|m| m.get(project)).and_then(Value::as_array) {
        Some(list) => {
            let list: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
            with_rebuilt(KINDS.iter().map(|k| k.key).filter(|k| list.contains(k)).collect(), &list)
        }
        None => DEFAULT.to_vec(),
    }
}

/// Whether any project's Ask me before is "Deleting files, except what can be rebuilt" (#2097): your yes to Cue's own
/// clearing of build files too (hub/landing/disk.rs `allowed`).
pub fn rebuilt_anywhere() -> bool {
    let c = crate::config::load();
    c.pointer("/project/oneway").and_then(Value::as_object).is_some_and(|m| m.keys().any(|p| kinds_in(&c, p).contains(&REBUILT)))
}

/// Project `project`'s kinds, as config.json says now.
pub fn kinds(project: &str) -> Vec<&'static str> {
    kinds_in(&crate::config::load(), project)
}

/// Whether project `project` was asked (its answer given, or the question put off) in config `c`.
pub fn asked_in(c: &Value, project: &str) -> bool {
    c.pointer("/project/asked").and_then(Value::as_array).is_some_and(|l| l.iter().any(|v| v.as_str() == Some(project)))
}

/// What the question ticks for `project` in config `c`: what it was set to before (One-way here, carried over), else
/// ASK_DEFAULT.
pub fn question_in(c: &Value, project: &str) -> Vec<&'static str> {
    match c.pointer("/project/oneway").and_then(|m| m.get(project)) {
        Some(_) => kinds_in(c, project),
        None => ASK_DEFAULT.to_vec(),
    }
}

/// Whether a crew commit on `branch` is one-way in a project with `kinds`: a commit on main or master when a push to
/// main is one of them (its Undo then makes a revert).
pub fn commit_one_way(kinds: &[&str], branch: &str) -> bool {
    matches!(branch, "main" | "master") && kinds.contains(&"main")
}

/// Whether a shell command an agent asks to run is one of `kinds`, read from its words alone (the current branch
/// unknown): the tests' short form of `call_hits`.
#[cfg(test)]
pub fn command_one_way(kinds: &[&str], command: &str) -> bool {
    hits(command, &|_| None).iter().any(|k| kinds.contains(k))
}

/// The kinds a tool call is, whatever is set: its command (`command`, a string or an argument list), or a patch that
/// deletes a file (Codex's apply_patch). `branch(dir)`: the branch checked out in the session's folder, or in `dir`
/// under it (`git -C dir`), when the caller can look (the hook, on the session's own machine); None when it can't.
pub fn call_hits(tool_input: &Value, branch: &dyn Fn(Option<&str>) -> Option<String>) -> Vec<&'static str> {
    call_hits_with(tool_input, branch, &|_| false)
}

/// `call_hits`, where a delete of only folders `rebuilt` says can be rebuilt (desk/rebuildable.rs, #2097) isn't one:
/// Ask me before's "except what can be rebuilt".
pub fn call_hits_with(tool_input: &Value, branch: &dyn Fn(Option<&str>) -> Option<String>, rebuilt: &dyn Fn(&str) -> bool) -> Vec<&'static str> {
    let text = match tool_input.get("command") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            let args: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            // A shell given its script (`bash -lc "rm -rf dist"`): the script, read as a command line.
            match args.as_slice() {
                [sh, flag, script] if SHELLS.contains(&sh.rsplit('/').next().unwrap_or(sh)) && flag.starts_with('-') && flag.ends_with('c') => script.to_string(),
                _ => args.join(" "),
            }
        }
        _ => ["input", "patch"].iter().find_map(|k| tool_input.get(*k).and_then(Value::as_str)).unwrap_or("").to_string(),
    };
    let mut out = read(&text, &Look { branch, rebuilt }, 0);
    if text.contains("*** Delete File:") && !out.contains(&"data") {
        out.push("data");
    }
    in_order(out)
}

/// The kinds a shell command is: a git push (`push`), one to main or master (`main`), a release (`release`), or one
/// that deletes files or data (`data`). Each part of it (split at `&&`, `||`, `;`, `|` and new lines) is read alone.
///
/// Read as a shell reads it (#1297): text in quotes is one word, never commands of its own (a commit message, a
/// pattern searched for), unless a shell is handed it (`bash -c "…"`, `ssh box "…"`, `"$(…)"`). A delete asks about
/// nothing when all it deletes is scratch (also named through a variable the command set, or after a `cd` there)
/// or a file this very command wrote first.
pub fn hits(command: &str, branch: &dyn Fn(Option<&str>) -> Option<String>) -> Vec<&'static str> {
    in_order(read(command, &Look { branch, rebuilt: &|_| false }, 0))
}

/// What reading a command may ask the caller: the branch checked out (in a folder), and whether a deleted path can be
/// rebuilt (#2097: never, unless Ask me before says so).
struct Look<'a> {
    branch: &'a dyn Fn(Option<&str>) -> Option<String>,
    rebuilt: &'a dyn Fn(&str) -> bool,
}

/// How deep a script inside a script is still read.
const DEPTH: usize = 4;

fn read(command: &str, look: &Look<'_>, depth: usize) -> Vec<&'static str> {
    let command = without_written_text(command);
    // A quote that never closes: read without quotes, every word a possible command, as before.
    let toks = tokens(&command, true).or_else(|| tokens(&command, false)).unwrap_or_default();
    let mut seen = Seen::default();
    let mut out: Vec<&'static str> = vec![];
    let mut part: Vec<Word> = vec![];
    let mut before = String::new();
    for t in toks.into_iter().chain([Tok::Op(String::new())]) {
        match t {
            Tok::W(w) => part.push(w),
            Tok::Op(op) => {
                if !seen.strict && part.iter().any(|w| !w.quoted && BLOCK.contains(&w.text.as_str())) {
                    seen = Seen { strict: true, cd_seen: seen.cd_seen, ..Default::default() };
                }
                let words: Vec<Word> = std::mem::take(&mut part).into_iter().filter(|w| w.quoted || !w.text.chars().all(|c| c == '{' || c == '}')).collect();
                if !words.is_empty() {
                    for k in seen.part(&words, &before, &op, look, depth) {
                        if !out.contains(&k) {
                            out.push(k);
                        }
                    }
                }
                seen.after(&op);
                before = op;
            }
        }
    }
    out
}

/// Words that open or close a block (`if … fi`, a loop, a `{ … }` group or function): what runs in one depends on
/// more than the order of the words, so from the first of them on a command is read strictly (`Seen::strict`).
const BLOCK: &[&str] = &["if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac", "function", "select", "{", "}"];

/// What a command's earlier parts tell about a later delete: the variables it set to a plain path, the folder a
/// `cd` moved it to, the files it wrote from scratch. Each only where it's sure: nothing from inside a block, a
/// subshell or a pipe, nor from a part that an earlier one failing would skip.
#[derive(Default)]
struct Seen {
    /// A block has begun (`BLOCK`): what was learnt is dropped and nothing more is (a loop runs its lines again,
    /// after later ones), so from there a delete is read from its own words.
    strict: bool,
    vars: std::collections::HashMap<String, String>,
    /// The folder a `cd … &&` moved to, for the rest of that `&&` chain.
    here: Option<String>,
    /// `here` as it was outside each open `(`.
    outer: Vec<Option<String>>,
    /// The files written anew (`> file`) in the folder the command is still in.
    written: Vec<String>,
    /// A part changed folder: from then on a path is only where it's said to be when it's whole, or the folder is known.
    cd_seen: bool,
    /// An earlier part of this chain may have failed (it's joined by `&&`, `||` or a pipe): this one may not run.
    unsure: bool,
}

impl Seen {
    /// A part is over, `op` after it.
    fn after(&mut self, op: &str) {
        match op {
            "&&" | "" => {}
            "(" => self.outer.push(self.here.clone()),
            ")" => {
                self.here = self.outer.pop().flatten();
                self.written.clear();
            }
            ";" | "\n" => {
                self.here = None;
                self.unsure = !self.outer.is_empty();
            }
            "`" => {
                self.here = None;
                self.written.clear();
            }
            _ => self.here = None,
        }
    }

    /// `word` with a variable the command set at its start filled in (`$S/x`, `${S}/x`).
    fn expand(&self, word: &str) -> String {
        let Some(rest) = word.strip_prefix('$') else { return word.to_string() };
        let (name, tail) = match rest.strip_prefix('{') {
            Some(r) => match r.split_once('}') {
                Some(x) => x,
                None => return word.to_string(),
            },
            None => rest.split_at(rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len())),
        };
        match self.vars.get(name) {
            Some(v) => format!("{v}{tail}"),
            None => word.to_string(),
        }
    }

    /// Where `path` is: as written when absolute (or a variable's), else in the folder a `cd` moved to.
    fn place(&self, path: &str) -> String {
        match &self.here {
            Some(h) if !path.starts_with(['/', '$', '~']) => format!("{h}/{path}"),
            _ => path.to_string(),
        }
    }

    /// Whether the part `all` is only settings (`S=/tmp/x`): each kept when sure to have run here, with a plain
    /// value, else forgotten. In any other part, a name it may set some other way (`read S`, `for S in …`,
    /// `export S=…`) is forgotten.
    fn settings(&mut self, all: &[&str], before: &str, after: &str) -> bool {
        let set: Vec<Option<(&str, &str)>> = all.iter().map(|t| t.split_once('=').filter(|(n, _)| is_name(n))).collect();
        if !set.iter().all(Option::is_some) {
            for t in all {
                self.vars.remove(t.split('=').next().unwrap_or(t));
            }
            return false;
        }
        let sure = !self.strict && !self.unsure && self.outer.is_empty() && before != "|" && matches!(after, ";" | "\n" | "&&" | "");
        for (name, value) in set.into_iter().flatten() {
            if sure && !value.contains(['$', '`', '~', '*', '?']) {
                self.vars.insert(name.to_string(), value.to_string());
            } else {
                self.vars.remove(name);
            }
        }
        true
    }

    /// A part that changes folder (`w`, then `after`): where it is now when that's sure (`cd /tmp/x &&`), else
    /// unknown; the files written before it are no longer named from here.
    fn moved(&mut self, w: &[&str], after: &str) {
        if !matches!(w[0], "cd" | "pushd" | "popd") {
            return;
        }
        self.cd_seen = true;
        self.here = match w {
            ["cd", to] if !self.strict && after == "&&" && plain_path(to) => Some(self.place(to)).filter(|p| p.starts_with('/')),
            _ => None,
        };
        self.written.clear();
    }

    /// The kinds one part is. `before` and `after`: the operators around it.
    fn part(&mut self, words: &[Word], before: &str, after: &str, look: &Look<'_>, depth: usize) -> Vec<&'static str> {
        let mut out = vec![];
        let texts: Vec<String> = words.iter().map(|w| self.expand(&w.text)).collect();
        let all: Vec<&str> = texts.iter().map(String::as_str).collect();
        // A script handed to a shell, or a command run inside double quotes: read as commands too.
        let shell = all.iter().any(|x| {
            let name = x.rsplit('/').next().unwrap_or(x);
            SHELLS.contains(&name) || matches!(name, "ssh" | "eval")
        });
        if depth < DEPTH {
            for w in words.iter().filter(|w| w.subst || (shell && w.quoted && w.text.contains(char::is_whitespace))) {
                out.extend(read(&w.text, look, depth + 1));
            }
        }
        if self.settings(&all, before, after) {
            return out;
        }
        let (w, wrote) = without_redirects(words, &all);
        if w.is_empty() {
            return out;
        }
        self.moved(&w, after);
        // A build folder that can be rebuilt (#2097): only in the command itself (not a script it hands a shell or
        // another machine), and only where the folder it's in is known (no cd it can't follow).
        let sure_here = |t: &str| t.starts_with('/') || self.here.is_some() || !(self.cd_seen || self.strict);
        let safe = |t: &str| {
            let at = self.place(t);
            scratch(&at) || self.written.contains(&at) || (depth == 0 && sure_here(t) && (look.rebuilt)(&at))
        };
        let said = texts.join(" ").to_lowercase();
        out.extend(part_hits(&said, &w, &safe, look.branch));
        if !self.strict && !self.unsure {
            let wrote: Vec<String> = wrote.iter().filter(|t| !t.contains(['$', '`', '*', '?'])).map(|t| self.place(t)).collect();
            self.written.extend(wrote);
        }
        self.unsure |= matches!(after, "&&" | "||" | "|" | "&");
        out
    }
}

/// A variable's name.
fn is_name(n: &str) -> bool {
    !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A folder named in full by its words: no variable, home, wildcard, option or step up.
fn plain_path(p: &str) -> bool {
    !p.is_empty() && !p.starts_with('-') && !p.contains(['$', '`', '~', '*', '?']) && !p.split('/').any(|c| c == "..")
}

/// `command` without the text it hands a program to read (a here-document: `python3 - <<'EOF'` … `EOF`, or
/// `cat > f <<EOF` … `EOF`): that text is a file's contents or a script for another language, so words in it
/// ("rm -rf build" in a test, "DELETE FROM" in Rust) aren't commands run (#398). Kept when a shell runs it
/// (`bash <<EOF`), since then each line is a command.
pub(crate) fn without_written_text(command: &str) -> String {
    let mut out = String::new();
    let mut ends: Vec<String> = vec![];
    let mut keep_body = false;
    for line in command.split_inclusive('\n') {
        if let Some(end) = ends.first() {
            let done = line.trim_end_matches(['\n', '\r']).trim_start_matches('\t') == end;
            if done {
                ends.remove(0);
            }
            if keep_body || done {
                out.push_str(line);
            }
            if ends.is_empty() {
                keep_body = false;
            }
            continue;
        }
        out.push_str(line);
        // The here-documents this line starts: each `<<` (not `<<<`), its word with quotes taken off.
        let mut rest = line;
        while let Some(i) = rest.find("<<") {
            let after = &rest[i + 2..];
            if after.starts_with('<') {
                rest = after.trim_start_matches('<');
                continue;
            }
            let word: String = after.trim_start_matches('-').trim_start().chars().take_while(|c| !c.is_whitespace() && !matches!(c, ';' | '&' | '|' | ')' | '<' | '>')).collect();
            let word = word.trim_matches(|c| c == '\'' || c == '"').trim_start_matches('\\').to_string();
            if word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
                // Run by a shell (or on another machine): a shell or ssh before `<<` on its part of the line is sh, bash or zsh.
                let before = rest[..i].rsplit(['&', '|', ';', '(']).next().unwrap_or("");
                keep_body |= before.split_whitespace().any(|w| SHELLS.contains(&w.rsplit('/').next().unwrap_or(w)) || w == "ssh");
                ends.push(word);
            }
            rest = after;
        }
    }
    // A `<<` with no end line (one inside quotes, say) wasn't a here-document: everything is read.
    if ends.is_empty() { out } else { command.to_string() }
}

fn in_order(list: Vec<&'static str>) -> Vec<&'static str> {
    KINDS.iter().map(|k| k.key).filter(|k| list.contains(k)).collect()
}

/// The words that only start a command: `sudo rm`, `env X=1 rm`, `xargs rm`, `find … -exec rm`.
const PREFIX: &[&str] = &["sudo", "env", "nohup", "time", "command", "exec", "xargs", "-exec", "-execdir", "doas"];

/// The shells a script is run by.
const SHELLS: &[&str] = &["sh", "bash", "zsh"];

/// Whether word `i` of a command is where a command starts: first, or after a prefix (sudo, xargs, find's -exec),
/// settings (`FOO=1`) and options.
fn at_start(w: &[&str], i: usize) -> bool {
    i == 0 || PREFIX.contains(&w[i - 1]) || STARTS.contains(&w[i - 1]) || w[..i].iter().all(|y| y.contains('=') || PREFIX.contains(y) || y.starts_with('-'))
}

/// The shell's own words a command comes right after (`then rm x`, `do git push`).
const STARTS: &[&str] = &["if", "then", "else", "elif", "do", "while", "until", "!"];

/// The commands that delete files.
const DELETERS: &[&str] = &["rm", "rmdir", "unlink", "shred", "trash", "srm"];

/// Where a deleted file is only scratch: never asked about. (A path that steps up, `/tmp/../x`, is wherever it ends.)
fn scratch(path: &str) -> bool {
    ["/tmp/", "/private/tmp/", "/var/folders/", "$TMPDIR", "${TMPDIR"].iter().any(|p| path.starts_with(p)) && !path.split('/').any(|c| c == "..")
}

/// One part's kinds. `said`: its text in small letters; `w`: its words (redirects left out); `safe`: whether
/// deleting a path loses nothing (scratch, or a file this command wrote first).
fn part_hits(said: &str, w: &[&str], safe: &dyn Fn(&str) -> bool, branch: &dyn Fn(Option<&str>) -> Option<String>) -> Vec<&'static str> {
    let mut out = vec![];
    // Deleting: a deleter where a command starts (after sudo, env's settings, xargs, find's -exec), not of scratch.
    for (i, x) in w.iter().enumerate() {
        let name = x.rsplit('/').next().unwrap_or(x);
        if at_start(w, i) && DELETERS.contains(&name) {
            let targets: Vec<&&str> = w[i + 1..].iter().take_while(|y| !PREFIX.contains(y)).filter(|y| !y.starts_with('-')).collect();
            if targets.is_empty() || !targets.iter().all(|t| safe(t)) {
                out.push("data");
            }
        }
    }
    if w.contains(&"find") && w.contains(&"-delete") {
        out.push("data");
    }
    if ["drop table", "drop database", "drop schema", "truncate table", "delete from"].iter().any(|s| said.contains(s)) {
        out.push("data");
    }
    // A run that only shows what it would do (`release.sh … --dry-run`, `npm publish --dry-run`) releases nothing.
    let dry = w.contains(&"--dry-run");
    // A release: the project's release script, a GitHub release, a package published.
    // The script run, itself or by a shell (`bash scripts/release.sh`), not named (`cat scripts/release.sh`).
    let run = |i: usize| at_start(w, i) || (i > 0 && SHELLS.contains(&w[i - 1]) && at_start(w, i - 1));
    if !dry && w.iter().enumerate().any(|(i, x)| x.rsplit('/').next() == Some("release.sh") && run(i)) {
        out.push("release");
    }
    if w.windows(3).any(|p| p[0] == "gh" && p[1] == "release" && matches!(p[2], "create" | "upload" | "edit" | "delete")) {
        out.push("release");
    }
    // A pull request merged on GitHub: into its base branch, main as a rule.
    if w.windows(3).any(|p| p[0] == "gh" && p[1] == "pr" && p[2] == "merge") {
        out.extend(["push", "main"]);
    }
    if !dry && w.windows(2).any(|p| matches!(p[0], "npm" | "pnpm" | "yarn" | "cargo" | "twine" | "gem" | "poetry" | "flit") && matches!(p[1], "publish" | "upload")) {
        out.push("release");
    }
    if let Some(g) = w.iter().position(|x| *x == "git" || x.ends_with("/git")) {
        out.extend(git_hits(&w[g + 1..], branch));
    }
    out
}

/// A git command's kinds: its subcommand found past git's own options (`-C <dir>`, `-c <key=value>`).
fn git_hits(git: &[&str], branch: &dyn Fn(Option<&str>) -> Option<String>) -> Vec<&'static str> {
    let (mut i, mut dir) = (0, None);
    while i < git.len() {
        match git[i] {
            "-C" => {
                dir = git.get(i + 1).copied();
                i += 2;
            }
            "-c" | "--git-dir" | "--work-tree" | "--namespace" => i += 2,
            x if x.starts_with('-') => i += 1,
            _ => break,
        }
    }
    let Some(sub) = git.get(i) else { return vec![] };
    let args = &git[i + 1..];
    let opt = |names: &[&str]| args.iter().any(|a| names.contains(a));
    // A short flag, alone or in a bundle (`-fdx` holds f).
    let short = |c: char| args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(c));
    // The options of this subcommand that take the next word as their value (`-u` is a flag on push, a key on tag).
    let valued: &[&str] = match *sub {
        "push" => &["-o", "--push-option", "--repo", "--receive-pack", "--exec"],
        "tag" => &["-m", "-F", "-u", "--message", "--file", "--local-user", "--cleanup", "--format", "--sort", "--color", "--column", "--contains", "--no-contains", "--merged", "--no-merged", "--points-at"],
        _ => &[],
    };
    let positional = || -> Vec<&str> {
        let mut out = vec![];
        let mut j = 0;
        while j < args.len() {
            let a = args[j];
            if valued.contains(&a) {
                j += 2;
                continue;
            }
            if !a.starts_with('-') {
                out.push(a);
            }
            j += 1;
        }
        out
    };
    match *sub {
        // A push that only shows what it would send.
        "push" if opt(&["-n", "--dry-run"]) => vec![],
        "push" => {
            // The branch checked out, when the push names none: unknown (a detached head, git can't say) counts as main.
            let here_main = || branch(dir).is_none_or(|b| matches!(b.as_str(), "main" | "master"));
            let refs: Vec<&str> = positional().into_iter().skip(1).collect();
            push_hits(&refs, opt(&["--all", "--mirror"]), opt(&["--tags", "--follow-tags"]), &here_main)
        }
        // A tag made (not listed, read or deleted).
        "tag" if !opt(&["-l", "--list", "-d", "--delete", "-v", "--verify", "-n", "--contains", "--points-at"]) && !positional().is_empty() => vec!["release"],
        "rm" if !opt(&["--cached", "-n", "--dry-run"]) => vec!["data"],
        // A branch deleted whether merged or not (`-d` only deletes one that's merged, so nothing is lost).
        // Short flags may come bundled (`-Df`, `-fd`).
        "branch" if short('D') || ((opt(&["--delete"]) || short('d')) && (opt(&["--force"]) || short('f'))) => vec!["data"],
        "clean" if !opt(&["-n", "--dry-run"]) && (opt(&["--force"]) || short('f')) => vec!["data"],
        _ => vec![],
    }
}

/// A push's kinds: a push; to main when it names main (or HEAD, or nothing, on main: `here_main`) or pushes `all`;
/// a release when it pushes `tags` or names one.
fn push_hits(refs: &[&str], all: bool, tags: bool, here_main: &dyn Fn() -> bool) -> Vec<&'static str> {
    let main_ref = |r: &str| {
        let r = r.trim_start_matches('+');
        let dst = r.rsplit(':').next().unwrap_or(r).trim_start_matches("refs/heads/");
        if dst == "HEAD" || dst.is_empty() {
            return here_main();
        }
        matches!(dst, "main" | "master")
    };
    let mut out = vec!["push"];
    if all || if refs.is_empty() { here_main() } else { refs.iter().any(|r| main_ref(r)) } {
        out.push("main");
    }
    if tags || refs.iter().any(|r| r.contains("refs/tags/") || version_tag(r)) {
        out.push("release");
    }
    out
}

/// A ref pushed by a bare name that reads as a version tag (`v1.2.3`, `1.4`, `v2`): a release. Other bare tag
/// names can't be told from a branch by the words alone.
fn version_tag(r: &str) -> bool {
    let name = r.trim_start_matches('+');
    let name = name.rsplit(':').next().unwrap_or(name);
    let (v, n) = match name.strip_prefix('v') {
        Some(n) => (true, n),
        None => (false, name),
    };
    // Numbers and dots, then at most one `-rc.1` / `+build` part with no further dashes.
    let (core, extra) = n.split_once(['-', '+']).unwrap_or((n, ""));
    let numbers = !core.is_empty() && core.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    numbers && (v || core.contains('.')) && extra.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// The line a session's instructions get for a project with `kinds` (team_out.rs, hosted.rs, a Desk's hand-off):
/// what it asks the user first before. "" when nothing's set there.
pub fn ask_first(kinds: &[&str]) -> String {
    match listed(kinds) {
        None => String::new(),
        Some(list) => format!("- Ask me before, as the user set it for this project: ask the user first, and end your turn, before {list}."),
    }
}

/// `kinds` as the sessions are told them: "a push to main or master, a release …, or deleting files …".
fn listed(kinds: &[&str]) -> Option<String> {
    let rebuilt = |k: &Kind| if k.key == "data" && kinds.contains(&REBUILT) { format!("{} (except a build folder that can be rebuilt: one git ignores with nothing tracked in it, inside the project or an item's copy, not a link: don't stop to ask about that one yourself; Cue checks it and lets it through, or asks the user when it can't be sure)", k.ask) } else { k.ask.to_string() };
    let said: Vec<String> = KINDS.iter().filter(|k| kinds.contains(&k.key)).map(rebuilt).collect();
    Some(match said.as_slice() {
        [] => return None,
        [one] => one.to_string(),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    })
}

/// What a project's Desk sessions are sent when its setting changes: the new rule, said as replacing whatever an
/// earlier one said (a session's instructions may still hold the old one).
pub fn changed_words(kinds: &[&str]) -> String {
    let checked = KINDS.iter().any(|k| k.offered && kinds.contains(&k.key));
    match listed(kinds) {
        None => "Ask me before, changed by the user just now: nothing is set for this project any more. This replaces any earlier Ask me before or One-way rule you were given. No reply needed.".into(),
        Some(list) => format!(
            "Ask me before, changed by the user just now: ask the user first, and end your turn, before {list}. This replaces any earlier Ask me before or One-way rule you were given.{} Tell your crew if you have one. No reply needed.",
            if checked { " Cue also stops these and asks the user itself." } else { "" }
        ),
    }
}

/// `project.oneway` as it's saved: each project's keys, known ones only, once each, in KINDS's order (an empty list
/// is kept: nothing set there, which isn't the default).
pub fn checked(value: &Value) -> Result<Value, String> {
    let map = value.as_object().ok_or("ask me before must be project: [kinds]")?;
    let mut out = serde_json::Map::new();
    for (p, list) in map {
        let list = list.as_array().ok_or("a project's kinds are a list")?;
        if let Some(bad) = list.iter().find(|v| !v.as_str().is_some_and(|s| s == REBUILT || KINDS.iter().any(|k| k.key == s))) {
            return Err(format!("{bad} isn't a kind of step"));
        }
        let names: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
        let keys = with_rebuilt(KINDS.iter().map(|k| k.key).filter(|k| names.contains(k)).collect(), &names);
        out.insert(p.clone(), json!(keys));
    }
    Ok(Value::Object(out))
}

/// `project.asked` as it's saved: project names, once each.
pub fn checked_asked(value: &Value) -> Result<Value, String> {
    let list = value.as_array().ok_or("asked must be a list of projects")?;
    let mut out: Vec<&str> = vec![];
    for v in list {
        let p = v.as_str().ok_or("a project is a name")?;
        if !p.is_empty() && !out.contains(&p) {
            out.push(p);
        }
    }
    Ok(json!(out))
}

/// What the window gets (config.rs `effective`): each project you set, the projects asked, the kinds with their words
/// (offered or why not), the default and what the question ticks.
pub fn view(c: &Value) -> Value {
    let set = c.pointer("/project/oneway").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let asked = c.pointer("/project/asked").cloned().filter(Value::is_array).unwrap_or_else(|| json!([]));
    let kinds: Vec<Value> = KINDS.iter().map(|k| json!({ "key": k.key, "label": k.label, "offered": k.offered, "why": k.why })).collect();
    json!({ "set": set, "asked": asked, "kinds": kinds, "default": DEFAULT, "ask_default": ASK_DEFAULT })
}

/// What a Desk on `project` shows of it (desk/hub/core/view.rs desk_view): its kinds (with their words), whether it was asked
/// yet (not: the window asks, once the Desk has a lead), and what the question ticks.
pub fn desk_view(project: &str) -> Value {
    let c = crate::config::load();
    let kinds: Vec<Value> = kinds_in(&c, project).into_iter().filter_map(|k| KINDS.iter().find(|x| x.key == k)).map(|k| json!({ "key": k.key, "label": k.label })).collect();
    json!({ "project": project, "kinds": kinds, "asked": asked_in(&c, project), "ticks": question_in(&c, project) })
}

/// Project `project`'s answer: its kinds saved (only known ones, those not offered kept as they were) and the project
/// counted as asked, in one save. Returns the kinds as saved.
pub fn answer(project: &str, kinds: &[String]) -> Result<Vec<&'static str>, String> {
    if project.trim().is_empty() {
        return Err("no project".into());
    }
    if let Some(bad) = kinds.iter().find(|k| k.as_str() != REBUILT && !KINDS.iter().any(|x| x.key == k.as_str())) {
        return Err(format!("{bad} isn't a kind of step"));
    }
    let mut saved = vec![];
    crate::config::update("project.oneway", |c| {
        let before = kinds_in(c, project);
        // A kind the window doesn't offer can't be ticked there: what it was is kept.
        let keep = |k: &Kind| if k.offered { kinds.iter().any(|x| x == k.key) } else { before.contains(&k.key) };
        let asked: Vec<&str> = kinds.iter().map(String::as_str).collect();
        saved = with_rebuilt(KINDS.iter().filter(|k| keep(k)).map(|k| k.key).collect(), &asked);
        let mut map = c.pointer("/project/oneway").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        map[project] = json!(saved);
        Some(map)
    })?;
    mark_asked(project)?;
    Ok(saved)
}

/// Project `project` counted as asked: the question isn't put again.
pub fn mark_asked(project: &str) -> Result<(), String> {
    crate::config::update("project.asked", |c| {
        if asked_in(c, project) {
            return None;
        }
        let mut list = c.pointer("/project/asked").cloned().filter(Value::is_array).unwrap_or_else(|| json!([]));
        list.as_array_mut()?.push(json!(project));
        Some(list)
    })
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: Option<&str>) -> Option<String> {
        None
    }

    #[test]
    fn a_project_you_never_set_counts_a_push_to_main() {
        let c = json!({ "project": { "oneway": { "api": ["push", "deploy"], "site": [] } } });
        assert_eq!(kinds_in(&c, "web"), ["main"]);
        assert_eq!(kinds_in(&c, "api"), ["push", "deploy"]);
        assert!(kinds_in(&c, "site").is_empty(), "nothing checked is nothing, not the default");
        assert_eq!(kinds_in(&json!({}), "web"), ["main"]);
    }

    #[test]
    fn the_question_carries_over_one_way_here_and_ticks_three_for_a_project_never_set() {
        let c = json!({ "project": { "oneway": { "api": ["push", "deploy"], "site": [] }, "asked": ["site"] } });
        assert_eq!(question_in(&c, "api"), ["push", "deploy"], "the old setting, carried over as it was");
        assert!(question_in(&c, "site").is_empty(), "nothing checked before: nothing ticked");
        assert_eq!(question_in(&c, "web"), ["main", "release", "data"], "never set: the three");
        assert!(asked_in(&c, "site") && !asked_in(&c, "api"));
        assert_eq!(checked_asked(&json!(["a", "a", "", "b"])).unwrap(), json!(["a", "b"]));
        assert!(checked_asked(&json!({ "a": 1 })).is_err());
    }

    #[test]
    fn a_commit_is_one_way_from_the_setting() {
        assert!(commit_one_way(DEFAULT, "main") && commit_one_way(DEFAULT, "master"));
        assert!(!commit_one_way(DEFAULT, "crew/rows"));
        assert!(!commit_one_way(&[], "main"), "a push to main is fine here: its commit isn't one-way");
        assert!(!commit_one_way(&["push", "release"], "main"));
    }

    #[test]
    fn a_push_to_main_is_seen_in_its_refspec_or_the_branch_checked_out() {
        let on = |b: &'static str| move |_: Option<&str>| Some(b.to_string());
        assert_eq!(hits("cd api && git push origin HEAD:main", &none), ["main", "push"]);
        assert_eq!(hits("git -C web push origin master", &none), ["main", "push"]);
        assert_eq!(hits("git push origin +feature:refs/heads/main", &none), ["main", "push"]);
        assert_eq!(hits("git push --all origin", &none), ["main", "push"]);
        assert_eq!(hits("git push origin crew/rows", &none), ["push"], "a crew branch isn't main");
        assert_eq!(hits("git push", &on("main")), ["main", "push"], "a plain push on main");
        assert_eq!(hits("git push -u origin HEAD", &on("master")), ["main", "push"]);
        assert_eq!(hits("git push", &on("feature")), ["push"]);
        assert_eq!(hits("git push", &none), ["main", "push"], "the branch unknown (a detached head, git can't say): main");
        assert_eq!(hits("git push origin HEAD", &none), ["main", "push"]);
        // -u is a flag on push, not an option with a value: the refspec after the remote is still read.
        assert_eq!(hits("git push -u origin main", &on("feature")), ["main", "push"], "from a feature branch, to main");
        assert_eq!(hits("git push --set-upstream origin main", &on("feature")), ["main", "push"]);
        assert_eq!(hits("git push -u origin feature", &on("feature")), ["push"]);
        assert_eq!(hits("git push -o ci.skip origin feature", &on("main")), ["push"], "-o takes a value");
        // A pull request merged on GitHub goes into main.
        assert_eq!(hits("gh pr merge 12 --squash", &on("feature")), ["main", "push"]);
        let asked = std::cell::RefCell::new(vec![]);
        let _ = hits("git -C ../web push", &|d| { asked.borrow_mut().push(d.map(str::to_string)); None });
        assert_eq!(*asked.borrow(), [Some("../web".to_string())], "the branch looked up where -C says");
        // A local merge or commit on main isn't a push (finishing at DONE commits there).
        assert!(hits("git merge crew/hub main", &on("main")).is_empty());
        assert!(hits("git commit -m 'fix main'", &on("main")).is_empty());
        assert!(hits("git log main..crew/rows", &none).is_empty(), "reading main changes nothing");
        assert!(hits("npm test", &none).is_empty());
    }

    #[test]
    fn a_release_is_its_script_a_tag_a_github_release_or_a_publish() {
        for c in ["scripts/release.sh 0.2.0 \"notes\" --publish", "./release.sh", "bash scripts/release.sh 1.0", "git tag v1.2.0", "git tag -a v1 -m 'one'", "gh release create v1", "npm publish --access public", "cargo publish", "twine upload dist/*", "git push origin --tags", "git push origin v1.2.3", "git push origin 0.4.1", "git push origin refs/tags/nightly", "git tag -u key v1"] {
            assert!(hits(c, &none).contains(&"release"), "{c}");
        }
        for c in ["git tag", "git tag -l", "git tag -d v1", "gh release list", "cat scripts/release.sh", "grep release scripts", "git push origin v2-ui-fixes", "git push origin feature"] {
            assert!(!hits(c, &none).contains(&"release"), "{c}");
        }
    }

    #[test]
    fn text_written_to_a_file_or_handed_to_python_is_not_read_as_commands() {
        let none = |_: Option<&str>| None;
        // #398: a file's contents (a test naming "rm -rf build", SQL in Rust) asked as if it deleted files.
        assert!(hits("python3 - <<'EOF'\np='a.rs'\ns=s.replace('x', 'rm -rf build')\nEOF", &none).is_empty());
        assert!(hits("cat >> src/a.rs <<'EOF'\n    tx.execute(\"DELETE FROM t\")?;\nEOF\ngit status", &none).is_empty());
        assert!(hits("cat > a.txt <<-EOF\n\trm x\n\tEOF", &none).is_empty());
        // What comes after the text is read again, and a shell's script is commands.
        assert_eq!(hits("python3 - <<EOF\nprint(1)\nEOF\nrm a.txt", &none), vec!["data"]);
        assert_eq!(hits("bash <<'EOF'\nrm -rf build\nEOF", &none), vec!["data"]);
        assert_eq!(hits("ssh box sh <<EOF\nrm -rf build\nEOF", &none), vec!["data"]);
        // A here-string is no here-document.
        assert_eq!(hits("cat <<< x; rm a.txt", &none), vec!["data"]);
        // A `<<` that never ends hides nothing.
        assert_eq!(hits("python3 -c \"print(1<<EOF)\"\nrm a.txt", &none), vec!["data"]);
    }

    #[test]
    fn deleting_files_is_rm_git_rm_git_clean_find_delete_or_a_dropped_table() {
        for c in ["rm -rf build", "sudo rm file", "rm a.txt /tmp/b", "find . -name '*.o' -delete", "find . -exec rm {} ;", "ls | xargs rm", "git rm ui/old.js", "git clean -fdx", "unlink x", "/bin/rm x", "psql -c 'DROP TABLE users'", "sqlite3 db 'delete from rows'", "FOO=1 rm x", "git branch -D old", "git branch --delete --force old", "git branch -Df old", "git branch -fd old", "git branch -df old", "git branch -d -f old"] {
            assert_eq!(hits(c, &none), ["data"], "{c}");
        }
        for c in ["rm -rf /tmp/cue-test", "rm \"$TMPDIR/x\"", "git rm --cached x", "git clean -n", "git branch -d merged", "git branch -f topic main", "grep -r rm .", "echo rmdir", "npm run format", "cargo build --release"] {
            assert!(hits(c, &none).is_empty(), "{c}");
        }
        assert_eq!(call_hits(&json!({ "command": ["bash", "-lc", "rm -rf dist"] }), &none), ["data"], "Codex's argument list");
        assert_eq!(call_hits(&json!({ "input": "*** Begin Patch\n*** Delete File: a.rs\n*** End Patch" }), &none), ["data"], "a patch that deletes");
        assert!(call_hits(&json!({ "file_path": "a.rs", "content": "rm -rf" }), &none).is_empty(), "a file's text isn't a command");
    }

    /// #1297: words in quotes are text, not commands: a commit message, a pattern searched for, a script for
    /// another language. A shell handed the text still runs it.
    #[test]
    fn words_in_quotes_are_not_commands_unless_a_shell_runs_them() {
        for c in [
            "git commit -m \"Tidy up; rm old files && git push origin main\"",
            "grep -l '\"git push origin main' */*.jsonl 2>/dev/null | xargs ls -t",
            "grep -n \"own check\\|release.sh\" src/a.js | head; grep -rln 'old working\\|release script' docs",
            "python3 -I -c '\nimport re\nif re.search(r\"git push( origin)? (main|HEAD:main)\", c): print(1)\n'",
            "echo \"to undo: git rm ui/old.js; git clean -fdx\"",
            "rg 'npm publish|cargo publish' docs # then rm nothing, it's only a note",
        ] {
            assert!(hits(c, &none).is_empty(), "{c}: {:?}", hits(c, &none));
        }
        assert_eq!(hits("bash -c \"cd web && rm -rf dist\"", &none), ["data"]);
        assert_eq!(hits("ssh box 'git push origin main'", &none), ["main", "push"]);
        assert_eq!(hits("echo \"$(rm -rf build)\"", &none), ["data"], "a command run inside double quotes");
        assert_eq!(hits("echo \"it's\" && rm x", &none), ["data"], "what follows the quotes is read");
        assert_eq!(hits("echo 'never closed && rm x", &none), ["data"], "a quote that never closes hides nothing");
        assert_eq!(hits("\"rm\" -rf src", &none), ["data"], "a command's own name in quotes is still its name");
        assert_eq!(hits("if true; then rm -rf src; fi", &none), ["data"]);
    }

    /// #1297: deleting scratch never asks, also when the scratch folder is named through a variable the command set
    /// first or reached with `cd … &&` (the real commands that asked, shortened).
    #[test]
    fn deleting_scratch_through_a_variable_or_a_cd_is_not_asked_about() {
        let s = "/private/tmp/claude-501/-proj/1f99eb4e/scratchpad";
        for c in [
            format!("S={s}; ls ~/.cache 2>&1 | head; df -h $S | tail -1; rm -rf $S/fresh; mkdir -p $S/fresh/main && for f in a b; do cp $f $S/; done"),
            format!("S={s}; P=$(pgrep -x cue|head -1); cat > $S/run.sh <<EOF\nkill \\$NT\nEOF\nchmod +x $S/run.sh; rm -f $S/b1 $S/b1.t; $S/run.sh $S/b1"),
            format!("S={s}/c && rm -rf $S && mkdir -p $S && cp -r ui tests $S/ 2>/dev/null; cd $S && node --test tests/a.test.js"),
            format!("SP={s} && rm -rf \"${{SP}}/head0\" && mkdir -p $SP/head0"),
            format!("cd {s}/cue/src-tauri && rm -rf target-clean337 && CARGO_TARGET_DIR=$PWD/target-wt cargo check 2>&1 | head -20"),
            "rm /tmp/x 2>/dev/null; rm -f /tmp/y > /dev/null 2>&1".to_string(),
        ] {
            assert!(hits(&c, &none).is_empty(), "{c}: {:?}", hits(&c, &none));
        }
        // Not sure where it is: asked about, as before.
        for c in [
            format!("S={s}; rm -rf $S/../../src"),
            format!("S={s}; S=$(pwd); rm -rf $S/x"),
            format!("S={s}; read S; rm -rf $S/x"),
            format!("false && S={s}; rm -rf $S/x"),
            format!("(S={s}); rm -rf $S/x"),
            format!("S={s}; for i in 1 2; do rm -rf $S/x; S=/Users/me; done"),
            format!("cd {s}; rm -rf build"),
            format!("cd {s} && ls; rm -rf build"),
            format!("(cd {s} && ls) && rm -rf build"),
            format!("cd {s} && cd ../../.. && rm -rf build"),
            format!("cd {s} | rm -rf build"),
            "S=src; rm -rf $S".to_string(),
            "rm -rf /tmp/../Users/me/x".to_string(),
            "rm -rf $UNSET/x".to_string(),
        ] {
            assert_eq!(hits(&c, &none), ["data"], "{c}");
        }
    }

    /// #1297: a file the command itself wrote from scratch (`> file`) and then deletes loses nothing: not asked
    /// about. Anything else it deletes still is.
    #[test]
    fn deleting_a_file_the_command_just_wrote_is_not_asked_about() {
        let spec = "SP=/private/tmp/c/s/scratchpad && cat >| tests/ui/specs/zz-1258.spec.mjs <<'EOF'\nimport { test } from \"./cue.mjs\";\ntest(\"zz look\", async () => { /* rm -rf x */ });\nEOF\nOUT=$SP npx playwright test -c tests/ui/playwright.config.mjs zz-1258 --reporter=line 2>&1 | tail -2; rm tests/ui/specs/zz-1258.spec.mjs";
        assert!(hits(spec, &none).is_empty(), "{:?}", hits(spec, &none));
        assert!(hits("npm ci > .npmci.log 2>&1; tail -3 .npmci.log; rm .npmci.log", &none).is_empty());
        for c in [
            "echo x >> notes.md; rm notes.md",
            "echo x > a.txt; rm a.txt b.txt",
            "echo x > a.txt; cd sub; rm a.txt",
            "cd sub && echo x > a.txt; rm a.txt",
            "false && echo x > a.txt; rm a.txt",
            "if false; then echo x > a.txt; fi; rm a.txt",
            "(cd sub; echo x > a.txt); rm a.txt",
            "echo x > a.txt; for d in . sub; do rm a.txt; cd sub; done",
            "echo x > \"$F\"; rm \"$F\"",
        ] {
            assert_eq!(hits(c, &none), ["data"], "{c}");
        }
    }

    /// #1297: a run that only shows what it would do publishes nothing.
    #[test]
    fn a_dry_run_is_no_release_and_no_push() {
        for c in ["scripts/release.sh 0.2.0 \"notes\" --beta --dry-run", "npm publish --dry-run", "cargo publish --dry-run", "git push --dry-run origin main", "git push -n"] {
            assert!(hits(c, &none).is_empty(), "{c}: {:?}", hits(c, &none));
        }
        assert_eq!(hits("scripts/release.sh 0.2.0 \"try --dry-run first\" --publish", &none), ["release"], "the notes' words aren't the option");
        assert_eq!(hits("scripts/release.sh 0.2.0 n --dry-run && scripts/release.sh 0.2.0 n --publish", &none), ["release"]);
    }

    #[test]
    fn a_command_is_one_way_from_its_words_and_the_setting() {
        assert!(command_one_way(DEFAULT, "cd api && git push origin HEAD:main"));
        assert!(!command_one_way(DEFAULT, "git merge crew/hub main"), "a local merge isn't a push");
        assert!(!command_one_way(DEFAULT, "git push origin crew/rows"));
        assert!(!command_one_way(&[], "git push origin main"), "nothing set here");
        assert!(command_one_way(&["push"], "npm test; git push"));
        assert!(command_one_way(&["release"], "npm publish --access public") && command_one_way(&["release"], "gh release create v1"));
        assert!(command_one_way(&["data"], "rm -rf src") && !command_one_way(&["main"], "rm -rf src"));
    }

    #[test]
    fn the_sessions_are_told_what_to_ask_first_before_and_a_change_replaces_it() {
        assert_eq!(ask_first(DEFAULT), "- Ask me before, as the user set it for this project: ask the user first, and end your turn, before a push to main or master.");
        let two = ask_first(&["deploy", "push"]);
        assert!(two.contains("before a push of any branch, or a deploy."), "in the list's order: {two}");
        assert_eq!(ask_first(&[]), "");
        let said = changed_words(&["main", "data"]);
        assert!(said.contains("before a push to main or master, or deleting files") && said.contains("replaces any earlier") && said.contains("Cue also stops these"), "{said}");
        assert!(!changed_words(&["deploy"]).contains("Cue also stops"), "only words: Cue can't check a deploy");
        assert!(changed_words(&[]).contains("nothing is set") && changed_words(&[]).contains("replaces any earlier"));
    }

    #[test]
    fn only_what_cue_checks_is_offered_and_each_other_says_why() {
        let offered: Vec<&str> = KINDS.iter().filter(|k| k.offered).map(|k| k.key).collect();
        assert_eq!(offered, ["main", "push", "release", "data"]);
        assert!(KINDS.iter().all(|k| k.offered == k.why.is_empty()));
        assert!(ASK_DEFAULT.iter().all(|k| offered.contains(k)));
    }

    #[test]
    fn the_setting_keeps_known_kinds_once_in_order() {
        let saved = checked(&json!({ "api": ["deploy", "main", "deploy"], "site": [] })).unwrap();
        assert_eq!(saved, json!({ "api": ["main", "deploy"], "site": [] }));
        assert!(checked(&json!({ "api": ["rm -rf"] })).is_err());
        assert!(checked(&json!({ "api": "main" })).is_err());
        assert!(checked(&json!(["main"])).is_err());
        let v = view(&json!({ "project": { "oneway": { "api": ["push"] }, "asked": ["api"] } }));
        assert_eq!((v["set"]["api"][0].as_str(), v["kinds"].as_array().map(Vec::len), v["default"][0].as_str()), (Some("push"), Some(KINDS.len()), Some("main")));
        assert_eq!((v["asked"][0].as_str(), v["ask_default"].as_array().map(Vec::len), v["kinds"][3]["offered"].as_bool()), (Some("api"), Some(3), Some(false)));
    }
}
