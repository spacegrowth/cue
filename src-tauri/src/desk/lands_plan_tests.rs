//! What a Desk's landing runs, resolved (desk/lands_plan.rs, #1128).

use super::lands::Place;
use super::lands_plan::*;
use serde_json::json;
use std::collections::HashMap;

fn files(list: &[(&str, &str)]) -> HashMap<String, String> {
    list.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect()
}

fn missing(step: &str, have: &HashMap<String, String>) -> Vec<String> {
    missing_in(step, &|p| have.get(p).cloned()).into_iter().map(|m| m.path).collect()
}

#[test]
fn a_script_the_repository_doesnt_have_is_named() {
    let have = files(&[("scripts/build.sh", "#"), ("web/package.json", r#"{"scripts":{"build":"vite build"}}"#)]);
    assert_eq!(missing("[Install] ./install.sh --app", &have), vec!["./install.sh"]);
    assert!(missing("./scripts/build.sh", &have).is_empty());
    assert!(missing("bash scripts/build.sh", &have).is_empty());
    assert_eq!(missing("bash scripts/nope.sh", &have), vec!["scripts/nope.sh"]);
    assert_eq!(missing("node tools/x.mjs .", &have), vec!["tools/x.mjs"]);
}

#[test]
fn a_cd_first_is_followed() {
    let have = files(&[("web/package.json", r#"{"scripts":{"build":"vite build"}}"#), ("web/run.sh", "#")]);
    assert!(missing("cd web && npm run build", &have).is_empty());
    assert!(missing("cd web; ./run.sh", &have).is_empty());
    assert_eq!(missing("cd web && npm run deploy", &have), vec!["web/package.json deploy"]);
    assert_eq!(missing("npm run build", &have), vec!["package.json"], "no package.json at the top");
    assert!(missing("cd /tmp && ./x.sh", &have).is_empty(), "a folder Cue can't tell isn't looked at");
}

#[test]
fn what_a_step_tests_for_or_runs_inline_isnt_a_script() {
    let have = files(&[]);
    assert!(missing(super::lands::APP_CHECK, &have).is_empty(), "the window check tests for its script first");
    assert!(missing("node -e 'console.log(1)'", &have).is_empty());
    assert!(missing("python3 -m pytest", &have).is_empty());
    assert!(missing("cargo test && make lint", &have).is_empty());
    assert!(missing("CI=1 npx vitest run 2>&1 | tail -5", &have).is_empty());
}

#[test]
fn deploys_previews_and_releases_are_told_apart() {
    assert_eq!(kind_of("[Deploy] vercel --prod"), "production");
    assert_eq!(kind_of("npm run deploy"), "production");
    assert_eq!(kind_of("vercel"), "preview");
    assert_eq!(kind_of("npm run deploy:preview"), "preview");
    assert_eq!(kind_of("netlify deploy --dir dist"), "preview");
    assert_eq!(kind_of("npm publish"), "release");
    assert_eq!(kind_of("scripts/release.sh 1.2.0"), "release");
    assert_eq!(kind_of("npm test"), "");
}

#[test]
fn the_plan_says_each_steps_command_and_source() {
    let dir = std::env::temp_dir().join(format!("cue-plan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("scripts/check.sh"), "#").unwrap();
    let top = dir.to_string_lossy().to_string();
    let c = json!({ "project": { "lands": { "p": { "check": "command", "check_steps": ["[Check] ./scripts/check.sh"], "after": "command", "after_steps": ["[Install] ./install.sh", "[Deploy] vercel --prod"], "push": "after" } } } });
    let v = plan_in(&c, "p", Place::Repo, &top, false);
    let steps = v["ways"][0]["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3);
    assert_eq!((steps[0]["phase"].as_str(), steps[0]["cmd"].as_str(), steps[0]["from"].as_str()), (Some("check"), Some("./scripts/check.sh"), Some("this Desk's settings")));
    assert_eq!(steps[1]["missing"][0]["path"], "./install.sh");
    assert_eq!(steps[2]["kind"], "production");
    assert_eq!(v["missing"], 1);
    assert!(v["push"].as_str().unwrap().contains("right after"));
    let _ = std::fs::remove_dir_all(&dir);

    // Nothing saved on Cue's own source: the usual steps, said as what they really run.
    let v = plan_in(&json!({}), "cue", Place::Cue, "", true);
    let steps = v["ways"][0]["steps"].as_array().unwrap();
    assert_eq!(steps[0]["from"], "Cue's usual for its own source");
    assert!(steps[0]["cmd"].as_str().unwrap().contains("check-window.mjs"));
    assert!(steps.iter().any(|s| s["cmd"].as_str().unwrap().contains("npx tauri build")));
    assert_eq!(v["missing"], 0, "nothing read where the folder isn't known");
    assert!(v["release"].as_str().unwrap().starts_with("Never"));
}
