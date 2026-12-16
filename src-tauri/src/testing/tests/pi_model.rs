//! The model a Pi runs on (#1680, #1709): with none picked, Pi's own default from its settings, from any provider (your
//! own proxy too), never a Claude model; the newest ChatGPT model or the first other one when Pi has no default; a
//! clear refusal when Pi has nothing but Claude models; the model and name you give at + New reach Pi; a Pi woken again
//! keeps the model it ran on; a Pi Desk's model picks are Pi's names, and a Claude default isn't used for its sessions.

use super::desk::{desk, ends, item, sent_to};
use crate::hosted::pi_models::StandIn;
use crate::hosted::{Agent, HostedEvent};
use crate::ipc::{start_session_with, StartOpts};
use crate::testing::World;

/// A Pi started by + New with `extra` flags and `name`: its id, or why it wasn't.
fn pi(w: &World, extra: &str, name: &str) -> Result<String, String> {
    let opts = StartOpts { hosted: true, extra: extra.into(), ..Default::default() };
    start_session_with(w.hub(), "pi", &w.home().to_string_lossy(), "", name, &opts).map(|r| r["session_id"].as_str().unwrap().to_string())
}

fn last_args(w: &World) -> String {
    w.hosted.launched().last().map(|l| l.args.join(" ")).unwrap_or_default()
}

#[test]
fn a_pi_with_no_model_picked_and_no_default_in_pis_settings_starts_on_chatgpt_under_the_name_you_gave() {
    let w = World::new();
    pi(&w, "", "fix-login").unwrap();
    let l = w.hosted.launched().pop().unwrap();
    assert_eq!(l.agent, Agent::Pi);
    let args = l.args.join(" ");
    assert!(args.contains("--model openai-codex/gpt-5.5"), "the newest ChatGPT model Pi lists: {args}");
    assert!(args.contains("--name fix-login"), "{args}");
}

#[test]
fn the_model_you_pick_reaches_pi_as_given_a_claude_one_included() {
    let w = World::new();
    pi(&w, "--model deepseek/deepseek-flash", "").unwrap();
    // Cue's own prompt and the project's skills follow (#1683): what's before them is yours.
    let yours = |w: &World| last_args(w).split(" --append-system-prompt ").next().unwrap_or_default().to_string();
    assert_eq!(yours(&w), "--model deepseek/deepseek-flash", "no ChatGPT added, no name");
    assert_eq!(last_args(&w).matches("--model").count(), 1, "{}", last_args(&w));
    pi(&w, "--model anthropic/claude-opus-5-5", "").unwrap();
    assert!(yours(&w).ends_with("--model anthropic/claude-opus-5-5"), "you picked it: {}", last_args(&w));
    assert_eq!(last_args(&w).matches("--model").count(), 1, "{}", last_args(&w));
}

#[test]
fn a_pi_set_up_only_for_your_own_proxy_starts_on_its_default_from_pis_settings() {
    let w = World::new();
    // No ChatGPT sign-in: only a provider of your own from Pi's models.json, with its own base URL; Pi's settings name
    // one of its models.
    let table = "provider  model        context  max-out  thinking  images\nmy-proxy  qwen3-coder  256K     32K      yes       no\nmy-proxy  kimi-k3      1M       64K      yes       no\n";
    let proxy = StandIn::lists(&format!("{table}<<cue: pi settings>>\n{{\"defaultProvider\":\"my-proxy\",\"defaultModel\":\"kimi-k3\"}}\n"));
    pi(&w, "", "on-proxy").unwrap();
    assert!(last_args(&w).contains("--model my-proxy/kimi-k3"), "Pi's own default: {}", last_args(&w));
    let l = crate::hosted::pi_models::listed("", true).unwrap();
    assert_eq!(l.iter().map(|m| m.value.as_str()).collect::<Vec<_>>(), ["my-proxy/qwen3-coder", "my-proxy/kimi-k3"], "the menus' list");
    drop(proxy);
    // Pi's settings name none: the first it lists.
    let _plain = StandIn::lists(table);
    pi(&w, "", "").unwrap();
    assert!(last_args(&w).contains("--model my-proxy/qwen3-coder"), "{}", last_args(&w));
}

#[test]
fn a_pi_with_nothing_but_claude_models_isnt_started_and_says_how_to_set_it_up() {
    let w = World::new();
    let _only = StandIn::lists("provider   model            context\nanthropic  claude-opus-5-5  1M\n<<cue: pi settings>>\n{\"defaultProvider\":\"anthropic\",\"defaultModel\":\"claude-opus-5-5\"}\n");
    let before = w.hosted.launched().len();
    let why = pi(&w, "", "").unwrap_err();
    assert!(why.starts_with("Pi on this Mac has no model Cue starts it on"), "{why}");
    assert!(why.contains("type /login and pick a provider") && why.contains("models.json") && why.contains("+ New's Model row"), "{why}");
    assert_eq!(w.hosted.launched().len(), before, "never started on Pi's Claude default");
    // A model you picked still starts.
    pi(&w, "--model anthropic/claude-opus-5-5", "").unwrap();
}

#[test]
fn a_pi_woken_again_runs_on_the_model_its_conversation_used() {
    let mut w = World::new();
    let sid = pi(&w, "--model openai-codex/gpt-5.4", "").unwrap();
    let log = w.hub().session_origin(&sid).unwrap().transcript_path;
    std::fs::create_dir_all(std::path::Path::new(&log).parent().unwrap()).unwrap();
    std::fs::write(&log, format!("{{\"type\":\"session\",\"id\":\"{sid}\"}}\n{{\"type\":\"model_change\",\"provider\":\"openai-codex\",\"modelId\":\"gpt-5.4\"}}\n")).unwrap();
    w.relaunch();
    w.send_to(&sid, "carry on");
    assert_eq!(w.hosted.launched().pop().unwrap().model.as_deref(), Some("openai-codex/gpt-5.4"));

    // One that never wrote its conversation: the one a new Pi starts on, not whatever Pi picks.
    let fresh = pi(&w, "", "").unwrap();
    w.relaunch();
    w.send_to(&fresh, "go");
    assert_eq!(w.hosted.launched().pop().unwrap().model.as_deref(), Some("openai-codex/gpt-5.5"));
}

/// A Desk run by a Pi lead: (Desk, lead), the lead at its prompt.
fn pi_desk(w: &World) -> (String, String) {
    let r = crate::ipc::desk_start_with_agent(w.hub(), &w.home().to_string_lossy(), true, Some("Pi desk"), Agent::Pi).unwrap();
    let (project, lead) = (r["id"].as_str().unwrap().to_string(), r["sid"].as_str().unwrap().to_string());
    let first = w.hosted.sent().into_iter().filter(|(s, _)| *s == lead).map(|(_, t)| t).next_back().unwrap_or_default();
    w.hosted_says(&lead, HostedEvent::Taken { text: first });
    ends(w, &lead, "I run the Desk now.");
    (project, lead)
}

#[test]
fn a_pi_desk_names_pis_models_and_never_hands_its_sessions_a_claude_default() {
    let w = World::new();
    let (project, lead) = pi_desk(&w);
    assert!(last_args(&w).contains("--model openai-codex/gpt-5.5"), "the lead itself: {}", last_args(&w));
    crate::desk::model_pick::set_default(&project, "opus").unwrap();
    let told = w.hub().desk_summary(&project, &lead, false).0;
    assert!(told.contains("New sessions are Pi and start on: Pi's model (Pi's own default"), "{told}");

    // Not named, with the Desk's default a Claude model: Pi's model (no default in Pi's settings here: ChatGPT's).
    ends(&w, &lead, "ITEM: Typo in the footer\nROUTE: #new -> new | why: small");
    w.settle();
    let args = last_args(&w);
    assert!(args.contains("--model openai-codex/gpt-5.5") && !args.contains("opus"), "{args}");

    // Named by its id alone: Pi's full name for it.
    ends(&w, &lead, "ITEM: Footer colour\nROUTE: #new -> new | model: GPT-5.4 | why: small");
    w.settle();
    assert_eq!(item(&desk(&w, &project), "Footer colour")["model"], "openai-codex/gpt-5.4");
    assert!(last_args(&w).contains("--model openai-codex/gpt-5.4"), "{}", last_args(&w));

    // One Pi doesn't list: refused, with its list.
    ends(&w, &lead, "ITEM: Footer font\nROUTE: #new -> new | model: opus | why: small");
    w.settle();
    let said = sent_to(&w, &lead).last().cloned().unwrap_or_default();
    assert!(said.starts_with("Refused: Pi here has no model called opus. Its models: openai-codex/gpt-5.4, openai-codex/gpt-5.5, deepseek/deepseek-flash."), "{said}");
}

#[test]
fn a_pi_model_word_is_matched_to_pis_names() {
    use crate::desk::model_pick::{for_pi, named_pi, DEFAULT};
    let list: Vec<(String, String)> = [("openai-codex/gpt-5.5", "gpt-5.5"), ("deepseek/deepseek-flash", "deepseek-flash")].iter().map(|(v, l)| (v.to_string(), l.to_string())).collect();
    let n = |w: &str| named_pi(w, Some(&list));
    assert_eq!(n("gpt-5.5"), Ok("openai-codex/gpt-5.5".into()));
    assert_eq!(n("DeepSeek/DeepSeek-Flash"), Ok("deepseek/deepseek-flash".into()));
    assert_eq!(n("Default"), Ok(DEFAULT.into()));
    assert!(n("opus").unwrap_err().contains("Its models: openai-codex/gpt-5.5, deepseek/deepseek-flash."));
    assert!(named_pi("gpt-5.5", Some(&[])).unwrap_err().contains("lists no models"));
    assert_eq!(named_pi("openai-codex/gpt-5.5", None), Ok("openai-codex/gpt-5.5".into()), "not read: as typed");
    assert_eq!((for_pi("opus"), for_pi("claude-fable-5-2"), for_pi("openai-codex/gpt-5.5")), (String::new(), String::new(), "openai-codex/gpt-5.5".to_string()));
}
