# How long a landing check takes, first time and second time (#1599)

Timed on this Mac on 2026-12-10, after #1585 landed. Only throwaway folders in the scratchpad were used; nothing live
was touched.

## What was timed
Two checks in a row, done the way the check now does them (`desk/hub/landing/warm_check.rs`):
- the project: a throwaway clone of Cue's source, the biggest Rust project here (3.9 GB of build output);
- check 1: make the kept copy, then build (`cargo build --lib`) into the build folder only checks use;
- check 2: one Rust file changed and committed, the same copy moved onto that commit and cleaned, then built again.

## Numbers

| | Making / moving the copy | Build |
|---|---|---|
| Check 1 (first time, nothing built yet) | 1 s | **145 s** |
| Check 2 (kept copy, one file changed) | 0 s | **12 s** |
| Check 3 (nothing changed) | (not timed) | 17 s |

The second check is about **12 times faster**. Before #1585, every check was like check 1.

Downloads were already on this Mac. On a Mac that has never built the project, check 1 would also download them, but
check 2 would not.

## The live app agrees
Cue's own kept check copy (`<Cue folder>/checks/warm-324d25e3a8e555af`) was made at 23:22 on 2026-12-09. It is now at
the 02:59 landing (#1596), with no new copies made since. Each landing moved the same copy forward.

## One leftover, not a check problem
Check 3 changed nothing and still took 17 s. That is because Cue's `src-tauri/build.rs:29` watches the `ext` folder,
which only exists where the add-on is set up. Without it (as in this clone), cargo reruns Cue's build script and
rebuilds Cue's own crate on every build. The real check links the add-on in, so it doesn't pay this. A public clone
or CI build without the add-on pays about 15 s each time. That is small and separate from the check, so no fix item.
