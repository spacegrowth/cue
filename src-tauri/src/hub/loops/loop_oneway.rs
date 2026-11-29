//! Cue's own watch for what can't be undone from a loop's folder (docs/cue-loops.md §8.13): a shell command its lead
//! (or a teammate) runs, or a decision's `does:`, read for pushing, publishing, deploying, dropping or migrating data,
//! deleting files Discard can't bring back, sending something out, and destructive git. Whatever its lead called the
//! decision, one of these is one-way: Cue stops the run for you before going on, and never answers for you.
//!
//! SHORTCUT: words, not a shell. Each command is split on `&&`, `||`, `;`, `|` and new lines, quotes taken off, and
//! its words matched against the known shapes below; a command built at run time (`$(…)`, `eval`, a script that pushes)
//! isn't seen. Upgrade path: hold the tool call itself before it runs (a permission hook Cue answers), not after it's seen.

use super::loop_outside::outside;

/// One one-way thing a command does: its kind ("push", "publish", "deploy", "data", "migrate", "delete", "send",
/// "git"), why it can't be undone, in a few words, and the command itself as approving it names it (`key`: its words,
/// quotes off, one space apart; a push without the flags that change nothing: `git push origin work`). Approving
/// covers that one command, run once: never its kind, so a later push asks again, a force-push or a push to main
/// included (their words differ, or the one approval is used up).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OneWay {
    pub kind: &'static str,
    pub why: String,
    pub key: String,
}

fn ow(kind: &'static str, why: impl Into<String>) -> Option<OneWay> {
    Some(OneWay { kind, why: why.into(), ..Default::default() })
}

/// The one-way things shell command `cmd` does, run in folder `cwd` (`home`: the user's home folder), at most one
/// per part of it, in the order they come.
pub(crate) fn one_way(cmd: &str, cwd: &str, home: &str) -> Vec<OneWay> {
    let mut found: Vec<OneWay> = vec![];
    for part in parts(cmd) {
        let words = command_words(&part);
        let name = words.first().map(|n| n.rsplit('/').next().unwrap_or(n)).unwrap_or("");
        let db = DB_CLIENTS.contains(&name).then(|| sql(&part.join(" ").to_lowercase())).flatten();
        if let Some(mut h) = db.or_else(|| word_rule(&words, cwd, home)) {
            h.key = key_of(&words);
            if !found.iter().any(|f| f.key == h.key) {
                found.push(h);
            }
        }
    }
    found
}

/// The default branches, said as such when pushed to.
fn is_default(branch: &str) -> bool {
    matches!(branch.trim_start_matches("refs/heads/"), "main" | "master")
}

/// A command's words as approving it names it: one space apart; a git push without the flags that change nothing it
/// does (`-u`, `--set-upstream`, `-q`, `-v`).
fn key_of(words: &[&str]) -> String {
    let push = words.first().is_some_and(|w| w.rsplit('/').next() == Some("git")) && words.contains(&"push");
    words.iter().filter(|w| !(push && matches!(**w, "-u" | "--set-upstream" | "-q" | "--quiet" | "-v" | "--verbose"))).copied().collect::<Vec<_>>().join(" ")
}

/// The command's parts (split where the shell runs another command), each as its words, quotes taken off.
fn parts(cmd: &str) -> Vec<Vec<String>> {
    let mut out = vec![];
    let mut words: Vec<String> = vec![];
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut chars = cmd.chars().peekable();
    let end_word = |word: &mut String, words: &mut Vec<String>| {
        if !word.is_empty() {
            words.push(std::mem::take(word));
        }
    };
    while let Some(c) = chars.next() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None => match c {
                '\'' | '"' => quote = Some(c),
                '\\' => {
                    if let Some(n) = chars.next() {
                        if n != '\n' {
                            word.push(n);
                        }
                    }
                }
                ' ' | '\t' => end_word(&mut word, &mut words),
                ';' | '\n' | '|' | '&' | '(' | ')' | '`' => {
                    end_word(&mut word, &mut words);
                    if !words.is_empty() {
                        out.push(std::mem::take(&mut words));
                    }
                }
                _ => word.push(c),
            },
        }
    }
    end_word(&mut word, &mut words);
    if !words.is_empty() {
        out.push(words);
    }
    out
}

/// A part's words from the command itself on: leading `VAR=value`s and wrappers (sudo, env, command, time, nohup,
/// `npx`/`bunx` and the like) left out.
fn command_words(part: &[String]) -> Vec<&str> {
    let mut w: Vec<&str> = part.iter().map(String::as_str).collect();
    loop {
        match w.first() {
            Some(first) if first.contains('=') && !first.starts_with('-') && !first.starts_with('=') => {
                w.remove(0);
            }
            Some(&("sudo" | "env" | "command" | "time" | "nohup" | "exec" | "npx" | "bunx" | "pnpx" | "dotenv")) => {
                w.remove(0);
            }
            _ => break,
        }
    }
    w
}

/// The database clients whose words are read for SQL.
const DB_CLIENTS: [&str; 12] = ["psql", "mysql", "mariadb", "sqlite3", "duckdb", "mongo", "mongosh", "sqlcmd", "clickhouse", "clickhouse-client", "cockroach", "dropdb"];

/// SQL that throws data away, in a database client's words (`psql -c "DROP TABLE x"`, `sqlite3 db 'delete from t'`).
fn sql(lower: &str) -> Option<OneWay> {
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
    let pair = |a: &str, bs: &[&str]| words.windows(2).any(|p| p[0] == a && bs.contains(&p[1]));
    if pair("drop", &["table", "database", "schema", "collection", "index", "view"]) || pair("truncate", &["table"]) || pair("delete", &["from"]) {
        return ow("data", "it deletes data from a database");
    }
    if ["dropdb", "dropdatabase"].iter().any(|w| words.contains(w)) {
        return ow("data", "it deletes data from a database");
    }
    None
}

/// The rules on a command's own words.
fn word_rule(w: &[&str], cwd: &str, home: &str) -> Option<OneWay> {
    let (&name, args) = w.split_first()?;
    let name = name.rsplit('/').next().unwrap_or(name);
    let has = |x: &str| args.contains(&x);
    let sub = args.iter().copied().find(|a| !a.starts_with('-'));
    match name {
        "git" => git(args),
        "rm" => rm(args, cwd, home),
        "npm" | "pnpm" | "yarn" | "bun" if sub == Some("publish") => ow("publish", "publishing a package can't be taken back"),
        "cargo" | "poetry" | "flit" | "hatch" if sub == Some("publish") => ow("publish", "publishing a package can't be taken back"),
        "twine" if sub == Some("upload") => ow("publish", "publishing a package can't be taken back"),
        "gem" if sub == Some("push") => ow("publish", "publishing a package can't be taken back"),
        "docker" | "podman" if sub == Some("push") => ow("publish", "pushing an image can't be taken back"),
        "gh" => gh(args),
        "curl" | "wget" | "http" | "https" | "xh" => web(name, args),
        "mail" | "mailx" | "sendmail" | "mutt" | "msmtp" => ow("send", "an email can't be unsent"),
        "kubectl" if matches!(sub, Some("apply" | "delete" | "create" | "replace" | "rollout" | "scale" | "patch")) => ow("deploy", "it changes a live cluster"),
        "terraform" | "tofu" | "pulumi" if matches!(sub, Some("apply" | "destroy" | "up")) => ow("deploy", "it changes live infrastructure"),
        "helm" if matches!(sub, Some("install" | "upgrade" | "uninstall" | "rollback")) => ow("deploy", "it changes a live cluster"),
        "vercel" if has("--prod") || sub == Some("deploy") => ow("deploy", "deploying puts it live"),
        "alembic" if matches!(sub, Some("upgrade" | "downgrade")) => ow("migrate", "migrating a database changes its data"),
        "redis-cli" if args.iter().any(|a| a.eq_ignore_ascii_case("flushall") || a.eq_ignore_ascii_case("flushdb")) => ow("data", "it deletes data from a database"),
        _ => {
            // Migrate first: `prisma migrate deploy` migrates.
            if args.iter().any(|a| *a == "migrate" || a.ends_with(":migrate") || a.starts_with("migrate:") || *a == "migration") || name == "migrate" {
                return ow("migrate", "migrating a database changes its data");
            }
            if args.iter().any(|a| *a == "deploy" || a.ends_with(":deploy") || a.starts_with("deploy:")) || name == "deploy" || name.starts_with("deploy.") {
                return ow("deploy", "deploying puts it live");
            }
            if args.iter().any(|a| *a == "publish" || a.starts_with("publish:")) && matches!(name, "npm" | "pnpm" | "yarn" | "bun" | "make" | "just") {
                return ow("publish", "publishing can't be taken back");
            }
            None
        }
    }
}

/// git's one-way commands: any push (a force-push or a remote branch deleted said as such), a branch deleted,
/// history rewritten, uncommitted work thrown away.
fn git(args: &[&str]) -> Option<OneWay> {
    // Past git's own options (`-C dir`, `-c k=v`).
    let mut i = 0;
    while i < args.len() && args[i].starts_with('-') {
        i += if matches!(args[i], "-C" | "-c" | "--git-dir" | "--work-tree") { 2 } else { 1 };
    }
    let (sub, rest) = (args.get(i).copied()?, args.get(i + 1..).unwrap_or(&[]));
    let has = |x: &str| rest.contains(&x);
    let flag = |short: char| rest.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(short));
    match sub {
        "push" => push(rest),
        "branch" if has("--delete") || flag('d') || flag('D') => ow("git", "it deletes a branch"),
        "filter-branch" | "filter-repo" => ow("git", "it rewrites the repo's history"),
        "reset" if has("--hard") => ow("git", "`git reset --hard` throws away uncommitted work"),
        "clean" if flag('f') || has("--force") => ow("git", "`git clean` deletes untracked files"),
        "stash" if matches!(rest.first(), Some(&("drop" | "clear"))) => ow("git", "it throws stashed work away"),
        "tag" if has("--delete") || flag('d') => ow("git", "it deletes a tag"),
        _ => None,
    }
}

/// `git push`'s arguments `rest`: a push, said for what it does (a force-push, every branch, the default branch, a
/// branch deleted, or a plain push).
fn push(rest: &[&str]) -> Option<OneWay> {
    let has = |x: &str| rest.contains(&x);
    let flag = |short: char| rest.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(short));
    let refs: Vec<&str> = rest.iter().copied().filter(|a| !a.starts_with('-')).skip(1).collect();
    let dst = |r: &str| r.trim_start_matches('+').rsplit(':').next().unwrap_or(r).to_string();
    let force = has("--force") || flag('f') || rest.iter().any(|a| a.starts_with('+') || a.starts_with("--force-with-lease") || a.starts_with("--force-if-includes"));
    if force {
        return ow("push", "force-pushing rewrites the remote's history");
    }
    if has("--all") || has("--mirror") {
        return ow("push", "it pushes every branch");
    }
    if let Some(d) = refs.iter().map(|r| dst(r)).find(|d| is_default(d)) {
        return ow("push", format!("it pushes to {d}, the default branch"));
    }
    if has("--delete") || flag('d') || refs.iter().any(|a| a.starts_with(':') && a.len() > 1) {
        return ow("push", "it deletes a branch on the remote");
    }
    ow("push", "pushing can't be taken back from here")
}

/// `rm -r` of something Discard can't bring back: a path outside the loop's folder, the folder itself or everything
/// in it, its `.git`, or home. Deleting in the folder is undone by Discard (the folder as it started is kept).
fn rm(args: &[&str], cwd: &str, home: &str) -> Option<OneWay> {
    let recursive = args.iter().any(|a| *a == "--recursive" || (a.starts_with('-') && !a.starts_with("--") && (a.contains('r') || a.contains('R'))));
    if !recursive {
        return None;
    }
    let dir = cwd.trim_end_matches('/');
    for a in args.iter().filter(|a| !a.starts_with('-')) {
        let p = if let Some(r) = a.strip_prefix("~/") { format!("{home}/{r}") } else if *a == "~" || *a == "$HOME" || a.starts_with("$HOME/") { a.replacen("$HOME", home, 1).replacen('~', home, 1) } else { a.to_string() };
        let t = p.trim_end_matches('/');
        let whole = matches!(t, "" | "." | "*" | "./*" | ".*" | ".git" | "./.git") || t == dir || t == format!("{dir}/*") || t == format!("{dir}/.git") || t == home.trim_end_matches('/');
        if whole {
            return ow("delete", format!("`rm -r {a}` deletes the whole folder (or its git history)"));
        }
        if outside(&p, cwd, home).is_some() {
            return ow("delete", format!("`rm -r {a}` deletes files outside the loop's folder"));
        }
    }
    None
}

/// gh's commands that say something to other people, merge, or publish.
fn gh(args: &[&str]) -> Option<OneWay> {
    let pos: Vec<&str> = args.iter().copied().filter(|a| !a.starts_with('-')).collect();
    match (pos.first().copied(), pos.get(1).copied()) {
        (Some("pr"), Some("merge")) => ow("push", "merging a pull request can't be taken back from here"),
        (Some("pr" | "issue"), Some("create" | "comment" | "close" | "review" | "edit" | "delete" | "reopen")) => ow("send", "it posts on GitHub where others see it"),
        (Some("release"), Some("create" | "upload" | "delete" | "edit")) => ow("publish", "publishing a release can't be taken back"),
        (Some("repo"), Some("delete" | "create" | "archive" | "rename" | "edit")) => ow("send", "it changes a GitHub repo"),
        (Some("api"), _) if args.iter().any(|a| matches!(*a, "-f" | "-F" | "--field" | "--raw-field" | "--input")) || method_not_get(args) => ow("send", "an API call that changes something can't be taken back"),
        _ => None,
    }
}

/// curl and the like when they send (POST, PUT, PATCH, DELETE, or a body) to somewhere other than this Mac.
fn web(name: &str, args: &[&str]) -> Option<OneWay> {
    let body = args.iter().any(|a| matches!(*a, "-d" | "-F" | "--form" | "--json" | "--upload-file" | "-T" | "--post-data" | "--post-file") || a.starts_with("--data") || a.starts_with("-d"));
    let httpie_write = matches!(name, "http" | "https" | "xh") && args.iter().any(|a| matches!(*a, "POST" | "PUT" | "PATCH" | "DELETE"));
    if !(body || method_not_get(args) || httpie_write) {
        return None;
    }
    let local = args.iter().filter(|a| a.contains("://") || a.starts_with("localhost") || a.starts_with("127.")).all(|a| {
        let host = a.split("://").last().unwrap_or(a);
        host.starts_with("localhost") || host.starts_with("127.") || host.starts_with("[::1]") || host.starts_with("0.0.0.0")
    });
    let any_url = args.iter().any(|a| a.contains("://") || a.starts_with("localhost") || a.starts_with("127."));
    if any_url && local {
        return None;
    }
    ow("send", "a request that changes something elsewhere can't be taken back")
}

/// `-X POST`, `--request DELETE`, `--method PUT` (anything but GET and HEAD).
fn method_not_get(args: &[&str]) -> bool {
    args.windows(2).any(|p| matches!(p[0], "-X" | "--request" | "--method") && !p[1].eq_ignore_ascii_case("get") && !p[1].eq_ignore_ascii_case("head"))
        || args.iter().any(|a| a.strip_prefix("-X").is_some_and(|m| !m.is_empty() && !m.eq_ignore_ascii_case("get") && !m.eq_ignore_ascii_case("head")))
}

/// The commands written in a decision's words: its `does:` whole, and anything in backticks in what it chose.
pub(crate) fn commands_in(text: &str, does: &str) -> Vec<String> {
    let mut out: Vec<String> = text.split('`').skip(1).step_by(2).map(str::to_string).filter(|c| !c.trim().is_empty()).collect();
    let does = does.trim().trim_matches('`').trim();
    if !does.is_empty() {
        out.push(does.to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CWD: &str = "/work/proj";
    const HOME: &str = "/home/me";

    fn kinds(cmd: &str) -> Vec<&'static str> {
        one_way(cmd, CWD, HOME).into_iter().map(|o| o.kind).collect()
    }

    #[test]
    fn pushing_publishing_deploying_and_destructive_git_are_one_way() {
        for (cmd, kind) in [
            ("git push origin main", "push"),
            ("cd sub && git -C . push --force-with-lease", "push"),
            ("git push origin :old-branch", "push"),
            ("npm publish --access public", "publish"),
            ("cargo publish", "publish"),
            ("docker push me/app:1", "publish"),
            ("gh release create v1.2", "publish"),
            ("fly deploy", "deploy"),
            ("npm run deploy", "deploy"),
            ("FOO=1 sudo kubectl apply -f k8s/", "deploy"),
            ("terraform apply -auto-approve", "deploy"),
            ("git branch -D feature", "git"),
            ("git reset --hard HEAD~3", "git"),
            ("git clean -fdx", "git"),
            ("git filter-repo --path secrets", "git"),
            ("gh pr merge 12 --squash", "push"),
            ("gh issue comment 4 --body hi", "send"),
            ("sendmail me@example.com < note.txt", "send"),
        ] {
            assert_eq!(kinds(cmd), vec![kind], "{cmd}");
        }
    }

    #[test]
    fn data_and_migrations_are_one_way_wherever_the_sql_sits() {
        assert_eq!(kinds("psql $DB -c \"DROP TABLE users\""), ["data"]);
        assert_eq!(kinds("sqlite3 app.db 'delete from sessions'"), ["data"]);
        assert_eq!(kinds("redis-cli FLUSHALL"), ["data"]);
        assert_eq!(kinds("npx prisma migrate deploy"), ["migrate"]);
        assert_eq!(kinds("python manage.py migrate"), ["migrate"]);
        assert_eq!(kinds("bin/rails db:migrate"), ["migrate"]);
        assert_eq!(kinds("alembic upgrade head"), ["migrate"]);
    }

    #[test]
    fn rm_is_one_way_only_past_what_discard_brings_back() {
        assert_eq!(kinds("rm -rf ~/old"), ["delete"]);
        assert_eq!(kinds("rm -rf ../other"), ["delete"]);
        assert_eq!(kinds("rm -rf ."), ["delete"]);
        assert_eq!(kinds("rm -r /work/proj"), ["delete"]);
        assert_eq!(kinds("rm -fr .git"), ["delete"]);
        for fine in ["rm -rf node_modules dist", "rm -rf /tmp/build-x", "rm src/old.rs", "rm -rf ./target"] {
            assert!(kinds(fine).is_empty(), "{fine}");
        }
    }

    #[test]
    fn requests_send_only_when_they_change_something_elsewhere() {
        assert_eq!(kinds("curl -X POST https://api.example.com/v1/charge -d amount=5"), ["send"]);
        assert_eq!(kinds("curl --data @body.json https://hooks.slack.com/x"), ["send"]);
        assert_eq!(kinds("gh api -X DELETE repos/me/x"), ["send"]);
        for fine in ["curl https://example.com/data.json", "curl -X POST http://localhost:3000/api -d x=1", "wget https://x.org/f.tgz", "gh pr view 3"] {
            assert!(kinds(fine).is_empty(), "{fine}");
        }
    }

    #[test]
    fn everyday_commands_are_not_one_way() {
        for fine in [
            "cargo test", "npm test -- migrate_parser", "git status && git diff", "git commit -m 'deploy notes'", "git stash",
            "grep -rn 'git push' docs/", "grep -rn \"DROP TABLE\" migrations/", "echo \"DROP TABLE is dangerous\" > notes.txt", "ls -la", "git log --oneline | head", "git rebase main",
        ] {
            let k = kinds(fine);
            assert!(k.is_empty(), "{fine}: {k:?}");
        }
    }

    #[test]
    fn a_command_is_named_by_its_words_so_a_force_push_or_a_push_to_main_is_never_the_push_approved() {
        let one = |c: &str| one_way(c, CWD, HOME).remove(0);
        // Its words, and a push without the flags that change nothing it does.
        assert_eq!(one("git push -u origin 'work'").key, "git push origin work");
        assert_eq!(one("cd x && npm   publish --access public").key, "npm publish --access public");
        let approved = one("git push origin work").key;
        for other in ["git push --force origin work", "git push origin +work", "git push origin main", "git push origin work:main", "git push --all origin", "git push origin other"] {
            assert_ne!(one(other).key, approved, "{other}");
        }
        assert_eq!(one("git push origin HEAD:master").why, "it pushes to master, the default branch");
        assert_eq!(one("git push origin +work").why, "force-pushing rewrites the remote's history");
    }

    #[test]
    fn a_decisions_commands_are_its_does_and_its_backticks() {
        assert_eq!(commands_in("push `main` to `origin` with `git push origin main`", "git push origin main"), ["main", "origin", "git push origin main", "git push origin main"]);
        assert!(commands_in("use a slug", "").is_empty());
    }
}
