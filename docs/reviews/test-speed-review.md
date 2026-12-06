# Review: how to make Cue's tests faster (#1395)

Measured on 5 December 2026, on the main Mac (14 cores), from two full runs that happened to be going: their
step times, and the test log sampled every two seconds so each test's time could be read. Nothing was run
specially and no code changed.

## The short answer

The tests are slow because almost all of them run one at a time, on a Mac with 14 cores. A second Mac is not
what's missing: this one sits mostly idle during a run.

Three changes take the full run from 22 minutes to about 6. A fourth stops most runs from happening at all.

## Where the 22 minutes go

| Step | Time | Share |
|---|---|---|
| Rust tests (2,796 tests, one program) | 11 min 19 s | 51% |
| Window tests (1,647 tests) | 7 min 22 s | 33% |
| Desk end-to-end (11 checks, Docker) | 1 min 39 s | 7% |
| App end-to-end (10 journeys) | 59 s | 4% |
| Build | 30 s | 2% |
| Code check | 14 s | 1% |
| Node tests | 4 s | 0% |
| **Whole run** | **22 min 7 s** | |

The run before it took 20 min 47 s. So "20+ minutes" is the steady state, not a bad day.

The 30-minute limit is per step, not per run. The longest step is 11 minutes, so nothing is close to it.

## What we are doing wrong

**1. The Rust tests take turns.** Of 2,796 tests, 1,601 are the kind that start a whole pretend Cue. Each one
changes settings that belong to the whole test program (its data folder, its clock, its database), so they
share one lock and run strictly one after another. Measured: those 1,601 tests take 595 of the step's 626
seconds. The other 1,195 tests finish in about half a minute. The Desk tests alone are 485 seconds (909
tests, about half a second each, mostly starting git).

So for ten minutes of every run, one core works and thirteen wait.

**2. The window tests use two browsers at a time.** There is 868 seconds of test work, split across two
workers, which gives the 7 minutes. The limit of two was set on purpose: many browsers opening next to a build
once stalled the Mac's screen. It is a safety setting that costs 4 to 5 minutes a run.

**3. The steps run one after another.** The Rust tests and the window tests have nothing to do with each
other, yet the window tests wait 11 minutes for the Rust tests to end.

**4. A full run is made for changes that can't break anything.** The two runs measured were for a version
number change and for two landings that added only a document. That was 44 minutes of this Mac's time
testing nothing new. (Correction to the first version of this review: Cue's own install was already skipped
for a documents-only item. The three installs in 45 minutes this evening followed code landings. What did
still run for documents was a project's own steps after landing, on Desks that have them.)

**5. Runs are back to back.** Landings came every 10 to 25 minutes this evening and a run takes 22, so a
full run was going the whole time: 22:04 to 22:25, 22:26 to 22:48, 22:48 onward. A landed change waits up to
about 40 minutes to hear if it broke something.

**6. Smaller things.**
- The app is compiled three or four times per run (plain build, test build, again for the Desk end-to-end,
  again with the end-to-end feature): about 1.5 to 2 minutes in all.
- Two tests are slow on their own: one with 300 old sessions (15 s) and one about a session's bar levelling
  off (13 s).
- Cue throws away the step times when it keeps a run's result, so nobody can see whether runs are getting
  slower. That is why this review had to watch runs live.

Not a problem: the landing check itself takes 2.6 seconds, and the build cache is warm (a 30-second build,
not a cold one).

## The fixes, ranked

| # | Fix | Saves per run | Cost | Risk |
|---|---|---|---|---|
| 1 | **Done (#1395).** No full run and no steps after landing for landings that changed only documents | The whole 22 min, for roughly a third of landings | An hour or two | Low: a few Markdown files are built into the app (the lead's instructions, the routing rules), so those count as code, and a test keeps that list whole |
| 2 | Run the turn-taking Rust tests as 6 programs side by side, each with a share of the tests | About 8 min (11 min → about 3) | 1 to 2 days | Some tests may trip over each other (a shared port or folder) and need fixing as they show up |
| 3 | Run the Rust step and the window step at the same time | About 3 to 7 min (the shorter step becomes free) | Half a day | Low; more load for a shorter time |
| 4 | Window tests with 4 browsers during the full run only | About 3.5 min (7.4 → about 3.7) | One setting, then a week of watching | The screen stall the limit of two was set for; back to two if it shows |
| 5 | Keep each step's time in the kept result, and show the run's length on the Desk line | Nothing directly | An hour | None. Without it the next slowdown goes unseen |
| 6 | Build once for all the steps | 1 to 1.5 min | A day | Medium: the builds differ on purpose |
| 7 | Shorten the two slow tests | About 25 s (less once fix 2 is in) | An hour or two | Low |

With 1 to 4 done: a run is about 6 minutes (build and check 1, tests side by side about 4, end-to-end 2.5
unless those also run beside the rest), and about a third fewer runs are made. Fix 2 also helps every
session directly: a wide card runs the same suite.

Do them in that order. Fix 1 is nearly free. Fix 2 is where the time is.

## Should we use the second Mac?

Not to make runs faster. It would make them slower.

- The second Mac has 8 cores (4 fast) and 16 GB, against 14 cores (10 fast) and 48 GB here. A run there
  would take roughly 30 to 35 minutes as things are (an estimate, not measured).
- Splitting one run across both Macs saves at most the 7 minutes of the window step. Fix 3 gets the same
  saving on this Mac alone, with no network, no second copy to keep in step, and no result to stitch together.
- It isn't ready: 42 GB free on its disk and the run's build folder is 33 GB; no Docker, so the Desk
  end-to-end would be skipped; Rust isn't on the path a script gets there.

What the second Mac is good for is taking the full run off this Mac, so the Mac you work on stays quick while
cards build. Cue can already send the run there (the setting exists; it's unset, so runs happen here). That is
worth doing after fixes 1 to 4, when a run there would be about 10 minutes instead of 30, and once its disk
has 40 GB more free.

## What was not measured

- A card's own tests (they differ per card).
- How much of the Desk tests' half second each is git, and whether a ready-made repository to copy would
  cut it. Worth a look only after fix 2.
- The second Mac's real run time.
