# Try first (#1483) and Open preview (#1484): live test report

A live run of the two features in Cue's real window, driven over WebDriver, for Desk item #1499. "Try first" is the
way of landing whose "When do you check?" is "Before it lands". "Open preview" is the button an item's page gets
from its session's `PREVIEW: #id <port>` line. Nothing in the product was changed for this run.

## How it was run

- Journey: `tests/e2e/journeys/desk-try-preview.test.js`, run with
  `tests/e2e/run.sh journeys/desk-try-preview.test.js`. The run used the e2e debug build of this branch, which has
  both commits (b1f90a28 and 59003a80).
- The Cue in the test was private. It had its own CUE_HOME, HOME and TMUX_TMPDIR under `/tmp/cue-e2e.XXXX`, and it was
  quiet with its window hidden. The real Cue app, its socket and its data folder were never touched.
- The test made a throwaway git project and started a Desk on it with New Desk → Start Desk. It gave the Desk's own
  way a check step (`echo c >> checked && test ! -f broken`) and a step after landing (`echo a >> after`), so the
  test can count how often each one ran.
- **Every lead and holder line was scripted.** The lead and the holders ran as hosted sessions through Cue's real
  stream-json transport, but the `claude` on PATH was a stand-in. The test wrote each line those sessions said
  (`ITEM`/`ROUTE`, `LANDS`, `DONE` + `CHECK`, `PREVIEW`), and the stand-in answered the lead's other messages with
  "OK.". No real Claude Code session ran, so no path had a real lead. A real `claude` under the private HOME would need
  your sign-in, and its runs could not be kept short or repeatable.
- Clicks in the window were real WebDriver clicks and keys: the settings box, the lead's Yes/No card, Looks right,
  and Send back with its box. The exceptions are listed in the table.
- Open preview: the test called `deskPreviewLook`, which is what the button runs (`desk_preview`), instead of clicking
  the button. A click would open your real browser.
- The table below is from the final run. Every screenshot in `try-first-preview/` comes from that run. A test run
  keeps its screenshots in its own folder; `CUE_REVIEW_SHOTS=1` writes them here instead, to refresh these.

## Results

| Path | What was done | Result | Screenshot |
|---|---|---|---|
| a | Settings box → How does it land? → "When do you check?" → Before it lands (a click). It saved by itself. The setting read `finished` before the click and `before` after it. | PASSED | [box](try-first-preview/a-settings-box.png), [picked](try-first-preview/a-before-picked.png), [saved](try-first-preview/a-saved.png) |
| b | The lead says `LANDS: check first -> finished`. A Yes/No card shows in its chat. No → Send answer: the card goes and the setting stays `before`. The same line again → Yes: it saves `finished`. `-> before` → Yes: it saves `before` again. No fallback was needed. | PASSED | [card](try-first-preview/b-lead-asks.png), [after No](try-first-preview/b-after-no.png), [after Yes](try-first-preview/b-after-yes.png) |
| c | The lead files "Header jumps" and routes it to a new session, which gets its own copy (desk-1). The holder writes a.txt and says DONE. The item is checked once, then waits "Ready to try · not on main yet". Main and the step after are untouched. | PASSED | [item](try-first-preview/c-waits-to-try.png), [Desk](try-first-preview/c-desk-not-on-main-yet.png) |
| k1 | The holder says `PREVIEW: #1 <port>` for a local http server the test started. `desk_preview` reports it answering, the page shows Open preview, and the item still waits to try. | PASSED | [Open preview](try-first-preview/k-open-preview-this-mac.png) |
| k2 | The test stops the server. `desk_preview` reports it not answering, and the page shows "Preview stopped" with "Ask it to start again". | PASSED | [stopped](try-first-preview/k-preview-stopped.png) |
| e | The item page's Send back button, its box typed into, then Enter. The item goes back to working on the same copy, and the holder gets the words. DONE again → it waits to try again on the same copy, and main is untouched. | PASSED | [box](try-first-preview/e-send-back-box.png), [sent back](try-first-preview/e-sent-back.png), [waits again](try-first-preview/e-waits-again.png) |
| i | The private Cue quits (SIGTERM) and starts again while the item waits. It still waits "not on main yet", and main is untouched. | PASSED | [after restart](try-first-preview/i-after-restart.png) |
| d | Looks right (button). It lands on main as "Header jumps (#1)" with a.txt as sent back. Its step after ran once. It is done, and no check ran again (2 checks before and 2 after). | PASSED | [done](try-first-preview/d-landed-done.png) |
| k3 | After landing, the test starts the app again on the same port. The done item's page has no Open preview and no "Preview stopped". By design, the preview is not offered once an item is done. | PASSED | [after landing](try-first-preview/k-after-landing.png) |
| g | Two more items, each on its own copy (desk-1 and desk-2), say DONE. Both wait to try, and the Desk says "2 waiting to land". | PASSED | [two waiting](try-first-preview/g-two-waiting.png) |
| f | Main gets a commit (other.txt) while "Footer gap" waits → Looks right. It is checked again, lands on top of that commit, and is done. | PASSED | [landed](try-first-preview/f-brought-up-landed.png) |
| h | Main changes c.txt while "Menu flicker" (which also writes c.txt) waits → Looks right. It clashes and goes back to working, and its holder is told to merge main and settle. The scripted holder commits its work, merges main, settles and says DONE. It waits again with "changed since you looked". | PASSED | [sent back](try-first-preview/h-clash-sent-back.png), [changed since you looked](try-first-preview/h-changed-since-you-looked.png) |
| j | On the same Desk: settings box → "When do you check?" → Once it's finished (a click). | BROKE (L1) | [box](try-first-preview/j-settings-box.png), [picked](try-first-preview/j-finished-picked.png), [not saved](try-first-preview/j-not-saved.png) |
| k (another machine) | Open preview carried from another machine. | NOT RUN | (none) |

**Another machine: not run live.** The only safe machine the harness could reach is a container from the desk_e2e
image (`scripts/test-desk-e2e.sh`, Docker through colima). That harness is a Rust test suite with its own Cue hub. It
is not this WebDriver window, and joining the two would mean building cue-host for Linux and registering a machine
in the private Cue, which this item didn't cover. The carried port (`moved`) is covered headless in
`src-tauri/src/testing/tests/desk_preview.rs`.

## Findings

### L1: "Once it's finished" picked in the settings box does not save (fixed, #1504)

- Steps: (1) Use a Desk whose own way is set to "Before it lands" (set by path a, then by the lead's LANDS line in b,
  and used by items since). (2) Open the Desk's Settings → How does it land? (3) Under "When do you check?", click
  Once it's finished.
- Expected: the change saves at once, as the box says ("Each change saves at once, with Undo") and as the opposite
  change did in path a. The Desk's own way then lands at DONE and runs its step after.
- Actual: "Once it's finished" shows as picked in the box. Thirty seconds later the Desk's setting in the window
  (`deskOf(desk).lands.set.check_first`) still reads `before`, and it still does after the box's Close. No Save
  button or confirm question showed. In the same run, the same click on "Before it lands" (path a) saved by itself
  within 15 s. Earlier runs set the same value through `desk_lands_set` directly instead of through the box. That
  saved, but the next item landed and its step after landing did not run. Its header said "Not checked before it goes
  in", so the Desk's check and after steps looked lost. Treat that half as unconfirmed: it came from a direct call,
  not from the window.
- Screenshots: [picked, not saved](try-first-preview/j-not-saved.png), [box](try-first-preview/j-finished-picked.png).

### L2: Two rows drawn on top of each other in Done today (and earlier under Not on main yet)

- Steps: land two items on a Desk (paths d and f), then look at the Desk's Done today column.
- Expected: one row each for "Header jumps" and "Footer gap".
- Actual: both titles and both "took … · landed …" lines sit in the same place, overlapping and hard to read. An
  earlier run showed the same kind of overlap with three items waiting: the "NOT ON MAIN YET · try it · Looks right
  lands it" label was drawn over the first row's title.
- Screenshot: [Done today overlap](try-first-preview/h-changed-since-you-looked.png) (bottom right).

### L3: The item page's bar says "Ready to check" for an item that is not on main

- Steps: an item on a try-first way says DONE and waits (path c).
- Expected: the page's bar names the same state as its row: "Ready to try · not on main yet".
- Actual: the row and the Desk say "Ready to try · not on main yet", but the item page's bar says "Ready to check ·
  Nothing to try …". The "Waiting on you" band above both says "done · ready for you to check". With an item that
  isn't on main yet, "check" reads as if it had landed.
- Screenshots: [item page](try-first-preview/c-waits-to-try.png), [after restart](try-first-preview/i-after-restart.png).

### L4: The lead's question about When you check shows the same "Now" and "After"

- Steps: the lead says `LANDS: check first -> finished` (path b).
- Expected: the card's Now / After lines show what changes: checked before it lands → lands, then you check.
- Actual: both lines read "Then into the project, then deploys. Nothing goes to GitHub." Only the question's title
  says what changes.
- Screenshot: [card](try-first-preview/b-lead-asks.png).

### Notes (not counted as breaks)

- Path h: when the clash message came, the item's work sat in its copy uncommitted (`?? c.txt`). The Desk commits it
  as it lands. The message says "merge main into desk/3, settle the clash there". A holder that merges as told
  without committing first gets git's "untracked file would be overwritten" error, not a clash. The scripted holder
  committed first.
- A holder's DONE without a `CHECK:` line is asked again for one ("its check line needs another go"). The scripted
  holders send one with each DONE.

- Open preview on this Mac after landing: the item's page offers no preview, but nothing stops the app its session
  started, and its copy is removed while that app may still be running from it. Cue only lets go of ports it carried
  itself, so this matches the design; noted in case "after landing" should mean more.
- A clash settled by keeping exactly main's version lands as an empty commit ("Footer moves (#2)" with no files) and
  is marked done (seen in the automated case for path 6b below).

## Known failing

None. Path j was listed in `KNOWN_FAILING` with L1 until #1504 fixed it: the Desk's view sent its ways only inside
`set`, and the window read them from `ways`, so Settings showed the Desk's own way as "Once it's finished" whatever
was saved, and picking that was no change. The view sends `ways` and `way_default` too now
(`desk_check_first::once_its_finished_picked_in_settings_on_a_desk_that_checks_before_it_lands_is_saved`). Every
path must pass.

## Automated cases

Headless World tests (a real hub, real git, stand-in sessions), run in every full run with the other Rust tests, and
one desk_e2e case on a real Linux machine (the full run's "desk e2e" step). All World cases pass; no automated case
is known failing, since L1–L4 are in the window, which these don't drive.

| # | Path | Test | Result |
|---|---|---|---|
| 1 | Two ways on one Desk: "once it's finished" lands, runs its step after and goes to check; "before it lands" keeps waiting, and Looks right lands it on top, checked again | `desk_try_matrix::beside_a_way_that_checks_once_finished_one_lands_and_the_other_still_waits_to_try` | pass |
| 2 | Looks right lands it, then runs its steps after | `desk_check_first::looks_right_lands_it_runs_its_steps_after_and_its_done` | pass |
| 3 | Send back returns to the same copy | `desk_check_first::send_back_takes_it_to_its_session_on_the_same_copy_and_its_done_waits_again` | pass |
| 4 | Main moves while waiting: brought up to date, checked again | `desk_check_first::main_moved_while_it_waited_is_brought_up_checked_again_and_landed` | pass |
| 5 | Two waiting at once (items at once 1): both hold copies, neither counts, a third still starts; each lands on its own Looks right, the second on top, checked again | `desk_try_matrix::two_waiting_to_try_hold_their_copies_past_items_at_once_and_each_lands_on_its_own_looks_right` | pass |
| 6 | A clash on the bring-up | `desk_check_first::a_clash_after_looks_right_goes_back_and_comes_back_changed_since_you_looked` | pass |
| 6b | The second of two waiting clashes once the first lands; settled, it waits "changed since you looked", then lands | `desk_try_matrix::the_second_of_two_waiting_clashes_once_the_first_lands_and_comes_back_changed_since_you_looked` | pass |
| 7 | A restart while waiting | `desk_check_first::waiting_to_try_survives_a_restart_and_looks_right_then_lands_it` | pass |
| 7a | Two waiting across a restart | `desk_try_matrix::two_waiting_to_try_survive_a_restart_and_each_lands_on_its_looks_right` | pass |
| 7b | Looks right said, then a restart before its landing ran: your yes kept, it lands, not checked again | `desk_try_matrix::looks_right_said_then_a_restart_before_its_landing_ran_still_lands_it` | pass |
| 8 | The lead proposes "before it lands": a Yes/No card; its line alone and No save nothing; Yes saves it; the next DONE waits to try | `desk_try_matrix::the_leads_check_before_it_lands_is_a_yes_no_card_saved_only_on_yes` | pass |
| 9a | Open preview on this Mac while waiting, then none once landed | `desk_try_preview::open_preview_on_this_mac_while_it_waits_to_try_and_none_once_it_landed` | pass |
| 9b | Open preview from another machine (carried to a port here) while waiting; landed on Looks right; carried port let go | `desk_try_preview::open_preview_from_another_machine_while_it_waits_to_try_then_let_go_once_it_landed` | pass |
| 9c | On a real Linux machine: Try first on an item held there, its app previewed before landing, landed on Looks right, carried port let go | `desk_e2e::bug_1499_try_first_on_an_item_held_on_the_machine_waits_opens_its_preview_then_lands_and_lets_it_go` | compiles; not run here |

The rest of `desk_check_first` (pull request Desk, the lead's LOOKS RIGHT needing your word, an item queued after, a
drop, a failed check after your yes, a failed step after) still passes.

**9c, and the live run's other-machine preview, could not run on this Mac.** Both need a Linux machine: Docker through
colima for a container (`scripts/test-desk-e2e.sh`), or an ssh machine (`--machine <alias>`). This Mac has neither:
Docker's app isn't installed (its `docker` link points at nothing), colima isn't installed, and no ssh machine is
set up. 9c runs in the full run's "desk e2e" step wherever Docker is, and in the nightly run on a real machine.
