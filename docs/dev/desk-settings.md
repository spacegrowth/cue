# Desk settings: the combinations table

Desk settings broke one combination at a time: a new setting worked in the steps its builder remembered and was
silently ignored in the rest (docs/reviews/desk-settings-review.md). The guard is one test that follows a single item
from its holder's DONE to closed, run once per supported combination of settings:

`src-tauri/src/testing/tests/desk_combos.rs` (`cargo test --lib -- desk_combos::`)

Each row is its own test, named after it. The story: DONE in its own copy, its check, its landing as one commit on its
line, its steps after landing, to check, Looks right, closed. On an ordinary project it also checks that nothing of
Cue's own install starts, falls due or shows.

## Columns today

| Column | Values |
| --- | --- |
| Whose source | an ordinary project, Cue's own |
| Where it works | own copy (the only choice in use) |
| How it lands | one commit per item (the only choice in use) |
| The line it lands on | main, another branch |
| Check | none, a step of its own |
| Steps after landing | none, each as it lands, a batch, the app's build/install/restart (Cue's own only) |
| Holder commits its work itself | no, yes |

On another branch no step after landing runs and nothing is installed (#1190): the rows say so. Every row also
checks the words: Settings' "When an item is done" answer and the settings card promise steps or an install only
where they run (#1340).

## The rule

**A new setting isn't done until it has a column in this table, and each of its choices a row.** A bug of the kind
"works on Cue's Desk, not on others" (or "on main, not on another branch") gets its row here with its fix.

The table runs with the related tests: `tests/card-tests.map` puts `desk_combos` in the `land` and `install` sets.
