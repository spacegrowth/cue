//! One person, one Mac.

use super::day::whole_day;
use super::rig::{Setup, CHECK, DEPLOY};
use serde_json::json;

#[test]
fn alone_on_main_with_no_pull_requests() {
    whole_day(Setup::alone("Alone on main"));
}

#[test]
fn with_a_check_and_a_deploy_after_landing() {
    whole_day(Setup { lands: json!({ "check": "command", "check_steps": [CHECK], "after": "command", "after_steps": [DEPLOY] }), ..Setup::alone("A check and a deploy") });
}

/// The same Desk, its check and its deploy asked for in the lead's chat and not in New Desk.
#[test]
fn with_a_check_and_a_deploy_set_by_telling_the_lead() {
    let by_chat = &[
        "LANDS: check -> command | steps: [Tests] echo run >> {home}/checked; ! grep -rq BROKEN --exclude-dir=.git . | why: you asked",
        "LANDS: after -> command | steps: [Deploy] test ! -e {home}/deploy-down && echo out >> {home}/deployed | why: you asked",
        "LANDS: at once -> 5 | why: you asked",
        "LANDS: install after -> 15 | why: you asked",
        "LANDS: who commits -> I do | why: you asked",
    ];
    whole_day(Setup { by_chat, ..Setup::alone("Set up by chat") });
}
