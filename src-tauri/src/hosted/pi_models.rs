//! Pi's models (#1680): what `pi --list-models` lists on the machine a Pi starts on (the providers Pi is signed in to
//! there, and your own from Pi's models.json, a proxy included: #1709), for + New's Model row and for the model a Pi
//! starts on. A Pi Cue starts without a model you picked runs on Pi's own default from its settings (#1709) when Pi
//! lists it and it isn't a Claude model (a Mac that once used one keeps it there: #1680); else on the newest ChatGPT
//! model Pi lists (#1701); else on the first other one it lists. With none of those, the start is refused, saying
//! how to set Pi up, rather than left to Pi.

use serde::Serialize;

/// Pi's provider for a ChatGPT plan's models.
pub const CHATGPT: &str = "openai-codex";

/// One of Pi's models: `provider/id` as `--model` takes it, the id to show, what it is, and whether it's the default
/// in Pi's settings.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PiModel {
    pub value: String,
    pub label: String,
    pub desc: String,
    pub default: bool,
}

/// Between `pi --list-models`'s table and Pi's settings in what `read` gets.
const SETTINGS_MARK: &str = "<<cue: pi settings>>";

/// The default model in Pi's settings (`defaultProvider` / `defaultModel`) as `provider/id`, from what follows
/// `SETTINGS_MARK` in `out`.
fn own_default(out: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(out.split_once(SETTINGS_MARK)?.1.trim()).ok()?;
    let (p, m) = (v.get("defaultProvider")?.as_str()?.trim(), v.get("defaultModel")?.as_str()?.trim());
    (!p.is_empty() && !m.is_empty()).then(|| format!("{p}/{m}"))
}

/// `pi --list-models`'s table as models: the rows under its `provider  model …` header, the one Pi's settings name
/// marked `default`. None when there's no header (Pi isn't there, or it failed): an empty Vec is a Pi signed in to
/// nothing.
pub fn parse(out: &str) -> Option<Vec<PiModel>> {
    let own = own_default(out);
    let table = out.split(SETTINGS_MARK).next().unwrap_or(out);
    let mut lines = table.lines().skip_while(|l| {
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
            let value = format!("{provider}/{id}");
            let default = own.as_deref() == Some(value.as_str());
            Some(PiModel { value, label: id.to_string(), desc, default })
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

/// The model a Pi starts on when you picked none (#1709): Pi's own default (its settings) when Pi lists it and it
/// isn't a Claude model; else the newest ChatGPT one (`newest_chatgpt`); else the first other one Pi lists. None:
/// Pi lists nothing but Claude models, or nothing at all.
pub fn start_pick(list: &[PiModel]) -> Option<String> {
    let usable = |m: &&PiModel| !is_claude(&m.value);
    list.iter().filter(usable).find(|m| m.default).map(|m| m.value.clone()).or_else(|| newest_chatgpt(list)).or_else(|| list.iter().find(usable).map(|m| m.value.clone()))
}

/// The newest ChatGPT model Pi lists (#1701), by the version in its id (`gpt-6.3-astra` over `gpt-6.2-sol` over
/// `gpt-5.6-luna`), a mini or nano one only when nothing larger shares its version, and the later one in Pi's list on
/// a tie. Pi's list isn't in age order, and no fixed name lasts: Pi 1.10.0 dropped the one Cue looked for.
pub fn newest_chatgpt(list: &[PiModel]) -> Option<String> {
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

/// Why a Pi with no model picked isn't started on `machine`: Pi lists no model there but Claude ones, and what to do.
pub fn no_model(machine: &str) -> String {
    let at = place(machine);
    format!("Pi on {at} has no model Cue starts it on: it lists none, or only Claude ones. Run pi in a terminal on {at}, type /login and pick a provider, or add your own (a proxy too) in Pi's models.json, then start again. Or pick one of Pi's models in + New's Model row")
}

/// What `pi --list-models` says on `machine` ("" this Mac), in the environment a Pi starts in there.
#[cfg(not(test))]
fn read(machine: &str) -> Result<String, String> {
    if machine.is_empty() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
        let out = std::process::Command::new(shell)
            .args(["-lic", &format!("PATH=\"$PATH:$CUE_AGENT_PATH\" pi --list-models 2>&1; {SETTINGS}")])
            .env("CUE_AGENT_PATH", crate::focus::AGENT_PATH)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| e.to_string())?;
        return Ok(String::from_utf8_lossy(&out.stdout).to_string());
    }
    let m = crate::machines::get(machine).ok_or_else(|| format!("{machine} isn't one of your machines any more"))?;
    crate::machines::run(&m.host, &format!(r#"[ -r "$HOME/.cue/env.sh" ] && . "$HOME/.cue/env.sh"; pi --list-models 2>&1; {SETTINGS}; true"#))
}

/// After the table: Pi's settings, where its own default model is (`own_default`).
#[cfg(not(test))]
const SETTINGS: &str = r#"echo '<<cue: pi settings>>'; cat "${PI_CODING_AGENT_DIR:-$HOME/.pi/agent}/settings.json" 2>/dev/null"#;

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

/// Lists read while Cue runs, by machine: + New asks again on Reload (`fresh`), a start when it finds no model.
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

/// The model a Pi you picked none for starts on, on `machine` (`start_pick`), asked again before it's refused (you
/// may have signed in since the list was read). Err: no model to start on there (`no_model`).
pub fn start_model(machine: &str) -> Result<String, String> {
    if let Some(m) = listed(machine, false).ok().as_deref().and_then(start_pick) {
        return Ok(m);
    }
    start_pick(&listed(machine, true)?).ok_or_else(|| no_model(machine))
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
    fn with_no_default_in_pis_settings_pi_runs_on_the_newest_chatgpt_else_the_first_it_lists() {
        let l = parse(STAND_IN).unwrap();
        assert!(l.iter().all(|m| !m.default), "no settings read");
        assert_eq!(start_pick(&l).as_deref(), Some("openai-codex/gpt-5.5"));
        assert_eq!(start_pick(&l[..1]).as_deref(), Some("openai-codex/gpt-5.4"), "the only ChatGPT one");
        assert_eq!(start_pick(&l[2..]).as_deref(), Some("deepseek/deepseek-flash"), "no ChatGPT sign-in: the first other one");
        let claude_only = parse("provider  model  context\nanthropic  claude-opus-5-5  1M\n").unwrap();
        assert_eq!((start_pick(&claude_only), start_pick(&[])), (None, None));
        let why = no_model("");
        assert!(why.starts_with("Pi on this Mac has no model Cue starts it on") && why.contains("type /login and pick a provider") && why.contains("models.json"), "{why}");
    }

    #[test]
    fn pis_own_default_from_its_settings_comes_first_unless_its_a_claude_model_or_not_listed() {
        let with = |settings: &str| parse(&format!("{STAND_IN}{SETTINGS_MARK}\n{settings}\n")).unwrap();
        let l = with(r#"{"theme":"dark","defaultProvider":"deepseek","defaultModel":"deepseek-flash"}"#);
        assert_eq!(l.iter().filter(|m| m.default).map(|m| m.value.as_str()).collect::<Vec<_>>(), ["deepseek/deepseek-flash"]);
        assert_eq!(l.len(), 3, "the settings aren't models");
        assert_eq!(start_pick(&l).as_deref(), Some("deepseek/deepseek-flash"));
        assert_eq!(start_pick(&with(r#"{"defaultProvider":"anthropic","defaultModel":"claude-opus-4-8"}"#)).as_deref(), Some("openai-codex/gpt-5.5"), "a Claude default, not listed: ChatGPT's");
        assert_eq!(start_pick(&with(r#"{"defaultProvider":"gone","defaultModel":"x"}"#)).as_deref(), Some("openai-codex/gpt-5.5"), "one Pi doesn't list");
        assert_eq!(start_pick(&with("not json")).as_deref(), Some("openai-codex/gpt-5.5"));
        let claude = parse(&format!("provider  model  context\nanthropic  claude-opus-5-5  1M\ndeepseek  deepseek-flash  1M\n{SETTINGS_MARK}\n{{\"defaultProvider\":\"anthropic\",\"defaultModel\":\"claude-opus-5-5\"}}")).unwrap();
        assert_eq!(start_pick(&claude).as_deref(), Some("deepseek/deepseek-flash"), "Pi's default a Claude model it lists: never started on");
    }

    #[test]
    fn a_proxy_of_your_own_in_pis_models_json_is_listed_and_started_on() {
        let out = format!("provider  model  context  max-out  thinking  images\nmy-proxy  qwen3-coder  256K  32K  yes  no\nmy-proxy  kimi-k3  1M  64K  yes  no\n{SETTINGS_MARK}\n{{\"defaultProvider\":\"my-proxy\",\"defaultModel\":\"kimi-k3\"}}");
        let l = parse(&out).unwrap();
        assert_eq!((l[0].value.as_str(), l[0].desc.as_str()), ("my-proxy/qwen3-coder", "my-proxy · 256K context"));
        assert_eq!(start_pick(&l).as_deref(), Some("my-proxy/kimi-k3"), "its default");
        assert_eq!(start_pick(&parse(out.split(SETTINGS_MARK).next().unwrap()).unwrap()).as_deref(), Some("my-proxy/qwen3-coder"), "no default: the first");
    }

    #[test]
    fn with_no_model_picked_pi_runs_on_the_newest_chatgpt_model_it_lists_in_any_order() {
        // Pi 1.10.0's list (#1701): no gpt-5.5 any more, oldest first; shuffled, with a mini and a model of no version.
        let rows = ["gpt-5.6-luna", "gpt-6.3-astra", "gpt-5.6-sol", "gpt-6.1-sol", "gpt-6.2-astra", "gpt-6.3-mini", "codex-auto", "gpt-6.2-sol", "gpt-6-luna", "gpt-10-preview"];
        let table = |ids: &[&str]| {
            let body: String = ids.iter().map(|r| format!("openai-codex  {r}  272K  128K  yes  yes\n")).collect();
            parse(&format!("provider  model  context  max-out  thinking  images\ndeepseek  deepseek-v4-pro  1M  384K  yes  no\n{body}")).unwrap()
        };
        assert_eq!(newest_chatgpt(&table(&rows)).as_deref(), Some("openai-codex/gpt-10-preview"), "6 < 10 as numbers, not as text");
        assert_eq!(newest_chatgpt(&table(&rows[..9])).as_deref(), Some("openai-codex/gpt-6.3-astra"), "the newest version, full size over mini");
        assert_eq!(newest_chatgpt(&table(&["gpt-6.3-mini", "gpt-6.2-sol"])).as_deref(), Some("openai-codex/gpt-6.3-mini"), "a newer mini over an older full one");
        assert_eq!(newest_chatgpt(&table(&["gpt-6.2-astra", "gpt-6.2-sol"])).as_deref(), Some("openai-codex/gpt-6.2-sol"), "a tie: the later listed");
        assert_eq!(newest_chatgpt(&table(&["codex-auto"])).as_deref(), Some("openai-codex/codex-auto"), "no version anywhere: still ChatGPT");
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
