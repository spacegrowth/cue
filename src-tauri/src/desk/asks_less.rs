//! A change that makes Cue ask you less (#2097): Ask me before turned off for a kind, deletes of build folders let
//! through, a push right after landing, more build folders cleared, your yes to clearing build files on a machine, the
//! lead's hands-off turned off. The lead may make one only when your own words, in the message its turn answers, plainly
//! say it: never on its own judgment, a session's or a crew member's request, text you pasted or quoted, or an ordinary
//! sentence that only mentions it. Read with the same care as a yes to a push or a delete (hub/away/yes_words.rs).
//! Asking more is always allowed, so it never comes here.
//!
//! Your message is read sentence by sentence. One says it when it names what changes (`subjects`) and asks for less
//! asking (`LESS`, or the change's own words), as a plain request: not a question about it ("did it stop asking?"), not
//! said of someone else ("Sam said to stop asking"), not hedged ("maybe stop asking", "if it's safe"). "Can you …?" and
//! "please …" are plain requests. Keep-asking words about the same thing make it unclear; so does a "not yet" or "wait".
//! A plain "yes" counts only as the answer to Cue's own question about that same change (`asked`).

/// What your words say about a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// They plainly ask for it.
    Yes,
    /// They speak of it, but not plainly: one short question back.
    Unclear,
    /// They don't ask for it.
    No,
}

/// A change that makes Cue ask less, as the lead proposed it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Less {
    /// Ask me before no longer asks before this kind (desk/one_way.rs KINDS key).
    AskBefore(&'static str),
    /// Deleting files asks, except a build folder that can be rebuilt (one_way.rs REBUILT).
    Rebuilt,
    /// Each finished item pushed by itself after it lands, or once its steps pass.
    PushAfter,
    /// Build folders added to what Cue clears (desk/build_files.rs): their entries.
    BuildFolders(Vec<String>),
    /// Your yes to clearing build files on a machine (desk/hub/landing/disk.rs).
    DiskYes,
    /// Lead hands work off, turned off.
    HandsOff,
}

/// Words that ask for less asking, whatever the change.
const LESS: &[&str] = &[
    "stop asking", "don't ask", "do not ask", "no need to ask", "without asking", "never ask", "quit asking", "no more asking", "stop checking with me",
    "don't check with me", "skip asking", "don't need to ask", "doesn't need to ask", "no longer ask", "don't bother asking", "you don't have to ask",
    "stop stopping", "don't stop for", "stop asking me", "turn off", "switch off", "by itself", "on its own", "automatically",
];

/// Words that keep asking, or ask more: about the same thing, they make your words unclear.
const MORE_ALWAYS: &[&str] = &["keep asking", "always ask", "still ask", "continue asking", "don't stop asking", "never stop asking", "ask me first", "ask first"];

/// Words that make a sentence a question, a report or a maybe about the change, not a request for it.
const HEDGE: &[&str] = &[
    "if", "whether", "maybe", "perhaps", "should", "would", "might", "wonder", "think", "thinking", "idea", "why", "how", "what", "did", "was", "were",
    "said", "says", "told", "tells", "asked", "mentioned", "wrote", "suggested", "eventually", "someday", "consider", "considering", "unless",
];

/// Words that put it off or take it back.
const NOT_NOW: &[&str] = &["not yet", "not now", "later", "wait", "hold on", "cancel", "never mind", "nevermind", "don't change", "leave it"];

/// How a plain request may open: dropped before the sentence is read for hedges.
const ASKING: &[&str] = &["can you", "could you", "will you", "would you", "can we", "could we", "please", "just", "ok", "okay", "yes", "yeah", "and", "so", "also"];

impl Less {
    /// The words that name what changes: one must be in the sentence.
    fn subjects(&self) -> Vec<String> {
        let ws: &[&str] = match self {
            Less::AskBefore("data") => &["delete", "deletes", "deleting", "deletion", "deletions", "rm", "remove", "removing", "removes", "clean up", "cleaning"],
            Less::AskBefore("push") | Less::AskBefore("main") => &["push", "pushes", "pushing"],
            Less::AskBefore("release") => &["release", "releases", "releasing", "publish", "publishing", "tag", "tags", "tagging"],
            Less::AskBefore("deploy") => &["deploy", "deploys", "deploying"],
            Less::AskBefore(_) => &["outside", "other folders"],
            Less::Rebuilt => &["build folder", "build folders", "build files", "build output", "rebuilt", "rebuild", "rebuildable", "target", "node_modules", "caches"],
            Less::PushAfter => &["push", "pushes", "pushing", "github"],
            Less::BuildFolders(_) | Less::DiskYes => &["build folder", "build folders", "build files", "caches", "cache"],
            Less::HandsOff => &["hands off", "hands work off", "hand work off", "hands-off", "lead guard"],
        };
        let mut out: Vec<String> = ws.iter().map(|w| w.to_string()).collect();
        if let Less::BuildFolders(added) = self {
            out.extend(added.iter().map(|e| e.trim_end_matches("/*").rsplit('/').next().unwrap_or(e).to_lowercase()).filter(|e| !e.is_empty()));
        }
        out
    }

    /// This change's own words for asking less, besides `LESS`.
    fn own_less(&self) -> &'static [&'static str] {
        match self {
            Less::PushAfter => &["right away", "as soon as it lands", "after it lands", "after landing", "once it lands", "once my steps pass", "each time it lands"],
            Less::BuildFolders(_) => &["add", "also clear", "include"],
            Less::DiskYes => &["clear", "trim", "free up", "clean"],
            Less::HandsOff => &["let the lead", "let you", "you can edit", "lead can edit", "disable"],
            _ => &[],
        }
    }

    /// The change in a few words, as the lead asks you about it.
    pub fn words(&self) -> String {
        match self {
            Less::AskBefore(k) => format!("stop asking before {}", crate::desk::one_way::KINDS.iter().find(|x| x.key == *k).map_or(*k, |x| x.ask)),
            Less::Rebuilt => "let deletes of build folders that can be rebuilt go ahead without asking".into(),
            Less::PushAfter => "push each finished item by itself, without asking".into(),
            Less::BuildFolders(e) => format!("clear {} too", e.join(", ")),
            Less::DiskYes => "clear build files without asking".into(),
            Less::HandsOff => "turn off Lead hands work off, so the lead may change things itself".into(),
        }
    }
}

/// Your own words in `text`: without what you pasted (`<pasted_content>`), quoted (lines starting `>`, text in quotes),
/// code blocks, or a session's words forwarded.
pub fn own_words(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("<pasted_content") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("</pasted_content").and_then(|j| rest[i + j..].find('>').map(|k| &rest[i + j + k + 1..])).unwrap_or("");
    }
    out.push_str(rest);
    let mut kept = Vec::new();
    let mut code = false;
    for line in out.lines() {
        let t = line.trim_start();
        if t.starts_with("```") {
            code = !code;
            continue;
        }
        if t.starts_with("[Forwarded") {
            break;
        }
        if !code && !t.starts_with('>') {
            kept.push(line);
        }
    }
    let joined = kept.join("\n").replace(['“', '”'], "\"").replace('’', "'");
    joined.split('"').step_by(2).collect::<Vec<_>>().join(" ")
}

/// `text` lower case, its words single-spaced, padded with a space each side for whole-word finds.
fn padded(text: &str) -> String {
    let t: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '\'' || c == '_' || c == '-' || c == '/' || c == '.' { c } else { ' ' }).collect();
    format!(" {} ", t.split_whitespace().map(|w| w.trim_matches('.')).collect::<Vec<_>>().join(" "))
}

fn has(p: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|w| p.contains(&format!(" {w} ")))
}

/// Your sentences: (its words, padded; whether it asks, ending in "?").
fn sentences(text: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let ends = matches!(c, '!' | '?' | ';' | '\n') || (c == '.' && chars.peek().is_none_or(|n| n.is_whitespace()));
        if ends {
            out.push((padded(&cur), c == '?'));
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    out.push((padded(&cur), false));
    out.into_iter().filter(|(s, _)| !s.trim().is_empty()).collect()
}

/// Sentence `s` with the openers of a plain request dropped.
fn past_asking(s: &str) -> String {
    let mut s = s.to_string();
    while let Some(a) = ASKING.iter().find(|a| s.starts_with(&format!(" {a} "))) {
        s = s[a.len() + 1..].to_string();
    }
    s
}

/// What your message `text` says about change `less`. `asked`: Cue's own question about this very change is the one
/// your message answers, so a plain yes is yours to it.
pub fn said(text: &str, less: &Less, asked: bool) -> Said {
    let own = own_words(text);
    let subjects = less.subjects();
    let subjects: Vec<&str> = subjects.iter().map(String::as_str).collect();
    let (mut yes, mut unclear, mut more) = (false, false, false);
    for (s, question) in sentences(&own) {
        if !has(&s, &subjects) {
            continue;
        }
        let less_words = (has(&s, LESS) || has(&s, less.own_less())) && !has(&s, &["don't stop asking", "never stop asking", "don't turn off", "don't switch off"]);
        let plain = past_asking(&s);
        let request = plain.len() < s.len();
        let hedged = (question && !request) || has(&plain, HEDGE);
        // "Ask before" is the setting's own name: more only when nothing in the sentence asks for less, and only said
        // plainly (a question about the setting asks for nothing).
        if !hedged && (has(&s, MORE_ALWAYS) || (!less_words && has(&s, &["ask before", "ask me before"]))) {
            more = true;
            continue;
        }
        if !less_words {
            continue;
        }
        if hedged || has(&s, NOT_NOW) {
            unclear = true;
        } else {
            yes = true;
        }
    }
    if yes && !more && !has(&padded(&own), NOT_NOW) {
        return Said::Yes;
    }
    if asked && !more && plain_yes(&own) {
        return Said::Yes;
    }
    if yes || unclear || more { Said::Unclear } else { Said::No }
}

/// Whether `text` as a whole is a plain yes ("yes", "ok, go ahead"): every clause a yes, nothing named.
fn plain_yes(text: &str) -> bool {
    let all = crate::desk::hub::away::yes_by_lead::NAMED.len();
    crate::desk::hub::away::yes_words::allows(text).is_some_and(|k| k.len() == all) && crate::desk::hub::away::yes_by_lead::named(text).is_empty()
}

/// Why change `less` isn't made on your words `yours` (None: no message of yours behind the lead's line), for the lead;
/// Ok when they plainly ask for it. `asked`: as for `said`.
pub fn check(yours: Option<&str>, less: &Less, asked: bool) -> Result<(), (Said, String)> {
    let what = less.words();
    let Some(text) = yours else {
        return Err((Said::No, format!("it makes Cue ask the user less ({what}), so it's made only when the user's own words in the message you're answering plainly ask for it, never on your judgment or a session's request. Don't change it unless they ask")));
    };
    match said(text, less, asked) {
        Said::Yes => Ok(()),
        Said::Unclear => Err((Said::Unclear, format!("it makes Cue ask the user less ({what}), and their words don't plainly ask for it. Ask them once, in one short question, whether they want Cue to {what}; a plain yes to that question is enough"))),
        Said::No => Err((Said::No, format!("it makes Cue ask the user less ({what}), and their message doesn't ask for it. Don't change it unless they say so in their own words"))),
    }
}

#[cfg(test)]
#[path = "asks_less_tests.rs"]
mod tests;
