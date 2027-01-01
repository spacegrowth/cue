# Faults the Desk setups found (#2100)

Each was found by a whole Desk's day or the settings pairs (`src-tauri/src/testing/tests/desk_setups/`,
docs/dev/desk-setups.md). All in the table are fixed, each with a test in the suite. **Found another?** Its failing test goes here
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

## Seen on the way, still so

Telling a lead to run on a machine it never ran on asks you about the same folder twice: "Move this Desk's lead to …?
Claude Code hasn't been trusted in … there: trust that folder?" (desk/hub/lead/lead_trust.rs), and once it has moved,
"Trust this folder on …?" in the new lead's chat (hub/machine_trust.rs, Claude Code's own trust on that machine).
Everything works once both are answered. `the_lead_moved_by_telling_it_to_a_machine_never_used_before`
(`desk_setups/machines.rs`) answers both: should one answer ever do, take its `d.trusts_box()` out.
