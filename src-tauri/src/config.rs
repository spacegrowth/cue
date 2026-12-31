//! config.json in Cue's data folder: every setting Cue has, shared with the Pi extension (which reads `pi.gate`).
//! Missing keys mean defaults; writes merge, so a setting never clobbers the others. Settings are read from
//! memory (cache.rs), kept current by saves and by `watch`.

use serde_json::{json, Value};
use std::sync::Arc;

mod cache;
#[cfg(target_os = "macos")]
pub mod login;
/// Elsewhere (the Linux test run) there is no login item: off, and switching it on says so.
#[cfg(not(target_os = "macos"))]
pub mod login {
    pub fn enabled() -> bool {
        false
    }
    pub fn set(_on: bool) -> Result<(), String> {
        Err("opening at login needs macOS".into())
    }
    pub fn first_run() {}
}
pub mod mac;
mod save;

pub use save::{forget, update_with, update_yours};

pub const HISTORY_DEFAULT: u64 = 300;

/// Your own Color (project.hue): { h: 0–360, k: 0–1 }, the hue and strength the window's colors are made from.
fn own_hue(v: &Value) -> bool {
    let n = |k: &str, max: f64| v[k].as_f64().is_some_and(|x| (0.0..=max).contains(&x));
    v.is_object() && n("h", 360.0) && n("k", 1.0)
}

fn path() -> std::path::PathBuf {
    crate::server::cue_dir().join("config.json")
}

/// Every setting, from memory: never a disk read, so it may be called anywhere, the hub's store held or not.
/// No settings (`{}`) until `refresh` has read the file.
pub fn load() -> Arc<Value> {
    cache::current(&path())
}

/// Read config.json again if it changed on disk (a hand edit); true when the settings changed. Called before
/// anything reads a setting (at launch, at the start of the hook process), then by `watch`.
pub fn refresh() -> bool {
    cache::refresh(&path())
}

/// How often config.json is looked at for a hand edit, and macOS asked what Settings shows (mac.rs).
const FILE_EVERY: std::time::Duration = std::time::Duration::from_secs(2);
const MAC_EVERY: std::time::Duration = std::time::Duration::from_secs(60);

static ON_CHANGE: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

/// Keep the settings and what macOS says current, on a thread of its own: config.json looked at every couple of
/// seconds, macOS asked now and every minute. `on_change` runs when either changed (the window redraws).
pub fn watch(on_change: impl Fn() + Send + Sync + 'static) {
    let _ = ON_CHANGE.set(Box::new(on_change));
    std::thread::spawn(|| {
        let mut asked: Option<std::time::Instant> = None;
        loop {
            if refresh() {
                changed();
            }
            if asked.is_none_or(|at| at.elapsed() >= MAC_EVERY) {
                mac::refresh_soon();
                asked = Some(std::time::Instant::now());
            }
            std::thread::sleep(FILE_EVERY);
        }
    });
}

/// The settings or what macOS says changed: tell `watch`'s caller.
fn changed() {
    if let Some(f) = ON_CHANGE.get() {
        f();
    }
}

/// Every setting with its default filled in — what the Settings screen shows.
pub fn effective() -> Value {
    let c = load();
    let mut all = from_config(&c);
    let mac = mac::facts();
    // Login Items as macOS last said (System Settings → Login Items), asked off-thread (mac.rs).
    all["login"] = json!({ "open": mac.login });
    // + New session runs it in Cue (tmux underneath; off: a terminal tab). Offered only when tmux is installed.
    all["sessions"] = json!({ "tmux_installed": mac.tmux, "terminal": mac.terminal });
    crate::voice::print::facts(&mut all["voice"]);   // Only my voice (#1923): `enrolled`, your voice print is there; `voice_checked` (#2059)
    all
}

/// The settings config.json alone says, with their defaults: `effective` but for what macOS says.
fn from_config(c: &Value) -> Value {
    let b = |p: &str, d: bool| c.pointer(p).and_then(Value::as_bool).unwrap_or(d);
    let (ins, snooze) = (b("/insights/on", false), c.pointer("/insights/snooze").and_then(Value::as_u64).unwrap_or(0));
    let now_ms = crate::clock::now_ms();
    // (flag() falls back to true, so defaults that are off must be listed here.)
    json!({
        "history": { "keep": history_keep() },
        "notify": { "finished": b("/notify/finished", true), "decisions": b("/notify/decisions", true), "cold": b("/notify/cold", true), "sound": crate::notify::sounds::choice(), "needs_sound": b("/notify/needs_sound", false) },
        "agents": { "show_driven": b("/agents/show_driven", false) },
        // Settings → Mini window (mini/mod.rs): "off" or "notch".
        "mini": { "mode": mini_mode_of(c) },
        // The voice Cue reads out in ("" the Mac's own, else a natural one, "af_heart"); `hands_free` (#1890): the headset and the Read only speaker over each chat's box, on till turned off (a saved choice kept; nothing listens or reads until one is pressed); `send_phrase`: the last words that send; `smart_turn` (#1921): it also sends when you've finished talking, on till turned off; `only_me` (#1923): it writes down only your voice once it's learned (`enrolled`, read only, `effective`), on till turned off.
        "voice": { "pick": c.pointer("/voice/pick").and_then(Value::as_str).unwrap_or(""), "hands_free": b("/voice/hands_free", true), "smart_turn": b("/voice/smart_turn", true), "only_me": b("/voice/only_me", true), "send_phrase": crate::voice::send_phrase(c.pointer("/voice/send_phrase").and_then(Value::as_str).unwrap_or("")) },
        // Insights (ui/insights.js): one switch for all of them, off until you turn it on. `snooze`: hidden until
        // then (ms), from a note's "Hide for a day / a week", which also holds off the hand-off before the cache
        // runs out. The queue note's "Got it" turns that one off alone.
        "insights": { "on": ins, "handoff": ins, "cache": ins, "queue": ins && b("/insights/queue", true), "ahead": ins && snooze <= now_ms, "snooze": snooze, "skills": c.pointer("/insights/skills").cloned().unwrap_or_else(|| json!({})) },
        // Tips (ui/tips.js): a key or command now and then on the line under the chat; on until turned off.
        "tips": { "on": b("/tips/on", true) },
        // Sessions Cue runs (hub/hosted.rs): every session is hosted; `on` stays for the window until it stops asking.
        "hosted": { "on": true, "rest_min": rest_minutes_in(c), "close_cold": close_cold_in(c) },
        // Updates (ipc/updates.rs): from the beta channel when `beta` is on; off until you turn it on.
        "updates": { "beta": beta_updates_in(c) },
        // The first-launch "Connect your agents" screen, closed with Done.
        "setup": { "done": b("/setup/done", false) },
        "usage": { "file": usage_file(), "claude": b("/usage/claude", true), "codex": b("/usage/codex", true) },
        "pi": { "gate": c.pointer("/pi/gate").and_then(Value::as_str).unwrap_or("dangerous") },
        "appearance": { "mode": c.pointer("/appearance/mode").and_then(Value::as_str).unwrap_or("system"), "zoom": zoom() },
        "context": { "keep": context_keep() },
        "turn": { "mode": turn_mode() },
        "quick": { "phrases": quick_phrases() },
        // `bullets`: the steps drawn as bullets with a clock (#931), off until you turn it on in Settings → Chat.
        "steps": { "mode": c.pointer("/steps/mode").and_then(Value::as_str).unwrap_or("line"), "bullets": b("/steps/bullets", false) },
        // `first`: the Mac account's first name (owner.rs), as the sessions are told to call you: the window reads "waiting
        // for <first>'s release" as waiting on you (ui/desk/item_state.js, #1147).
        "owner": { "names": c.pointer("/owner/names").cloned().filter(Value::is_array).unwrap_or_else(|| json!([])), "first": crate::owner::first_name() },
        // A project's dot color, by folder name: the swatch you picked (0–7); unlisted folders hash to one.
        "project": { "all": c.pointer("/project/all").and_then(Value::as_u64).filter(|n| *n < 10), "hue": c.pointer("/project/hue").cloned().filter(own_hue), "pins": c.pointer("/project/pins").cloned().filter(Value::is_array).unwrap_or_else(|| json!([])), "names": c.pointer("/project/names").cloned().filter(Value::is_object).unwrap_or_else(|| json!({})), "moves": c.pointer("/project/moves").cloned().filter(Value::is_object).unwrap_or_else(|| json!({})), "folders": c.pointer("/project/folders").cloned().filter(Value::is_object).unwrap_or_else(|| json!({})), "made": c.pointer("/project/made").cloned().filter(Value::is_array).unwrap_or_else(|| json!([])), "oneway": crate::desk::one_way::view(c), "never": c.pointer("/project/never").cloned().filter(Value::is_object).unwrap_or_else(|| json!({})) },
    })
}

/// Projects pinned beside All projects in the header, up to this many.
pub const PINS_MAX: usize = 3;
/// Quick phrases: chips above a session's text box (in the window) that send
/// their text, after anything typed in the box. Yours, from Settings, up to `QUICK_MAX`.
pub const QUICK_MAX: usize = 4;
/// The projects pinned beside All projects: names, each once, at most `PINS_MAX`.
fn pins(value: &Value) -> Result<Value, String> {
    let mut pins: Vec<&str> = Vec::new();
    for p in value.as_array().ok_or("pins must be a list")?.iter().filter_map(Value::as_str).filter(|p| !p.is_empty()) {
        if !pins.contains(&p) {
            pins.push(p);
        }
    }
    if pins.len() > PINS_MAX {
        return Err(format!("at most {PINS_MAX} pinned projects"));
    }
    Ok(json!(pins))
}
/// Projects you made in the projects list (+ New project…), kept while empty: names, trimmed, each once.
pub const MADE_MAX: usize = 50;
fn made(value: &Value) -> Result<Value, String> {
    let mut made: Vec<&str> = Vec::new();
    for p in value.as_array().ok_or("made must be a list")?.iter().filter_map(Value::as_str).map(str::trim).filter(|p| !p.is_empty()) {
        if p.chars().count() > 40 {
            return Err("a project's name is 40 characters at most".into());
        }
        if !made.contains(&p) {
            made.push(p);
        }
    }
    if made.len() > MADE_MAX {
        return Err(format!("at most {MADE_MAX} projects made here"));
    }
    Ok(json!(made))
}
/// The names you gave projects in Cue (project: name), shown in place of the folder's or repository's own.
/// Each one trimmed, its spaces single, at most `NAME_MAX` characters; an empty one is dropped (the folder's
/// name again).
const NAME_MAX: usize = 40;
fn names(value: &Value) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for (p, n) in value.as_object().ok_or("names must be project: name")? {
        let n = n.as_str().ok_or("a name must be text")?.split_whitespace().collect::<Vec<_>>().join(" ");
        if !n.is_empty() && n != *p {
            out.insert(p.clone(), json!(n.chars().take(NAME_MAX).collect::<String>()));
        }
    }
    Ok(Value::Object(out))
}
/// Settings → Mini window as saved in `c`: "notch" or "off". The right edge ("rail", taken out in #1755) is the
/// notch now, so anyone who had it keeps a mini window.
pub fn mini_mode_of(c: &Value) -> &'static str {
    match c.pointer("/mini/mode").and_then(Value::as_str) {
        Some("notch" | "rail") => "notch",
        _ => "off",
    }
}
pub fn quick_phrases() -> Vec<String> {
    match load().pointer("/quick/phrases").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(Value::as_str).map(String::from).collect(),
        None => ["Commit", "Go ahead", "Think hard"].map(String::from).to_vec(),
    }
}

/// Where your own usage meters are read from (Settings → Usage file).
pub const USAGE_FILE_DEFAULT: &str = "~/.cue/usage.csv";
pub fn usage_file() -> String {
    load().pointer("/usage/file").and_then(Value::as_str).filter(|p| !p.trim().is_empty()).unwrap_or(USAGE_FILE_DEFAULT).to_string()
}

/// A switch in config.json, with its default: memory only (no ask of macOS).
pub fn flag(pointer: &str) -> bool {
    from_config(&load()).pointer(pointer).and_then(Value::as_bool).unwrap_or(true)
}

/// Whether Claude Code itself compacts a session of `tokens` context left idle, just before its hour's cache
/// runs out (idle compaction, since 2.1.299: on unless its settings say `"idleCompaction": false`, from
/// CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS, 200k by default and never under 100k). Such a session needs no hand-off
/// note from Cue ahead of its cache: its next message sends Claude Code's summary.
/// SHORTCUT: doesn't check Claude Code's version (2.1.290 and up); an older one gets no note ahead on big
/// sessions. Upgrade path: read the version its logs name, or `claude --version` once a day.
pub fn idle_compacts(tokens: u64) -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    let settings = std::fs::read_to_string(format!("{home}/.claude/settings.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    idle_compacts_in(settings.as_ref(), std::env::var("CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS").ok().as_deref(), tokens)
}
/// idle_compacts, given Claude Code's settings and its CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS.
fn idle_compacts_in(settings: Option<&Value>, min_env: Option<&str>, tokens: u64) -> bool {
    if settings.and_then(|v| v.pointer("/idleCompaction")).and_then(Value::as_bool) == Some(false) {
        return false;
    }
    let min = min_env.and_then(|v| v.parse::<u64>().ok()).map_or(200_000, |n| n.max(100_000));
    tokens >= min
}

/// What a finished card shows when a Stop hook made the agent continue: "answer" | "last".
pub fn turn_mode() -> String {
    load().pointer("/turn/mode").and_then(Value::as_str).filter(|m| *m == "last").unwrap_or("answer").to_string()
}

/// Settings → Chat → A message to a busy session (#1868): "turn" keeps it in Cue till its turn ends; else its next step.
pub fn busy_keeps_till_turn_end() -> bool {
    load().pointer("/send/busy").and_then(Value::as_str) == Some("turn")
}

/// Settings → Get beta builds: updates from the beta channel (ipc/updates.rs).
pub fn beta_updates() -> bool {
    beta_updates_in(&load())
}
/// `beta_updates`, from these settings: on only when set to true.
pub(crate) fn beta_updates_in(c: &Value) -> bool {
    c.pointer("/updates/beta").and_then(Value::as_bool).unwrap_or(false)
}

/// Text size: the window's zoom, one of these steps (⌘+ / ⌘− / ⌘0, or Settings → Text size).
pub const ZOOM_STEPS: [f64; 4] = [0.9, 1.0, 1.15, 1.3];

/// The text size you picked (1.0 until you pick one; anything not a step reads as 1.0).
pub fn zoom() -> f64 {
    load().pointer("/appearance/zoom").and_then(Value::as_f64).and_then(zoom_step).unwrap_or(1.0)
}
fn zoom_step(z: f64) -> Option<f64> {
    ZOOM_STEPS.into_iter().find(|s| (s - z).abs() < 0.001)
}

/// How many earlier exchanges each session keeps for context (Settings → Context; default 5).
/// How many minutes a session Cue runs sits idle before its agent's process is ended (hub/rest.rs; its next message
/// starts it again on its conversation): 30 unless Settings → Agents says, 0 never.
pub fn rest_minutes() -> u64 {
    rest_minutes_in(&load())
}
fn rest_minutes_in(c: &Value) -> u64 {
    c.pointer("/hosted/rest_min").and_then(Value::as_u64).unwrap_or(30).min(24 * 60)
}

/// Whether Cue closes cold sessions nobody needs by itself (hub/close_cold.rs, #1604): None until you answer the
/// first-run question (nothing closes till then), then your answer, also in Settings → Agents.
pub fn close_cold() -> Option<bool> {
    close_cold_in(&load())
}
fn close_cold_in(c: &Value) -> Option<bool> {
    c.pointer("/hosted/close_cold").and_then(Value::as_bool)
}

pub fn context_keep() -> usize {
    load().pointer("/context/keep").and_then(Value::as_u64).unwrap_or(5).clamp(1, 50) as usize
}

/// Sessions moved to another project in Cue (session id: project), shown under it in place of their folder's.
/// The agent stays in its folder. Each project trimmed; an empty one is dropped (its folder's again).
const MOVES_MAX: usize = 500;
fn moves(value: &Value) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for (sid, p) in value.as_object().ok_or("moves must be session: project")? {
        let p = p.as_str().ok_or("a project must be text")?.trim();
        if !sid.is_empty() && !p.is_empty() {
            out.insert(sid.clone(), json!(p));
        }
    }
    if out.len() > MOVES_MAX {
        return Err(format!("at most {MOVES_MAX} moved sessions"));
    }
    Ok(Value::Object(out))
}
/// Folders put in a project in Cue (+ New's Project, or Move to project): "<folder>" on this Mac,
/// "<machine>:<folder>" on another, to the project. Every session in that folder or under it, now and
/// later, shows under it (model.rs project_at). The agent stays in its folder.
const FOLDERS_MAX: usize = 500;
fn folders(value: &Value) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for (dir, p) in value.as_object().ok_or("folders must be folder: project")? {
        let p = p.as_str().ok_or("a project must be text")?.trim();
        let dir = dir.trim_end_matches('/');
        let path = dir.split_once(':').map_or(dir, |(_, f)| f);
        if !path.starts_with('/') && !path.starts_with('~') {
            return Err(format!("“{dir}” isn't a folder"));
        }
        if !p.is_empty() {
            out.insert(dir.to_string(), json!(p));
        }
    }
    if out.len() > FOLDERS_MAX {
        return Err(format!("at most {FOLDERS_MAX} folders"));
    }
    Ok(Value::Object(out))
}
/// The folders put in a project: folder (or "<machine>:<folder>") → the project.
pub fn folders_put() -> std::collections::HashMap<String, String> {
    load().pointer("/project/folders").and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|p| (k.clone(), p.to_string()))).collect())
        .unwrap_or_default()
}
/// The moved sessions: session id → the project it shows under.
pub fn moved() -> std::collections::HashMap<String, String> {
    moves_in(&load())
}

/// The moved sessions in config `c`.
pub fn moves_in(c: &Value) -> std::collections::HashMap<String, String> {
    c.pointer("/project/moves").and_then(Value::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| v.as_str().map(|p| (k.clone(), p.to_string()))).collect())
        .unwrap_or_default()
}

/// A session started from another (a hand-off, a fork) shows under the project that one was moved to.
pub fn carry_move(from: &str, to: &str) {
    if to.is_empty() {
        return;
    }
    let _ = update("project.moves", |c| {
        let mut all = moves_in(c);
        let p = all.get(from)?.clone();
        all.insert(to.to_string(), p);
        Some(Value::Object(all.into_iter().map(|(k, v)| (k, json!(v))).collect()))
    });
}

pub fn history_keep() -> usize {
    load().pointer("/history/keep").and_then(Value::as_u64).unwrap_or(HISTORY_DEFAULT).max(10) as usize
}

/// The settings the window may save. A key it saves that isn't here fails as "unknown setting" (the test
/// below reads the window's scripts for every key they save).
pub(crate) const ALLOWED: &[&str] = &["history.keep", "notify.finished", "notify.decisions", "notify.cold", "notify.sound", "notify.needs_sound", "pi.gate", "appearance.mode", "appearance.zoom", "context.keep", "turn.mode", "send.busy", "agents.show_driven", "login.open", "quick.phrases", "steps.mode", "steps.bullets", "reply.style", "setup.done", "usage.file", "usage.claude", "usage.codex", "sessions.tmux", "project.all", "project.hue", "project.pins", "project.names", "project.moves", "project.folders", "project.made", "project.oneway", "project.lands", "project.machine", "project.build", "project.model", "project.asked", "project.never", "owner.names", "insights.on", "insights.queue", "insights.snooze", "insights.skills", "tips.on", "updates.beta", "voice.pick", "voice.hands_free", "voice.smart_turn", "voice.only_me", "voice.send_phrase","mini.mode", "hosted.rest_min", "hosted.close_cold"];

/// Set one dotted key ("history.keep", "notify.finished", "pi.gate"), keeping everything else.
pub fn set(key: &str, value: Value) -> Result<(), String> {
    match key {
        "login.open" => {
            let on = value.as_bool().ok_or("must be true or false")?;
            mac::switch_login(on)?;
            yours(key, json!(on))
        }
        _ => yours(key, checked(key, value)?),
    }
}

/// A setting the window may save, changed from what it is now (`f`, given the whole config: None leaves it)
/// with no other save between the read and the write (save.rs), the new value checked as `set` checks it.
/// True when it wrote. Not for the settings that do more than save (login.open).
pub fn update(key: &str, f: impl FnOnce(&Value) -> Option<Value>) -> Result<bool, String> {
    update_with(key, |c| match f(c) {
        Some(v) => Ok((Some(checked(key, v)?), true)),
        None => Ok((None, false)),
    })
}

/// `value` as setting `key` saves it, or why it can't be.
fn checked(key: &str, value: Value) -> Result<Value, String> {
    if !ALLOWED.contains(&key) {
        return Err(format!("unknown setting {key}"));
    }
    match key {
        "pi.gate" | "appearance.mode" | "mini.mode" | "notify.sound" | "turn.mode" | "send.busy" | "steps.mode" | "reply.style" | "voice.pick" => checked_choice(key, &value),
        "project.all" | "project.hue" | "project.pins" | "project.made" | "project.names" | "project.moves" | "project.folders" | "project.oneway" | "project.lands" | "project.machine" | "project.build" | "project.model" | "project.asked" | "project.never" => checked_project(key, value),
        "insights.skills" | "quick.phrases" | "owner.names" => checked_list(key, value),
        _ => checked_plain(key, value),
    }
}

/// A setting that's one of a few names.
fn checked_choice(key: &str, value: &Value) -> Result<Value, String> {
    Ok(match key {
        "pi.gate" => match value.as_str() {
            Some(g @ ("dangerous" | "all" | "off")) => json!(g),
            _ => return Err("gate must be dangerous, all or off".into()),
        },
        "appearance.mode" => match value.as_str() {
            Some(m @ ("system" | "light" | "dark")) => json!(m),
            _ => return Err("appearance must be system, light or dark".into()),
        },
        // Settings → Mini window (mini/mod.rs): Cue at the notch, or not at all.
        "mini.mode" => match value.as_str() {
            Some(m @ ("off" | "notch")) => json!(m),
            _ => return Err("the mini window must be off or notch".into()),
        },
        "notify.sound" => match value.as_str() {
            Some(c) if crate::notify::sounds::CHOICES.contains(&c) => json!(c),
            _ => return Err(format!("the sound must be one of {}", crate::notify::sounds::CHOICES.join(", "))),
        },
        "turn.mode" => match value.as_str() {
            Some(m @ ("answer" | "last")) => json!(m),
            _ => return Err("turn mode must be answer or last".into()),
        },
        "send.busy" => match value.as_str() {
            Some(m @ ("step" | "turn")) => json!(m),
            _ => return Err("a message to a busy session goes at its step or its turn".into()),
        },
        // Steps in the chat: one line each (open one with a tap), everything open, or hidden.
        "steps.mode" => match value.as_str() {
            Some(m @ ("line" | "all" | "hidden")) => json!(m),
            _ => return Err("steps must be line, all or hidden".into()),
        },
        // How they write (reply_style.rs): short, short + full (folded), or full.
        "reply.style" => match value.as_str() {
            Some(m @ ("short" | "fold" | "full")) => json!(m),
            _ => return Err("how they write must be short, fold or full".into()),
        },
        "voice.pick" => match value.as_str() {
            Some(v) if v.len() <= 24 && v.chars().all(|c| c.is_ascii_lowercase() || c == '_') => json!(v),
            _ => return Err("the voice must be one of Kokoro's names, or empty for the Mac's own".into()),
        },
        _ => return Err(format!("unknown setting {key}")),
    })
}

/// A project setting: the window's Color, pins, names, moves, folders and what's one-way there.
fn checked_project(key: &str, value: Value) -> Result<Value, String> {
    Ok(match key {
        "project.all" => json!(value.as_u64().filter(|n| *n < 10).ok_or("a swatch is 0 to 9")?),
        // Your own Color, past the ten: a hue and a strength (null: one of the ten, project.all).
        "project.hue" if value.is_null() || own_hue(&value) => value,
        "project.hue" => return Err("your own color is a hue (0 to 360) and a strength (0 to 1)".into()),
        "project.pins" => pins(&value)?,
        "project.made" => made(&value)?,
        "project.names" => names(&value)?,
        "project.moves" => moves(&value)?,
        "project.folders" => folders(&value)?,
        // Ask me before, per project, and the projects it was asked for (desk/one_way.rs).
        "project.oneway" => crate::desk::one_way::checked(&value)?,
        "project.asked" => crate::desk::one_way::checked_asked(&value)?,
        // How work lands, per project (desk/lands.rs).
        "project.lands" => crate::desk::lands::checked(&value)?,
        // The model a Desk's new sessions start on (desk/model_pick.rs).
        "project.model" => crate::desk::model_pick::checked(&value)?,
        // Where each Desk's new sessions start, and its clone's folder on each machine (desk/machine_pref.rs).
        "project.machine" => crate::desk::machine_pref::checked(&value)?,
        // What each Desk clears so builds don't fill the disk (desk/build_files.rs, #1426).
        "project.build" => crate::desk::build_files::checked(&value)?,
        // Words never committed, per project (desk/hub/landing/commit.rs).
        "project.never" => never(&value)?,
        _ => return Err(format!("unknown setting {key}")),
    })
}

/// Words never committed, per project: project → its words (each trimmed, kept once, none empty; at most 50 of 60
/// characters).
fn never(value: &Value) -> Result<Value, String> {
    let map = value.as_object().ok_or("words never committed must be project: [words]")?;
    let mut out = serde_json::Map::new();
    for (p, list) in map {
        let list = list.as_array().ok_or("a project's words are a list")?;
        let mut words: Vec<String> = Vec::new();
        for w in list {
            let w = w.as_str().ok_or("a word is text")?.trim();
            if w.chars().count() > 60 {
                return Err("a word is at most 60 characters".into());
            }
            if !w.is_empty() && !words.iter().any(|x| x.eq_ignore_ascii_case(w)) {
                words.push(w.to_string());
            }
        }
        if words.len() > 50 {
            return Err("at most 50 words a project".into());
        }
        out.insert(p.clone(), json!(words));
    }
    Ok(Value::Object(out))
}

/// Project `project`'s words never committed, as config.json says now.
pub(crate) fn never_words(project: &str) -> Vec<String> {
    let c = load();
    c.pointer("/project/never").and_then(|m| m.get(project)).and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

/// Your own names and emails (`owner.names`), as config.json says now: never in anything Cue pushes.
pub(crate) fn owner_names() -> Vec<String> {
    load().pointer("/owner/names").and_then(Value::as_array).map(|l| l.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

/// A setting that's a list or a map: hand-off skills, quick phrases, your names.
fn checked_list(key: &str, value: Value) -> Result<Value, String> {
    Ok(match key {
        // The skill that hands a session off, per machine and agent ("build-box|claude", "|codex" for this
        // Mac): one command name each, as the session's "/" menu lists it.
        "insights.skills" => {
            let map = value.as_object().ok_or("skills must be machine|agent: skill")?;
            let one_name = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 120 && !s.chars().any(char::is_whitespace));
            if map.len() > 200 || !map.iter().all(|(k, v)| k.len() <= 200 && k.contains('|') && one_name(v)) {
                return Err("each hand-off skill is one command name".into());
            }
            value
        }
        // Your own names and emails: never in anything Cue pushes, any project (desk/hub/landing/push_check.rs).
        "owner.names" => {
            let list = value.as_array().ok_or("your names must be a list")?;
            let mut names: Vec<String> = Vec::new();
            for n in list {
                let n = n.as_str().ok_or("a name is text")?.trim();
                if n.chars().count() > 120 {
                    return Err("a name is at most 120 characters".into());
                }
                if !n.is_empty() && !names.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                    names.push(n.to_string());
                }
            }
            if names.len() > 20 {
                return Err("at most 20 names".into());
            }
            json!(names)
        }
        "quick.phrases" => {
            let list = value.as_array().ok_or("phrases must be a list")?;
            let phrases: Vec<String> = list.iter().filter_map(Value::as_str).map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect();
            if phrases.len() > QUICK_MAX {
                return Err(format!("at most {QUICK_MAX} phrases"));
            }
            if phrases.iter().any(|p| p.chars().count() > 40) {
                return Err("keep each phrase to 40 characters".into());
            }
            json!(phrases)
        }
        _ => return Err(format!("unknown setting {key}")),
    })
}

/// A setting that's a number, a path or on/off (any other allowed key is on/off).
fn checked_plain(key: &str, value: Value) -> Result<Value, String> {
    Ok(match key {
        "history.keep" => json!(value.as_u64().ok_or("keep must be a number")?.max(10)),
        "sessions.tmux" => json!(value.as_bool().ok_or("tmux must be on or off")?),
        "context.keep" => json!(value.as_u64().ok_or("keep must be a number")?.clamp(1, 50)),
        "hosted.rest_min" => json!(value.as_u64().ok_or("the idle time must be a number of minutes")?.min(24 * 60)),
        "appearance.zoom" => json!(value.as_f64().and_then(zoom_step).ok_or("text size must be 0.9, 1, 1.15 or 1.3")?),
        // Your usage meters' CSV file (a path; ~ is your home folder). Empty: back to the default.
        "usage.file" => json!(Some(value.as_str().ok_or("the usage file must be a path")?.trim()).filter(|p| !p.is_empty()).unwrap_or(USAGE_FILE_DEFAULT)),
        // Hands-free's send phrase (#1890): the last words heard that send; empty, back to "send it".
        "voice.send_phrase" => json!(crate::voice::send_phrase(value.as_str().ok_or("the send phrase must be words")?)),
        // Insights hidden until this time (ms since 1970); 0 shows them again.
        "insights.snooze" => json!(value.as_u64().ok_or("snooze must be a time")?),
        "login.open" => return Err(format!("{key} is saved with config::set")),
        _ => json!(value.as_bool().ok_or("must be true or false")?),
    })
}

/// Write one dotted key as-is (no checks): for values Cue sets itself. One save at a time (save.rs).
pub fn remember(key: &str, value: Value) -> Result<(), String> {
    update_with(key, |_| Ok((Some(value), ())))
}

/// Write one dotted key you set in the window (`set`): saved even over a config.json that isn't settings (kept
/// aside first, save.rs).
fn yours(key: &str, value: Value) -> Result<(), String> {
    update_yours(key, |_| Ok((Some(value), ())))
}

/// Is Cue actually connected? Checked live so the Settings screen can say why nothing shows up.
pub fn connections() -> Value {
    let home = std::env::var("HOME").unwrap_or_default();
    let hooked = |file: &str| -> Vec<&'static str> {
        let cfg = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        ["PermissionRequest", "Stop", "UserPromptSubmit", "SessionEnd"]
            .into_iter()
            .filter(|e| {
                cfg.as_ref()
                    .and_then(|v| v.pointer(&format!("/hooks/{e}")))
                    .is_some_and(|g| g.to_string().contains("cue-hook") || g.to_string().contains("cue-claude-hook"))
            })
            .collect()
    };
    let claude = hooked(&format!("{home}/.claude/settings.json"));
    let claude_present = std::path::Path::new(&format!("{home}/.claude")).exists();
    let codex = hooked(&format!("{home}/.codex/hooks.json"));
    let codex_present = std::path::Path::new(&format!("{home}/.codex")).exists();
    let pi_ext = std::path::Path::new(&format!("{home}/.pi/agent/extensions/cue.ts")).exists();
    let pi_present = std::path::Path::new(&format!("{home}/.pi")).exists();
    json!({
        "claude": { "events": claude, "ok": claude.len() == 4, "present": claude_present },
        "codex": { "events": codex, "ok": codex.len() == 4, "present": codex_present },
        "pi": { "ok": pi_ext, "present": pi_present },
    })
}

/// Settings → Connect (what install.sh does, for an app downloaded on its own): Claude Code and Codex
/// get Cue's hooks in their settings file (backed up first; their other hooks and settings stay as
/// they are), Pi gets Cue's extension (`pi_ext`: the copy bundled in the app).
pub fn connect(harness: &str, pi_ext: &std::path::Path) -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "no home folder".to_string())?;
    crate::hook::write_shim();
    let hook = crate::server::cue_dir().join("bin/cue-hook");
    match harness {
        "claude" => {
            let settings = format!("{home}/.claude/settings.json");
            add_hooks(std::path::Path::new(&settings), &hook.to_string_lossy(), "claude")?;
            add_status_line(std::path::Path::new(&settings))?;
            Ok("Connected Claude Code. New sessions show up in Cue; in one already open, type /hooks once (or restart it with claude --resume).".into())
        }
        "codex" => {
            add_hooks(std::path::Path::new(&format!("{home}/.codex/hooks.json")), &hook.to_string_lossy(), "codex")?;
            Ok("Connected Codex. In Codex, run /hooks once to trust them.".into())
        }
        "pi" => {
            let dir = std::path::PathBuf::from(format!("{home}/.pi/agent/extensions"));
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            std::fs::copy(pi_ext, dir.join("cue.ts")).map_err(|e| format!("Couldn't add Cue's Pi extension: {e}"))?;
            Ok("Connected Pi. New Pi sessions load Cue's extension.".into())
        }
        _ => Err(format!("Cue doesn't know how to connect {harness}")),
    }
}

/// Cue's hook entries in an agent's settings file: earlier Cue entries replaced, everything else kept.
fn add_hooks(path: &std::path::Path, hook: &str, harness: &str) -> Result<(), String> {
    let cfg: Value = match std::fs::read_to_string(path) {
        Ok(text) if !text.trim().is_empty() => serde_json::from_str(&text).map_err(|e| format!("{} isn't valid JSON ({e}). Fix it, then connect again.", path.display()))?,
        _ => json!({}),
    };
    if path.exists() {
        let backup = format!("{}.cue-backup-{}", path.display(), crate::model::now_ms());
        std::fs::copy(path, &backup).map_err(|e| format!("Couldn't back up {}: {e}", path.display()))?;
    }
    let cfg = merge_hooks(cfg, hook, harness, true).map_err(|e| format!("{e} in {}", path.display()))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, serde_json::to_string_pretty(&cfg).unwrap_or_default() + "\n").map_err(|e| format!("Couldn't write {}: {e}", path.display()))
}

/// An agent's settings with Cue's hook entries in: earlier Cue entries replaced, everything else kept.
/// (No files: Connect writes the result here, + New → Machine on a machine.)
pub fn merge_hooks(mut cfg: Value, hook: &str, harness: &str, on_mac: bool) -> Result<Value, String> {
    if !cfg.is_object() {
        return Err("the settings aren't an object".into());
    }
    let hooks = cfg.as_object_mut().unwrap().entry("hooks").or_insert_with(|| json!({}));
    let Some(events) = hooks.as_object_mut() else { return Err("\"hooks\" isn't an object".into()) };
    let ours = |cmd: &str| cmd.contains("cue-hook") || cmd.contains("cue-claude-hook");
    for groups in events.values_mut() {
        if let Some(list) = groups.as_array_mut() {
            for g in list.iter_mut() {
                if let Some(hs) = g.get_mut("hooks").and_then(Value::as_array_mut) {
                    hs.retain(|h| !h.get("command").and_then(Value::as_str).is_some_and(ours));
                }
            }
            list.retain(|g| g.get("hooks").and_then(Value::as_array).is_none_or(|hs| !hs.is_empty()));
        }
    }
    events.retain(|_, g| g.as_array().is_none_or(|l| !l.is_empty()));
    for (event, group) in wanted(hook, harness, on_mac) {
        let list = events.entry(event).or_insert_with(|| json!([]));
        if let Some(l) = list.as_array_mut() {
            l.push(group);
        }
    }
    Ok(cfg)
}

/// Cue's hook command for event `what`, as Connect writes it into an agent's settings. Quoted: the path has a space in
/// it ("Application Support"). A hosted Codex trusts only this exact guard command (hosted/codex_hooks.rs).
pub(crate) fn hook_command(hook: &str, what: &str, harness: &str) -> String {
    format!("\"{hook}\" {what} {harness}")
}

/// Cue's hook entries for one agent (`on_mac`: this Mac's, not a machine's): event name, and the group that
/// goes under it.
fn wanted(hook: &str, harness: &str, on_mac: bool) -> Vec<(&'static str, Value)> {
    // Claude Code waits as long as you take; Codex caps hooks (600 s by default).
    let wait = if harness == "claude" { 86400 } else { 3600 };
    let cmd = |what: &str| hook_command(hook, what, harness);
    let mut want = vec![
        ("PermissionRequest", json!({ "matcher": "*", "hooks": [{ "type": "command", "command": cmd("permission"), "timeout": wait }] })),
        ("Stop", json!({ "hooks": [{ "type": "command", "command": cmd("stop"), "timeout": 5 }] })),
        ("UserPromptSubmit", json!({ "hooks": [{ "type": "command", "command": cmd("prompt"), "timeout": 5 }] })),
        ("SessionEnd", json!({ "hooks": [{ "type": "command", "command": cmd("end"), "timeout": 3 }] })),
    ];
    // Ask me before (desk/one_way.rs): a tool call checked before it runs, and stopped to ask you when it's a step its
    // project's Desk asks first about (on a machine, a push to main always is: hub/guard.rs). Here and on a machine.
    // Claude Code runs its commands through Bash; Codex names its shell tools in more ways, and deletes with a patch.
    // On this Mac edits are checked too: a Desk item's holder stays in its own copy (desk/hub/landing/copy_guard.rs,
    // #483), and copies are only here. And Claude's subagent tool: a Desk lead starts crew with a CREW: line (#1864).
    let matcher = match (harness, on_mac) {
        ("claude", true) => "Bash|Edit|Write|MultiEdit|NotebookEdit|Agent|Task",
        ("claude", false) => "Bash",
        _ => "*",
    };
    want.push(("PreToolUse", json!({ "matcher": matcher, "hooks": [{ "type": "command", "command": cmd("guard"), "timeout": wait }] })));
    if harness == "claude" {
        // A turn that ends on an API error (a usage limit) fires this, not Stop.
        want.push(("StopFailure", json!({ "hooks": [{ "type": "command", "command": cmd("failure"), "timeout": 5 }] })));
        // Compacting (typed /compact, or its context filled up): not waiting on you until it's done.
        want.push(("PreCompact", json!({ "hooks": [{ "type": "command", "command": cmd("compact"), "timeout": 5 }] })));
        // A permission prompt waiting in its terminal that Cue can't answer (a sandboxed command's network access).
        want.push(("Notification", json!({ "matcher": "permission_prompt", "hooks": [{ "type": "command", "command": cmd("notice"), "timeout": 5 }] })));
    }
    want
}

/// Claude Code's settings with Cue's status line (`cmd`) in, and the command it replaces (Cue's runs it
/// from there, unchanged): None when Cue's is in already (the one saved then is kept). Here and on a machine.
pub fn wrap_status_line(cfg: &Value, cmd: &str) -> Option<(Value, String)> {
    let line = cfg.get("statusLine").cloned().filter(Value::is_object).unwrap_or_else(|| json!({}));
    let was = line.get("command").and_then(Value::as_str).unwrap_or("").to_string();
    if was.contains("cue-statusline") {
        return None;
    }
    let mut line = line;
    line["type"] = json!("command");
    line["command"] = json!(cmd);
    let mut cfg = cfg.clone();
    cfg["statusLine"] = line;
    Some((cfg, was))
}

/// Cue's status line on this Mac (bin/cue-statusline, written at launch): Claude Code tells only its status
/// line a session's context window and your plan's usage, so Cue's passes them on and runs yours. Your
/// command is saved to statusline.orig first, the settings file backed up as on Connect.
fn add_status_line(path: &std::path::Path) -> Result<(), String> {
    let Some(cfg) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object) else { return Ok(()) };
    let cmd = format!("\"{}\"", crate::server::cue_dir().join("bin/cue-statusline").display());
    let Some((cfg, was)) = wrap_status_line(&cfg, &cmd) else { return Ok(()) };
    std::fs::write(crate::server::cue_dir().join("statusline.orig"), &was).map_err(|e| format!("Couldn't save your status line: {e}"))?;
    let backup = format!("{}.cue-backup-{}", path.display(), crate::model::now_ms());
    std::fs::copy(path, &backup).map_err(|e| format!("Couldn't back up {}: {e}", path.display()))?;
    std::fs::write(path, serde_json::to_string_pretty(&cfg).unwrap_or_default() + "\n").map_err(|e| format!("Couldn't write {}: {e}", path.display()))
}

/// At launch: an agent you connected with an older Cue gets the hooks this one added (once; its
/// settings file is backed up as on Connect). One you never connected is left alone.
pub fn refresh_hooks() {
    let home = std::env::var("HOME").unwrap_or_default();
    let hook = crate::server::cue_dir().join("bin/cue-hook").to_string_lossy().to_string();
    for (harness, file) in [("claude", format!("{home}/.claude/settings.json")), ("codex", format!("{home}/.codex/hooks.json"))] {
        let Some(cfg) = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let ours = |e: &str| cfg.pointer(&format!("/hooks/{e}")).is_some_and(|g| g.to_string().contains("cue-hook"));
        let want = wanted(&hook, harness, true);
        if hooks_stale(&cfg, &want) {
            if let Err(e) = add_hooks(std::path::Path::new(&file), &hook, harness) {
                eprintln!("cue: couldn't add new hooks for {harness}: {e}");
            }
        }
        // Connected Claude Code: Cue's status line too (once; yours keeps running from it).
        if harness == "claude" && want.iter().any(|(e, _)| ours(e)) {
            if let Err(e) = add_status_line(std::path::Path::new(&file)) {
                eprintln!("cue: couldn't add Cue's status line: {e}");
            }
        }
    }
}

/// Whether connected settings `cfg` need Cue's hooks written again: one of `want` missing, or one whose matcher changed
/// since it was written (#1864: the guard's took Claude's subagent tool too). Not connected: never.
fn hooks_stale(cfg: &Value, want: &[(&str, Value)]) -> bool {
    let mine = |e: &str| cfg.pointer(&format!("/hooks/{e}")).and_then(Value::as_array).and_then(|l| l.iter().find(|g| g.to_string().contains("cue-hook")).cloned());
    if !want.iter().any(|(e, _)| mine(e).is_some()) {
        return false;
    }
    want.iter().any(|(e, g)| mine(e).is_none_or(|m| m.get("matcher") != g.get("matcher")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_hook_whose_matcher_changed_is_written_again() {
        use serde_json::json;
        let want = super::wanted("/b/cue-hook", "claude", true);
        let now = super::merge_hooks(json!({}), "/b/cue-hook", "claude", true).unwrap();
        assert!(!super::hooks_stale(&now, &want), "as written now");
        let mut old = now.clone();
        old["hooks"]["PreToolUse"][0]["matcher"] = json!("Bash|Edit|Write|MultiEdit|NotebookEdit");
        assert!(super::hooks_stale(&old, &want), "an older guard, without Agent|Task");
        assert!(!super::hooks_stale(&json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "command": "mine" }] }] } }), &want), "not connected");
        let fixed = super::merge_hooks(old, "/b/cue-hook", "claude", true).unwrap();
        assert_eq!(fixed["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
        assert!(!super::hooks_stale(&fixed, &want));
    }

    /// Every setting the window saves (a Settings switch or choice, or a call from its scripts) is one Cue
    /// takes: a key left off ALLOWED fails as "unknown setting" only when someone flips it.
    #[test]
    fn every_setting_the_window_saves_is_allowed() {
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui");
        let mut keys = Vec::new();
        for entry in std::fs::read_dir(&ui).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "js") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap();
            for opener in ["toggle(\"", "seg(\"", "setSetting(\"", "set_setting\", { key: \""] {
                for (i, _) in src.match_indices(opener) {
                    let rest = &src[i + opener.len()..];
                    let key: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_').collect();
                    // A dotted key and its closing quote: not a class name (classList.toggle) or a built key.
                    if key.contains('.') && rest[key.len()..].starts_with('"') {
                        keys.push((key, path.file_name().unwrap().to_string_lossy().to_string()));
                    }
                }
            }
        }
        assert!(keys.iter().any(|(k, _)| k == "history.keep"), "the scan found the Settings keys");
        let missing: Vec<_> = keys.iter().filter(|(k, _)| !super::ALLOWED.contains(&k.as_str())).collect();
        assert!(missing.is_empty(), "saved by the window but not allowed: {missing:?}");
    }

    #[test]
    fn idle_compaction_covers_big_idle_sessions_unless_turned_off() {
        use super::idle_compacts_in;
        let off = serde_json::json!({ "idleCompaction": false });
        let on = serde_json::json!({});
        assert!(idle_compacts_in(Some(&on), None, 200_000), "200k and up by default");
        assert!(!idle_compacts_in(Some(&on), None, 199_000));
        assert!(!idle_compacts_in(None, None, 150_000), "no settings file: Claude Code's default");
        assert!(idle_compacts_in(None, Some("120000"), 120_000), "the variable lowers it");
        assert!(!idle_compacts_in(None, Some("50000"), 90_000), "never under 100k");
        assert!(!idle_compacts_in(Some(&off), None, 500_000), "turned off: Cue's note ahead is back");
    }

    use super::*;

    #[test]
    fn text_size_takes_only_its_steps() {
        for z in ZOOM_STEPS {
            assert_eq!(zoom_step(z), Some(z));
        }
        // A number that's nearly a step (as JSON may round it) is that step; anything else isn't one.
        assert_eq!(zoom_step(1.1500000001), Some(1.15));
        for z in [0.0, 0.5, 1.2, 2.0, -1.0, f64::NAN] {
            assert_eq!(zoom_step(z), None, "{z}");
        }
    }

    #[test]
    fn projects_made_are_trimmed_names_each_once() {
        assert_eq!(made(&json!([" checkout ", "", "login", "checkout", 7])), Ok(json!(["checkout", "login"])));
        assert!(made(&json!(["x".repeat(41)])).is_err());
        assert!(made(&json!((0..=MADE_MAX).map(|n| n.to_string()).collect::<Vec<_>>())).is_err());
        assert!(made(&json!("checkout")).is_err());
    }

    #[test]
    fn pinned_projects_are_names_each_once_and_three_at_most() {
        assert_eq!(pins(&json!(["cue", "", "web", "cue", 7])), Ok(json!(["cue", "web"])));
        assert_eq!(pins(&json!(["a", "b", "c"])), Ok(json!(["a", "b", "c"])));
        assert!(pins(&json!(["a", "b", "c", "d"])).is_err());
        assert!(pins(&json!("cue")).is_err());
    }

    #[test]
    fn a_projects_name_is_tidied_and_an_empty_one_means_its_own_again() {
        assert_eq!(names(&json!({ "cue": "  My   app ", "web": "", "api": "api" })), Ok(json!({ "cue": "My app" })));
        assert_eq!(names(&json!({ "x": "a".repeat(50) })), Ok(json!({ "x": "a".repeat(40) })));
        assert!(names(&json!({ "x": 3 })).is_err());
        assert!(names(&json!(["x"])).is_err());
    }

    #[test]
    fn a_moved_session_names_its_project_and_an_empty_one_goes_back() {
        assert_eq!(moves(&json!({ "s1": "  web ", "s2": "", "": "x" })), Ok(json!({ "s1": "web" })));
        assert!(moves(&json!({ "s1": 3 })).is_err());
        assert!(moves(&json!(["s1"])).is_err());
    }

    #[test]
    fn connect_keeps_your_settings_and_hooks_and_replaces_only_cues() {
        let dir = std::env::temp_dir().join(format!("cue-connect-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        std::fs::write(&path, r#"{
  "model": "opus",
  "hooks": {
    "Stop": [{ "hooks": [{ "type": "command", "command": "my-own-check" }] }, { "hooks": [{ "type": "command", "command": "\"/old/bin/cue-hook\" stop claude" }] }],
    "PreToolUse": [{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "guard" }] }]
  },
  "theme": "dark"
}"#).unwrap();
        add_hooks(&path, "/new/bin/cue-hook", "claude").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        // Your keys stay in their order; your own hooks stay; the old Cue entry is replaced.
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["model", "hooks", "theme"]);
        let stop = v["hooks"]["Stop"].to_string();
        assert!(stop.contains("my-own-check") && stop.contains("/new/bin/cue-hook") && !stop.contains("/old/bin"));
        assert_eq!(v["hooks"]["PreToolUse"][0]["hooks"][0]["command"], "guard");
        for e in ["PermissionRequest", "UserPromptSubmit", "SessionEnd", "StopFailure"] {
            assert!(v["hooks"][e].to_string().contains("/new/bin/cue-hook"), "{e}");
        }
        // No SessionStart any more: an older Cue's entry is taken out. Ask me before's check is on this Mac and a machine
        // (a machine's for Bash only: an item's copies, whose edits are checked, are on this Mac).
        assert!(v["hooks"]["SessionStart"].is_null(), "an older Cue's SessionStart is gone");
        assert!(v["hooks"]["PreToolUse"][1].to_string().contains("guard claude"), "Ask me before's check, after yours");
        let machine = merge_hooks(json!({}), "$HOME/.cue/cue-hook", "claude", false).unwrap();
        assert!(machine["hooks"]["SessionStart"].is_null() && !machine["hooks"]["Stop"].is_null());
        assert_eq!(machine["hooks"]["PreToolUse"], json!([{ "matcher": "Bash", "hooks": [{ "type": "command", "command": "\"$HOME/.cue/cue-hook\" guard claude", "timeout": 86400 }] }]), "a machine gets the guard");
        let codex = merge_hooks(json!({}), "$HOME/.cue/cue-hook", "codex", false).unwrap();
        assert_eq!(codex["hooks"]["PreToolUse"][0]["matcher"], "*");
        // Connecting again doesn't add a second copy.
        add_hooks(&path, "/new/bin/cue-hook", "claude").unwrap();
        let again: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(again["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).any(|e| e.file_name().to_string_lossy().contains(".cue-backup-")));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Settings saved from many threads at once (the window's commands run off its thread now): every one is
    /// kept, and a reader never finds the file half written (which it would take for no settings at all).
    #[test]
    fn settings_saved_at_once_from_many_threads_all_stay() {
        let dir = std::env::temp_dir().join(format!("cue-cfg-many-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        std::fs::write(dir.join("config.json"), r#"{"history":{"keep":12}}"#).unwrap();
        refresh();
        let writers: Vec<_> = (0..16).map(|i| std::thread::spawn(move || remember(&format!("many.k{i}"), json!(i)).unwrap())).collect();
        let reader = std::thread::spawn(|| (0..200).all(|_| load()["history"]["keep"] == 12));
        for w in writers {
            w.join().unwrap();
        }
        let never_empty = reader.join().unwrap();
        let c = load();
        std::env::remove_var("CUE_HOME");
        std::fs::remove_dir_all(&dir).ok();
        assert!(never_empty, "a read in the middle of a save saw no settings");
        assert_eq!(c["history"]["keep"], 12);
        for i in 0..16 {
            assert_eq!(c["many"][format!("k{i}")], i, "k{i} lost to another save");
        }
    }

    /// Lists changed from what they are (a hand-off skill set, a machine added) by many threads at
    /// once: each change is made to what the one before it saved, so none is lost.
    #[test]
    fn changes_made_from_the_saved_value_at_once_from_many_threads_all_stay() {
        let dir = std::env::temp_dir().join(format!("cue-cfg-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _g = crate::db::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("CUE_HOME", &dir);
        std::fs::write(dir.join("config.json"), "{}").unwrap();
        let switches: Vec<_> = (0..16)
            .map(|i| {
                std::thread::spawn(move || {
                    update("insights.skills", |c| {
                        let mut skills = c.pointer("/insights/skills").cloned().unwrap_or_else(|| json!({}));
                        skills[format!("s{i}|claude")] = json!("handoff");
                        Some(skills)
                    })
                    .unwrap()
                })
            })
            .collect();
        let machines: Vec<_> = (0..8).map(|i| std::thread::spawn(move || crate::machines::add(&format!("box{i}"), "").unwrap())).collect();
        for t in switches {
            assert!(t.join().unwrap(), "each one wrote");
        }
        for t in machines {
            t.join().unwrap();
        }
        let c = load();
        let unchanged = update("insights.skills", |_| None).unwrap();
        let refused = update("insights.skills", |_| Some(json!("not a list"))).is_err();
        std::env::remove_var("CUE_HOME");
        std::fs::remove_dir_all(&dir).ok();
        let on = c["insights"]["skills"].as_object().unwrap();
        for i in 0..16 {
            assert!(on.contains_key(&format!("s{i}|claude")), "s{i} lost to another change: {on:?}");
        }
        assert_eq!(c["machines"]["list"].as_array().unwrap().len(), 8, "a machine lost to another add");
        assert!(!unchanged, "nothing to change: nothing written");
        assert!(refused, "checked as set checks it");
    }
}
