# Faults the Desk setups found (#2100)

Each was found by a whole Desk's day or the settings pairs (`src-tauri/src/testing/tests/desk_setups/`,
docs/dev/desk-setups.md). All in the table are fixed, each with a test in the suite; any under it aren't yet. **Found another?** Its failing test goes here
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
| Cue restarted while another machine was away never heard that machine's sessions again: a DONE said there meanwhile never landed | #2122 |
| After that restart, its item said it needed you, with a trust question you had answered long ago | #2122 |
| What you wrote to a session while its machine was away was lost when Cue restarted before it came back | #2122 |

## Not fixed yet

None.
