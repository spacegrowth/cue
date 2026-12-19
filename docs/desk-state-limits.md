# Desk actions an item's state still refuses (#1783)

Every place Cue refuses, or hides, an action on a Desk item because of the state the item is in. Each limit says
which states, where in the code, what it protects, and a recommendation:

- **Keep**: it protects your work or there's truly nothing to do. Keep it, but the refusal should say why in plain words
  (most already do).
- **Lift**: nothing is lost if Cue lets it through. Most of these are the window hiding a button the hub would accept.

Read from the code as of `a75b6789`. Nothing in the app changes in this item.

State names, as the code has them: `new` (not routed), `queued` (waiting its turn, or for a free copy),
`working`, `needs_you` / `needs_resume` (holder stopped), `finishing` (committing, landing, installing, or stopped on
a question while doing that; `try` = waiting for you to try it before it lands), `to_check`, `done`, `held` (parked,
or paused before it started), `paused` (shown state of a paused item), `dropped`.

## The short list to pick from

| # | Limit | Recommendation |
|---|---|---|
| 1 | Park refused on a done item | **Lift: #1782 does this** |
| 2 | Drop hidden on a done item (the hub and the lead can drop one) | Lift |
| 3 | Give hidden on a parked or paused item (the hub lets your Give take one) | Lift |
| 4 | Looks right hidden while an item waits for its install | Lift, with the button saying it isn't installed yet |
| 5 | Install now refused while the Desk is paused | Lift: your press overrides your own Desk pause |
| 6 | An item's Resume hidden while the whole Desk is paused | Lift: show it, or show why it's hidden |
| 7 | Pause and Park hidden on a closed Desk's items | Lift |
| 8 | The lead's ROUTE / START refused on a parked item, even when you asked | Lift: accept your quoted words, as UNPARK does |
| 9 | The lead's HOLD (code hold) refused on a parked item | Lift |
| 10 | Put it before refused when the item ahead is at work | Keep, but offer "Pause it and start this" |

Everything else below is a **keep**: either it protects work in flight (a commit, an install, a landing, your
check), or there is nothing to do in that state (Resume on an item that isn't paused).

## Your actions in the window

Hub: `desk_item_act` in `src-tauri/src/desk/hub/turn/act.rs:867` → `act_on` → `apply`. Window: the item's buttons and
⋯ menus in `ui/desk/page.js` (`deskMoreItems` :896, `deskRowMoreItems` :925, the page's main buttons :880-893) and
`ui/desk/away.js` (`deskPauseMi`, `deskParkMi` :643-649).

### Park
- **Refused (hub):** done; parked already; already being parked (a landing that isn't at a safe point is parked
  later, not refused). `src-tauri/src/desk/hub/stall/park.rs:92` (`hold`, the match at :95-99).
- **Hidden (window):** done, dropped, parked, being parked. `ui/desk/away.js:649` (`deskParkMi`).
- **Protects:** nothing on done; the other two are no-ops.
- **Recommendation:** **lift for done: being lifted by #1782.** Parked already / being parked: keep as they are
  (nothing to do, and the refusal says so).

### Pause / Resume
- **Pause refused (hub):** done; parked; paused already. `park.rs:153` (`pause`, :155-162).
- **Resume refused (hub):** not paused. `park.rs:182` (`resume`, :185-187).
- **Hidden (window):** Pause on done, dropped, parked (`away.js:646`). Resume on a paused item **while its whole Desk
  is paused** (`away.js:645`). Pause and Park both hidden on a **closed Desk's** items when the page shows what it
  waits on (`page.js:880`).
- **Protects:** done and parked have nothing running to pause; Resume on a non-paused item is a no-op. Resume under
  a Desk pause: what it sends is held until the Desk resumes, so the button would look like it did nothing.
- **Recommendation:** keep the hub refusals (no-ops, said plainly). **Lift** the Desk-paused hide: show Resume, and
  either resume just that item or say "the Desk is paused: it carries on once you resume the Desk". **Lift** the
  closed-Desk hide: parking or pausing an item on a closed Desk harms nothing.

### Drop
- **Refused (hub):** never for your Drop; any state. `act.rs:632` (`drop_item`). The lead's DROP: any state, needs a
  why (`unstick.rs:381`).
- **Hidden (window):** on a done item, in both the item page's ⋯ and its row's ⋯ (`page.js:873`, `page.js:905`,
  `page.js:926`). The item's page also offers Drop only while no session is on it (`page.js:873`, `bare`); with a
  session, Drop is only in its row's ⋯ in the Items list.
- **Protects:** nothing: the hub already drops a done item when the lead asks.
- **Recommendation:** **lift**: show Drop on a done item (two presses, as now), and in the page's ⋯ whether or not a
  session is on it.

### Start now / Start / Resume (one button, `start_now`)
- **Refused (hub):**
  - the machine it would start on already takes its most items at once: refused with the offer to raise the
    limit (#712). `act.rs:540-545`, `act.rs:915-921`. A capacity limit, not a state one.
  - at work and its session is at work on it now ("X is at work on it now"). `act.rs:585-590` (`resume`).
  - on a parked item, Start puts it back where it was (no refusal): `act.rs:72-78`, `park.rs:218`.
- **Hidden (window):** shown only on new, queued, parked, waiting for a free copy, or a session that stopped
  mid-turn. Not on working (session live), finishing, to check, done. `page.js:905-917`, `page.js:928-930`.
- **Protects:** a session mid-turn is not woken a second time onto the same work.
- **Recommendation:** keep. There is nothing to start in the hidden states.

### Start on (which machine)
- **Refused (hub):** once anyone holds it, or done/dropped: "it has started already: it stays where it is".
  `src-tauri/src/desk/hub/landing/remote_item.rs:181-183`.
- **Protects:** a session's work in its folder on one machine isn't stranded by the item pointing at another.
- **Recommendation:** keep. Moving a started item to another machine is a different action (a route to a new
  session there), not this picker.

### Reorder (drag in Up next)
- **Refused (hub):** the whole drag, if any item in the order has started ("has started, so it can't move"), or one
  would sit above the item it waits on. `act.rs:677-698` (`reorder`).
- **Hidden (window):** only new and queued rows can be dragged. `ui/desk/list.js:499` (`deskQMoves`).
- **Protects:** the "waits on" check keeps an item from being put ahead of the work it needs. Started items have no
  queue place left.
- **Recommendation:** keep.

### Put it before…
- **Refused (hub):** it doesn't wait on another item; the item ahead is gone; **the item ahead is at work.**
  `act.rs:716-727` (`put_before`).
- **Hidden (window):** only on a queued item that waits on another (`page.js:912`).
- **Protects:** the item ahead's session isn't stopped mid-work behind your back.
- **Recommendation:** keep, but where it's refused because the one ahead is at work, offer "Pause #x and start this
  now" instead of a dead end.

### Looks right
- **Refused (hub):** commits on its branch that aren't on main ("they're still on its branch. Send it back so they
  land"). `act.rs:871-876`. Otherwise no state check: an item waiting to be tried lands (`try_first.rs:98`).
- **Hidden (window):** shown only to check or waiting to try (`ui/desk/desk.js:141`). Hidden **while it waits for its
  install** (`desk.js:128`, `page.js:883`, `ui/desk/progress.js:67`) and for a few seconds after a Looks right (its
  Undo). Uncommitted files show "Commit to main" in its place (`desk.js:136`, `ui/desk/c_item.js:141`).
- **Protects:** the unlanded-commits refusal keeps work from being closed while it isn't on main: that would lose it.
  The install-wait hide is there because there's nothing installed to try yet.
- **Recommendation:** keep the unlanded-commits refusal. **Lift** the install-wait hide: show Looks right, worded
  "Looks right (not installed yet)", for when the change is clear without trying it.

### Undo / Reopen on a done item
- **Refused (hub):** not done ("nothing to undo"); done by your pick and its build item still exists.
  `act.rs:263-271` (`reopen`), `act.rs:353-365` (`can_send_back`).
- **Protects:** a picked option's build item carries it on; reopening the pick under it would leave two items doing
  the same thing.
- **Recommendation:** keep; the refusal names the build item. Drop that item first to reopen.

### Send back
- **Refused (hub):** nobody holds it; no words on an item that isn't done; done by your pick with its build still
  there. Sent back while its install runs: held until the install ends, not refused. `act.rs:293-294`,
  `act.rs:353-365`, `act.rs:62-64`.
- **Hidden (window):** shown on items to check, waiting to try, waiting for install, and on a stopped landing's bar
  (`page.js:883`, `page.js:743`, `page.js:772-795`). At work, your words go as a note instead.
- **Protects:** an install in progress isn't cut off; nobody holding it means there's no session to send it to.
- **Recommendation:** keep.

### Install now / Skip install
- **Refused (hub):** not waiting for an install; **Install now while its Desk is paused** ("it installs once you
  resume"). `src-tauri/src/desk/hub/landing/steps_queue.rs:374-387`, `act.rs:240-244`.
- **Hidden (window):** only on an item waiting for its install (`desk.js:257-260`).
- **Protects:** the Desk pause you set.
- **Recommendation:** keep "not waiting". **Lift** the Desk-paused refusal: you pressing Install now on one item is
  clearer than the Desk-wide pause you set earlier.

### Run the landing again / Review without landing again / Clear and land
- **Refused (hub):** not finishing, or not stopped on a question; its pull request is open for review; its work isn't
  on main yet (Review); nothing of Cue's in the main folder, or those files changed since (Clear and land).
  `src-tauri/src/desk/hub/landing/install.rs:96-103`, `install.rs:157-162`, `clear_land.rs:82-94`.
- **Protects:** a landing in progress, a PR someone is reviewing, and your own edits in the main folder.
- **Recommendation:** keep.

### Give (to a session)
- **Refused (hub):** done ("it's done"). Parked: refused only for the lead; your Give takes a parked item and clears
  the park. `src-tauri/src/desk/hub/turn/route.rs:930` (`give_to`, :943-949).
- **Hidden (window):** on done, **parked**, **paused**, and any item someone holds. `page.js:887`.
- **Protects:** done: nothing is left to do on it (Reopen is the way back).
- **Recommendation:** keep for done. **Lift** for parked and paused: the hub already accepts your Give there.

### The way it lands
- **Refused (hub):** done; to check; being checked; waiting to try; past its commit / landing line.
  `src-tauri/src/desk/hub/turn/way.rs:11` (`too_late`).
- **Protects:** a check or a landing that already ran by the old way.
- **Recommendation:** keep.

### Notes to its holder
- **Refused (hub):** never for yours. With nobody holding it, or done or dropped, the window sends it to the lead
  (`ui/desk/act.js:100`).
- **Recommendation:** nothing to change.

## The Desk lead's lines (what it can't do for you)

Several of your complaints about "Cue won't let it" come from here: the lead tries, Cue refuses, the lead tells you
it can't. All in `src-tauri/src/desk/hub/stall/unstick.rs` unless named.

| Lead line | Refused states | Where | Protects | Recommendation |
|---|---|---|---|---|
| Any of these on a done item (except DROP, TAKE COPY) | done | `unstick.rs:54-56` | nothing to do | keep |
| ROUTE | parked; done; finishing while committing / installing | `route.rs:652` (`unroutable`), `route.rs:380` (`route_under_way`) | parked: only you start it; under way: a commit or install in progress | keep done and under way. **Lift parked when you asked**: accept your quoted words, as UNPARK does |
| ROUTE back to its holder while finishing stopped | no why given | `route.rs:674` (`unfinish`) | the holder knowing what to fix | keep |
| START | parked; paused; anything not queued | `unstick.rs:273` (`start`, :278-291) | parked as above | **lift parked when you asked** (same as ROUTE) |
| UNPARK | not parked; your words don't ask for it | `unstick.rs:337-357` | your park being yours | keep (it already takes your quoted words) |
| CLOSE / LOOKS RIGHT on an item to check | no message of yours asking for it | `unstick.rs:439` (`close_checked`), `unstick.rs:63` | your check being yours | keep |
| LOOKS RIGHT on anything else | not finishing | `unstick.rs:88` (`looks_right_early`) | nothing to close | keep |
| CLOSE while committing or installing | finishing: commit / build / install | `unstick.rs:105-119` | the commit or install | keep |
| TAKE COPY | waiting to try; in the landing line; its session at work in it | `unstick.rs:174-186` | work in flight | keep |
| LAND FIRST / COPY FIRST | not in the landing line / not waiting for a copy | `unstick.rs:226-228`, `:254` | nothing to move up | keep |
| PAUSE / RESUME / PARK | as yours, above | `park.rs` | as yours | as yours |
| DROP | no why given | `unstick.rs:381-384` | you seeing why | keep |
| NOTE | done | `route.rs:527`, `route.rs:600` | a finished item restarted on old work | keep |
| MOVE (to another Desk) | done; finishing; a feature with open pieces; a copy of a different repository | `src-tauri/src/desk/move_desk.rs:55-69` | a landing in progress; the copy's work | keep |
| HOLD (code hold) | done; parked | `src-tauri/src/desk/holds.rs:146-151` | done: nothing to hold for | keep for done; **lift parked**: a parked item's work still exists and can clash |

## The remote path (items on another machine)

Items on another machine go through the same `desk_item_act` and lead lines above. There is no separate state check
for them, except:

- **Start on** refuses a started item (above).
- One landing at a time on each machine (`src-tauri/src/desk/hub/landing/lands_on.rs`): a wait, not a refusal.
- The socket refuses answering a Desk card from outside the window (`src-tauri/src/server/mod.rs:362`): about who
  answers, not item state.

## Next steps

Each lift above is a small change on its own. Pick the ones to lift; each becomes its own item.
