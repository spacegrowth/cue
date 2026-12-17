//! A file the item and another session both changed in the shared folder, where the other's change can't be taken out
//! by its text (a `sed -i`, an inline script, a write): split hunk by hunk (#658). e7361cace took the whole of trees.rs
//! into #650's commit, other items' half-done edits with it, and main stopped building; since #653 such a file was left
//! out whole, the item's own part with it, so main could miss what the item's other files need.
//!
//! Each hunk of the file's change since HEAD goes to the sessions whose own words hold its text: the commands and
//! edits the item's sessions sent (its holder, former holders, their crews), or those of the sessions that changed the
//! file. Only what they sent counts (tool calls, their replies), never what tools gave back, so a file read whole isn't
//! a claim on it. A hunk both hold is the one's that sent its lines last (#1253: #1248's session wrote lines and undid
//! them, #1251's wrote them again after); one neither holds, or both with no clear last, can't be told apart: the file is
//! left out as before. A hunk with no line worth telling by (blank lines, braces) goes with the hunk nearest it.

use crate::desk::hub::theirs::theirs::{Own, Theirs};
use serde_json::Value;

/// Whose a hunk is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Who {
    Mine,
    Theirs,
    /// Both or neither hold it.
    Unsure,
    /// No line worth telling it by.
    Plain,
}

/// A line that says something: three letters or digits at least (not a brace, a blank, `Ok(())`).
pub(crate) fn telling(l: &str) -> bool {
    l.chars().filter(|c| c.is_alphanumeric()).count() >= 3
}

/// What some sessions sent (their tool calls and replies), each with when (ms; 0 when its line didn't say).
#[derive(Default)]
pub(crate) struct Sent(Vec<(u64, String)>);

impl Sent {
    /// When `line` was last sent (`part`: either half of it, for a long line, as a replace's text often holds).
    fn last_of(&self, line: &str, part: bool) -> Option<u64> {
        let n = line.chars().count();
        let halves: Vec<String> = if part && n >= 24 {
            vec![line.chars().take(n / 2).collect(), line.chars().skip(n / 2).collect()]
        } else {
            vec![line.to_string()]
        };
        self.0.iter().filter(|(_, t)| halves.iter().any(|h| t.contains(h.as_str()))).map(|(at, _)| *at).max()
    }

    /// Whether any of it holds `line`.
    pub(crate) fn holds(&self, line: &str) -> bool {
        self.last_of(line, false).is_some()
    }
}

impl From<&str> for Sent {
    /// One text, sent at 0.
    fn from(text: &str) -> Sent {
        Sent(vec![(0, text.to_string())])
    }
}

impl From<Vec<(u64, String)>> for Sent {
    fn from(texts: Vec<(u64, String)>) -> Sent {
        Sent(texts)
    }
}

/// Whose `lines` are, by which sessions' words hold them (each line trimmed); held by both, the last to send them.
/// Held by neither whole (a line a replace made from part of it): by either half of each line.
fn whose(lines: &[&str], mine: &Sent, theirs: &Sent) -> Who {
    let key: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| telling(l)).collect();
    if key.is_empty() {
        return Who::Plain;
    }
    match told(&key, mine, theirs, false) {
        Who::Unsure if !key.iter().any(|l| mine.holds(l) || theirs.holds(l)) => told(&key, mine, theirs, true),
        w => w,
    }
}

/// `whose` by whole lines, or (`part`) by halves.
fn told(key: &[&str], mine: &Sent, theirs: &Sent, part: bool) -> Who {
    let n = key.len();
    let later = |a: &Sent, b: &Sent, l: &str| a.last_of(l, part).is_some_and(|at| b.last_of(l, part).is_none_or(|o| at > o));
    let (m, t) = (key.iter().filter(|l| mine.last_of(l, part).is_some()).count(), key.iter().filter(|l| theirs.last_of(l, part).is_some()).count());
    match (m, t) {
        (m, t) if m == n && t < n => Who::Mine,
        (m, t) if t == n && m < n => Who::Theirs,
        (m, 0) if m > 0 => Who::Mine,
        (0, t) if t > 0 => Who::Theirs,
        // Both sent them: the file has the last writer's (a change undone and written again after, #1253): each line
        // the one sent, the other sent again after.
        _ if m > 0 && key.iter().all(|l| theirs.last_of(l, part).is_none() || later(mine, theirs, l)) => Who::Mine,
        _ if t > 0 && key.iter().all(|l| mine.last_of(l, part).is_none() || later(theirs, mine, l)) => Who::Theirs,
        _ => Who::Unsure,
    }
}

/// `git diff -U0`'s hunk headers: (index of the first old line, old count, index of the first new line, new count).
fn hunk_heads(diff: &str) -> Vec<(usize, usize, usize, usize)> {
    let side = |s: &str| -> Option<(usize, usize)> {
        let (start, count) = match s.split_once(',') {
            Some((a, b)) => (a.parse::<usize>().ok()?, b.parse::<usize>().ok()?),
            None => (s.parse::<usize>().ok()?, 1),
        };
        // A count of 0 names the line it comes after; else its first line, from 1.
        Some((if count == 0 { start } else { start.saturating_sub(1) }, count))
    };
    diff.lines()
        .filter_map(|l| {
            let mut parts = l.strip_prefix("@@ ")?.split(' ');
            let (o, n) = (side(parts.next()?.strip_prefix('-')?)?, side(parts.next()?.strip_prefix('+')?)?);
            Some((o.0, o.1, n.0, n.1))
        })
        .collect()
}

/// `head` with only the hunks of `diff` (HEAD to `now`, `-U0`) that `mine`'s text holds, not `theirs`'s. None when a
/// hunk can't be told apart, or the hunks don't fit the files.
pub(crate) fn split(head: &str, now: &str, diff: &str, mine: &Sent, theirs: &Sent) -> Option<String> {
    let (old, new): (Vec<&str>, Vec<&str>) = (head.split_inclusive('\n').collect(), now.split_inclusive('\n').collect());
    let heads = hunk_heads(diff);
    if heads.is_empty() {
        return None;
    }
    let who = hunks_whose(&old, &new, &heads, mine, theirs)?;
    if who.contains(&Who::Unsure) {
        return None;
    }
    // A plain hunk goes with the nearest one told (by its line in HEAD).
    let told: Vec<usize> = (0..who.len()).filter(|i| who[*i] != Who::Plain).collect();
    if told.is_empty() {
        return None;
    }
    let settled: Vec<Who> = (0..who.len())
        .map(|i| if who[i] != Who::Plain { who[i] } else { who[*told.iter().min_by_key(|j| heads[**j].0.abs_diff(heads[i].0)).unwrap_or(&told[0])] })
        .collect();
    let mut out = String::with_capacity(head.len());
    let mut at = 0;
    for (&(o, b, n, d), w) in heads.iter().zip(&settled) {
        if o < at {
            return None;
        }
        out.extend(old[at..o].iter().copied());
        out.extend(if *w == Who::Mine { &new[n..n + d] } else { &old[o..o + b] }.iter().copied());
        at = o + b;
    }
    out.extend(old.get(at..)?.iter().copied());
    Some(out)
}

/// Whose each hunk is: by its added lines, else (none worth telling by) by those it removed. None when the hunks don't
/// fit the files.
fn hunks_whose(old: &[&str], new: &[&str], heads: &[(usize, usize, usize, usize)], mine: &Sent, theirs: &Sent) -> Option<Vec<Who>> {
    let mut who: Vec<Who> = Vec::new();
    for &(o, b, n, d) in heads {
        let (gone, added) = (old.get(o..o + b)?, new.get(n..n + d)?);
        who.push(match whose(added, mine, theirs) {
            Who::Plain => whose(gone, mine, theirs),
            w => w,
        });
    }
    Some(who)
}

/// Whether the change from `head` to `now` (`diff`, `-U0`) still has a hunk of the sessions that sent `theirs` (#1253):
/// one theirs by their words, or one that can't be told apart whose lines they sent some of. A file they only read, or
/// changed and undid (the item's session sending the lines after them), has none; nor does one unchanged.
pub(crate) fn theirs_left(head: &str, now: &str, diff: &str, mine: &Sent, theirs: &Sent) -> bool {
    let (old, new): (Vec<&str>, Vec<&str>) = (head.split_inclusive('\n').collect(), now.split_inclusive('\n').collect());
    let heads = hunk_heads(diff);
    let Some(who) = hunks_whose(&old, &new, &heads, mine, theirs) else { return true };
    heads.iter().zip(&who).any(|(&(o, b, n, d), w)| match w {
        Who::Theirs => true,
        Who::Unsure => old[o..o + b].iter().chain(&new[n..n + d]).any(|l| telling(l.trim()) && theirs.holds(l.trim())),
        _ => false,
    })
}

/// Whether `sent` holds a line (one worth telling by) of every hunk of the change from `head` to `now` (`diff`,
/// `-U0`): the whole change is in their words. False with no such hunk.
pub(crate) fn holds_every_hunk(head: &str, now: &str, diff: &str, sent: &Sent) -> bool {
    let (old, new): (Vec<&str>, Vec<&str>) = (head.split_inclusive('\n').collect(), now.split_inclusive('\n').collect());
    let heads = hunk_heads(diff);
    let mut told = 0;
    for &(o, b, n, d) in &heads {
        let (Some(gone), Some(added)) = (old.get(o..o + b), new.get(n..n + d)) else { return false };
        let key: Vec<&str> = gone.iter().chain(added).map(|l| l.trim()).filter(|l| telling(l)).collect();
        if key.is_empty() {
            continue;
        }
        if !key.iter().any(|l| sent.last_of(l, false).is_some() || sent.last_of(l, true).is_some()) {
            return false;
        }
        told += 1;
    }
    told > 0
}

/// Whether `sent` holds a line (one worth telling by, whole or either half) of some hunk of the change from `head` to
/// `now` (`diff`, `-U0`): some of the change is in their words (#1271).
pub(crate) fn holds_a_hunk(head: &str, now: &str, diff: &str, sent: &Sent) -> bool {
    let (old, new): (Vec<&str>, Vec<&str>) = (head.split_inclusive('\n').collect(), now.split_inclusive('\n').collect());
    hunk_heads(diff).into_iter().any(|(o, b, n, d)| {
        let (gone, added) = (old.get(o..o + b).unwrap_or_default(), new.get(n..n + d).unwrap_or_default());
        gone.iter().chain(added).map(|l| l.trim()).filter(|l| telling(l)).any(|l| sent.last_of(l, false).is_some() || sent.last_of(l, true).is_some())
            || middle_sent(&gone.concat(), &added.concat(), sent)
    })
}

/// Whether `sent` holds what changed inside the lines from `gone` to `added` (their common start and end taken off):
/// a replace of part of a line (`'land() +'` to `'land() + more() +'`) sends neither line whole. Some run of its
/// words, at least half of it, must be in their words.
fn middle_sent(gone: &str, added: &str, sent: &Sent) -> bool {
    let start = gone.chars().zip(added.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum::<usize>();
    let (g, a) = (&gone[start..], &added[start..]);
    let end = g.chars().rev().zip(a.chars().rev()).take_while(|(x, y)| x == y).map(|(c, _)| c.len_utf8()).sum::<usize>();
    let alnum = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).count();
    [&g[..g.len() - end], &a[..a.len() - end]].into_iter().any(|mid| {
        let words: Vec<(usize, usize)> = mid.split_whitespace().map(|w| (w.as_ptr() as usize - mid.as_ptr() as usize, w.len())).take(40).collect();
        let need = (alnum(mid) + 1) / 2;
        (0..words.len()).any(|i| (i..words.len()).any(|j| {
            let run = &mid[words[i].0..words[j].0 + words[j].1];
            alnum(run) >= need.max(3) && sent.holds(run)
        }))
    })
}

/// Each string in `v`, and those of a string that's JSON itself (a Codex call's arguments), appended to `out`.
fn strings(v: &Value, out: &mut String) {
    match v {
        Value::String(s) => {
            if s.starts_with('{') {
                if let Ok(inner) = serde_json::from_str::<Value>(s) {
                    return strings(&inner, out);
                }
            }
            out.push_str(s);
            out.push('\n');
        }
        Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        Value::Object(o) => o.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

/// What the sessions of `logs` sent from `since` (ms) on, each log line's words with when: their tool calls and replies,
/// never what came back to them (a file they read). Claude Code's, Codex's and Pi's logs alike.
pub(crate) fn sent_by(logs: &[String], since: u64) -> Sent {
    let mut all = Sent::default();
    for log in logs {
        // A byte that isn't UTF-8 spoils only its own line, not the whole log (#1713).
        let Some(text) = crate::logs::steps::read_lossy(log) else { continue };
        for line in text.lines().filter(|l| l.contains("assistant") || l.contains("_call")) {
            let Ok(e) = serde_json::from_str::<Value>(line) else { continue };
            let at = crate::logs::transcript::stamp(&e);
            if at != 0 && at < since {
                continue;
            }
            let sent = e.get("type").and_then(Value::as_str) == Some("assistant")
                || e.pointer("/message/role").and_then(Value::as_str) == Some("assistant")
                || e.pointer("/payload/type").and_then(Value::as_str).is_some_and(|t| matches!(t, "function_call" | "custom_tool_call" | "local_shell_call"));
            if sent {
                let mut out = String::new();
                strings(e.get("message").or_else(|| e.get("payload")).unwrap_or(&e), &mut out);
                all.0.push((at, out));
            }
        }
    }
    all
}

/// Of `path` in `folder` (changed since HEAD, `since` its last commit not the item's own), the item's part told hunk
/// by hunk: None when it can't be.
pub(crate) fn own_by_hunk(theirs: &Theirs, folder: &str, path: &str, since: u64) -> Option<Own> {
    let abs = format!("{}/{path}", folder.trim_end_matches('/'));
    let their_logs = theirs.logs_of(&abs);
    if their_logs.is_empty() || theirs.mine_logs.is_empty() {
        return None;
    }
    let git = |args: &[&str]| crate::desk::hub::landing::git::git("", folder, &[], args);
    let now = std::fs::read_to_string(&abs).ok()?;
    let head = git(&["show", &format!("HEAD:./{path}")])?;
    let diff = git(&["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", "HEAD", "--", path])?;
    let mine = sent_by(&theirs.mine_logs, since);
    let other = sent_by(&their_logs, since);
    let part = split(&head, &now, &diff, &mine, &other)?;
    Some(if part == head { Own::Nothing } else if part == now { Own::Whole } else { Own::Part(part.into_bytes()) })
}

#[cfg(test)]
mod tests {
    use super::{holds_a_hunk, split, Sent};

    fn split_by(head: &str, now: &str, diff: &str, mine: &str, theirs: &str) -> Option<String> {
        split(head, now, diff, &Sent::from(mine), &Sent::from(theirs))
    }

    fn diff_of(head: &str, now: &str) -> String {
        let dir = std::env::temp_dir().join(format!("cue-by-hunk-{}-{}", std::process::id(), head.len() * 31 + now.len()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::write(&a, head).unwrap();
        std::fs::write(&b, now).unwrap();
        let o = std::process::Command::new(crate::safe_git::git_bin()).args(["diff", "--no-index", "-U0", "--no-color"]).arg(&a).arg(&b).output().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    const HEAD: &str = "fn a() {\n    one();\n}\n\nfn b() {\n    two();\n}\n";

    #[test]
    fn each_hunk_goes_to_whose_commands_hold_it() {
        let now = "fn a() {\n    one();\n    mine_added();\n}\n\nfn b() {\n    two_changed_by_them();\n}\n";
        let d = diff_of(HEAD, now);
        let mine = "python3 - <<'EOF'\ns=s.replace('one();\\n', 'one();\\n    mine_added();\\n')\nEOF";
        let theirs = "sed -i '' 's/two();/two_changed_by_them();/' x.rs";
        assert_eq!(split_by(HEAD, now, &d, mine, theirs).as_deref(), Some("fn a() {\n    one();\n    mine_added();\n}\n\nfn b() {\n    two();\n}\n"));
        assert_eq!(split_by(HEAD, now, &d, theirs, mine).as_deref(), Some("fn a() {\n    one();\n}\n\nfn b() {\n    two_changed_by_them();\n}\n"));
    }

    /// A script that changed the file holds some of its change, whole lines or the part it replaced inside a line; one
    /// that only names the file, or sends a common word of the change, doesn't (#1271).
    #[test]
    fn a_hunk_is_held_by_its_lines_or_the_part_replaced_inside_one() {
        let head = "fn main() {\n    println!(\"{}\", land() + tidy());\n}\n";
        let now = "fn main() {\n    println!(\"{}\", land() + land_more() + tidy());\n}\n";
        let d = diff_of(head, now);
        let held = |sent: &str| holds_a_hunk(head, now, &d, &Sent::from(sent));
        assert!(held("s.replace('land() +', 'land() + land_more() +')"), "the part replaced inside the line");
        assert!(held("open('m.rs','w').write('    println!(\"{}\", land() + land_more() + tidy());')"), "the whole line");
        assert!(!held("let p = 'm.rs'; // more land, tidy"), "only names the file");
        let (h2, n2) = ("note = 'as committed'\n", "note = 'another half-done change'\n");
        assert!(!holds_a_hunk(h2, n2, &diff_of(h2, n2), &Sent::from("a change to another file")), "a word or two of it");
    }

    #[test]
    fn a_hunk_both_or_neither_hold_cant_be_told() {
        let now = "fn a() {\n    one();\n    mine_added();\n}\n\nfn b() {\n    two();\n}\n";
        let d = diff_of(HEAD, now);
        assert_eq!(split_by(HEAD, now, &d, "mine_added();", "mine_added();"), None, "both");
        assert_eq!(split_by(HEAD, now, &d, "other", "else"), None, "neither");
    }

    /// Lines both sent are the last sender's: another session wrote them and undid that, and the item's session wrote
    /// them again after (#1253, #1248's session and #1251's), or the other way round.
    #[test]
    fn a_hunk_both_sent_is_the_last_senders() {
        let now = "fn a() {\n    one();\n    pipe_made_closed();\n}\n\nfn b() {\n    two();\n}\n";
        let d = diff_of(HEAD, now);
        let (early, late) = (Sent::from(vec![(1_000, "s.replace(x, 'pipe_made_closed();')".to_string())]), Sent::from(vec![(2_000, "pipe_made_closed();".to_string())]));
        assert_eq!(split(HEAD, now, &d, &late, &early).as_deref(), Some(now), "the item's session sent it last");
        assert_eq!(split(HEAD, now, &d, &early, &late).as_deref(), Some(HEAD), "the other session sent it last");
    }

    #[test]
    fn a_removal_goes_by_what_it_removed() {
        let head = "fn a() {\n    one();\n}\n\nfn b() {\n    two();\n}\n\nfn c() {\n    three();\n}\n";
        // Theirs drops fn c; mine adds a line and a blank one to fn a.
        let now = "fn a() {\n    one();\n\n    mine_added();\n}\n\nfn b() {\n    two();\n}\n";
        let d = diff_of(head, now);
        let got = split_by(head, now, &d, "mine_added();", "s.replace('\\nfn c() {\\n    three();\\n}\\n', '')\nfn c() {\nthree();").unwrap();
        assert_eq!(got, "fn a() {\n    one();\n\n    mine_added();\n}\n\nfn b() {\n    two();\n}\n\nfn c() {\n    three();\n}\n");
    }

    #[test]
    fn a_plain_hunk_goes_with_the_nearest() {
        let head = "alpha();\nbeta();\n";
        let now = "alpha();\nmine_new();\nbeta();\n}\n";
        let d = diff_of(head, now);
        assert_eq!(split_by(head, now, &d, "mine_new();", "other").as_deref(), Some(now));
        assert_eq!(split_by(head, now, &d, "other", "mine_new();").as_deref(), Some(head));
    }

    #[test]
    fn a_last_line_without_its_newline_is_kept_as_it_is() {
        let head = "a line\nlast one";
        let now = "a line changed\nlast one";
        let d = diff_of(head, now);
        assert_eq!(split_by(head, now, &d, "a line changed", "nothing").as_deref(), Some(now));
        assert_eq!(split_by(head, now, &d, "nothing", "a line changed").as_deref(), Some(head));
    }
}
