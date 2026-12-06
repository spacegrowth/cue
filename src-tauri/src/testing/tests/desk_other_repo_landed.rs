//! An item in another repository worked on a machine (#1454): Cue's marker of the latest main there
//! (`refs/cue/landed/<main>`, desk/hub/landing/lands_on.rs) is that repository's own main, whatever is sent to its
//! holder, never the Desk's. With the Desk's main, which shares no history with it, its DONE's word check read the
//! repository's whole history instead of the item's own commits.

use super::desk_commit::{ends, item};
use super::desk_other_repo::{desk_routing_in, holder_in, second_on_box, second_repo};
use super::desk_remote::note_from_lead;
use super::team::{git, main_repo};
use crate::testing::World;

#[test]
fn a_note_to_an_item_in_another_repo_on_a_machine_keeps_that_repos_own_main_there_and_it_lands() {
    let w = World::new();
    let dir = main_repo(&w);
    let second = second_repo(&dir);
    let (there, _ssh) = second_on_box(&w, &second);
    let route = format!("ROUTE: #new -> new | repo: {{repo}} | on: box | in: {} | why: its code is there", there.display());
    let (dir, second, project, _, _) = desk_routing_in(&w, &dir, &second, &route);
    let (id, h, cwd) = holder_in(&w, &project, "Login screen");
    let landed = || git(&there, &["rev-parse", "refs/cue/landed/main"]).trim().to_string();
    let second_main = git(&second, &["rev-parse", "main"]).trim().to_string();
    assert_eq!(landed(), second_main, "started from the second repository's main");
    // Anything more sent to its holder there brings that machine up to the latest main first (#1159): its own.
    note_from_lead(&w, &id);
    assert_ne!(landed(), git(&dir, &["rev-parse", "HEAD"]).trim(), "never the Desk's own main in another repository");
    assert_eq!(landed(), second_main, "still the second repository's main");
    std::fs::write(cwd.join("app/login.rs"), "fn login() {}\n").unwrap();
    git(&cwd, &["add", "app/login.rs"]);
    git(&cwd, &["commit", "-q", "-m", "login"]);
    let sha = git(&cwd, &["rev-parse", "HEAD"]).trim().to_string();
    ends(&w, &h, &format!("Built.\nDONE: #{id} | branch: desk/{id} | commit: {sha}"));
    w.advance(1000);
    w.settle();
    assert_eq!(git(&second, &["rev-parse", "main^"]).trim(), second_main, "one commit on the second's main line");
    assert_eq!(item(&w, &project, "Login screen")["state"], "to_check");
}
