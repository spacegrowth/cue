//! A session's own scratch folder (#720): a shell command that only writes inside it runs without a permission
//! prompt, so work left running overnight never waits on you to make a folder, copy, unpack or build there.
//!
//! The scratch folder is the one Claude Code gives each session: `<tmp>/claude-<uid>/<project>/<session id>/scratchpad`
//! (`/tmp` or `/private/tmp`, or CLAUDE_CODE_TMPDIR). The agent's PreToolUse hook (hook.rs `guard`) says yes to such
//! a call itself; anything this can't read for sure is left to the agent's own flow (its prompt), as before.
//!
//! What counts, each part of the command read alone (parts joined by `&&`, `;`, a new line or `|`):
//! - `mkdir` of folders in it; `cp` into it; `mv` within it; `cd` into it;
//! - `tar` unpacking into it (`-C` or a `cd` there) or packing to a file in it; `git archive` (to a file in it or
//!   piped on);
//! - a build run there (cargo, npm/pnpm/yarn, make, go, swift);
//! - commands that only read (ls, cat, grep, find without its writing options, …).
//!
//! Every place is read as the folder it names (a relative one from where the command is), and a place reached through
//! a link (a symlink in its path, or as the place itself) is out, as is writing after a part that may have made links
//! (a copy, an unpack) in the same command. `sed` that writes a file or runs a command, `rsync` given another shell
//! or a remote end, and `git -c` are out too.
//!
//! Output redirected anywhere but there (or /dev/null) is out, and so is anything this doesn't read word for word:
//! `$` (a variable or `$(…)`), backquotes, `~`, `..`, `||`, `&` (run in the background), a here-document. Deleting
//! is never in the list, so deletes, pushes and releases still go to Ask me before and their own prompt.

/// Whether `command`, run in folder `cwd` by session `sid`, only writes inside that session's scratch folder.
pub(crate) fn only_writes_in_scratch(command: &str, cwd: &str, sid: &str) -> bool {
    let roots = tmp_roots();
    let ours = |p: &str| in_scratch_dir(p, sid, &roots) && no_links(p, &roots);
    if sid.is_empty() || sid.contains('/') {
        return false;
    }
    let Some(tokens) = tokens(command) else { return false };
    // The command's parts, each with the operator after it ("" at the end).
    let mut parts: Vec<(Vec<Tok>, String)> = vec![];
    let mut seg: Vec<Tok> = vec![];
    for t in tokens {
        match t {
            Tok::Op(o) => parts.push((std::mem::take(&mut seg), o)),
            w => seg.push(w),
        }
    }
    parts.push((seg, String::new()));
    // Which pipeline each part is in (the index of its first part): its parts run at once.
    let mut group = vec![0usize; parts.len()];
    for i in 1..parts.len() {
        group[i] = if parts[i - 1].1 == "|" { group[i - 1] } else { i };
    }
    // The cwd, while it's the scratch folder (or a folder in it).
    let start_in = resolve(cwd, None).filter(|c| ours(c));
    let mut here = start_in.clone();
    // The cwd as the statement (an `&&` chain) began: after `;` the cwd is only sure to be the scratch folder if
    // it was then too (a `cd` that failed leaves it where it was).
    let mut chain_start = start_in;
    // A part before this one may have made links (a copy, an unpack): what it made isn't there to check yet.
    let mut links = false;
    let mut checked_any = false;
    for (i, (seg, op)) in parts.iter().enumerate() {
        let piped = (i > 0 && parts[i - 1].1 == "|") || op == "|";
        if !seg.is_empty() {
            let beside = (group[i]..parts.len()).take_while(|&j| group[j] == group[i]).any(|j| j != i && makes_links(&parts[j].0));
            let Some(cd) = segment(seg, here.as_deref(), piped, links || beside, &ours) else { return false };
            if let Some(to) = cd {
                here = to;
            }
            links |= makes_links(seg);
            checked_any = true;
        } else if !op.is_empty() && op != "\n" && op != ";" {
            return false; // `&& x` with nothing before it
        }
        match op.as_str() {
            "&&" | "|" => {}
            ";" | "\n" | "" => {
                if here != chain_start {
                    here = None;
                }
                chain_start = here.clone();
            }
            _ => return false,
        }
    }
    checked_any
}

/// Where Claude Code's per-user temp folders can be: CLAUDE_CODE_TMPDIR's, else /tmp's (and /private/tmp, the same
/// folder on a Mac).
fn tmp_roots() -> Vec<String> {
    // SAFETY: getuid has no preconditions and can't fail.
    let uid = unsafe { libc::getuid() };
    let mut out = vec![];
    if let Ok(t) = std::env::var("CLAUDE_CODE_TMPDIR") {
        let t = t.trim_end_matches('/');
        if t.starts_with('/') && !t.is_empty() {
            out.push(format!("{t}/claude-{uid}"));
        }
    }
    out.push(format!("/tmp/claude-{uid}"));
    out.push(format!("/private/tmp/claude-{uid}"));
    out
}

/// Whether absolute `path` is session `sid`'s scratch folder or in it: `<root>/<project>/<sid>/scratchpad[/…]`.
fn in_scratch_dir(path: &str, sid: &str, roots: &[String]) -> bool {
    if !path.starts_with('/') || has_parent_step(path) {
        return false;
    }
    roots.iter().any(|r| {
        let Some(rest) = path.strip_prefix(r.as_str()).and_then(|x| x.strip_prefix('/')) else { return false };
        let mut parts = rest.split('/');
        let (Some(project), Some(s), Some(pad)) = (parts.next(), parts.next(), parts.next()) else { return false };
        !project.is_empty() && !project.starts_with('.') && s == sid && pad == "scratchpad"
    })
}

fn has_parent_step(path: &str) -> bool {
    path.split('/').any(|c| c == "..")
}

/// `p` without empty or `.` steps and a trailing slash.
fn clean(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').filter(|c| !c.is_empty() && *c != ".").collect();
    format!("/{}", parts.join("/"))
}

/// The folder word `p` names: an absolute path as it is, a relative one from `here` (the cwd, when it's in the
/// scratch folder). None for one not read for sure (`~`, `..`, an option).
fn resolve(p: &str, here: Option<&str>) -> Option<String> {
    if p.is_empty() || p.starts_with('~') || p.starts_with('-') || has_parent_step(p) {
        return None;
    }
    if p.starts_with('/') { Some(clean(p)) } else { here.map(|h| clean(&format!("{h}/{p}"))) }
}

/// Whether word `p` names a place in the scratch folder, not reached through a link.
fn place_ok(p: &str, here: Option<&str>, ours: &dyn Fn(&str) -> bool) -> bool {
    resolve(p, here).is_some_and(|x| ours(&x))
}

/// Whether absolute `path`, from its temp root on, has no symlink in it: none of its steps that exist yet (the place
/// itself too) is a link that would take a write somewhere else.
fn no_links(path: &str, roots: &[String]) -> bool {
    let Some((root, rest)) = roots.iter().find_map(|r| Some((r, path.strip_prefix(r.as_str())?.strip_prefix('/')?))) else { return false };
    let mut at = std::path::PathBuf::from(root);
    let step = |at: &std::path::Path| match std::fs::symlink_metadata(at) {
        Ok(m) => Some(!m.file_type().is_symlink()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => Some(false),
    };
    match step(&at) {
        Some(false) => return false,
        None => return true,
        Some(true) => {}
    }
    for c in rest.split('/').filter(|c| !c.is_empty() && *c != ".") {
        at.push(c);
        match step(&at) {
            Some(false) => return false,
            None => return true, // not there yet: nothing in it to follow
            Some(true) => {}
        }
    }
    true
}

/// Whether the folder or file at `path` (if it's there) holds no symlink, looked through up to a bound (a tree too big
/// to look through counts as holding one).
fn tree_clean(path: &str) -> bool {
    let mut budget = 20_000usize;
    let mut todo = vec![std::path::PathBuf::from(path)];
    while let Some(p) = todo.pop() {
        let m = match std::fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return false,
        };
        if m.file_type().is_symlink() {
            return false;
        }
        if m.is_dir() {
            let Ok(rd) = std::fs::read_dir(&p) else { return false };
            for e in rd {
                let Ok(e) = e else { return false };
                budget = match budget.checked_sub(1) {
                    Some(b) => b,
                    None => return false,
                };
                todo.push(e.path());
            }
        }
    }
    true
}

/// Where a copy or move lands, checked: `dest`, or when it's a folder already, each source's name in it (or the
/// folder itself for a source ending in `/`, whose contents go in); none through a link, nor with one inside it.
fn lands_ok(srcs: &[&str], dest: &str, here: Option<&str>, ours: &dyn Fn(&str) -> bool) -> bool {
    let Some(d) = resolve(dest, here).filter(|d| ours(d)) else { return false };
    if !std::path::Path::new(&d).is_dir() {
        return tree_clean(&d);
    }
    srcs.iter().all(|s| {
        let name = s.rsplit('/').next().unwrap_or("");
        if name.is_empty() || name == "." {
            return tree_clean(&d);
        }
        let t = format!("{d}/{name}");
        ours(&t) && tree_clean(&t)
    })
}

/// Commands that can make links where they write (a copy of a link is a link; an archive can hold them).
const LINK_MAKERS: &[&str] = &["cp", "ditto", "rsync", "mv", "tar", "bsdtar", "gtar", "unzip"];

/// Whether a part's command is one that may make links.
fn makes_links(seg: &[Tok]) -> bool {
    let cmd = seg.iter().filter_map(|t| if let Tok::Word(w) = t { Some(w.as_str()) } else { None }).find(|w| !is_setting(w));
    cmd.is_some_and(|c| LINK_MAKERS.contains(&c))
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Word(String),
    /// `>` or `>>` (out) or `<` (in); the next word is its file.
    Redir(&'static str),
    /// `&&`, `||`, `;`, `|`, `&`, or a new line.
    Op(String),
}

/// `command` as words, redirections and operators, quotes taken off; None for anything not read for sure.
fn tokens(command: &str) -> Option<Vec<Tok>> {
    let mut lx = Lexer { c: command.chars().collect(), i: 0, out: vec![], word: String::new(), in_word: false, bare_digits: true };
    while lx.i < lx.c.len() {
        lx.step()?;
    }
    lx.flush();
    Some(lx.out)
}

/// Reads a command a character at a time.
struct Lexer {
    c: Vec<char>,
    i: usize,
    out: Vec<Tok>,
    word: String,
    in_word: bool,
    /// Whether the word so far is all unquoted digits (a file descriptor before `>`).
    bare_digits: bool,
}

impl Lexer {
    fn at(&self, k: usize) -> Option<char> {
        self.c.get(k).copied()
    }

    fn flush(&mut self) {
        if self.in_word {
            self.out.push(Tok::Word(std::mem::take(&mut self.word)));
            self.in_word = false;
        }
        self.bare_digits = true;
    }

    /// Text added to the word that can't be a file descriptor.
    fn add(&mut self, s: impl IntoIterator<Item = char>) {
        self.word.extend(s);
        self.in_word = true;
        self.bare_digits = false;
    }

    /// The character at `i` read, and `i` moved past it (and whatever it takes with it). None: not read for sure.
    fn step(&mut self) -> Option<()> {
        let ch = self.c[self.i];
        match ch {
            '$' | '`' => return None,
            '\'' => {
                let end = self.c[self.i + 1..].iter().position(|&x| x == '\'')? + self.i + 1;
                let text: Vec<char> = self.c[self.i + 1..end].to_vec();
                self.add(text);
                self.i = end + 1;
            }
            '"' => self.double_quoted()?,
            '\\' => {
                let x = self.at(self.i + 1)?;
                if x != '\n' {
                    self.add([x]);
                }
                self.i += 2;
            }
            ' ' | '\t' => {
                self.flush();
                self.i += 1;
            }
            '\n' | ';' => {
                self.flush();
                self.out.push(Tok::Op(ch.to_string()));
                self.i += 1;
            }
            '#' if !self.in_word => {
                // A comment, to the line's end.
                while self.i < self.c.len() && self.c[self.i] != '\n' {
                    self.i += 1;
                }
            }
            // Subshells, groups, brace lists (`{.,.}.` makes `..`), and a glob or history at a word's start: not
            // read here.
            '(' | ')' | '{' | '}' => return None,
            '*' | '?' | '[' | '!' if !self.in_word => return None,
            '&' | '|' => self.operator(ch),
            '<' | '>' => self.redirect(ch)?,
            _ => {
                if !ch.is_ascii_digit() {
                    self.bare_digits = false;
                }
                self.word.push(ch);
                self.in_word = true;
                self.i += 1;
            }
        }
        Some(())
    }

    fn double_quoted(&mut self) -> Option<()> {
        let mut j = self.i + 1;
        let mut text = String::new();
        loop {
            match self.at(j)? {
                '"' => break,
                '$' | '`' => return None,
                '\\' => {
                    text.push(self.at(j + 1)?);
                    j += 2;
                }
                x => {
                    text.push(x);
                    j += 1;
                }
            }
        }
        self.add(text.chars());
        self.i = j + 1;
        Some(())
    }

    /// `&`, `&&`, `|`, `||`, or `&>` (both streams to a file).
    fn operator(&mut self, ch: char) {
        self.flush();
        if ch == '&' && self.at(self.i + 1) == Some('>') {
            self.i += 2;
            if self.at(self.i) == Some('>') {
                self.i += 1;
            }
            self.out.push(Tok::Redir(">"));
        } else if self.at(self.i + 1) == Some(ch) {
            self.out.push(Tok::Op(format!("{ch}{ch}")));
            self.i += 2;
        } else {
            self.out.push(Tok::Op(ch.to_string()));
            self.i += 1;
        }
    }

    /// `<`, `>`, `>>`, `>|`, with a file descriptor before it (`2>`), or one stream to another (`2>&1`).
    fn redirect(&mut self, ch: char) -> Option<()> {
        if self.in_word && self.bare_digits {
            self.word.clear();
            self.in_word = false;
        }
        self.flush();
        if matches!((ch, self.at(self.i + 1)), ('<', Some('<' | '(')) | ('>', Some('('))) {
            return None; // a here-document, or a process read or written as a file
        }
        let mut j = self.i + 1;
        let mut kind: &'static str = if ch == '<' { "<" } else { ">" };
        if ch == '>' && self.at(j) == Some('>') {
            kind = ">>";
            j += 1;
        }
        if ch == '>' && self.at(j) == Some('|') {
            j += 1;
        }
        if self.at(j) == Some('&') {
            j += 1;
            let start = j;
            while self.at(j).is_some_and(|d| d.is_ascii_digit() || d == '-') {
                j += 1;
            }
            if j == start {
                return None;
            }
        } else {
            self.out.push(Tok::Redir(kind));
        }
        self.i = j;
        Some(())
    }
}

/// Commands that only read (their output, when redirected, is checked like any other).
const READERS: &[&str] = &["ls", "pwd", "echo", "printf", "true", "cat", "head", "tail", "wc", "grep", "test", "du", "df", "file", "stat", "which", "diff", "cmp", "shasum", "md5", "realpath", "basename", "dirname", "sleep"];

/// One part of the command (no operators in it): its words checked, with `here` saying whether the cwd is the
/// scratch folder. None: it may write elsewhere. Some(Some(b)): it's a `cd`, after which the cwd is (b) or isn't
/// there; Some(None): anything else allowed.
/// `after_links`: a part before it (or beside it in a pipeline) may have made links, so it may only read or build:
/// anything it writes could go through one.
fn segment(seg: &[Tok], here: Option<&str>, piped: bool, after_links: bool, ours: &dyn Fn(&str) -> bool) -> Option<Option<Option<String>>> {
    let words = words_of(seg, here, after_links, ours)?;
    // Settings before the command (`CARGO_TARGET_DIR=…`): a path in one must be in the scratch folder.
    let k = words.iter().take_while(|w| is_setting(w)).count();
    for w in &words[..k] {
        let (_, v) = w.split_once('=')?;
        if (v.starts_with('/') || v.starts_with('.') || v.starts_with('~')) && !place_ok(v, here, ours) {
            return None;
        }
    }
    let (&cmd, args) = words[k..].split_first()?;
    if cmd == "cd" {
        let to = not_opts(args);
        let [dir] = to.as_slice() else { return None };
        if piped {
            return None;
        }
        // After links were made: only into a folder that's there already (so checked), without one inside it.
        let to = resolve(dir, here).filter(|d| ours(d) && (!after_links || (std::path::Path::new(d).is_dir() && tree_clean(d))));
        return Some(Some(to));
    }
    if after_links {
        let git_reads = cmd == "git" && !args.iter().any(|a| a.starts_with("-o") || a.starts_with("--output"));
        if !READERS.contains(&cmd) && !BUILDS.contains(&cmd) && !git_reads {
            return None;
        }
    }
    command_ok(cmd, args, here, ours).then_some(None)
}

/// The words of a part, each redirection's file checked and left out.
fn words_of<'a>(seg: &'a [Tok], here: Option<&str>, after_links: bool, ours: &dyn Fn(&str) -> bool) -> Option<Vec<&'a str>> {
    let mut words = vec![];
    let mut it = seg.iter();
    while let Some(t) = it.next() {
        match t {
            Tok::Word(w) => words.push(w.as_str()),
            Tok::Redir(kind) => {
                let Some(Tok::Word(file)) = it.next() else { return None };
                if *kind != "<" && file != "/dev/null" && (after_links || !place_ok(file, here, ours)) {
                    return None;
                }
            }
            Tok::Op(_) => return None,
        }
    }
    Some(words)
}

/// Whether command `cmd` with `args` only writes in the scratch folder.
fn command_ok(cmd: &str, args: &[&str], here: Option<&str>, ours: &dyn Fn(&str) -> bool) -> bool {
    let places_ok = |list: &[&str]| list.iter().all(|p| place_ok(p, here, ours));
    let paths = not_opts(args);
    match cmd {
        "mkdir" => {
            // `-m <mode>` takes a word that isn't a folder.
            let mode = args.iter().position(|a| *a == "-m").and_then(|i| args.get(i + 1)).copied();
            let dirs: Vec<&str> = paths.iter().copied().filter(|p| Some(*p) != mode).collect();
            !dirs.is_empty() && places_ok(&dirs)
        }
        "cp" | "ditto" | "rsync" => {
            let odd = args.iter().any(|a| a.starts_with("--remove-source") || a.starts_with("--delete") || *a == "-t" || a.starts_with("--target"));
            let Some((dest, srcs)) = paths.split_last() else { return false };
            !odd && (cmd != "rsync" || rsync_ok(args, &paths)) && !srcs.is_empty() && lands_ok(srcs, dest, here, ours)
        }
        "mv" => {
            let Some((dest, srcs)) = paths.split_last() else { return false };
            !srcs.is_empty() && places_ok(&paths) && lands_ok(srcs, dest, here, ours)
        }
        "touch" => !paths.is_empty() && places_ok(&paths),
        "tar" | "bsdtar" | "gtar" => tar_ok(args, here, ours),
        "unzip" => {
            let d = args.iter().position(|a| *a == "-d").and_then(|i| args.get(i + 1));
            d.map_or(here.is_some(), |d| place_ok(d, here, ours)) && !args.contains(&"-:")
        }
        "git" => git_ok(args, here, ours),
        "find" => !args.iter().any(|a| matches!(*a, "-delete" | "-exec" | "-execdir" | "-ok" | "-okdir") || a.starts_with("-fprint") || a.starts_with("-fls")),
        "sed" => sed_ok(args),
        c if BUILDS.contains(&c) => build_ok(cmd, args, here, ours),
        c => READERS.contains(&c),
    }
}

/// Builds run in the scratch folder (build_ok).
const BUILDS: &[&str] = &["cargo", "npm", "pnpm", "yarn", "make", "go", "swift"];

/// `rsync` copying here, on this Mac: no other shell or program to run (`-e`, `--rsh`, `--rsync-path`), no remote
/// end (`host:path`), and only long options known to change nothing but what's copied and how it's shown.
fn rsync_ok(args: &[&str], paths: &[&str]) -> bool {
    const LONG: &[&str] = &[
        "archive", "recursive", "verbose", "quiet", "progress", "human-readable", "stats", "dry-run", "checksum", "update", "compress", "times",
        "perms", "links", "copy-links", "safe-links", "hard-links", "exclude", "include", "exclude-from", "include-from", "itemize-changes",
        "size-only", "ignore-existing", "existing", "relative", "omit-dir-times", "no-perms", "no-owner", "no-group", "no-times", "executability",
        "mkpath", "whole-file", "sparse", "prune-empty-dirs", "cvs-exclude", "one-file-system",
    ];
    for a in args {
        if let Some(long) = a.strip_prefix("--") {
            let name = long.split_once('=').map_or(long, |(n, _)| n);
            if !LONG.contains(&name) {
                return false;
            }
        } else if let Some(cluster) = a.strip_prefix('-') {
            // `e` (the shell to use) and `T` (a temp folder anywhere) take a value; anything not a letter is odd.
            if cluster.chars().any(|c| c == 'e' || c == 'T' || !c.is_ascii_alphanumeric()) {
                return false;
            }
        }
    }
    !paths.iter().any(|p| p.contains(':'))
}

/// `sed` that only reads and prints: not in place (`-i`), not a script from a file (`-f`), and no script that writes a
/// file or runs a command (`w`, `W`, `e`, or an `s` with its `w` or `e` flag).
fn sed_ok(args: &[&str]) -> bool {
    let mut scripts: Vec<&str> = vec![];
    let mut plain: Vec<&str> = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = args[i];
        i += 1;
        if a == "--" {
            plain.extend(&args[i..]);
            break;
        }
        if let Some(long) = a.strip_prefix("--") {
            let (name, val) = long.split_once('=').map_or((long, None), |(n, v)| (n, Some(v)));
            match name {
                "expression" => {
                    let v = match val {
                        Some(v) => v,
                        None => {
                            let Some(v) = args.get(i) else { return false };
                            i += 1;
                            v
                        }
                    };
                    scripts.push(v);
                }
                "quiet" | "silent" | "regexp-extended" | "null-data" | "zero-terminated" | "posix" | "separate" | "unbuffered" | "sandbox" | "debug" => {}
                _ => return false,
            }
            continue;
        }
        if let Some(cluster) = a.strip_prefix('-').filter(|c| !c.is_empty()) {
            for (k, ch) in cluster.char_indices() {
                match ch {
                    'n' | 'E' | 'r' | 's' | 'u' | 'z' => {}
                    'e' => {
                        let rest = &cluster[k + 1..];
                        if rest.is_empty() {
                            let Some(v) = args.get(i) else { return false };
                            i += 1;
                            scripts.push(v);
                        } else {
                            scripts.push(rest);
                        }
                        break;
                    }
                    _ => return false, // -i (in place), -f (a script from a file), anything else
                }
            }
            continue;
        }
        plain.push(a);
    }
    if scripts.is_empty() {
        let Some(first) = plain.first() else { return false };
        scripts.push(first);
    }
    // Read both ways sed reads a bracket in a pattern (GNU's, and the Mac's, where `[/]` doesn't end it): fine only
    // if fine either way.
    scripts.iter().all(|s| sed_script_ok(s, false) && sed_script_ok(s, true))
}

/// Whether sed script `s` only reads and prints. `brackets`: a `[…]` in a pattern is read as one (the Mac's sed).
fn sed_script_ok(s: &str, brackets: bool) -> bool {
    let c: Vec<char> = s.chars().collect();
    let blank = |c: &[char], mut i: usize| {
        while c.get(i).is_some_and(|x| *x == ' ' || *x == '\t') {
            i += 1;
        }
        i
    };
    let mut i = 0;
    loop {
        while c.get(i).is_some_and(|x| x.is_whitespace() || *x == ';') {
            i += 1;
        }
        if i >= c.len() {
            return true;
        }
        // Up to two addresses, `1,5` or `/a/,/b/`, then any `!`.
        for _ in 0..2 {
            let Some(j) = sed_addr(&c, i, brackets) else { return false };
            i = blank(&c, j);
            if c.get(i) != Some(&',') {
                break;
            }
            i = blank(&c, i + 1);
        }
        while c.get(i) == Some(&'!') {
            i = blank(&c, i + 1);
        }
        let Some(&cmd) = c.get(i) else { return false };
        i += 1;
        match cmd {
            '{' => continue,
            '}' | '=' | 'd' | 'D' | 'g' | 'G' | 'h' | 'H' | 'n' | 'N' | 'p' | 'P' | 'x' | 'z' | 'F' => {}
            'q' | 'Q' | 'l' => {
                i = blank(&c, i);
                while c.get(i).is_some_and(|x| x.is_ascii_digit()) {
                    i += 1;
                }
            }
            // A label: to `;` or the line's end (GNU's reading; the Mac's takes the whole line, which is no wider).
            ':' | 'b' | 't' | 'T' => {
                while c.get(i).is_some_and(|x| *x != ';' && *x != '\n') {
                    i += 1;
                }
            }
            // Text, or a file to read: the rest of the line. One with a `;` in it is read differently by the two seds.
            'a' | 'i' | 'c' | 'r' | 'R' => {
                while let Some(&x) = c.get(i) {
                    if x == '\\' {
                        i += 2;
                        continue;
                    }
                    if x == '\n' {
                        break;
                    }
                    if x == ';' || x == '}' {
                        return false;
                    }
                    i += 1;
                }
                continue;
            }
            's' => {
                let Some(&d) = c.get(i) else { return false };
                if d == '\\' || d == '\n' {
                    return false;
                }
                let Some(j) = sed_delimited(&c, i + 1, d, brackets) else { return false };
                let Some(j) = sed_delimited(&c, j, d, false) else { return false };
                i = j;
                // Its flags: none that writes a file (`w`) or runs the result (`e`).
                while let Some(&f) = c.get(i) {
                    match f {
                        'g' | 'p' | 'i' | 'I' | 'm' | 'M' => i += 1,
                        x if x.is_ascii_digit() => i += 1,
                        _ => break,
                    }
                }
            }
            'y' => {
                let Some(&d) = c.get(i) else { return false };
                if d == '\\' || d == '\n' {
                    return false;
                }
                let Some(j) = sed_delimited(&c, i + 1, d, false) else { return false };
                let Some(j) = sed_delimited(&c, j, d, false) else { return false };
                i = j;
            }
            _ => return false, // w, W, e, and anything not known
        }
        // A command ends at `;`, a new line, a `}` or the script's end.
        i = blank(&c, i);
        match c.get(i) {
            None | Some(';' | '\n' | '}') => {}
            _ => return false,
        }
    }
}

/// A sed address at `i` (a line, `$`, `/re/`, `\cREc`, `first~step`, `+n`), or none: where reading goes on.
fn sed_addr(c: &[char], mut i: usize, brackets: bool) -> Option<usize> {
    match c.get(i) {
        Some(x) if x.is_ascii_digit() || *x == '+' || *x == '~' => {
            i += 1;
            while c.get(i).is_some_and(|x| x.is_ascii_digit() || *x == '~') {
                i += 1;
            }
        }
        Some('$') => i += 1,
        Some('/') => i = sed_delimited(c, i + 1, '/', brackets)?,
        Some('\\') => {
            let d = *c.get(i + 1)?;
            if d == '\n' || d == '\\' {
                return None;
            }
            i = sed_delimited(c, i + 2, d, brackets)?;
        }
        _ => return Some(i),
    }
    while matches!(c.get(i), Some('I' | 'M')) {
        i += 1;
    }
    Some(i)
}

/// Past text from `i` that ends at an unescaped `d`: where after `d` is. `brackets`: a `[…]` is passed over whole.
/// None: no end on this line.
fn sed_delimited(c: &[char], mut i: usize, d: char, brackets: bool) -> Option<usize> {
    while let Some(&x) = c.get(i) {
        if x == '\\' {
            i += 2; // an escaped character (an escaped new line too, in a replacement)
            continue;
        }
        if x == '\n' {
            return None;
        }
        if brackets && x == '[' {
            let mut j = i + 1;
            if c.get(j) == Some(&'^') {
                j += 1;
            }
            if c.get(j) == Some(&']') {
                j += 1;
            }
            loop {
                match c.get(j)? {
                    '[' if matches!(c.get(j + 1), Some(':' | '.' | '=')) => {
                        let k = c[j + 1];
                        j += 2;
                        while !(c.get(j)? == &k && c.get(j + 1) == Some(&']')) {
                            j += 1;
                        }
                        j += 2;
                    }
                    ']' => break,
                    '\n' => return None,
                    _ => j += 1,
                }
            }
            i = j + 1;
            continue;
        }
        if x == d {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// The words that aren't options.
fn not_opts<'a>(list: &[&'a str]) -> Vec<&'a str> {
    list.iter().copied().filter(|a| !a.starts_with('-')).collect()
}

fn is_setting(w: &str) -> bool {
    w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()))
}

/// What a `tar` call does: its mode ('x' unpack, 'c' pack, 't' list), its archive, and the folders it goes to.
#[derive(Default)]
struct TarCall<'a> {
    mode: Option<char>,
    file: Option<&'a str>,
    dirs: Vec<&'a str>,
}

/// `tar`: unpacking only into the scratch folder (`-C` there, or the cwd there), never with absolute names kept;
/// packing only to a file there (or to its output, piped on); listing anywhere.
fn tar_ok(args: &[&str], here: Option<&str>, ours: &dyn Fn(&str) -> bool) -> bool {
    let Some(t) = tar_read(args) else { return false };
    match t.mode {
        Some('x') => if t.dirs.is_empty() { here.is_some() } else { t.dirs.iter().all(|d| place_ok(d, here, ours)) },
        Some('c') => t.file.is_some_and(|f| f == "-" || place_ok(f, here, ours)),
        Some(_) => true,
        None => false,
    }
}

/// A `tar` call's words read; None for an option that writes outside where it's pointed, or one missing its value.
fn tar_read<'a>(args: &[&'a str]) -> Option<TarCall<'a>> {
    let mut t = TarCall::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i];
        i += 1;
        if let Some(long) = a.strip_prefix("--") {
            let (name, val) = long.split_once('=').map_or((long, None), |(n, v)| (n, Some(v)));
            let mut value = || match val {
                Some(v) => Some(v),
                None => {
                    i += 1;
                    args.get(i - 1).copied()
                }
            };
            match name {
                "extract" | "get" => t.mode = Some('x'),
                "create" | "append" | "update" => t.mode = Some('c'),
                "list" => t.mode = t.mode.or(Some('t')),
                "absolute-names" | "transform" | "xform" | "to-command" | "unlink-first" | "recursive-unlink" | "use-compress-program" => return None,
                "file" => t.file = Some(value()?),
                "directory" | "cd" => t.dirs.push(value()?),
                _ => {}
            }
            continue;
        }
        // A cluster of one-letter options: `-xzf a.tar`, or the first word without its dash (`xzf a.tar`).
        let cluster = a.strip_prefix('-').or((i == 1).then_some(a));
        if let Some(cluster) = cluster.filter(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_alphanumeric())) {
            i = tar_cluster(cluster, args, i, &mut t)?;
        }
    }
    Some(t)
}

/// One cluster of `tar`'s one-letter options read into `t`, those taking a value taking the words from `i` on:
/// where reading goes on.
fn tar_cluster<'a>(cluster: &str, args: &[&'a str], mut i: usize, t: &mut TarCall<'a>) -> Option<usize> {
    for ch in cluster.chars() {
        match ch {
            'x' => t.mode = Some('x'),
            'c' | 'r' | 'u' => t.mode = Some('c'),
            't' => t.mode = t.mode.or(Some('t')),
            'P' | 's' | 'I' | 'U' | 'T' => return None,
            'f' | 'C' | 'b' => {
                let v = args.get(i).copied()?;
                i += 1;
                match ch {
                    'f' => t.file = Some(v),
                    'C' => t.dirs.push(v),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Some(i)
}

/// `git`: only `archive`, written to a file in the scratch folder or to its output (piped on). `-C <dir>` (where
/// it reads from) may be anywhere; settings given on the line (`-c`, `--config-env`) or another place for git's own
/// programs (`--exec-path`) are out: a setting can name a program to run.
fn git_ok(args: &[&str], here: Option<&str>, ours: &dyn Fn(&str) -> bool) -> bool {
    let mut i = 0;
    while i < args.len() && args[i].starts_with('-') {
        let a = args[i];
        if a == "-c" || (a.starts_with("-c") && !a.starts_with("--")) || a.starts_with("--config-env") || a.starts_with("--exec-path") {
            return false;
        }
        if matches!(a, "-C" | "--git-dir" | "--work-tree") {
            i += 1;
        }
        i += 1;
    }
    if args.get(i) != Some(&"archive") {
        return false;
    }
    let rest = &args[i + 1..];
    let mut j = 0;
    while j < rest.len() {
        let a = rest[j];
        if a == "--remote" || a.starts_with("--remote=") || a == "--exec" || a.starts_with("--exec=") {
            return false;
        }
        let out = if a == "-o" || a == "--output" {
            j += 1;
            match rest.get(j) {
                Some(f) => Some(*f),
                None => return false,
            }
        } else {
            a.strip_prefix("--output=").or_else(|| a.strip_prefix("-o").filter(|f| !f.is_empty()))
        };
        if let Some(f) = out {
            if !place_ok(f, here, ours) {
                return false;
            }
        }
        j += 1;
    }
    true
}

/// A build: run with the cwd in the scratch folder, and any folder it's pointed at there too.
fn build_ok(cmd: &str, args: &[&str], here: Option<&str>, ours: &dyn Fn(&str) -> bool) -> bool {
    if here.is_none() {
        return false;
    }
    let sub = args.iter().find(|a| !a.starts_with('-')).copied().unwrap_or("");
    let fine = match cmd {
        "cargo" => matches!(sub, "build" | "b" | "check" | "c" | "test" | "t" | "fetch" | "metadata" | "tree"),
        "npm" | "pnpm" | "yarn" => matches!(sub, "install" | "i" | "ci" | "test" | "build" | "run" | "" ),
        "go" => matches!(sub, "build" | "test" | "vet"),
        "swift" => matches!(sub, "build" | "test"),
        "make" => true,
        _ => false,
    };
    // What a target or script is named for: putting things outside the folder.
    // (`npm install` / `npm i` only fetches into the folder; `make install` puts things outside it.)
    let fetch = |a: &str| cmd != "make" && matches!(a, "install" | "i");
    let outward = args.iter().any(|a| !fetch(a) && ["install", "deploy", "publish", "release", "push", "upload"].iter().any(|w| a.contains(w)));
    if !fine || outward {
        return false;
    }
    // Options that point it at other folders: each must be in the scratch folder.
    const POINTERS: &[&str] = &["--manifest-path", "--target-dir", "--prefix", "-C", "--directory", "--cwd", "--dir", "--package-path", "--scratch-path", "-o", "--out-dir", "--artifact-dir", "--global", "-g", "--location"];
    for (i, a) in args.iter().enumerate() {
        let (name, val) = a.split_once('=').map_or((*a, None), |(n, v)| (n, Some(v)));
        if matches!(name, "-g" | "--global" | "--location") {
            return false;
        }
        if POINTERS.contains(&name) {
            let Some(v) = val.or_else(|| args.get(i + 1).copied()) else { return false };
            if !place_ok(v, here, ours) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(sid: &str) -> String {
        // SAFETY: getuid has no preconditions and can't fail.
        format!("/private/tmp/claude-{}/-Users-me-app/{sid}/scratchpad", unsafe { libc::getuid() })
    }

    fn ok(command: &str) -> bool {
        only_writes_in_scratch(command, "/Users/me/app", "s1")
    }

    #[test]
    fn making_copying_unpacking_and_building_in_its_own_scratch_folder_is_allowed() {
        let p = pad("s1");
        for c in [
            format!("mkdir -p {p}/src"),
            format!("git -C /Users/me/app archive HEAD | tar -x -C {p}/src"),
            format!("git archive --format=tar -o {p}/app.tar HEAD"),
            format!("mkdir -p {p}/b && tar xf {p}/app.tar -C {p}/b"),
            format!("cd {p}/src && cargo build -q 2>&1 | tail -5"),
            format!("cd '{p}/src' && npm ci && npm run build > {p}/build.log 2>&1"),
            format!("cp -R /Users/me/app/ui {p}/ui"),
            format!("ls {p}; cat {p}/build.log | grep error"),
            format!("cd {p} && tar czf out.tgz src"),
            format!("mkdir -p /tmp/claude-{}/-Users-me-app/s1/scratchpad/x", unsafe { libc::getuid() }),
        ] {
            assert!(ok(&c), "should run without a prompt: {c}");
        }
    }

    #[test]
    fn deletes_pushes_releases_and_writes_elsewhere_still_prompt() {
        let p = pad("s1");
        let other = pad("s2");
        for c in [
            format!("rm -rf {p}/src"),
            format!("mkdir -p {p}/a && git push origin main"),
            format!("cd {p} && scripts/release.sh 1.0"),
            format!("mkdir -p {other}/x"),
            format!("mkdir -p {p}/../../s2/scratchpad"),
            "mkdir -p /Users/me/app/out".to_string(),
            format!("cp {p}/a /Users/me/app/a"),
            "echo hi > /Users/me/app/x".to_string(),
            format!("cd {p}; cargo build"),
            format!("cd {p} || cargo build"),
            format!("cargo build --manifest-path {p}/Cargo.toml"),
            format!("cd {p} && cargo publish"),
            format!("tar xf {p}/a.tar"),
            format!("tar xPf {p}/a.tar -C {p}"),
            format!("mkdir $HOME/x {p}/y"),
            format!("mkdir $(echo /etc) {p}/y"),
            format!("cd {p} && cargo build & rm -rf /"),
            format!("cd {p} && make; make install"),
            "git archive HEAD -o /Users/me/out.tar".to_string(),
            format!("cd {p} && npm install -g thing"),
            format!("find {p} -delete"),
            format!("sed -i '' s/a/b/ {p}/f"),
            format!("mkdir {p}/{{.,.}}./x"),
            format!("cd {p} && npm run deploy"),
            format!("cd {p} && make install"),
        ] {
            assert!(!ok(&c), "should still prompt: {c}");
        }
        assert!(!only_writes_in_scratch(&format!("mkdir {p}/x"), "/", ""), "no session id: nothing is its own");
    }

    #[test]
    fn a_session_started_in_its_scratch_folder_builds_there() {
        let p = pad("s1");
        assert!(only_writes_in_scratch("mkdir out && cargo build", &format!("{p}/src"), "s1"));
        assert!(!only_writes_in_scratch("mkdir out", "/Users/me/app", "s1"));
    }

    #[test]
    fn sed_that_writes_a_file_or_runs_a_command_prompts() {
        let p = pad("s1");
        for c in [
            format!("sed -n '/error/p' {p}/build.log"),
            format!("sed 's/a/b/g' {p}/f > {p}/g"),
            format!("sed -e 's/a/b/' -e '/x/d' {p}/f"),
            format!("sed -E '1,5{{s/[0-9]+/n/2;p}}' {p}/f"),
            format!("sed 's|/a|/b|' {p}/f"),
            format!("sed -n '$p' {p}/f"),
        ] {
            assert!(ok(&c), "should run without a prompt: {c}");
        }
        for c in [
            format!("sed 'w /Users/me/app/x' {p}/f"),
            format!("sed -n '1W /Users/me/app/x' {p}/f"),
            format!("sed 's/a/b/w /Users/me/app/x' {p}/f"),
            format!("sed 's/a/b/gw /Users/me/app/x' {p}/f"),
            format!("sed 's/.*/date/e' {p}/f"),
            format!("sed '1e date' {p}/f"),
            format!("sed -e p -e 'w /Users/me/app/x' {p}/f"),
            format!("sed --expression='w /Users/me/app/x' {p}/f"),
            format!("sed -f {p}/script.sed {p}/f"),
            format!("sed 's/[/]/x/w /Users/me/app/x' {p}/f"),
            format!("sed 'b x;w /Users/me/app/x' {p}/f"),
            format!("sed -i '' s/a/b/ {p}/f"),
            format!("sed --in-place s/a/b/ {p}/f"),
        ] {
            assert!(!ok(&c), "should still prompt: {c}");
        }
    }

    #[test]
    fn rsync_with_another_shell_or_a_remote_end_prompts() {
        let p = pad("s1");
        assert!(ok(&format!("rsync -a /Users/me/app/ui/ {p}/ui")));
        assert!(ok(&format!("rsync -av --exclude=target /Users/me/app/ {p}/app")));
        for c in [
            format!("rsync -e 'sh -c date' /Users/me/app/a {p}/a"),
            format!("rsync -avze sh /Users/me/app/a {p}/a"),
            format!("rsync --rsh=sh /Users/me/app/a {p}/a"),
            format!("rsync --rsync-path=/bin/sh /Users/me/app/a {p}/a"),
            format!("rsync --rsync-path /bin/sh /Users/me/app/a {p}/a"),
            format!("rsync -a host:/etc {p}/a"),
            format!("rsync -a --log-file=/Users/me/app/log /Users/me/app/a {p}/a"),
            format!("rsync -a -T /Users/me /Users/me/app/a {p}/a"),
        ] {
            assert!(!ok(&c), "should still prompt: {c}");
        }
    }

    #[test]
    fn git_with_settings_on_its_line_prompts() {
        let p = pad("s1");
        assert!(ok(&format!("git -C /Users/me/app archive -o {p}/a.tar HEAD")));
        for c in [
            format!("git -c core.pager=date archive -o {p}/a.tar HEAD"),
            format!("git -ccore.pager=date archive -o {p}/a.tar HEAD"),
            format!("git -C /Users/me/app -c tar.tgz.command=date archive -o {p}/a.tgz HEAD"),
            format!("git --config-env=core.pager=X archive -o {p}/a.tar HEAD"),
            format!("git --exec-path=/Users/me/bin archive -o {p}/a.tar HEAD"),
        ] {
            assert!(!ok(&c), "should still prompt: {c}");
        }
    }

    /// A real scratch folder for session `sid`, with a link `out` in it to a folder outside it; removed when dropped.
    struct RealPad {
        top: std::path::PathBuf,
        pad: String,
        sid: String,
    }

    impl RealPad {
        fn new(tag: &str) -> Self {
            // SAFETY: getuid has no preconditions and can't fail.
            let uid = unsafe { libc::getuid() };
            let top = std::path::PathBuf::from(format!("/tmp/claude-{uid}/-cue-scratch-test-{}-{tag}", std::process::id()));
            let sid = format!("s-{tag}");
            let pad = format!("{}/{sid}/scratchpad", top.display());
            std::fs::create_dir_all(format!("{pad}/dir/inner")).unwrap();
            std::fs::create_dir_all(top.join("elsewhere")).unwrap();
            std::os::unix::fs::symlink(top.join("elsewhere"), format!("{pad}/out")).unwrap();
            std::os::unix::fs::symlink(top.join("elsewhere"), format!("{pad}/dir/name")).unwrap();
            std::fs::write(format!("{pad}/f"), "x").unwrap();
            RealPad { top, pad, sid }
        }

        fn ok(&self, command: &str) -> bool {
            only_writes_in_scratch(command, "/Users/me/app", &self.sid)
        }
    }

    impl Drop for RealPad {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.top);
        }
    }

    #[test]
    fn a_place_reached_through_a_link_prompts() {
        let r = RealPad::new("links");
        let p = &r.pad;
        for c in [
            format!("mkdir -p {p}/new/x"),
            format!("cp /Users/me/app/a {p}/dir/a"),
            format!("cd {p} && touch dir/new"),
            format!("echo hi > {p}/dir/inner/log"),
        ] {
            assert!(r.ok(&c), "should run without a prompt: {c}");
        }
        for c in [
            format!("mkdir -p {p}/out/x"),
            format!("cp /Users/me/app/a {p}/out"),
            format!("cp /Users/me/app/a {p}/out/a"),
            format!("echo hi > {p}/out/a"),
            format!("cd {p} && touch out"),
            format!("cd {p}/out && cargo build"),
            format!("cd {p} && echo hi > ./out/a"),
            format!("mv {p}/f {p}/out"),
            // A copy into a folder that holds a link by the source's name: the copy would go through it.
            format!("cp /Users/me/app/name {p}/dir"),
            format!("cp -R /Users/me/app/ui/ {p}/dir"),
            format!("tar xf {p}/a.tar -C {p}/out"),
            format!("git archive -o {p}/out/a.tar HEAD"),
        ] {
            assert!(!r.ok(&c), "should still prompt: {c}");
        }
        // The session's cwd through a link isn't its scratch folder.
        assert!(!only_writes_in_scratch("mkdir x", &format!("{p}/out"), &r.sid));
    }

    #[test]
    fn writing_after_a_part_that_may_make_links_prompts() {
        let p = pad("s1");
        for c in [
            format!("tar xf {p}/a.tar -C {p}/b && cp /Users/me/app/a {p}/b/x/a"),
            format!("tar xf {p}/a.tar -C {p}/b && echo hi > {p}/b/x/a"),
            format!("cp -R /Users/me/app/ui {p}/ui && mkdir -p {p}/ui/x"),
            format!("cp -R /Users/me/app/ui {p}/ui; cd {p}/ui && touch a"),
            format!("cp /Users/me/app/a {p}/b/x | tar xf - -C {p}/b"),
            format!("tar xf {p}/a.tar -C {p}/b && cd {p}/b && cargo build"),
        ] {
            assert!(!ok(&c), "should still prompt: {c}");
        }
        // Reading after an unpack is fine, and so is an unpack piped in.
        assert!(ok(&format!("tar xf {p}/a.tar -C {p}/b && ls {p}/b")));
        assert!(ok(&format!("git -C /Users/me/app archive HEAD | tar -x -C {p}/src")));
    }
}
