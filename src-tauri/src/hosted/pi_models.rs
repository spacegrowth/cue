//! Pi's models (#1680): what `pi --list-models` lists on the machine a Pi starts on (only the providers Pi is signed in
//! to there), for + New's Model row and for the model a Pi starts on. Pi's own default can be a Claude model (its
//! settings say so on a Mac that once used one), so a Pi Cue starts without a model you picked runs on ChatGPT: the
//! newest ChatGPT model Pi lists there (#1701). With no ChatGPT sign-in there, the start is refused, saying
//! how to sign in, rather than left to Pi's default.

use serde::Serialize;

/// Pi's provider for a ChatGPT plan's models.
pub const CHATGPT: &str = "openai-codex";

/// One of Pi's models: `provider/id` as `--model` takes it, the id to show, and what it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PiModel {
    pub value: String,
    pub label: String,
    pub desc: String,
}

/// `pi --list-models`'s table as models: the rows under its `provider  model …` header. None when there's no header
/// (Pi isn't there, or it failed): an empty Vec is a Pi signed in to nothing.
pub fn parse(out: &str) -> Option<Vec<PiModel>> {
    let mut lines = out.lines().skip_while(|l| {
        let w: Vec<&str> = l.split_whitespace().take(2).collect();
        w != ["provider", "model"]
    });
    lines.next()?;
    let models = lines
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (provider, id) = (w.next()?, w.next()?);
            let context = w.next().unwrap_or("");
            let who = if provider == CHATGPT { "ChatGPT".to_string() } else { provider.to_string() };
            let desc = if context.is_empty() { who } else { format!("{who} · {context} context") };
            Some(PiModel { value: format!("{provider}/{id}"), label: id.to_string(), desc })
        })
        .collect();
    Some(models)
}

/// Whether model `name` (as Pi takes it: `provider/id`, or an id or alias alone) is one of Claude's.
pub fn is_claude(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    let (provider, id) = n.split_once('/').unwrap_or(("", &n));
    let bare = id.split(['[', ':']).next().unwrap_or(id);
    provider == "anthropic" || bare.contains("claude") || ["opus", "sonnet", "haiku", "fable"].iter().any(|a| bare == *a || bare.starts_with(&format!("{a}-")))
}

/// Whether Pi's `args` (+ New's flags, the Desk's `--model`) already say what it runs on.
pub fn picked(args: &[String]) -> bool {
    args.iter().any(|a| matches!(a.as_str(), "--model" | "-m" | "--provider" | "--models") || a.starts_with("--model=") || a.starts_with("--provider="))
}

/// The ChatGPT model a Pi starts on when you picked none: the newest Pi lists (#1701), by the version in its id
/// (`gpt-6.3-astra` over `gpt-6.2-sol` over `gpt-5.6-luna`), a mini or nano one only when nothing larger shares its
/// version, and the later one in Pi's list on a tie. Pi's list isn't in age order, and no fixed name lasts: Pi 1.10.0
/// dropped the one Cue looked for.
pub fn chatgpt_pick(list: &[PiModel]) -> Option<String> {
    list.iter().filter(|m| m.value.starts_with(&format!("{CHATGPT}/"))).max_by_key(|m| newness(&m.label)).map(|m| m.value.clone())
}

/// How new a ChatGPT model is from its id: its version (`gpt-6.3-astra` → [6, 3]; none → []), then whether it's full size.
fn newness(id: &str) -> (Vec<u32>, bool) {
    let id = id.to_ascii_lowercase();
    let version = id.strip_prefix("gpt-").and_then(|r| r.split('-').next()).map(|v| v.split('.').map_while(|n| n.parse().ok()).collect()).unwrap_or_default();
    (version, !["mini", "nano"].iter().any(|s| id.contains(s)))
}

/// Where a Pi runs, as a person says it: "this Mac", or the machine's name.
fn place(machine: &str) -> String {
    if machine.is_empty() { "this Mac".into() } else { crate::machines::display_name(machine) }
}

/// Why a Pi with no model picked isn't started on `machine`: no ChatGPT sign-in there, and what to do.
pub fn not_signed_in(machine: &str) -> String {
    let at = place(machine);
    format!("Pi isn't signed in to ChatGPT on {at}, so Cue didn't start it on Pi's own default (which can be a Claude model). To sign in, run pi in a terminal on {at}, type /login and pick ChatGPT, then start again. Or pick one of Pi's models in + New's Model row")
}

/// What `pi --list-models` says on `machine` ("" this Mac), in the environment a Pi starts in there.
#[cfg(not(test))]
fn read(machine: &str) -> Result<String, String> {
    if machine.is_empty() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let out = std::process::Command::new(shell)
            .args(["-lic", "PATH=\"$PATH:$CUE_AGENT_PATH\" pi --list-models 2>&1"])
            .env("CUE_AGENT_PATH", crate::focus::AGENT_PATH)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        return Ok(String::from_utf8_lossy(&out.stdout).to_string());
    }
    let m = crate::machines::get(machine).ok_or_else(|| format!("{machine} isn't one of your machines any more"))?;
    crate::machines::run(&m.host, r#"[ -r "$HOME/.cue/env.sh" ] && . "$HOME/.cue/env.sh"; pi --list-models 2>&1; true"#)
}

/// Tests never run Pi: what the stand-in Pi lists (`StandIn`), a ChatGPT sign-in and another provider unless one
/// says otherwise.
#[cfg(test)]
fn read(_machine: &str) -> Result<String, String> {
    Ok(crate::locking::lock(stand_in(), "pi models stand-in").clone().unwrap_or_else(|| STAND_IN.to_string()))
}

#[cfg(test)]
pub(crate) const STAND_IN: &str = "provider      model          context  max-out  thinking  images\nopenai-codex  gpt-5.4        272K     128K     yes       yes\nopenai-codex  gpt-5.5        272K     128K     yes       yes\ndeepseek      deepseek-flash 1M       384K     yes       yes\n";

#[cfg(test)]
fn stand_in() -> &'static std::sync::Mutex<Option<String>> {
    static S: std::sync::OnceLock<std::sync::Mutex<Option<String>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// The stand-in Pi lists `said` while this lives (a test's), STAND_IN again after.
#[cfg(test)]
pub(crate) struct StandIn;
#[cfg(test)]
impl StandIn {
    pub(crate) fn lists(said: &str) -> Self {
        *crate::locking::lock(stand_in(), "pi models stand-in") = Some(said.to_string());
        StandIn
    }
}
#[cfg(test)]
impl Drop for StandIn {
    fn drop(&mut self) {
        *crate::locking::lock(stand_in(), "pi models stand-in") = None;
    }
}

/// Lists read while Cue runs, by machine: + New asks again on Reload (`fresh`), a start when it finds no ChatGPT.
fn kept() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<PiModel>>> {
    static K: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Vec<PiModel>>>> = std::sync::OnceLock::new();
    K.get_or_init(Default::default)
}

/// Pi's models on `machine` ("" this Mac): as read before unless `fresh`. Err: Pi isn't there, or said something else.
pub fn listed(machine: &str, fresh: bool) -> Result<Vec<PiModel>, String> {
    if !fresh && !cfg!(test) {
        if let Some(l) = crate::locking::lock(kept(), "pi models kept").get(machine) {
            return Ok(l.clone());
        }
    }
    let said = read(machine)?;
    let Some(l) = parse(&said) else {
        let first = said.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("it said nothing");
        return Err(format!("couldn't read Pi's models on {}: {first}", place(machine)));
    };
    crate::locking::lock(kept(), "pi models kept").insert(machine.to_string(), l.clone());
    Ok(l)
}

/// The model a Pi you picked none for starts on, on `machine`: a ChatGPT one (`chatgpt_pick`), asked again before it's
/// refused (you may have signed in since the list was read). Err: no ChatGPT sign-in there (`not_signed_in`).
pub fn start_model(machine: &str) -> Result<String, String> {
    if let Some(m) = listed(machine, false).ok().as_deref().and_then(chatgpt_pick) {
        return Ok(m);
    }
    chatgpt_pick(&listed(machine, true)?).ok_or_else(|| not_signed_in(machine))
}

/// The model Pi's conversation at `path` last ran on (`provider/id`, from its last `model_change`), if it says.
pub fn from_log(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    text.lines().rev().filter(|l| l.contains("\"model_change\"")).find_map(|l| {
        let e: serde_json::Value = serde_json::from_str(l).ok()?;
        let (p, m) = (e.get("provider")?.as_str()?, e.get("modelId")?.as_str()?);
        Some(format!("{p}/{m}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pis_table_becomes_its_models_and_a_pi_signed_in_to_nothing_lists_none() {
        let l = parse(&format!("some shell greeting\n{STAND_IN}")).unwrap();
        assert_eq!(l.iter().map(|m| m.value.as_str()).collect::<Vec<_>>(), ["openai-codex/gpt-5.4", "openai-codex/gpt-5.5", "deepseek/deepseek-flash"]);
        assert_eq!((l[1].label.as_str(), l[1].desc.as_str()), ("gpt-5.5", "ChatGPT · 272K context"));
        assert_eq!(parse("provider  model  context  max-out  thinking  images\n"), Some(vec![]));
        assert_eq!(parse("zsh: command not found: pi\n"), None);
    }

    #[test]
    fn with_no_model_picked_pi_runs_on_chatgpt_its_own_pick_first() {
        let l = parse(STAND_IN).unwrap();
        assert_eq!(chatgpt_pick(&l).as_deref(), Some("openai-codex/gpt-5.5"));
        assert_eq!(chatgpt_pick(&l[..1]).as_deref(), Some("openai-codex/gpt-5.4"), "the only ChatGPT one");
        assert_eq!(chatgpt_pick(&l[2..]), None, "no ChatGPT sign-in");
        let why = not_signed_in("");
        assert!(why.starts_with("Pi isn't signed in to ChatGPT on this Mac") && why.contains("type /login and pick ChatGPT"), "{why}");
    }

    #[test]
    fn with_no_model_picked_pi_runs_on_the_newest_chatgpt_model_it_lists_in_any_order() {
        // Pi 1.10.0's list (#1701): no gpt-5.5 any more, oldest first; shuffled, with a mini and a model of no version.
        let rows = ["gpt-5.6-luna", "gpt-6.3-astra", "gpt-5.6-sol", "gpt-6.1-sol", "gpt-6.2-astra", "gpt-6.3-mini", "codex-auto", "gpt-6.2-sol", "gpt-6-luna", "gpt-10-preview"];
        let table = |ids: &[&str]| {
            let body: String = ids.iter().map(|r| format!("openai-codex  {r}  272K  128K  yes  yes\n")).collect();
            parse(&format!("provider  model  context  max-out  thinking  images\ndeepseek  deepseek-v4-pro  1M  384K  yes  no\n{body}")).unwrap()
        };
        assert_eq!(chatgpt_pick(&table(&rows)).as_deref(), Some("openai-codex/gpt-10-preview"), "6 < 10 as numbers, not as text");
        assert_eq!(chatgpt_pick(&table(&rows[..9])).as_deref(), Some("openai-codex/gpt-6.3-astra"), "the newest version, full size over mini");
        assert_eq!(chatgpt_pick(&table(&["gpt-6.3-mini", "gpt-6.2-sol"])).as_deref(), Some("openai-codex/gpt-6.3-mini"), "a newer mini over an older full one");
        assert_eq!(chatgpt_pick(&table(&["gpt-6.2-astra", "gpt-6.2-sol"])).as_deref(), Some("openai-codex/gpt-6.2-sol"), "a tie: the later listed");
        assert_eq!(chatgpt_pick(&table(&["codex-auto"])).as_deref(), Some("openai-codex/codex-auto"), "no version anywhere: still ChatGPT");
    }

    #[test]
    fn claude_models_are_known_by_provider_name_or_alias() {
        for c in ["anthropic/claude-opus-5-5", "claude-sonnet-5-5", "openrouter/anthropic/claude-haiku", "opus", "Sonnet", "fable[1m]", "opus:high"] {
            assert!(is_claude(c), "{c}");
        }
        for o in ["openai-codex/gpt-5.5", "deepseek/deepseek-flash", "gpt-5.5", "opusx"] {
            assert!(!is_claude(o), "{o}");
        }
    }

    #[test]
    fn a_model_already_on_the_line_is_a_pick() {
        let w = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert!(picked(&w("--model openai-codex/gpt-5.5")) && picked(&w("--provider deepseek")) && picked(&w("--model=x")));
        assert!(!picked(&w("--thinking high")));
    }

    #[test]
    fn a_conversation_says_the_model_it_last_ran_on() {
        let dir = std::env::temp_dir().join(format!("cue-pi-models-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("s.jsonl");
        std::fs::write(&p, "{\"type\":\"session\"}\n{\"type\":\"model_change\",\"provider\":\"openai-codex\",\"modelId\":\"gpt-5.4\"}\n{\"type\":\"model_change\",\"provider\":\"openai-codex\",\"modelId\":\"gpt-5.5\"}\n{\"type\":\"message\"}\n").unwrap();
        assert_eq!(from_log(&p.to_string_lossy()).as_deref(), Some("openai-codex/gpt-5.5"));
        assert_eq!(from_log("/nowhere/at/all.jsonl"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
