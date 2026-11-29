//! A loop's reviewer (docs/cue-loops.md §3.1, L3): once a round's check passes, a fresh agent with no memory of
//! building it reads the goal, the check's result and the whole diff, and answers with findings (blocking,
//! should-fix, note, each with file:line) and the premise question: does this do what was meant, not only what was
//! said. A blocking finding sends the loop round again; a wrong premise stops it for you.

use crate::db::{Finding, Review, Run};

/// The most of the diff the reviewer is handed.
const DIFF_LIMIT: usize = 150_000;

/// The reviewer's model for a run: its own, else the lead's (from its transcript), else Claude Code's default.
pub(crate) fn model_for(run: &Run, transcript: &str) -> Option<String> {
    let own = run.reviewer_model.trim();
    if !own.is_empty() && own != "off" {
        return Some(own.to_string());
    }
    (!transcript.is_empty()).then(|| crate::logs::steps::model_of(transcript)).flatten()
}

/// What the reviewer is asked: the goal, the check and its result (with no check command: whether it's done, from
/// "done when", is its to judge), the files, the diff.
pub(crate) fn prompt(run: &Run, diff: &str) -> String {
    let rd = run.rounds.last();
    let counts = rd.and_then(|r| r.passed).map(|p| format!(" ({p} tests pass)")).unwrap_or_default();
    let check = if run.check_cmd.is_empty() {
        format!("There is no check command: you are the check. It's done when: {}\n\nDecide whether that holds now, from the files in {} (read them, and run commands that change nothing, as you need). Add to your JSON \"done\": true | false, and \"missing\": \"what isn't there yet\" when it isn't.", run.done_when, run.cwd)
    } else {
        let done = if run.done_when.is_empty() { String::new() } else { format!(" (it proves this: {})", run.done_when) };
        format!("Cue ran `{}` in {}{done} and it passes{counts}; you don't need to run it.", run.check_cmd, run.cwd)
    };
    format!(
        "Review this change. The goal it was made for:\n\n{goal}\n\n{check}\n\nFiles changed: {files}\n\nThe diff:\n```diff\n{diff}\n```\n\nAnswer with only a JSON object:\n{{\"findings\": [{{\"severity\": \"blocking\" | \"should-fix\" | \"note\", \"file\": \"path:line\", \"text\": \"what is wrong and why\"}}], \"premise_ok\": true | false, \"premise\": \"one paragraph: does this do what the goal meant, not only what it says?\"}}\n\nBlocking means it must not be committed as it is: a bug, a weakened or skipped test, a change outside what the goal asked for. Should-fix and note don't hold it back. No findings is a fine answer.{decisions}",
        goal = run.goal,
        files = rd.map(|r| r.files.join(", ")).filter(|f| !f.is_empty()).unwrap_or_else(|| "none".into()),
        decisions = decisions_part(run),
    )
}

/// The lead's own judgment calls, for the reviewer to weigh: each by its id, and how to flag one as risky.
fn decisions_part(run: &Run) -> String {
    if run.decisions.is_empty() {
        return String::new();
    }
    let list: Vec<String> = run.decisions.iter().map(|d| {
        let why = if d.why.is_empty() { String::new() } else { format!(" (why: {})", d.why) };
        let now = if d.status == "changed" { format!(" — the user changed it to: {}", d.change) } else { String::new() };
        format!("{}: {}{why}{now}", d.id, d.text)
    }).collect();
    format!("\n\nThe lead made these judgment calls on its own:\n{}\n\nIf one of them is risky (it may not be what the user wants, or other work rests on a guess), add \"risky\": [{{\"decision\": \"d1\", \"why\": \"…\"}}] to your JSON. A risky decision isn't a blocking finding.", list.join("\n"))
}

/// The reviewer's answer read: its findings and its premise verdict. Unreadable: an error, never a pass.
pub(crate) fn read(text: &str) -> Result<(Vec<Finding>, bool, String, Vec<(String, String)>), String> {
    let start = text.find('{').ok_or("the reviewer didn't answer with its findings")?;
    let end = text.rfind('}').ok_or("the reviewer didn't answer with its findings")?;
    let v: serde_json::Value = serde_json::from_str(&text[start..=end]).map_err(|_| "the reviewer's answer wasn't readable".to_string())?;
    let findings = v["findings"]
        .as_array()
        .ok_or("the reviewer's answer had no findings list")
        .map(|a| {
            a.iter()
                .filter_map(|f| {
                    let text = f["text"].as_str()?.trim().to_string();
                    let sev = f["severity"].as_str().unwrap_or("note").to_lowercase();
                    let severity = if sev.starts_with("block") { "blocking" } else if sev.starts_with("should") { "should-fix" } else { "note" };
                    Some(Finding { severity: severity.into(), file: f["file"].as_str().unwrap_or("").trim().to_string(), text })
                })
                .collect()
        })?;
    let premise_ok = v["premise_ok"].as_bool().ok_or("the reviewer's answer didn't say whether the premise holds")?;
    let risky = v["risky"].as_array().map(|a| a.iter().filter_map(|r| Some((r["decision"].as_str()?.trim().to_string(), r["why"].as_str().unwrap_or("").trim().to_string()))).collect()).unwrap_or_default();
    Ok((findings, premise_ok, v["premise"].as_str().unwrap_or("").trim().to_string(), risky))
}

/// The reviewer's "done" verdict (with no check command) and what it says is missing; None when it gave none.
fn done_in(text: &str) -> Option<(bool, String)> {
    let v: serde_json::Value = serde_json::from_str(&text[text.find('{')?..=text.rfind('}')?]).ok()?;
    Some((v["done"].as_bool()?, v["missing"].as_str().unwrap_or("").trim().to_string()))
}

/// Ask the reviewer about `run` (blocking: minutes). Never fails: a reviewer that couldn't run says why.
pub(crate) fn review(run: &Run, transcript: &str) -> Review {
    let model = model_for(run, transcript);
    let base: Option<crate::changes::Base> = run.base.clone().and_then(|b| serde_json::from_value(b).ok());
    let diff = base.map(|b| crate::changes::loops::diff_text(&b, DIFF_LIMIT)).unwrap_or_default();
    let named = model.clone().unwrap_or_else(|| "Claude Code's default".into());
    match ask(&run.cwd, model.as_deref(), &prompt(run, &diff)) {
        Ok(a) => match read(&a.text) {
            Ok((mut findings, premise_ok, premise, risky)) => {
                // With no check command its verdict is the gate: not done is a blocking finding, and no verdict is an error.
                let mut error = String::new();
                if run.check_cmd.is_empty() {
                    match done_in(&a.text) {
                        Some((true, _)) => {}
                        Some((false, missing)) => findings.push(Finding { severity: "blocking".into(), file: String::new(), text: format!("Not done yet: {}", if missing.is_empty() { run.done_when.as_str() } else { missing.as_str() }) }),
                        None => error = "the reviewer didn't say whether it's done".into(),
                    }
                }
                Review { model: named, findings, premise_ok, premise, risky, error, usd: a.spent.usd, tokens: a.spent.tokens, ..Default::default() }
            }
            Err(e) => Review { model: named, premise_ok: true, error: e, usd: a.spent.usd, tokens: a.spent.tokens, ..Default::default() },
        },
        Err(e) => Review { model: named, premise_ok: true, error: e, ..Default::default() },
    }
}

/// The reviewer asked (in tests, the one a test stands in: `stand_in`).
fn ask(cwd: &str, model: Option<&str>, prompt: &str) -> Result<crate::btw::Answer, String> {
    #[cfg(test)]
    {
        let _ = cwd;
        return stand::ask(model, prompt);
    }
    #[cfg(not(test))]
    crate::btw::loops::ask_reviewer(std::path::Path::new(cwd), model, prompt)
}

/// Tests: the reviewer as a test says it answers (none: it has no findings).
#[cfg(test)]
pub mod stand {
    use std::sync::{Arc, Mutex};

    type Reviewer = Arc<dyn Fn(Option<&str>, &str) -> Result<crate::btw::Answer, String> + Send + Sync>;
    static REVIEWER: Mutex<Option<Reviewer>> = Mutex::new(None);

    /// `f` answers every review from now on (the model and the prompt in, its answer out).
    pub fn stand_in(f: impl Fn(Option<&str>, &str) -> Result<crate::btw::Answer, String> + Send + Sync + 'static) {
        *crate::locking::lock(&REVIEWER, "the loop reviewer's stand-in") = Some(Arc::new(f));
    }

    /// No stand-in: every review comes back clean.
    pub fn reset() {
        *crate::locking::lock(&REVIEWER, "the loop reviewer's stand-in") = None;
    }

    pub(super) fn ask(model: Option<&str>, prompt: &str) -> Result<crate::btw::Answer, String> {
        let f = crate::locking::lock(&REVIEWER, "the loop reviewer's stand-in").clone();
        match f {
            Some(f) => f(model, prompt),
            None => Ok(crate::btw::Answer { text: r#"{"findings": [], "premise_ok": true, "premise": "It does what was meant."}"#.into(), spent: Default::default() }),
        }
    }

    /// An answer with `json` as its text, costing `usd`.
    pub fn says(json: &str, usd: f64) -> Result<crate::btw::Answer, String> {
        Ok(crate::btw::Answer { text: json.into(), spent: crate::btw::Spent { tokens: 1200, usd } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reviewers_answer_is_read_with_its_severities_and_premise() {
        let (f, ok, why, _) = read("Here:\n{\"findings\":[{\"severity\":\"BLOCKING\",\"file\":\"a.rs:3\",\"text\":\"off by one\"},{\"severity\":\"should fix\",\"text\":\"name\"}],\"premise_ok\":false,\"premise\":\"It fixes the test, not the bug.\"}").unwrap();
        assert_eq!((f.len(), f[0].severity.as_str(), f[1].severity.as_str(), ok, why.as_str()), (2, "blocking", "should-fix", false, "It fixes the test, not the bug."));
        assert!(read("no json here").is_err());
        assert!(read("{}").is_err(), "an answer without its findings is an error, never a pass");
        assert!(read("{\"findings\":[]}").is_err(), "nor one that doesn't judge the premise");
        assert!(read("{\"findings\":[],\"premise_ok\":true}").is_ok(), "no findings is a fine answer");
        let (.., risky) = read(r#"{"findings":[],"premise_ok":true,"risky":[{"decision":"d2","why":"a guess at the format"}]}"#).unwrap();
        assert_eq!(risky, [("d2".to_string(), "a guess at the format".to_string())]);
    }

    #[test]
    fn the_reviewer_is_the_loops_model_else_the_leads() {
        let run = Run { reviewer_model: "opus".into(), ..Default::default() };
        assert_eq!(model_for(&run, "").as_deref(), Some("opus"));
        let run = Run { reviewer_model: String::new(), ..Default::default() };
        assert_eq!(model_for(&run, ""), None);
    }
}
