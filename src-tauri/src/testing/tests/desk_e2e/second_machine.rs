//! The Desk kinds with another machine, on a real one (#2121): a Linux container with a small disk of its own, its
//! sessions run there by Cue's cue-host over real ssh. The days are desk_setups/machines.rs's own, each step looked at
//! as you'd see it; desk_setups/real.rs makes the machine. Only ever a container: on a machine of your own
//! (`--machine`) scripts/test-desk-e2e.sh leaves these out, as they fill its disk and cut its network.

use super::super::desk_setups::real;

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn a_whole_day_with_the_sessions_there() {
    real::sessions_there_a_whole_day();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn a_whole_day_with_the_lead_there() {
    real::lead_there_a_whole_day();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn a_whole_day_with_the_folder_there() {
    real::folder_there_a_whole_day();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn the_lead_and_sessions_there_and_it_goes_away_and_fills_up() {
    real::lead_and_sessions_there_which_goes_away();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn this_mac_and_it_both_ticked_and_it_goes_away_and_fills_up() {
    real::both_ticked_which_goes_away();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn the_folder_there_and_it_goes_away_and_fills_up() {
    real::folder_there_which_goes_away();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn it_goes_away_right_after_a_done() {
    real::gone_right_after_a_done();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn work_lands_there_by_telling_the_lead_and_back_here() {
    real::work_lands_there_and_back_here();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn the_lead_moved_there_for_the_first_time() {
    real::the_leads_first_move_there();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn the_lead_moved_here_and_back_there() {
    real::the_lead_moves_here_and_back_there();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn cue_restarted_while_it_is_away() {
    real::cue_restarted_while_it_is_away();
}

#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn it_loses_its_own_internet_while_cue_still_reaches_it() {
    real::it_loses_its_own_internet();
}
