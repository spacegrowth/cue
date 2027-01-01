# Connection drops (#2126)

What Cue does when a connection goes, for every kind of drop against everything it does, with the test that keeps it
so. Tests are in `src-tauri/src/testing/tests/` unless a path says otherwise; `drops::x` is `drops.rs`, test `x`.

## The rules

1. What is down is named, and told apart: **This Mac is offline**, **Can't reach Claude** (or Codex), **box has no
   internet**, **Lost the connection to box**. Until it's known: **No connection**. Cue looks (`reach.rs`): one small web
   request to the agent's service and, when that fails, to two sites that are always up, from where the agent runs.
2. One quiet line on the session, its card and its item, which clears itself. No card, no notification, nothing to its
   Desk's lead, its loop or its crew's lead.
3. Nothing lost, sent twice or run twice. An agent gives up after its own tries; its session then waits, and Cue sends it
   on **once** ("Carry on where you stopped: the connection is back."). Your own message, or Stop, ends the wait.
4. Looks slow down (5 s up to 1 min, one for everybody who waits at the same place), and everything that waits tries at
   once when this Mac's network changes or it wakes.
5. Retrying isn't working or thinking, and out of reach isn't stopped, failed or stuck.
6. A service that answers with its own failure (overloaded, error 500) is waited out by time alone, and given up on,
   for you, after 8 times spread over about an hour and a half. A limit, a sign-in or a refused request is never a drop.

## What was wrong

| Before | Now |
| --- | --- |
| A session whose agent gave up (about 3 min offline) ended as "Stopped trying": a card and a notification each, its lead and loop told, and it never went on | Waits quietly, goes on by itself once |
| "No connection", whatever was down | Says which: this Mac, the service, or that machine |
| A helper, crew member or item silent for want of a connection was called stuck, and the lead told to step in | Not stuck while there's no way through, nor until a quiet spell has passed after it's back |
| This Mac offline: every other machine was "not answering", new work said so to the lead, a stand-in lead started, and after 30 min you were asked to move the item | Said as this Mac being offline; nobody asked, no stand-in, items start once by themselves |
| A pull request or push with no connection stopped the item and asked you; a push after landing was never tried again | Waits in the line, tried each minute and at once on a network change; kept over a restart |
| A DONE on a machine that couldn't push asked you after 3 tries | Waits as long as it takes |
| MCP servers that failed in the drop stayed failed until you reconnected them | Reconnected when it's back, in waiting and idle sessions |
| An answer given while its machine was cut off was asked again after Cue restarted | Goes once the machine is back |
| A pause that had grown to minutes was sat out after waking or changing network | Tried at once |
| git's own line naming the cause was dropped from what you saw; on another machine, all of git's words were | Kept |
| A Desk's lead and a loop treated the drop as a failed turn | Their turn goes on once it's back |

## The table

Kinds of drop: **A** this Mac offline · **B** the agent's service down or failing · **C** slow or flapping · **D** the
link to a machine cut (seconds, minutes, hours) · **E** that machine without internet, the link fine · **F** sleep and
wake · **G** change of network · **H** Cue restarted meanwhile · **I** two machines at once.

| What Cue does | Drops | What happens | Kept by |
| --- | --- | --- | --- |
| A reply under way, its agent still trying | A B E | Its line names what's down and the try | `drops::what_is_down_is_named_this_mac_the_service_or_that_machine`, `drops_machines::a_machine_that_lost_its_own_internet_is_named_…`, `retrying::*` |
| A reply under way, its agent gave up | A | Waits an hour with nothing said, goes on once | `drops::the_internet_gone_here_for_an_hour_…`, `drops::down_for_ten_hours_few_are_sent_…` |
| | B | Waited out, slower each time, then yours | `drops::a_service_that_keeps_failing_…`, `agent_gave_up::*` |
| | C | Few carry-ons, never a stream | `drops::a_flapping_link_sends_few_carry_ons` |
| | D | Nothing sent till the link is back, then once | `drops_machines::a_link_cut_for_seconds_minutes_or_hours_…` |
| | E | Only that machine's sessions wait | `drops_machines::a_machine_that_lost_its_own_internet_…`; real machine: `desk_e2e::second_machine::it_loses_its_own_internet_while_cue_still_reaches_it` |
| | F | On within seconds of waking, once | `drops_machines::asleep_for_a_night_…` |
| | G | Looked at again at once | `drops::a_change_of_network_or_waking_looks_again_at_once` |
| | H | Still waits, still goes on once, not "cut" | `drops::cue_restarted_while_it_waits_still_carries_it_on_once` |
| | I | Each as its own comes back | `drops_machines::two_machines_away_at_once_…`, `machine_away_at_start::two_machines_away_…` |
| A reply there, the link cut | D H | Heard in order, once, when it's back | `machine_away_at_start::*`, `desk_setups::machines::*` |
| A terminal session | A | Waits too; the carry-on is typed once | `drops::a_terminal_session_waits_too_…` |
| The carry-on never taken | A C | Not sent again and again | `drops_machines::a_carry_on_that_is_never_taken_…` |
| Sending and queued messages | A | Your message goes, once, in place of the carry-on | `drops::a_message_you_write_while_it_waits_…` |
| | D H | Kept, goes once under its own id | `machine_away_at_start::what_you_wrote_to_it_while_its_machine_was_away_…` |
| | D H, this Mac | The same, in order, files too; its agent gone or its host not answering: says it didn't go, with Send again (#2177) | `sent_in_the_drop::*` |
| A question put to you while it waits | A | You answer it, it waits on, and goes on once | `drops_machines::a_question_that_comes_while_it_waits_is_answered_and_it_waits_on` |
| Files | A | Go with your message, once | `drops_machines::a_file_sent_while_it_waits_…` |
| | D | A copy cut midway says so and leaves nothing half there | `uploads::a_machine_that_drops_mid_copy_says_so_and_types_no_path` |
| What the session, card and item say | A B E | The same line everywhere, counted as not working | `drops_desk::an_item_whose_session_has_no_connection_…`; window: `retry-line`, `stuck-counts` |
| | D | "Lost the connection to box"; offline here, "This Mac is offline" | window: `retry-line`; `drops_machines::a_machine_out_of_reach_only_because_this_mac_is_offline_…` |
| Stop during a retry or the wait | A | Ends it; nothing sent when it's back | `drops::stop_while_it_waits_…`, `retrying::*` |
| Background agents | A B E | Not stuck | `drops::background_agents_silent_for_want_of_a_connection_…` |
| Crew | A | Its row says what's down, its lead isn't told | `drops_desk::a_crew_member_with_no_connection_…` |
| Loops | A | The round goes on with its lead | `drops_machines::a_loops_round_waits_…` |
| Questions and permissions | A | One card, answered once | `drops_machines::a_question_asked_before_the_drop_…` |
| | D H | Your answer isn't asked for again | `machine_away_at_start::what_you_answered_while_its_machine_was_away_…`, `a_question_it_asked_meanwhile_is_one_card` |
| DONE | A | Heard as ever once it's back | `drops_desk::an_item_whose_session_has_no_connection_…` |
| | D | Waits, "Machine not answering", lands once | `desk_remote::a_machine_that_doesnt_answer_at_done_…` |
| | E | Waits to be pushed, however long | `drops_machines::a_done_on_a_machine_with_no_internet_…` |
| Landing and pull requests | A | Waits in the line, opens by itself | `drops_desk::a_pull_request_with_no_connection_…` |
| Pull request checks | A | Says no connection, read again when it's back | `drops_desk::an_open_pull_request_that_cant_be_read_…` |
| Push | A H | By itself, over a restart, once | `drops_desk::a_push_after_landing_…` |
| A push you said yes to | A | Only what you said yes to; more landed since, you're asked again | `drops_desk::a_push_you_said_yes_to_…` |
| Starting a session | A | Keeps its first message and goes on with it | `drops_machines::a_session_started_with_no_connection_…` |
| Starting an item on a machine | A | Waits, the machine not blamed, starts once | `drops_machines::with_this_mac_offline_an_item_for_a_machine_…` |
| | D H | Waits, starts once | `desk_machine_away::*` |
| The lead's own chat | A | Waits; what its Desk has for it is told once it can hear | `drops_desk::a_lead_with_no_connection_…` |
| | A | A crew report it had taken isn't sent again; its answer is still your chat's | `desk_lead_error_crew::a_crew_report_taken_before_the_connection_went_is_answered_once_its_back` |
| | A, lead on a machine | No stand-in | `drops_machines::with_this_mac_offline_a_lead_on_a_machine_…` |
| | D | A stand-in, the Desk handed back after | `desk_remote_lead::a_lead_whose_machine_drops_…` |
| MCP servers | A | Reconnected when it's back; one waiting for a sign-in left alone | `drops::mcp_servers_that_went_with_the_connection_…` |
| Usage and limits | A | A limit that resets offline goes on once it's back | `drops::a_limit_that_resets_with_no_connection_…` |
| | A | A limit or a sign-in is never taken for a drop | `drops_machines::out_of_usage_and_a_sign_in_…` |

Drops are only ever played: a stand-in for the network (`testing/net.rs`), git pointed at a closed port, and a Linux
container taken off its network (`scripts/test-desk-e2e.sh`). No test touches this Mac's network or a real machine.

## What the add-on's screens need

- A session's `retry.label` is the line to show ("This Mac is offline", "Can't reach Claude", "box has no internet"). With
  `retry.attempt` 0, show for how long (`retry.since_ms`) in place of the try.
- `no_link.held`: it waits and goes on by itself. Say so, with Stop, and never as working.
- `offline` in the state: this Mac has no internet. Say that in place of "not answering" for any other machine.
- An item's `finish.wait` and `finish.pushed` may now say it waits for the connection: plain words, nothing to press.
