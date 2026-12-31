//! The Desk's lines that act on the work (#1172: parse.rs split along this seam): CLOSE, LOOKS RIGHT, TAKE COPY,
//! LAND FIRST, COPY FIRST, START, PARK, HOLD, UNHOLD, TELL DESK(S), DISAGREE, FINDING, UNPARK, DROP, PAUSE, RESUME,
//! LANDS, WAY, TO LEAD, COPY, LOOP, MOVE, SHOW, INSTALL, RUN AGAIN, RENAME, STOP, DESIGNS and PREVIEW, read by parse.rs's `said_line`.

use super::*;

/// A line that acts on the work (`word`: what's before its colon): CLOSE, START, HOLD, PAUSE, LANDS, COPY, LOOP…
pub(super) fn work_line(word: &str, body: &str) -> Option<Line> {
    match word {
        "CLOSE" => unstick("close", body),
        // LOOKS RIGHT (#957): the lead closes an item with you to check, on your word, as your Looks right does.
        "LOOKS RIGHT" => unstick("looks_right", &dashed(body)),
        "TAKE COPY" => unstick("take_copy", body),
        "LAND FIRST" => unstick("land_first", body),
        // LAND (#1882): an item whose session stopped on it with its work committed goes to Landing on the lead's word.
        "LAND" => unstick("land", &dashed(body)),
        "COPY FIRST" => unstick("copy_first", body),
        "START" => unstick("start", body),
        "PARK" => unstick("hold", body),
        // HOLD with an area holds code for every Desk on the repository (#540); without one it's PARK's first name
        // (#385), which still works.
        "HOLD" => hold(body).or_else(|| unstick("hold", body)),
        "UNHOLD" => unhold(body),
        w @ ("TELL DESK" | "TELL DESKS") => crate::desk::tell::parse(w, body),
        "DISAGREE" => crate::desk::escalate::parse(body),
        "FINDING" => crate::desk::tell::parse_finding(body),
        // UNPARK (#499): its why after a dash ("UNPARK: #12 — why: …") or a "|" as the other lines have it.
        "UNPARK" => unstick("unpark", &dashed(body)),
        // DROP (#544): the item is gone, as its Drop does; its why after a dash or a "|".
        "DROP" => unstick("drop", &dashed(body)),
        // With an item (#365) it pauses that item; with none (#366), the whole Desk.
        "PAUSE" => unstick("pause", body).or_else(|| whole_desk(true, body)),
        "RESUME" => unstick("resume", body).or_else(|| whole_desk(false, body)),
        "LANDS" => crate::desk::ways::parse_lands(body).or_else(|| lands(body)),
        "WAY" => crate::desk::ways::parse_pick(body),
        "TO LEAD" => to_lead(body),
        "COPY" => copy(body),
        "LOOP" => loop_line(body),
        "MOVE" => crate::desk::move_desk::parse(body),
        "SHOW" => show(body),
        "RUN AGAIN" => run_again(body),
        "PUT BACK" => crate::desk::hub::landing::put_back::parse(body).map(|(id, files, drop)| Line::PutBack { id, files, drop }),
        "RENAME" => rename(body),
        "STOP" => stop(body),
        _ => None,
    }
}

/// `STOP: #<id>` or `STOP: #<id> | why: …` (#1912): Line::Stop. One item, its id alone before any "|".
fn stop(body: &str) -> Option<Line> {
    match run_again(body)? {
        Line::RunAgain { id } => Some(Line::Stop { id }),
        _ => None,
    }
}

/// `RENAME: <session> -> <new name>` (or → / =>), a why after a "|" left out (#1849): Line::Rename. Quotes or
/// backticks around either side go; neither may be empty.
fn rename(body: &str) -> Option<Line> {
    let (head, _) = body.split_once(" | ").unwrap_or((body, ""));
    let (who, name) = ["->", "→", "=>"].iter().find_map(|a| head.split_once(a))?;
    let bare = |s: &str| s.trim().trim_matches(['`', '*', '"', '“', '”', '\'']).trim().to_string();
    let (who, name) = (bare(who), bare(name));
    (!who.is_empty() && !name.is_empty() && !who.starts_with('<') && !name.starts_with('<')).then_some(Line::Rename { who, name })
}

/// `INSTALL: main`, `INSTALL: main | why: …` or a plain `INSTALL:` (#867): Line::Install; `INSTALL: #<id>` is RUN
/// AGAIN's (#1580). Anything else after it (the line explained in prose) isn't one.
pub(super) fn install(body: &str) -> Option<Line> {
    let (head, _) = body.split_once('|').unwrap_or((body, ""));
    let head = head.trim().trim_matches(['`', '*']).trim();
    if head.starts_with('#') {
        return run_again(body);
    }
    (head.is_empty() || head.eq_ignore_ascii_case("main")).then_some(Line::Install)
}

/// `RUN AGAIN: #<id>` or `RUN AGAIN: #<id> | why: …` (#1580): Line::RunAgain. One item, its id alone before any "|".
fn run_again(body: &str) -> Option<Line> {
    let (head, _) = body.split_once('|').unwrap_or((body, ""));
    let head = head.trim().trim_matches(['`', '*']).trim();
    if !head.starts_with('#') || head.contains(' ') {
        return None;
    }
    id_of(head).map(|id| Line::RunAgain { id })
}

/// `LOOP: <project> | name: … | goal: … | done when: … | check: … | rounds: … | time: … | spend: … | decisions: …
/// | report: yes | checks: <page>` (#583, #1402): None without a project.
fn loop_line(body: &str) -> Option<Line> {
    const LABELS: [&str; 11] = ["name", "goal", "done when", "check", "rounds", "time", "spend", "decisions", "folder", "report", "checks"];
    let ps = parts(body);
    let project = ps.first()?.trim_matches(['`', '*', '"']).trim();
    if project.is_empty() || project.contains(':') {
        return None;
    }
    let mut got: Vec<(&str, String)> = Vec::new();
    for p in &ps[1..] {
        let label = p.split_once(':').and_then(|(k, _)| LABELS.iter().find(|l| k.trim().eq_ignore_ascii_case(l)));
        match (label, got.last_mut()) {
            (Some(l), _) => got.push((l, labelled(p, l).unwrap_or_default().to_string())),
            (None, Some(last)) => last.1 = format!("{} | {p}", last.1),
            (None, None) => {}
        }
    }
    let said = |l: &str| got.iter().rev().find(|(k, _)| *k == l).map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    let digits = |v: String| v.trim_start_matches('$').split(|c: char| !(c.is_ascii_digit() || c == '.')).next().unwrap_or("").to_string();
    let check = said("check").trim_matches('`').to_string();
    let decisions = said("decisions").to_ascii_lowercase().replace("oneway", "one-way");
    Some(Line::Loop(LoopDraft {
        project: project.to_string(),
        name: said("name"),
        goal: said("goal"),
        done_when: said("done when"),
        check: if ["none", "no", "-", "\"\""].contains(&check.to_ascii_lowercase().as_str()) { String::new() } else { check },
        rounds: digits(said("rounds")).parse().ok(),
        time_min: digits(said("time")).parse().ok(),
        spend_usd: digits(said("spend")).parse().ok(),
        decisions: if ["one-way", "every", "none"].contains(&decisions.as_str()) { decisions } else { String::new() },
        folder: said("folder").trim_matches('`').to_string(),
        report: ["yes", "true", "on", "tell", "report", "report only"].contains(&said("report").to_ascii_lowercase().trim_end_matches('.')),
        checks: said("checks").trim_matches('`').to_string(),
    }))
}

/// `COPY: #<id> | in: <repo> | branch: <name> | why: …` (#557): a branch name git would take, no spaces.
fn copy(body: &str) -> Option<Line> {
    let ps = parts(body);
    let head = ps.first()?;
    if !head.starts_with('#') || head.contains(' ') {
        return None;
    }
    let (mut repo, mut branch, mut why) = (String::new(), String::new(), String::new());
    for p in &ps[1..] {
        if let Some(r) = labelled(p, "in") {
            repo = r.trim_matches('`').to_string();
        } else if let Some(b) = labelled(p, "branch") {
            branch = b.trim_matches('`').to_string();
        } else if let Some(w) = labelled(p, "why") {
            why = w.to_string();
        }
    }
    let ok = |b: &str| !b.is_empty() && !b.starts_with(['-', '/']) && !b.contains("..") && b.chars().all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
    if repo.is_empty() || !ok(&branch) {
        return None;
    }
    Some(Line::Copy { id: id_of(head)?, repo, branch, why })
}

/// `HOLD: #<id> | area: <globs> | till: <words> | why: …` (#540): None without an `area:` part (then it's a PARK).
fn hold(body: &str) -> Option<Line> {
    let ps = parts(body);
    let head = ps.first()?;
    if !head.starts_with('#') || head.contains(' ') {
        return None;
    }
    let (mut area, mut till, mut why) = (None, String::new(), String::new());
    for p in &ps[1..] {
        if let Some(a) = labelled(p, "area") {
            area = Some(a.split(',').map(|g| g.trim().trim_matches('`').to_string()).filter(|g| !g.is_empty()).collect());
        } else if let Some(t) = labelled(p, "till") {
            till = t.to_string();
        } else if let Some(w) = labelled(p, "why") {
            why = w.to_string();
        }
    }
    Some(Line::Hold { id: id_of(head)?, area: area?, till, why })
}

/// `SHOW: #<id> #<id>` or `SHOW: desk` (#818), or `SHOW: rules <name>` (#1031). None when it names none of them.
fn show(body: &str) -> Option<Line> {
    let words: Vec<&str> = body.split(|c: char| c.is_whitespace() || c == ',' || c == '|').filter(|w| !w.is_empty()).collect();
    let first = words.first().map(|w| w.trim_matches(['`', '*', '.', ':']).to_ascii_lowercase()).unwrap_or_default();
    if first == "rules" || first == "skill" || first == "skills" {
        return Some(Line::Rules { names: words[1..].iter().map(|w| w.trim_matches(['`', '*', '.']).to_string()).filter(|w| !w.is_empty()).collect() });
    }
    let desk = first == "desk";
    let mut ids: Vec<String> = Vec::new();
    for w in &words {
        if let Some(id) = w.strip_prefix('#').map(|d| d.trim_end_matches(['.', ')', '`', '*'])).filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_alphanumeric())) {
            ids.push(id.to_ascii_lowercase());
        }
    }
    (desk || !ids.is_empty()).then_some(Line::Show { ids, desk })
}

/// `UNHOLD: #<id>` (#540); anything after a "|" is left alone.
fn unhold(body: &str) -> Option<Line> {
    let head = *parts(body).first()?;
    (head.starts_with('#') && !head.contains(' ')).then(|| id_of(head)).flatten().map(|id| Line::Unhold { id })
}

/// `PAUSE: why: …` / `RESUME: why: …` with no item: the whole Desk (#366). None for one naming an item.
fn whole_desk(on: bool, body: &str) -> Option<Line> {
    (!body.trim_start().starts_with('#')).then(|| Line::Pause { on, why: labelled(body, "why").unwrap_or(body).to_string() })
}

/// `CLOSE: #<id> | commit: <sha> | why: …` and the other lines that unstick an item (#347): Line::Unstick. Its why may
/// be written with no label; a commit only on CLOSE.
fn unstick(what: &str, body: &str) -> Option<Line> {
    let ps = parts(body);
    let head = ps.first()?;
    // LAND FIRST may name another Desk's item (#540): "loops#533", "loops #533".
    let other = what == "land_first" && !head.starts_with('#') && head.contains('#');
    if !other && (!head.starts_with('#') || head.contains(' ')) {
        return None;
    }
    let (mut commit, mut why) = (String::new(), String::new());
    for p in &ps[1..] {
        match (labelled(p, "commit"), labelled(p, "why")) {
            (Some(c), _) if what == "close" => commit = c.trim_matches('`').to_string(),
            (_, Some(w)) => why = w.to_string(),
            _ if why.is_empty() => why = p.to_string(),
            _ => {}
        }
    }
    if !commit.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(Line::Unstick { what: what.into(), id: if other { item_ref(head)? } else { id_of(head)? }, commit: commit.to_ascii_lowercase(), why })
}

/// `body` with a dash between its item and its why ("#12 — why: …") read as a "|" (#499).
fn dashed(body: &str) -> String {
    match body.split_once(char::is_whitespace) {
        Some((head, rest)) if head.starts_with('#') => {
            let rest = rest.trim_start();
            match rest.strip_prefix(['—', '–', '-']) {
                Some(r) => format!("{head} | {}", r.trim_start()),
                None => body.to_string(),
            }
        }
        _ => body.to_string(),
    }
}

/// "#107 5173", "#107 http://localhost:5173/ and 8080", "#107 stopped": the item and the ports its app answers on, the
/// first one to open (up to three); a word like stopped and no port: none. Anything else says nothing.
pub(super) fn preview(body: &str) -> Option<Line> {
    let (id, rest) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
    if !id.starts_with('#') {
        return None;
    }
    let id = id_of(id)?;
    let port = |w: &str| -> Option<u16> {
        let w = w.rsplit(':').next().unwrap_or(w);
        let digits: String = w.trim_start_matches(|c: char| !c.is_ascii_digit()).chars().take_while(char::is_ascii_digit).collect();
        digits.parse::<u16>().ok().filter(|p| *p > 0)
    };
    // A word as "port" or "and" carries no number; a host's dots (127.0.0.1) are part of a word with a colon after.
    let mut ports: Vec<u16> = rest.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.contains('.') || w.contains(':')).filter_map(port).collect();
    ports.dedup();
    ports.truncate(3);
    let gone = ["stopped", "stop", "none", "gone", "off"].iter().any(|w| rest.trim().trim_end_matches('.').eq_ignore_ascii_case(w));
    (!ports.is_empty() || gone).then_some(Line::Preview { id, ports })
}

/// "#107 https://…" (the link may be in <> or (), or a markdown link): the item and its first web link.
pub(super) fn designs(body: &str) -> Option<Line> {
    let (id, rest) = body.split_once(char::is_whitespace)?;
    if !id.starts_with('#') {
        return None;
    }
    let id = id_of(id)?;
    let at = rest.find("https://").or_else(|| rest.find("http://"))?;
    let url: String = rest[at..].chars().take_while(|c| !c.is_whitespace() && !matches!(c, '>' | ')' | ']' | '"' | '`' | '*')).collect();
    let url = url.trim_end_matches(['.', ',', ';']).to_string();
    (url.len() > "https://".len()).then_some(Line::Designs { id, url })
}
