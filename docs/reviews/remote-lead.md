# A Desk's lead on another machine (#1719)

The Desk stays on this Mac: its folder, its items' copies, landing, holds and the Inbox. Only the lead, the session
that routes and reviews, runs on another machine. That is different from a Desk made for a folder on another machine
(#1020, `DeskSpace.machine`): that one has no folder here and lands there. The two settings are independent; a Desk
can have both (its lead then runs where its folder is, as today).

## What's saved

`DeskSpace.lead_machine`: the machine the lead runs on, "" for this Mac (the default; nothing changes for it). The
lead runs in the Desk's clone there (`machine_folders[lead_machine]`, the folder item sessions there use; downloaded
first by `remote_setup.rs` when it isn't there yet). Saved with the Desk (desk_spaces' JSON, no migration).

`DeskSpace.stand_in`: the lead that's away (its id, name, machine, why) and the stand-in running here, saved with the
Desk so a restart still hands back. `DeskRun.lead_asked` / `lead_moving` (not saved): when each Desk last asked its
lead's machine, and Desks whose stand-in is starting or handing back (one at a time).

## Every place that assumes the lead is on this Mac

| Place | What it assumes | For a lead elsewhere |
|---|---|---|
| `desk/hub/core/view.rs` `desk_folder` | A Desk without a space goes by its lead's folder, and only when the lead is here | Desks with a space (every Desk made since #1020) go by `DeskSpace.folder`, never the lead's: a remote lead changes nothing. The spaceless fallback stays (a lead there has no folder here: the Desk then goes by its project, as before) |
| `desk/holds.rs` `repo_key` | Keyed by `desk_folder` | Same as above: the Desk's folder here, so holds stay on this Mac's repository |
| `desk/hub/lead/mod.rs` `start` (where a new lead starts) | A new lead starts in the Desk's folder here | Given no folder, it asks `desk_lead_start_place`: the lead machine's clone (downloaded first when missing), started with `machine:`; the Desk's folder here while a stand-in runs |
| `desk/hub/lead/run.rs` `desk_lead_candidate` | A lead must be a session of the Desk's project (by its folder's name) | The away lead a stand-in runs for is always taken back, whatever its clone there is called |
| `desk/hub/lead/mod.rs` `set_lead` | Tells the lead it replaces that it no longer runs the Desk | Not the away lead when a stand-in takes over (it's told on its return instead) |
| `desk/hub/landing/copies.rs` | Helper copies of a lead's crew are cleared only when the lead is here (`origin.machine` empty) | Kept that way: the crew of a lead elsewhere works in copies on its machine, which this Mac never removes. The Desk's old-copies sweep goes by the Desk folder, not the lead |
| `desk/hub/landing/*` (landing, install, PR) | Run on the Desk's folder here, or the item's landing machine | Unchanged: landing never looks at where the lead is |
| `hub/team/review.rs` `unanswered` | Reads the lead's transcript on this Mac | A hosted session on a machine already writes its transcript to a copy here (`machines/log_mirror.rs`, `started_transcript`), so the lead's crew reviews are read from that copy, i.e. over the machine link. The SHORTCUT note is updated; a World test covers a remote lead's review |
| `hub/team/review.rs` `looked` / `review_teammate` | Reads a member's changes in its folder | Already goes by `origin.machine` (git over the link) |
| Desk block (`desk/hub/lead/run.rs` `lands_for`) | Says nothing about where the lead runs | Adds a "Where you run:" line for a lead on another machine, or the stand-in's line; nothing for a lead here |
| `desk/lead_skills/core.md`, `machines.md` | Nothing about a lead elsewhere | A short paragraph: where the lead runs, that landing is on this Mac, that a stand-in may take over |
| `desk/hub/landing/health.rs` `desks_on` | A machine's Desks are those sending items there or landing there | Also the Desks whose lead runs there, so the lead's Desk hears when it goes off and comes back |
| New Desk (`ui/desk/home.js`) | Lead runs where the folder is | "Lead runs on" (This Mac or a machine) and "Its copy there", shown when Cue has a machine and the folder is on this Mac |
| Desk settings (`ui/lands_machines.js`, Where does work run?) | No lead place | "Lead runs on" row: pick a machine, its copy there (the known one filled in), Move the lead: a new lead there, sent the old lead's last reply |
| Sending to the lead, Inbox, routing, ASK cards | Go by the lead's session id | Unchanged: hosted sessions on machines take messages and answer over the link already (#1282) |

## Drop, full disk, and hand-back

- Each finishing tick, a Desk with a lead elsewhere asks that machine once a minute (`fit`'s ask over the link: answers,
  free space). No answer, or a disk under the new-session limit, puts the machine off (`health.rs`, as for items).
- Its lead's machine off: Cue starts a stand-in lead here in the Desk's folder, sent the Desk block plus a hand-off
  note (who it stands in for, why, the away lead's last reply), and makes it the Desk's lead. The away lead is left
  running (it may come back mid-turn) and isn't told it was replaced; messages go to the stand-in. A Decision row
  says so.
- The machine back (answers with room): the away lead is made the lead again and sent the stand-in's last reply as its
  hand-off note; the stand-in is told it no longer runs the Desk (it isn't closed: the idle limit closes it in time).
  When the away lead is gone, a new lead starts there instead.
- Changing "Lead runs on" while a stand-in runs ends the stand-in the same way.

## Tests (Rust World, `testing/tests/desk_remote_lead.rs`)

1. A Desk with its lead on "box": the lead starts there in the Desk's clone, its chat log read from its copy here
   (what crew reviews read); its block says where it runs; its ROUTE of a new item starts the item on this Mac, and
   the item's DONE lands on this Mac's checkout.
2. box unplugged: a stand-in starts here with the hand-off note and gets your next message; box back: the lead there
   is the lead again with the stand-in's note, and the stand-in is parked.
3. box's disk nearly full: the same stand-in, and back once there's room.
4. A lead on this Mac: no machine is asked, no stand-in ever starts, and its block says nothing of where it runs.
5. Lead runs on in the settings: a folder is needed the first time; the lead moves to box with the last lead's
   reply, and back to this Mac.

Window: `tests/ui/specs/desk-lead-on.spec.mjs` (New Desk's and the settings' pickers).
