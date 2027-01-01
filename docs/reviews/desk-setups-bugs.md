# Faults the Desk setups found (#2100)

Each was found by a whole Desk's day or the settings pairs (`src-tauri/src/testing/tests/desk_setups/`,
docs/dev/desk-setups.md). All in the table are fixed, each with a test in the suite; those under it aren't yet. **Found another?** Its failing test goes here
whole, with the file it belongs in, and nowhere in the suite, so nothing on main fails for it; the fix takes it over.

| What went wrong | Fixed by |
| --- | --- |
| A Desk on one Mac never checked its free disk, and started sessions on a full one | #2117 |
| Merging green pull requests, turned on by chat, left the ones already in review unmerged | #2110 |
| "Before it lands" did nothing on a branch or in the shared folder | #2109 |
| A finished item was opened again when the next one improved the same line | #2111 |
| In the shared folder the Desk's check never ran | #2114 |
| A web project's check couldn't find its packages, so nothing landed | #2113 |
| A new Desk for a folder on another machine started nothing | #2116 |
| An item filed just as its only machine went away never started | #2118 |
| A lead told to run on a machine it never ran on stayed put, and was told it had moved | #2106 |
| After a restart, an item in GitHub's merge queue claimed a folder that was gone | #2100 |
| A lead told to run on a machine it never ran on asked you about the same folder twice: Cue's trust, then Claude Code's own (one yes now covers both, for that folder, machine and move) | #2106 |

## Not fixed yet

**Cue restarted while another machine is away never hears that machine's sessions again** (found by #2121, on a real
machine; the stand-in hands a session back even while it's "away", so it never showed there).

- What you see: the machine is back, its session has said DONE, and its item never moves: it says it needs you, with a
  trust question you answered long ago and nothing to answer. Still so after three and a half more hours of Cue's time.
- Steps: an item at work on another machine; the machine goes away; Cue restarts (an install does it); the machine is
  back. Writing to that session is what picks it up again, so nothing it did is lost, only unheard.
- Cause: a host's sessions are picked up once, as Cue starts (`reattach_hosted`, hub/hosted.rs); one whose machine
  doesn't answer then is skipped, and nothing tries it again when the machine answers. Only a start does
  (`Hosts::start`, hosted/hosts.rs). "Needs you" comes with the restart: that session now counts as stopped, and the
  last thing in its chat is Cue's own Trust question (hub/asks.rs notes it as "asked: …"), answered or not.

Its test, for `desk_setups/real.rs`:

```rust
/// Cue restarts while box is away, and a session there says it's done meanwhile: once box is back, its DONE is heard
/// and its work lands by itself.
pub(in super::super) fn cue_restarted_while_it_is_away() {
    let mut d = Day::start(real("Cue restarted while a real box is away", At::Sessions));
    let header = d.files("Header jumps", None);
    d.writes(&header, "header.txt", "fixed\n");
    d.goes_away();
    d.minutes(3);
    d.done(&header);
    d.restart();
    d.minutes(2);
    d.is(&header, "working", "still at work as far as Cue knows: you have nothing to do");
    d.comes_back();
    d.minutes(10);
    d.waits_for("its DONE to be heard", || d.state(&header) == "to_check");
    lands(&d, &header, "Header jumps");
    evening(&d, &[&header]);
}
```

and for `desk_e2e/second_machine.rs`:

```rust
#[test]
#[ignore = "needs Docker and the machine image: scripts/test-desk-e2e.sh"]
fn cue_restarted_while_it_is_away() {
    real::cue_restarted_while_it_is_away();
}
```

With it fixed, `day_box_goes_away` (`desk_setups/machines.rs`) can restart Cue while a real box is away too, as it does on
the stand-in.
