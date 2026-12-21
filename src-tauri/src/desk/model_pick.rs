//! Which model a Desk's new sessions start on (#620). The lead can name one on a route to a new session
//! (`ROUTE: #id -> new | model: fable | why: …`); without one, the Desk's default from its settings; without that,
//! Claude Code's own pick. The name is matched against Claude Code's list of models on this Mac when that's in, so
//! "Fable" or "opus" become the value Claude Code takes; one it doesn't list is refused, with the list. The chosen
//! model is kept on the item, and the session starts with `--model <it>`. Kept in Cue's settings
//! (`project.model`: Desk → model), never in the project.

use serde_json::{json, Value};

/// "Claude Code picks": no `--model` flag.
pub(crate) const DEFAULT: &str = "default";
/// The longest model name taken.
const MAX: usize = 80;

/// A model name as it can go on a start line: no spaces, quotes or shell marks, at most MAX characters.
fn plain(m: &str) -> bool {
    !m.is_empty() && m.len() <= MAX && m.chars().all(|c| c.is_ascii_alphanumeric() || "-_.[]:/@".contains(c))
}

/// `project.model` as saved: Desk → model, each a plain name ("default" dropped: that's no setting).
pub(crate) fn checked(value: &Value) -> Result<Value, String> {
    let map = value.as_object().ok_or("a Desk's model must be desk: model")?;
    let mut out = serde_json::Map::new();
    for (desk, m) in map {
        let m = m.as_str().ok_or("a model is text")?.trim();
        if m.is_empty() || m.eq_ignore_ascii_case(DEFAULT) {
            continue;
        }
        if !plain(m) {
            return Err(format!("{m} isn't a model name"));
        }
        out.insert(desk.clone(), json!(m));
    }
    Ok(Value::Object(out))
}

/// Desk `desk`'s default model in config `c` ("" for none: Claude Code picks).
pub(crate) fn default_in(c: &Value, desk: &str) -> String {
    c.pointer("/project/model").and_then(|m| m.get(desk)).and_then(Value::as_str).unwrap_or("").to_string()
}

/// Desk `desk`'s default model ("" for none).
pub(crate) fn default_of(desk: &str) -> String {
    default_in(&crate::config::load(), desk)
}

/// Model `model` as a person names it (#1314, the new Desk's settings card): the name with a capital ("sonnet" as
/// "Sonnet"); "" for Claude Code's default. Never Claude Code's list: the card is drawn holding the hub's store, and
/// that list is read from the database and disk.
pub(crate) fn label(model: &str) -> String {
    let model = model.trim();
    if model.is_empty() || model.eq_ignore_ascii_case(DEFAULT) {
        return String::new();
    }
    let mut c = model.chars();
    c.next().map(|f| format!("{}{}", f.to_uppercase(), c.as_str())).unwrap_or_default()
}

/// Desk `desk`'s default model set to `model` ("" or "default": Claude Code picks).
pub(crate) fn set_default(desk: &str, model: &str) -> Result<String, String> {
    let model = model.trim();
    if desk.trim().is_empty() {
        return Err("no Desk".into());
    }
    let model = if model.eq_ignore_ascii_case(DEFAULT) { "" } else { model };
    if !model.is_empty() && !plain(model) {
        return Err(format!("{model} isn't a model name"));
    }
    crate::config::update_yours("project.model", |c| {
        let mut map = c.pointer("/project/model").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
        if model.is_empty() {
            map.as_object_mut().map(|m| m.remove(desk));
        } else {
            map[desk] = json!(model);
        }
        Ok((Some(map), ()))
    })?;
    Ok(model.to_string())
}

/// The lead's `model:` word as the value Claude Code takes, matched against `list` (Claude Code's models: value, label;
/// None while it isn't read yet): its value or its label, any case ("Opus" or "opus"), or a label that starts with it
/// ("Fable" for "Fable 5.2"). "default" is Claude Code's own pick. Err: why it's refused, as the lead is told.
pub(crate) fn named(word: &str, list: Option<&[(String, String)]>) -> Result<String, String> {
    let w = word.trim().trim_matches(['"', '`', '*', '.']).trim();
    if w.eq_ignore_ascii_case(DEFAULT) {
        return Ok(DEFAULT.into());
    }
    if !plain(w) {
        return Err(format!("\"{w}\" isn't a model name"));
    }
    let Some(list) = list.filter(|l| !l.is_empty()) else { return Ok(w.to_ascii_lowercase()) };
    let bare = |s: &str| s.split('[').next().unwrap_or(s).to_ascii_lowercase();
    let lw = w.to_ascii_lowercase();
    let found = list.iter().find(|(v, l)| v.eq_ignore_ascii_case(w) || l.eq_ignore_ascii_case(w))
        .or_else(|| list.iter().find(|(v, l)| bare(v) == lw || l.to_ascii_lowercase().split_whitespace().next() == Some(lw.as_str())))
        .or_else(|| list.iter().find(|(v, _)| bare(v).starts_with(&format!("claude-{lw}-"))));
    match found {
        Some((v, _)) => Ok(v.clone()),
        // A full id or one with a bracket ([1m]) goes as typed: Claude Code's list names aliases, not every id.
        None if w.contains('-') || w.contains('[') => Ok(w.to_string()),
        None => {
            let names: Vec<&str> = list.iter().filter(|(v, _)| !v.eq_ignore_ascii_case(DEFAULT)).map(|(v, l)| if l.is_empty() { v.as_str() } else { l.as_str() }).collect();
            Err(format!("Claude Code here has no model called {w}. Its models: {}.", names.join(", ")))
        }
    }
}

/// The lead's `model:` word for a new Pi session (#1680), matched against `list` (Pi's models: `provider/id`, id): its
/// value or its id alone, any case, kept as Pi names it. "default" is Cue's pick for Pi (#1709: Pi's own default).
/// Err: one Pi doesn't list, with the list.
pub(crate) fn named_pi(word: &str, list: Option<&[(String, String)]>) -> Result<String, String> {
    let w = word.trim().trim_matches(['"', '`', '*', '.']).trim();
    if w.eq_ignore_ascii_case(DEFAULT) {
        return Ok(DEFAULT.into());
    }
    if !plain(w) {
        return Err(format!("\"{w}\" isn't a model name"));
    }
    let Some(list) = list else { return Ok(w.to_string()) };
    match list.iter().find(|(v, l)| v.eq_ignore_ascii_case(w) || l.eq_ignore_ascii_case(w)) {
        Some((v, _)) => Ok(v.clone()),
        None if list.is_empty() => Err(format!("Pi here lists no models (it isn't signed in to anything), so it can't start on {w}.")),
        None => Err(format!("Pi here has no model called {w}. Its models: {}.", list.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// The lead's `model:` word for a new Codex session (#1713), matched against `list` (a running Codex's own `model/list`:
/// model, display name; None when no Codex here could be asked): its model or its name, any case, as Codex takes it.
/// "default" is Codex's own pick (its config). A Claude model is never one: Codex runs OpenAI's (or its configured
/// provider's) models. Err: why it's refused, with the list when there is one.
pub(crate) fn named_codex(word: &str, list: Option<&[(String, String)]>) -> Result<String, String> {
    let w = word.trim().trim_matches(['"', '`', '*', '.']).trim();
    if w.eq_ignore_ascii_case(DEFAULT) {
        return Ok(DEFAULT.into());
    }
    // One of Codex's own, by its id or the name it shows ("GPT-5.5 mini", spaces and all): its id.
    if let Some((v, _)) = list.and_then(|l| l.iter().find(|(v, n)| v.eq_ignore_ascii_case(w) || n.eq_ignore_ascii_case(w))) {
        return Ok(v.clone());
    }
    if !plain(w) {
        return Err(format!("\"{w}\" isn't a model name"));
    }
    let names = |l: &[(String, String)]| l.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>().join(", ");
    match list {
        Some([]) => Err(format!("Codex here lists no models, so it can't start on {w}.")),
        Some(l) => Err(format!("Codex here has no model called {w}. Its models: {}.", names(l))),
        None if crate::hosted::pi_models::is_claude(w) => Err(format!("{w} is a Claude model, which Codex doesn't run: name one of Codex's (its /model list), or leave model: out for Codex's own default.")),
        None => Ok(w.to_string()),
    }
}

/// The Desk's default `set` as a Codex takes it (#1713): none when it's a Claude model (the Desk's setting for its
/// Claude sessions) or a Pi `provider/model` name (Codex names its models alone): a Codex then starts on its own
/// default, from its config.
pub(crate) fn for_codex(set: &str) -> String {
    if crate::hosted::pi_models::is_claude(set) || set.contains('/') { String::new() } else { set.to_string() }
}

/// The model a new session of `agent` starts on when its route named `asked` ("" or "default" for none): for Claude
/// Code `claude()` (desk_start_model); for Pi or Codex, the one asked, else the Desk's default as that agent takes it.
pub(crate) fn start_model_for(agent: crate::hosted::Agent, desk: &str, asked: &str, claude: impl FnOnce() -> String) -> String {
    let set = || default_of(desk);
    match agent {
        crate::hosted::Agent::Claude => claude(),
        _ if !asked.is_empty() && asked != DEFAULT => asked.to_string(),
        crate::hosted::Agent::Pi => for_pi(&set()),
        crate::hosted::Agent::Codex => for_codex(&set()),
    }
}

/// Pi's models on `machine` ("" this Mac) as (value, id); None when Pi couldn't be asked.
pub(crate) fn listed_pi(machine: &str) -> Option<Vec<(String, String)>> {
    crate::hosted::pi_models::listed(machine, false).ok().map(|l| l.into_iter().map(|m| (m.value, m.label)).collect())
}

/// Codex's models on `machine` ("" this Mac) as (value, display name), from Cue's one Codex model reader
/// (hosted/codex_models.rs `listed`: one shared read per machine, the hidden ones left out, a failure kept until + New's
/// Reload, #1713). None when Codex there couldn't be asked. The same code in tests: only the read is stood in.
pub(crate) fn listed_codex(machine: &str) -> Option<Vec<(String, String)>> {
    read_codex_models(machine).ok().map(|l| l.into_iter().map(|m| (m.value, m.label)).collect())
}

/// Codex's models on `machine`, as read there before (none read again for a route's check).
#[cfg(not(test))]
fn read_codex_models(machine: &str) -> Result<Vec<crate::hosted::codex_models::CodexModel>, String> {
    crate::hosted::codex_models::listed(machine, false)
}

/// Tests never start a Codex: what `codex_stand_in` set for that machine, else Codex couldn't be asked.
#[cfg(test)]
fn read_codex_models(machine: &str) -> Result<Vec<crate::hosted::codex_models::CodexModel>, String> {
    crate::locking::lock(codex_stand_ins(), "codex models stand-in").get(machine).cloned().ok_or_else(|| format!("couldn't read Codex's models on {machine}: no Codex there"))
}

/// Tests: Codex on `machine` lists `models` (value, display name).
#[cfg(test)]
pub(crate) fn codex_stand_in(machine: &str, models: &[(&str, &str)]) {
    let l = models.iter().map(|(v, n)| crate::hosted::codex_models::CodexModel { value: v.to_string(), label: n.to_string(), desc: String::new(), default: false }).collect();
    crate::locking::lock(codex_stand_ins(), "codex models stand-in").insert(machine.to_string(), l);
}

#[cfg(test)]
fn codex_stand_ins() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<crate::hosted::codex_models::CodexModel>>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Vec<crate::hosted::codex_models::CodexModel>>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// The Desk's default `set` as a Pi takes it (#1680): none when it's a Claude model (the Desk's setting for its Claude
/// sessions): a Pi then starts on Pi's own default (`pi_models::start_pick`).
pub(crate) fn for_pi(set: &str) -> String {
    if crate::hosted::pi_models::is_claude(set) { String::new() } else { set.to_string() }
}

/// Claude Code's models on this Mac, as last read (value, label); None while it's still read (never waits).
#[cfg(not(test))]
pub(crate) fn listed() -> Option<Vec<(String, String)>> {
    let home = crate::commands::home_folder("");
    crate::commands::models_for(&home, "", false).map(|l| l.into_iter().map(|a| (a.value, a.label)).collect())
}

/// Tests never start Claude Code to read its list: a fixed one, as Claude Code names its models.
#[cfg(test)]
pub(crate) fn listed() -> Option<Vec<(String, String)>> {
    let l = [("default", "Default (recommended)"), ("fable", "Fable"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")];
    Some(l.iter().map(|(v, n)| (v.to_string(), n.to_string())).collect())
}

/// The model a session of a Desk starts or resumes on (#1226): `asked` (its item's own, from the lead's route), else
/// `set` (the Desk's setting), else, while that's Default, the model the Desk's lead runs on (`lead`). Always one named
/// when any is known, so Claude Code's own default on the machine it runs on (Sonnet on one, Opus on another) never
/// decides. "" only when none is known.
pub(crate) fn resolve(asked: &str, set: &str, lead: impl FnOnce() -> Option<String>) -> String {
    let given = |m: &str| plain(m.trim()) && !m.trim().eq_ignore_ascii_case(DEFAULT);
    if given(asked) {
        return asked.trim().to_string();
    }
    if given(set) {
        return set.trim().to_string();
    }
    lead().filter(|m| given(m)).unwrap_or_default()
}

impl crate::hub::Hub {
    /// The model Desk `desk`'s new session starts on, `asked` its item's own ("" or "default" for none): `resolve`.
    pub(crate) fn desk_start_model(&self, desk: &str, asked: &str) -> String {
        resolve(asked, &default_of(desk), || {
            let lead = self.read(|st| st.desk.lead_sid(desk).map(str::to_string))?;
            self.session_model(&lead)
        })
    }

    /// The model Claude Code session `sid` runs on, as its log says (on a machine, Cue's copy of it here).
    pub(crate) fn session_model(&self, sid: &str) -> Option<String> {
        let o = self.session_origin(sid).filter(|o| o.harness == "claude")?;
        crate::terminal::focus::model_args(&o.transcript_path, &o.machine).into_iter().nth(1)
    }

    /// The model Desk session `sid` goes on with when it's started again or handed off (#1226): the item it holds's,
    /// else its Desk's (`desk_start_model`). None: not a Desk's session, or no model known.
    pub(crate) fn desk_session_model(&self, sid: &str) -> Option<String> {
        let (desk, asked) = self.read(|st| {
            let desk = crate::hub::team::crew_set::desk_of(st, sid)?;
            let held = st.desk.items.iter().find(|i| i.state != "done" && i.holder.as_ref().is_some_and(|h| h.is(sid)));
            Some((desk, held.map(|i| i.model.clone()).unwrap_or_default()))
        })?;
        Some(self.desk_start_model(&desk, &asked)).filter(|m| !m.is_empty())
    }
}

/// The `--model` flag a new session starts with for `model` ("" for none: Claude Code picks).
pub(crate) fn flag(model: &str) -> String {
    if model.is_empty() || model.eq_ignore_ascii_case(DEFAULT) || !plain(model) { String::new() } else { format!("--model {model}") }
}

/// What a route to new names after `| model: `, from Claude Code's models in `list` (value, label), its own pick left
/// out (#1851): "fable, opus, sonnet or haiku"; "<name>" while the list isn't read yet. In the model's own slot, not a
/// sentence of its own: every whole Desk block carries it, and the busy Desk's block has a size to keep.
fn model_names(list: Option<Vec<(String, String)>>) -> String {
    let mut names: Vec<String> = list.unwrap_or_default().into_iter().map(|(v, _)| v).filter(|v| !v.eq_ignore_ascii_case(DEFAULT)).collect();
    match names.pop() {
        None => "<name>".to_string(),
        Some(last) if names.is_empty() => last,
        Some(last) => format!("{} or {last}", names.join(", ")),
    }
}

/// What the lead reads of the Desk's default in its <desk> block, with how to pick another. A Pi lead's new sessions
/// are Pi (#1680): a Claude default isn't theirs, and with none they start on Pi's own default (#1709). A Codex lead's
/// are Codex (#1713), on Codex's models.
pub(crate) fn lead_line(desk: &str, agent: crate::hosted::Agent) -> String {
    let d = default_of(desk);
    if agent == crate::hosted::Agent::Codex {
        let d = for_codex(&d);
        let now = if d.is_empty() { "Codex's own default model (from its config; never a Claude model)".to_string() } else { d };
        return format!("New sessions are Codex and start on: {now}. Name another on a route to new with | model: <model>, as Codex's /model lists it (e.g. gpt-5.5).");
    }
    if agent == crate::hosted::Agent::Pi {
        let d = for_pi(&d);
        let now = if d.is_empty() { "Pi's model (Pi's own default from its settings, any provider Pi is set up for; never a Claude model unless the user picks one)".to_string() } else { d };
        return format!("New sessions are Pi and start on: {now}. Name another on a route to new with | model: <provider/model>, as pi --list-models names it.");
    }
    let now = if d.is_empty() { "Claude Code's own pick".to_string() } else { d };
    format!("New sessions start on: {now}, the Desk's default; | model: {} on a route to new.", model_names(listed()))
}

#[cfg(test)]
mod tests {
    use super::{for_codex, model_names, named_codex};

    #[test]
    fn the_lead_reads_claude_codes_models_in_the_model_slot_or_a_placeholder_till_they_are_read() {
        let l = |v: &[&str]| Some(v.iter().map(|s| (s.to_string(), String::new())).collect());
        assert_eq!(model_names(l(&["default", "fable", "opus", "sonnet"])), "fable, opus or sonnet");
        assert_eq!(model_names(l(&["default", "opus"])), "opus");
        assert_eq!(model_names(l(&["default"])), "<name>");
        assert_eq!(model_names(None), "<name>");
    }

    fn codex_list() -> Vec<(String, String)> {
        vec![("gpt-5.5".into(), "GPT-5.5".into()), ("gpt-5.5-mini".into(), "GPT-5.5 mini".into())]
    }

    #[test]
    fn a_codex_model_is_checked_against_codexs_own_list_and_never_taken_from_claudes() {
        let list = codex_list();
        let l = Some(list.as_slice());
        assert_eq!(named_codex("gpt-5.5", l), Ok("gpt-5.5".into()));
        assert_eq!(named_codex("GPT-5.5 MINI", l), Ok("gpt-5.5-mini".into()), "by its shown name, any case");
        assert_eq!(named_codex("default", l), Ok("default".into()), "Codex's own pick");
        assert_eq!(named_codex("o9", l), Err("Codex here has no model called o9. Its models: gpt-5.5, gpt-5.5-mini.".into()));
        assert_eq!(named_codex("opus", l), Err("Codex here has no model called opus. Its models: gpt-5.5, gpt-5.5-mini.".into()));
        assert_eq!(named_codex("gpt-5.5", Some(&[][..])), Err("Codex here lists no models, so it can't start on gpt-5.5.".into()));
        // No Codex could be asked: taken as said, but never a Claude model.
        assert_eq!(named_codex("gpt-5.5", None), Ok("gpt-5.5".into()));
        assert!(named_codex("fable", None).unwrap_err().starts_with("fable is a Claude model, which Codex doesn't run"));
        assert!(named_codex("rm -rf", None).is_err(), "not a model name");
    }

    #[test]
    fn a_codex_takes_no_claude_or_pi_default() {
        assert_eq!(for_codex("gpt-5.5"), "gpt-5.5");
        assert_eq!(for_codex("opus"), "", "the Desk's Claude default: Codex's own instead");
        assert_eq!(for_codex("openai-codex/gpt-5.5"), "", "a Pi provider/model name");
    }

    #[test]
    fn codexs_list_is_the_one_readers_by_value_and_name_and_none_when_it_couldnt_read() {
        super::codex_stand_in("pick-box", &[("gpt-5.5", "GPT-5.5"), ("gpt-5.5-mini", "GPT-5.5 mini")]);
        assert_eq!(super::listed_codex("pick-box"), Some(vec![("gpt-5.5".into(), "GPT-5.5".into()), ("gpt-5.5-mini".into(), "GPT-5.5 mini".into())]));
        super::codex_stand_in("pick-empty-box", &[]);
        assert_eq!(super::listed_codex("pick-empty-box"), Some(vec![]), "a list with nothing in it is a list");
        assert_eq!(super::listed_codex("pick-no-codex-box"), None, "Codex there couldn't be asked");
    }
}
