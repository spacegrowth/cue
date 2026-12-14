// Fakes for src-tauri/src/ipc/loops.rs: the saved loops (kept in the page; ?loops=2 starts with two), and the checks a folder suggests.
CueBridge.area("loops", (w) => {
  let n = 0;
  const made = (l) => ({ id: `l${++n}`, project: "", session_id: null, max_rounds: 5, on_green: "wait", reviewer_model: null, created_ms: w.now() + n, updated_ms: w.now() + n, data: {}, ...l });
  const list = w.q.get("loops") === "2" ? [
    // The first was saved before names (its name is its goal's start); the second has a name, a line for people and a
    // plan (src-tauri/src/db/loops.rs More).
    made({ project: "web", goal: "Make npm test pass on this branch; don't change what the tests assert", check_cmd: "npm test", done_when: "npm test passes on this branch" }),
    made({ project: "api", name: "Parser tests green", summary: "Get the parser's tests passing again, without changing what they check.", plan: ["Run the tests; list what fails", "Fix the parser, not the tests", "Run them again until they pass"], goal: "Fix the failing parser tests", done_when: "The parser tests pass", check_cmd: "pytest", max_rounds: 3, on_green: "commit" }),
  ] : [];
  // ?sched=1: a recurring loop (every night 02:00) with two weeks of runs.
  if (w.q.get("sched") === "1") list.push(made({ id: "lsched", project: "api", goal: "Keep main green", check_cmd: "cargo test", max_rounds: 2, on_green: "commit", time_min: 30, spend_usd: 3, schedule: { every: "daily", at_min: 120, day: 0, at_ms: 0, paused: false }, cwd: "/Users/me/api" }));
  // Runs (src-tauri/src/hub/loops/runner.rs): ?runs=all starts with one running, one green and one stopped.
  const t0 = w.now() - 40 * 60000;
  const round = (n, from, pass, extra = {}) => ({ n, started_ms: t0 + from * 60000, checked_ms: pass == null ? null : t0 + (from + 6) * 60000, pass, exit: pass == null ? null : pass ? 0 : 1, passed: pass == null ? null : pass ? 12 : 10, failed: pass == null ? null : pass ? 0 : 2, tail: pass === false ? "---- parser::keeps_quotes stdout ----\nthread 'parser::keeps_quotes' panicked at src/parser.rs:88:9:\nassertion `left == right` failed\n  left: \"a\"\n right: \"\\\"a\\\"\"\n\nfailures:\n    parser::keeps_quotes\n    parser::trims_ends\n\ntest result: FAILED. 10 passed; 2 failed; 0 ignored" : "", check_ms: 41000, notes: "", ...extra });
  const run = (r) => ({ id: `r${++n}`, loop_id: "l1", session_id: "s-api", project: "api", cwd: "/Users/me/api", check_cmd: "cargo test", max_rounds: 3, on_green: "wait", branch: "fix-parser", head: "", base: null, changes: null, commit: "", kept: "", resume_ms: null, why: "", step: "", created_ms: t0, updated_ms: w.now(), ended_ms: null, ...r });
  const base = { root: "/Users/me/api", commit: "abc", untracked: [] };
  const changes = { files: [{ path: "src/parser.rs", add: 24, del: 6 }, { path: "tests/parser.rs", add: 12, del: 0 }], add: 36, del: 6 };
  // ?runs=stops: one run stopped at each kind of stop, and a green one with the reviewer's findings.
  const review = (findings, extra = {}) => ({ model: "opus", findings, premise_ok: true, premise: "It does what the goal meant.", error: "", usd: 0.42, tokens: 38000, ...extra });
  const spent = { time_min: 45, spend_usd: 10, clock_ms: 23 * 60000, spent_usd: 3.4, tokens: 412000, reviewer_model: "" };
  const stops = () => [
    run({ ...spent, goal: "Flaky reader tests", status: "stopped", stop: "progress", round: 3, why: "The same 2 tests failed in rounds 2 and 3.", rounds: [round(1, 0, false), round(2, 8, false, { said: "Raised the layout wait from 200ms to 800ms in both tests.", failing: ["reader_keeps_place_on_resize", "reader_scrolls_to_mark"] }), round(3, 16, false, { said: "Wrapped both tests in a 3× retry.", failing: ["reader_keeps_place_on_resize", "reader_scrolls_to_mark"] })], base, changes, ended_ms: t0 + 31 * 60000 }),
    run({ ...spent, goal: "Search index rebuild", status: "stopped", stop: "spend", spend_usd: 5, spent_usd: 5.02, round: 3, why: "It used its $5 before the check passed.", rounds: [round(1, 0, false), round(2, 8, false), round(3, 16, false, { failing: ["index::rebuild_keeps_aliases"] })], base, changes, ended_ms: t0 + 26 * 60000 }),
    run({ ...spent, goal: "Teams in the hub", status: "stopped", stop: "shared", round: 2, why: "It changed the files ui/core.js and ui/styles/board.css that Lint sweep is changing too.", stop_files: ["ui/core.js", "ui/styles/board.css"], stop_with: "Lint sweep · loop · round 1", stop_with_id: "r-lint", rounds: [round(1, 0, false), round(2, 8, true)], base, changes, ended_ms: t0 + 20 * 60000 }),
    run({ ...spent, goal: "Dates to chrono", status: "stopped", stop: "tests", round: 2, why: "It edited the file tests/dates.rs: what a test asserts may have changed to make it pass.", stop_files: ["tests/dates.rs"], rounds: [round(1, 0, false), round(2, 8, true)], base, changes, ended_ms: t0 + 18 * 60000 }),
    run({ ...spent, goal: "Parser cleanup", status: "stopped", stop: "reviewer", branch: "fix-parser", round: 1, why: "The reviewer couldn't run: zsh: command not found: claude", rounds: [round(1, 0, true)], base, changes, ended_ms: t0 + 12 * 60000 }),
    run({ ...spent, goal: "Export to CSV", project: "web", cwd: "/Users/me/web", check_cmd: "npm test", status: "green", round: 2, branch: "main", why: "It's on main: committing there waits for you.", rounds: [round(1, 0, true, { review: review([{ severity: "blocking", file: "src/export/csv.ts:57", text: "A field with a newline isn't quoted." }]) }), round(2, 8, true, { review: review([{ severity: "should-fix", file: "src/export/csv.ts:80", text: "The header row is built twice." }, { severity: "note", file: "", text: "No test runs a million rows." }]) })], base, changes, ended_ms: t0 + 22 * 60000 }),
  ];
  // ?runs=sched: the recurring loop's two weeks (one a day, a fix on one night, one still open).
  const nightly = () => Array.from({ length: 13 }, (_, i) => run({ ...spent, loop_id: "lsched", goal: "Keep main green", spend_usd: 3, spent_usd: i === 9 ? 1.8 : 0.4, scheduled: true, status: i === 0 ? "green" : i === 9 ? "aside" : "committed", round: i === 9 ? 2 : 1, rounds: [round(1, 0, true)], created_ms: t0 - i * 86400000, ended_ms: t0 - i * 86400000 + 9 * 60000, history: i >= 8, base, changes: i % 3 ? changes : null }));
  // ?runs=more: a check its lead proposed before round 1, a stop for files outside its folder, and a discarded run that
  // changed a file outside its folder (its decisions read only).
  const outsideFile = "/Users/me/.config/menubar/plugins/sync-status.sh";
  const dictated = "There's a sync plugin that copies my Mac's notes folder to the build box one way. Make sure they're all working: the menu bar item turns green when a sync ran in the last ten minutes, and the log says why when it doesn't.";
  const more = () => [
    run({ ...spent, goal: dictated, done_when: "The sync shows green in the menu bar, and the log says why when it isn't.", check_cmd: "", project: "menubar", cwd: "/Users/me/code/menubar", status: "stopped", stop: "check", round: 0, rounds: [], proposed: "./scripts/sync-status.sh --quiet", why: "Its lead proposes this command to tell when it's done. Use it, edit it, or let the reviewer judge.", base, ended_ms: t0 + 3 * 60000 }),
    run({ ...spent, goal: "Make the sync plugin show its last run", done_when: "The plugin's menu shows the last sync time", check_cmd: "./scripts/sync-status.sh", project: "menubar", cwd: "/Users/me/code/menubar", status: "stopped", stop: "outside", round: 1, rounds: [round(1, 0, true)], outside: [outsideFile], stop_files: [outsideFile], why: `It changed the file ${outsideFile} outside the loop's folder /Users/me/code/menubar.`, base, changes: null, ended_ms: t0 + 9 * 60000 }),
    run({ ...spent, goal: "Tidy the plugin's log lines", done_when: "Each log line has a time", check_cmd: "./scripts/sync-status.sh", project: "menubar", cwd: "/Users/me/code/menubar", status: "discarded", round: 1, rounds: [round(1, 0, false)], outside: [outsideFile], base, changes: null, ended_ms: t0 + 14 * 60000,
      decisions: [{ id: "d1", text: "Times in UTC", why: "the log is read on two machines", files: ["sync-status.sh"], by: "", round: 1, of: 3, at_ms: t0 + 8 * 60000, status: "open", change: "", applied_round: 0, risky: "" }] }),
  ];
  // ?runs=decide: a run stopped before a one-way decision (a push its lead wants), with a reversible call it made and
  // logged; and one whose lead called a migration reversible, caught by Cue.
  const decideRuns = () => [
    run({ ...spent, goal: "Get the release branch's CI green", check_cmd: "npm test", project: "web", cwd: "/Users/me/web", status: "stopped", stop: "decide", round: 2, rounds: [round(1, 0, false), round(2, 8, null)], base, changes, ended_ms: t0 + 19 * 60000,
      why: "A one-way decision waits for you: push the branch so CI runs on it",
      decisions: [
        { id: "d1", text: "Pin the flaky date test to UTC", why: "it failed only in the evening", files: ["tests/dates.test.ts"], by: "", round: 1, of: 3, at_ms: t0 + 6 * 60000, status: "open", change: "", applied_round: 0, risky: "", kind: "reversible", kind_why: "one test file, in the folder" },
        { id: "d2", text: "push the branch so CI runs on it", why: "the failure only shows on CI's Linux runner", files: [], by: "", round: 2, of: 3, at_ms: t0 + 18 * 60000, status: "asking", change: "", applied_round: 0, risky: "", kind: "one-way", kind_why: "the remote can't be unpushed", does: "git push origin release/2.4", cue: "pushing can't be taken back from here", asked: true },
      ] }),
    run({ ...spent, goal: "Rename the users table's email column", check_cmd: "npm test", project: "api", status: "stopped", stop: "decide", round: 1, rounds: [round(1, 0, null)], base, changes, ended_ms: t0 + 7 * 60000,
      why: "A one-way decision waits for you: squash the old migrations into one",
      decisions: [
        { id: "d1", text: "squash the old migrations into one", why: "tidier history", files: ["migrations/001_users.sql", "migrations/002_email.sql"], by: "", round: 1, of: 3, at_ms: t0 + 6 * 60000, status: "asking", change: "", applied_round: 0, risky: "", kind: "one-way", kind_why: "a quick tidy", does: "", cue: "it touches a sign-off path (migrations/001_users.sql)", asked: true },
      ] }),
  ];
  // ?runs=crew (on world-team): its lead "lead" runs a loop, round 2 of 3 with its crew, two calls made on its own;
  // ?runs=crewdecide: the same run stopped on a push that waits for you; ?runs=crewdone: the same run committed on
  // green after 2 rounds, its lead having noted something for next time. The loop runs every night at 02:00: its 13
  // nights before this run (their leads gone), and the notes it carries (two of yours, one an earlier run learned).
  const crewRun = (how) => {
    const day = (i) => { const d = new Date(w.now()); d.setHours(2, 0, 0, 0); return d.getTime() - i * 86400000; };
    const nights = ["ok", "ok", "fix", "ok", "ok", "ok", "ok", "fix", "ok", "ok", "bad", "ok", "fix"];
    const past = nights.map((k, i) => run({ ...spent, id: `rn${i + 1}`, loop_id: "lcrew", session_id: `gone-${i + 1}`, project: "cue", cwd: "/work/cue", goal: "Build the team view", scheduled: true, max_rounds: 3,
      status: k === "bad" ? "aside" : "committed", stop: k === "bad" ? "progress" : "", round: k === "ok" ? 1 : 2, rounds: [round(1, 0, k === "ok")], created_ms: day(13 - i), ended_ms: day(13 - i) + 20 * 60000 }));
    const note = (id, text, by, run_id, at_ms) => ({ id, text, by, run_id, at_ms });
    const notes = [note("n1", "never skip a test", "you", "", day(17) + 9 * 3600000), note("n2", "rows keep their place; never move them out", "you", "", day(11) + 15 * 3600000),
      note("n3", "the date tests read today's date; give them a fixed clock", "lead", "rn11", day(2) + 25 * 60000)];
    if (how === "done") notes.push(note("n4", "hub's tests need the crew's folder made first", "lead", "r1", t0 + 30 * 60000));
    list.push(made({ id: "lcrew", project: "cue", name: "Team view", goal: "Build the team view", done_when: "cargo test passes; each part reviewed", check_cmd: "cargo test", max_rounds: 3, cwd: "/work/cue",
      on_green: "commit", scope: ["ui/", "hub/"], schedule: { every: "daily", at_min: 120, day: 0, at_ms: 0, paused: false }, notes }));
    const calls = [
      { id: "d1", text: "Rows keep their place when a teammate is set aside", why: "moving rows lost the reader's place", files: ["ui/team.js"], by: "rows", round: 1, of: 3, at_ms: t0 + 6 * 60000, status: "open", change: "", applied_round: 0, risky: "", kind: "reversible" },
      { id: "d2", text: "Held skill until hub lands", why: "both change hub/team_out.rs", files: [], by: "", round: 2, of: 3, at_ms: t0 + 16 * 60000, status: "open", change: "", applied_round: 0, risky: "", kind: "reversible" },
    ];
    if (how === "decide") calls.push({ id: "d3", text: "push crew/hub so CI runs on it", why: "the failure only shows on CI", files: [], by: "", round: 2, of: 3, at_ms: t0 + 18 * 60000, status: "asking", change: "", applied_round: 0, risky: "", kind: "one-way", kind_why: "the remote can't be unpushed", does: "git push origin crew/hub", cue: "pushing can't be taken back from here", asked: true });
    // A run of today's Cue (books 1): each round's work time and spend kept, adding up to the run's.
    const r1 = round(1, 0, false, { usd: 0.7, work_ms: 8 * 60000, failing: ["hub::keeps_order", "hub::sets_aside"], tail: "running 12 tests\n✕ hub › keeps_order: expected [a, b, c], got [a, c, b]\ntest result: FAILED. 10 passed; 2 failed", said: "Rows kept their place; hub left alone (its tests fail on order)." });
    const state = how === "decide" ? { status: "stopped", stop: "decide", why: "A one-way decision waits for you: push crew/hub so CI runs on it", ended_ms: t0 + 19 * 60000, rounds: [r1, round(2, 8, null, { usd: 0.5, work_ms: 6 * 60000 })] }
      : how === "done" ? { status: "committed", commit: "4f2a9c1e", branch: "crew/team-view", clock_ms: 31 * 60000, spent_usd: 1.52, ended_ms: t0 + 31 * 60000, committed_ms: t0 + 31 * 60000,
        rounds: [r1, round(2, 8, true, { usd: 0.4, review: review([]), review_usd: 0.42, work_ms: 23 * 60000, said: "Hub keeps its order now; all 12 pass." })] }
      : { status: "working", step: "hub fixing 1 test", rounds: [r1, round(2, 8, null, { usd: 0.5, work_ms: 6 * 60000 })] };
    return [run({ ...spent, books: 1, id: "r1", loop_id: "lcrew", session_id: "lead", project: "cue", cwd: "/work/cue", goal: "Build the team view", check_cmd: "cargo test", max_rounds: 3, clock_ms: 14 * 60000, spent_usd: 1.2,
      on_green: "commit", scope: ["ui/", "hub/"], round: 2, base: { ...base, root: "/work/cue" }, changes, decisions: calls, mates: [{ name: "hub" }, { name: "rows" }], ...state }), ...past.reverse()];
  };
  // ?runs=t (the Loops page, its T mock): eight loops over the last day and the next 12 hours, the clock's Friday 17:00:
  // Keep main green ran at 02:00 and waits for you (green after a fix, a crew, two calls of its own); Parser tests
  // green runs now; Review each PR on each commit; two nightly ones; three run once. ?runs=tcalm: the same with
  // nothing waiting (main stayed green; the parser finished 20 minutes ago).
  const tLoops = (calm) => {
    const day = new Date(w.now()); day.setHours(0, 0, 0, 0);
    const at = (daysAgo, hh, mm = 0) => day.getTime() - daysAgo * 86400000 + (hh * 60 + mm) * 60000;
    const M = 60000;
    const rd = (n, from, mins, pass, extra = {}) => ({ n, started_ms: from, checked_ms: pass == null ? null : from + mins * M, pass, exit: pass == null ? null : pass ? 0 : 1, passed: pass == null ? null : pass ? 12 : 10, failed: pass == null ? null : pass ? 0 : 2, tail: "", check_ms: 41000, notes: "", ...extra });
    const sched = (every, hh, d = 0) => ({ every, at_min: hh * 60, day: d, at_ms: 0, paused: false });
    list.push(
      made({ id: "lmain", project: "api", name: "Keep main green", goal: "Keep main green", done_when: "npm test passes", check_cmd: "npm test", max_rounds: 3, schedule: sched("daily", 2), cwd: "/Users/me/api" }),
      made({ id: "lparser", project: "parser", name: "Parser tests green", goal: "Fix the failing parser tests", done_when: "The parser tests pass", check_cmd: "cargo test -p parser", max_rounds: 3 }),
      made({ id: "lpr", project: "web", name: "Review each PR", goal: "Review each PR", done_when: "Each PR has its notes", check_cmd: "", judge: true, max_rounds: 1, schedule: { every: "head", at_min: 0, day: 0, at_ms: 0, paused: false } }),
      made({ id: "ldeps", project: "api", name: "Nightly dependency check", goal: "Update what's outdated", done_when: "npm test passes", check_cmd: "npm test", max_rounds: 2, schedule: sched("weekly", 3, 0) }),
      made({ id: "lbundle", project: "web", name: "Bundle size under 300 KB", goal: "Keep the bundle under 300 KB", done_when: "The build is under 300 KB", check_cmd: "npm run size", max_rounds: 2, schedule: sched("daily", 18) }),
      made({ id: "lrate", project: "api", name: "Rate limits per key", goal: "Give each API key its own limit", done_when: "npm test passes", check_cmd: "npm test", max_rounds: 3 }),
      made({ id: "lnpm", project: "web", name: "npm test passes on this branch", goal: "Make npm test pass", done_when: "npm test passes", check_cmd: "npm test", max_rounds: 3 }),
      made({ id: "lsearch", project: "web", name: "Faster search index", goal: "Make the search index faster", done_when: "The index builds in under 2s", check_cmd: "npm run bench", max_rounds: 3 }),
    );
    // Each run carries its own loop's check (not the fixture's default cargo test) and no branch unless it says one.
    const checks = { lmain: "npm test", lparser: "cargo test -p parser", lpr: "", ldeps: "npm test", lbundle: "npm run size", lrate: "npm test", lnpm: "npm test", lsearch: "npm run bench" };
    const ok = (loop_id, project, start, mins, said, extra = {}) => run({ loop_id, project, check_cmd: checks[loop_id], branch: "", status: "committed", round: 1, rounds: [rd(1, start, mins, true, { said })], created_ms: start, ended_ms: start + mins * M, spent_usd: 0.4, ...extra });
    const out = [];
    // Keep main green: ten nights, a fix on three of them; last night waits on you (or, calm, stayed green).
    const mates = [{ name: "deps" }, { name: "tests" }, { name: "review" }];
    if (calm) out.push(ok("lmain", "api", at(0, 2), 24, "Stayed green overnight: all 212 tests passed in the first round. Nothing to merge.", { mates, check_cmd: "npm test" }));
    else out.push(run({ loop_id: "lmain", project: "api", check_cmd: "npm test", status: "green", round: 2, branch: "crew/keep-green", base, created_ms: at(0, 2), ended_ms: at(0, 2, 41), clock_ms: 41 * M, spent_usd: 0.8, time_min: 45, spend_usd: 10, mates,
      changes: { files: [{ path: "package.json", add: 1, del: 1 }, { path: "package-lock.json", add: 40, del: 52 }], add: 41, del: 53 },
      rounds: [rd(1, at(0, 2), 14, false, { said: "Found 2 failing date tests: zod 4.0 reads dates in a new way." }), rd(2, at(0, 2, 20), 21, true, { said: "Main is green again after one fix overnight. The 02:00 run found 2 failing date tests: zod 4.0 reads dates in a new way. In round 2 the crew put zod back to 3.23, and all 212 tests pass." })],
      decisions: [
        { id: "d1", text: "Put zod back to 3.23", why: "4.0 means 14 call sites; too big for a night run", files: ["package.json"], by: "deps", round: 2, of: 3, at_ms: at(0, 2, 22), status: "open", change: "", applied_round: 0, risky: "", kind: "reversible" },
        { id: "d2", text: "Left the slow upload test as is", why: "slow, not failing", files: [], by: "", round: 2, of: 3, at_ms: at(0, 2, 30), status: "open", change: "", applied_round: 0, risky: "", kind: "reversible" },
      ] }));
    for (let i = 1; i <= 9; i++) out.push(ok("lmain", "api", at(i, 2), 20, "Main stayed green.", { round: [3, 7].includes(i) ? 2 : 1 }));
    // Parser tests green: round 2 of 3 now (calm: done 20 minutes ago).
    const pStart = w.now() - 38 * M;
    out.push(calm
      ? run({ loop_id: "lparser", project: "parser", check_cmd: "cargo test -p parser", status: "committed", round: 2, branch: "crew/parser-tests", created_ms: pStart - 20 * M, ended_ms: w.now() - 20 * M, clock_ms: 38 * M, spent_usd: 2.1, time_min: 45, spend_usd: 10, mates: [{ name: "dates" }, { name: "numbers" }, { name: "docs" }],
        rounds: [rd(1, pStart - 20 * M, 16, false), rd(2, pStart - 2 * M, 16, true, { said: "All 12 parser tests pass after 2 rounds. Round 1 got 10 of 12 passing; in round 2 dates fixed the two date tests and the crew committed to crew/parser-tests." })],
        decisions: [{ id: "d1", text: "Kept the old date format in CSV export", why: "the export's readers expect it", files: [], by: "dates", round: 2, of: 3, at_ms: pStart, status: "open", change: "", applied_round: 0, risky: "", kind: "reversible" }] })
      : run({ loop_id: "lparser", project: "parser", check_cmd: "cargo test -p parser", status: "working", round: 2, step: "dates and numbers fixing the last two of 12 tests", created_ms: w.now() - 14 * M, clock_ms: 14 * M, spent_usd: 0.9, time_min: 45, spend_usd: 10, mates: [{ name: "dates" }, { name: "numbers" }],
        rounds: [rd(1, w.now() - 14 * M, 7, false), rd(2, w.now() - 6 * M, 0, null)] }));
    // Review each PR: four PRs since yesterday, one with a note after a second look.
    [[0, 20, 0, 1, "Read PR #211; nothing to note."], [0, 23, 30, 1, "Read PR #212; nothing to note."], [-1, 9, 0, 1, "Read PR #213; fine."], [-1, 13, 0, 2, "Read PR #213 and #214. #214's upload retry has no limit; the note is on the PR."]]
      .forEach(([d, hh, mm, rounds, said]) => out.push(ok("lpr", "web", d === 0 ? at(1, hh, mm) : at(0, hh, mm), 9, said, { round: rounds, check_cmd: "" })));
    for (let i = 0; i < 10; i++) out.push(ok("ldeps", "api", at(i, 3), 12, "Nothing to update: all 48 packages are current and the tests pass."));
    [[1, 1], [2, 1], [3, 2], [4, 1], [5, 1]].forEach(([i, r]) => out.push(ok("lbundle", "web", at(i, 18), 6, i === 1 ? "Last night's build was 284 KB, 3 KB more than the night before. Nothing to do." : "The build is under 300 KB.", { round: r })));
    out.push(ok("lrate", "api", at(1, 18, 30), 62, "Each API key now gets its own limit. Committed to crew/rate-limits.", { spent_usd: 3.1 }));
    out.push(ok("lnpm", "web", at(2, 11), 30, "Green in 2 rounds: a missing mock and a stale snapshot. Committed to crew/npm-test.", { round: 2 }));
    out.push(run({ loop_id: "lsearch", project: "web", check_cmd: checks.lsearch, branch: "", status: "aside", round: 1, rounds: [rd(1, at(2, 15), 20, false, { said: "You stopped it after round 1: it was rewriting the tokenizer, not the index." })], created_ms: at(2, 15), ended_ms: at(2, 15, 25) }));
    return out.sort((a, b) => b.created_ms - a.created_ms);
  };
  // Each kind of stop, each drafted run and each decision run is a loop of its own.
  const own = (prefix, rs) => rs.map((r, i) => ({ ...r, loop_id: `${prefix}${i + 1}` }));
  // ?runs=report (#1015): a run that only reports, at work in round 1: three FOUND lines kept as its lead wrote them
  // (how bad | a short plain line | where | fix, #1061),
  // and its lead waiting on the suite it runs in the background, started 22 minutes ago.
  const reportRun = () => [run({ loop_id: "l-sweep", goal: "Pre-release test sweep", report: true, check_cmd: "", status: "working", round: 1, max_rounds: 1, step: "", time_min: 60, clock_ms: 24 * 60000,
    waiting_on: "cargo test", waiting_ms: w.now() - 22 * 60000,
    rounds: [round(1, 0, null, { found: ["low | Board's search drops the last letter you type | where: ui/board/search.js", "high | The login page breaks when you send it | where: src/login.rs, POST /login returns 500 | fix: check the form's empty fields before saving", "medium | Export does nothing on an empty list | where: ui/export.js | fix: say there's nothing to export"] })] })];
  // ?runs=reported (#1061): the same run ended, its session gone: what it found on its card at the end of the chat,
  // under its lead's last words.
  const reportedRun = () => reportRun().map((r) => ({ ...r, status: "reported", session_id: "s-gone", waiting_on: "", waiting_ms: 0, why: "Told the Desk lead: 3 problems.", ended_ms: w.now() - 60000,
    rounds: r.rounds.map((rd) => ({ ...rd, said: "Swept the app. Three problems, below." })) }));
  const runs = w.q.get("runs") === "report" ? reportRun() : w.q.get("runs") === "reported" ? reportedRun() : w.q.get("runs") === "crew" ? crewRun("") : w.q.get("runs") === "crewdecide" ? crewRun("decide") : w.q.get("runs") === "crewdone" ? crewRun("done") : w.q.get("runs") === "t" ? tLoops(false) : w.q.get("runs") === "tcalm" ? tLoops(true) : w.q.get("runs") === "decide" ? own("l-dec", decideRuns()) : w.q.get("runs") === "more" ? own("l-more", more()) : w.q.get("runs") === "stops" ? own("l-stop", stops()) : w.q.get("runs") === "sched" ? nightly() : w.q.get("runs") === "all" ? [
    run({ goal: "Make the parser tests pass", status: "working", round: 2, step: "fixing 2 failing tests", head: "9c1e4f2a", setup: [{ run: "git worktree add ../api-parser -b fix-parser", skipped: "" }], ready: "its check runs: 2 failing, 10 of 12 pass.",
      rounds: [round(1, 0, false, { said: "Quotes now stay in the token; two tests still read them stripped.", files: ["src/parser.rs"], failing: ["parser::keeps_quotes", "parser::trims_ends"], asked: [{ q: "Should trim_ends keep tabs?", answer: "Yes, keep tabs" }] }), round(2, 8, null)], ...(w.q.get("chip") === "1" ? { session_id: "eng", project: "order-engine", spent_usd: 1.2, time_min: 45, spend_usd: 10, clock_ms: 14 * 60000 } : {}) }),
    run({ loop_id: "l-export", goal: "Fix the failing export tests", project: "web", cwd: "/Users/me/web", check_cmd: "npm test", status: "green", round: 2, rounds: [round(1, 0, false), round(2, 8, true)], base, changes, ended_ms: t0 + 15 * 60000 }),
    run({ loop_id: "l-dates", goal: "Make the date tests pass", status: "stopped", round: 3, why: "Used its 3 rounds before the check passed.", rounds: [round(1, 0, false), round(2, 8, false), round(3, 16, false)], base, changes, ended_ms: t0 + 23 * 60000 }),
  ] : [];
  // &pins=lmain,lpr (#1516): those loops pinned, in that order, as Cue read them back after a restart.
  (w.q.get("pins") || "").split(",").filter(Boolean).forEach((id, k) => { const l = list.find((x) => x.id === id); if (l) l.pinned_ms = t0 - 3600000 + k * 60000; });
  // &dec=1: the running and the green run carry the decisions their leads made (and a teammate's, a risky one).
  const dec = (id, round, of, text, why, files, extra = {}) => ({ id, text, why, files, by: "", round, of, at_ms: t0 + round * 8 * 60000, status: "open", change: "", applied_round: 0, risky: "", ...extra });
  if (w.q.get("dec") === "1" && runs.length) {
    runs[0].decisions = [
      dec("d1", 1, 3, "Quotes are kept in the token, not stripped", "the old parser kept them and callers rely on it", ["src/parser.rs"]),
      dec("d2", 2, 3, "Trim only ASCII whitespace", "the spec doesn't say; Unicode trimming changed 3 snapshots", ["src/parser.rs", "tests/parser.rs"], { by: "rows" }),
    ];
    runs[1].decisions = [
      dec("d1", 1, 2, "Export dates as ISO 8601 in UTC", "the API already sends UTC", ["src/export/csv.ts"], { risky: "the goal's example shows local dates" }),
      dec("d2", 1, 2, "Quote every field", "simpler than quoting only when needed", ["src/export/csv.ts"], { status: "kept" }),
    ];
  }
  /** A session id sent as Tauri reads it (sessionId); missing: refused, as Tauri refuses a missing argument. */
  const needSid = (sid) => { if (!sid) throw "invalid args `sessionId`: command missing required key sessionId"; return sid; };
  return {
    loop_runs: () => runs,
    // A run's changes since it began, as one diff (src-tauri/src/ipc/loops.rs loop_run_diff): each of its Changed files.
    loop_run_diff: ({ id }) => {
      const r = runs.find((x) => x.id === id);
      if (!r) throw "that run is gone";
      // &shared=1: the folder is shared, and three files another session edited meanwhile show in it too.
      const others = w.q.has("shared") ? [{ path: "ui/a.js" }, { path: "ui/b.js" }, { path: "ui/other.js" }] : [];
      return [...(r.changes?.files || []), ...others].map((f) => `diff --git a/${f.path} b/${f.path}\n--- a/${f.path}\n+++ b/${f.path}\n@@ -1,2 +1,3 @@\n-old ${f.path}\n+new ${f.path}\n+more\n same\n`).join("");
    },
    loop_decide: ({ id, decision, act, text }) => {
      const r = runs.find((x) => x.id === id), d = r.decisions.find((x) => x.id === decision);
      // A decision that waits for you: Approve, Change (do this instead), Stop (src-tauri/src/hub/loops/loop_decisions.rs).
      if (d.status === "asking") {
        if (act === "keep") throw "Approve it, change it, or stop the run first";
        if (act === "stop") { r.decisions.filter((x) => x.status === "asking").forEach((x) => { x.status = "declined"; }); Object.assign(r, { status: "aside", stop: "" }); w.emit("loop-runs", runs); return "Stopped: it won't do that. Its changes stay in the folder"; }
        if (act === "change" && !text?.trim()) throw "Say what you want instead";
        Object.assign(d, act === "change" ? { status: "changed", change: text.trim(), applied_round: r.round } : { status: "approved" });
        const left = r.decisions.filter((x) => x.status === "asking").length;
        if (!left) { r.decisions.forEach((x) => { if (x.asked) x.told = true; }); Object.assign(r, { status: "working", stop: "", why: "", step: "carrying on with your answer", ended_ms: null }); }
        w.emit("loop-runs", runs);
        const did = act === "change" ? "Sent your change" : "Approved";
        return left ? `${did}; ${left} more wait${left === 1 ? "s" : ""} for you` : `${did}: it carries on with round ${r.round}`;
      }
      if (act === "keep") { d.status = d.status === "kept" ? "open" : "kept"; w.emit("loop-runs", runs); return d.status === "kept" ? "Kept" : "Marked open again"; }
      if (!text?.trim()) throw "Say what you want instead";
      if (r.status === "committed" || r.status === "discarded") return "Not redone: it's committed. New loop from this starts one with your change";
      Object.assign(d, { status: "changed", change: text.trim(), applied_round: 0 });
      if (["green", "stopped", "aside"].includes(r.status)) {
        r.round += 1; r.max_rounds = Math.max(r.max_rounds, r.round);
        d.applied_round = r.round;
        Object.assign(r, { status: "working", step: "working on your fixes", ended_ms: null });
        r.rounds.push({ ...round(r.round, 30, null), started_ms: w.now(), notes: `You decided ${d.text} in round ${d.round}; the user wants ${d.change} instead.` });
        w.emit("loop-runs", runs);
        return "Sent: a round to redo it";
      }
      w.emit("loop-runs", runs);
      return "Will apply next round";
    },
    loop_start: ({ id, cwd }) => {
      const l = list.find((x) => x.id === id);
      // ?nofolder=1: Cue can't find the loop's folder on this Mac until one is chosen (ipc/loop_folder.rs).
      if (w.q.get("nofolder") === "1" && !cwd && !l.cwd) throw `no folder: Cue couldn't find ${l.project}'s folder on this Mac: choose it`;
      // A run of it under way or paused: refused (ipc/loops.rs RUNNING).
      if (runs.some((x) => x.loop_id === id && ["working", "checking", "reviewing", "limited", "committing", "paused", "held"].includes(x.status))) throw "It's already running: Open it";
      if (cwd) l.cwd = cwd;
      // No check command and the reviewer not chosen: its lead proposes one first (round 0).
      if (!l.check_cmd && !l.judge) {
        const r = run({ loop_id: id, goal: l.goal, done_when: l.done_when, project: l.project, check_cmd: "", max_rounds: l.max_rounds, on_green: l.on_green, status: "working", round: 0, rounds: [], step: "proposing a check command", created_ms: w.now() });
        runs.unshift(r);
        return r;
      }
      const r = run({ loop_id: id, goal: l.goal, done_when: l.done_when || "", project: l.project, check_cmd: l.check_cmd, max_rounds: l.max_rounds, on_green: l.on_green, status: "working", round: 1, step: "working on it", created_ms: w.now(), rounds: [{ ...round(1, 0, null), started_ms: w.now() }] });
      runs.unshift(r);
      return r;
    },
    loop_act: ({ id, act, text }) => {
      const r = runs.find((x) => x.id === id);
      // A check proposed before round 1: Use this (words refused) or Let the reviewer judge; round 1 starts.
      if ((act === "usecheck" || act === "judge") && r.stop === "check") {
        const cmd = act === "judge" ? "" : (text || "").trim();
        if (cmd && /^\p{Lu}/u.test(cmd) && cmd.split(/\s+/).length >= 3) throw "Cue can't run that: it isn't a program your shell knows";
        Object.assign(r, { check_cmd: cmd, round: 1, rounds: [{ ...round(1, 0, null), started_ms: w.now() }], status: "working", stop: "", why: "", step: "working on it", ended_ms: null });
        w.emit("loop-runs", runs);
        return cmd ? `Started: Cue runs ${cmd} after each round` : "Started: the reviewer judges when it's done";
      }
      // Let tonight's run go: the next scheduled run starts at its time, this one still waiting on you.
      if (act === "let_next") {
        r.lets_next = true;
        w.emit("loop-runs", runs);
        return "Its next run goes at its time";
      }
      // Up next's Pause before it / Go on to it: flips the flag; the round's end pauses it.
      if (act === "pause_next") {
        r.pause_next = !r.pause_next;
        w.emit("loop-runs", runs);
        return r.pause_next ? "It pauses before its next round" : "It goes on to its next round";
      }
      if (act === "discard" && !r.changes?.files?.length) {
        Object.assign(r, { status: "discarded" });
        w.emit("loop-runs", runs);
        return `Ended: nothing in its folder to undo${r.outside?.length ? `. Not undone, outside its folder: ${r.outside.join(", ")}` : ""}`;
      }
      const to = { pause: "paused", resume: "working", stop: "stopped", commit: "committing", fixes: "working", aside: "aside", discard: "discarded", more: "working", allow: "checking", leave: "working", takeover: "paused", wait: "held", pause_other: "checking", rereview: "reviewing" }[act];
      if (act === "fixes" && !text?.trim()) throw "Say what to fix";
      Object.assign(r, { status: to, why: act === "stop" ? `You stopped it in round ${r.round}.` : r.why, step: act === "wait" ? `waiting for ${(r.stop_with || "").split(" · ")[0]}` : r.step });
      w.emit("loop-runs", runs);
      return { pause: "Paused", resume: "Resumed", stop: "Stopped", commit: `Asked it to commit on ${text || "fix-parser"}`, fixes: "Sent: another round", aside: "Set aside", discard: "Discarded: its folder is back as it was", more: act === "more" && text ? `Spend raised to ${text}` : "One more round", allow: "Allowed: it carries on", leave: "Sent: put those files back, as another round", takeover: "Taken over: it's yours until you Resume" }[act];
    },
    pick_folder: () => "/Users/me/code/web",
    // Read's Open file…: cancelled unless a test picks one.
    pick_file: () => null,
    loops_list: () => [...list].sort((a, b) => b.created_ms - a.created_ms),
    loop_templates: () => [
      { template: "Fix until green", goal: "Make the suite pass on this branch; don't change what the tests assert", check_cmd: "", max_rounds: 3, on_green: "wait", time_min: 30, spend_usd: 6, scope: [], signoff: ["**/migrations/**"], schedule: null, mates: [] },
      { template: "Build from a spec", goal: "", check_cmd: "", max_rounds: 4, on_green: "wait", time_min: 90, spend_usd: 20, scope: [], signoff: ["**/migrations/**"], schedule: null, mates: [{ name: "first", what: "", files: [] }, { name: "second", what: "", files: [] }] },
      { template: "Bug bash over a list", goal: "Fix each of these issues: ", check_cmd: "", max_rounds: 2, on_green: "wait", time_min: 60, spend_usd: 12, scope: [], signoff: ["**/migrations/**"], schedule: null, mates: [] },
      { template: "Keep a branch green", goal: "Keep this branch green: when the suite is red, fix it", check_cmd: "", max_rounds: 2, on_green: "commit", time_min: 30, spend_usd: 3, scope: [], signoff: ["**/migrations/**"], schedule: { every: "daily", at_min: 120, day: 0, at_ms: 0, paused: false }, mates: [] },
    ],
    // Tauri hands a command its arguments camelCased: sessionId, as the window must send it.
    loop_draft: ({ sessionId }) => ({ project: "api-server", session_id: needSid(sessionId), goal: "Fix the date parser so the suite passes", check_cmd: "cargo test --lib dates", max_rounds: 5, on_green: "wait", time_min: 45, spend_usd: 10, scope: ["src/dates.rs"], signoff: ["**/migrations/**"], schedule: null, mates: [], cwd: "/Users/me/api", sources: { goal: "your message at 13:40", check: "seen run in this chat at 14:02", scope: "files this chat changed", reviewer: "the lead's model" } }),
    // A loop drafted in a reply (src-tauri/src/hub/loops: loop_draft_steps, loop_start_draft): a step that pushes or
    // deletes counts one-way here; Start refuses it without approve.
    loop_draft_steps: ({ draft }) => (draft.setup || []).map((s) => ({ run: s.run, in: s.in || "", why: s.why || "", one_way: /git push/.test(s.run) ? ["it pushes: the remote can't be unpushed"] : /rm -rf/.test(s.run) ? ["it deletes files outside git"] : [] })),
    loop_start_draft: ({ sessionId, draft, approve }) => {
      const session_id = needSid(sessionId);
      const steps = (draft.setup || []).filter((s) => /git push|rm -rf/.test(s.run));
      if (steps.length && !approve) throw `${steps[0].run} is one-way: approve it to start`;
      // Cue saves the draft as a loop (its name, summary and plan kept), then starts it.
      const l = made({ name: draft.name || "", summary: draft.summary || "", plan: draft.plan || [], goal: draft.goal, done_when: draft.done_when, project: draft.project, check_cmd: draft.check || "", max_rounds: draft.rounds || 5, cwd: draft.folder });
      list.push(l);
      const r = run({ loop_id: l.id, session_id: `s-draft-${n}`, goal: draft.goal, done_when: draft.done_when, project: draft.project, cwd: draft.folder, check_cmd: draft.check || "", max_rounds: draft.rounds || 5, status: "working", round: 0, rounds: [], step: "making its folder", created_ms: w.now(), from: session_id });
      runs.unshift(r);
      w.emit("loop-runs", runs);
      return r;
    },
    // What Start or Check again is running now (#1685): nothing, unless a spec says (cue.override).
    loop_draft_progress: ({ sessionId }) => (needSid(sessionId), null),
    // Check again: ready unless the draft's check names a folder the fake says isn't there.
    loop_ready_draft: ({ sessionId, draft }) => {
      needSid(sessionId);
      if (/missing/.test(draft.check || "")) throw `Not ready: scripts/missing not found (its check: ${draft.check}); nothing was started.`;
      return "its check passes now.";
    },
    loop_save: ({ l }) => {
      if (!l.goal?.trim()) throw "Say what the loop is for.";
      if (!l.done_when?.trim()) throw "Say when it's done, in plain words.";
      // Cue asks your shell; here, a sentence is the one thing that isn't a command.
      if (/^\p{Lu}/u.test(l.check_cmd || "") && l.check_cmd.split(/\s+/).length >= 3) throw "The check command isn't one Cue can run: it isn't a program your shell knows. Say it in plain words under Done when, and leave Check command empty (the lead proposes one at Start) or write a command.";
      // An edit (it has an id) replaces that loop, keeping when it was made.
      const at = l.id ? list.findIndex((x) => x.id === l.id) : -1;
      if (l.id && at < 0) throw "that loop is gone";
      if (at >= 0) { list[at] = { ...list[at], ...l, goal: l.goal.trim(), check_cmd: l.check_cmd.trim(), updated_ms: w.now() }; return list[at]; }
      const saved = made({ ...l, goal: l.goal.trim(), check_cmd: l.check_cmd.trim() });
      list.push(saved);
      return saved;
    },
    // Edit on a loop's card while its run is under way (src-tauri/src/ipc/loops.rs loop_save_live): saved as loop_save
    // does; the run takes the changes from its next round, the one under way keeps what it started with.
    loop_save_live: ({ l }) => {
      const at = list.findIndex((x) => x.id === l.id);
      if (at < 0) throw "that loop is gone";
      if (!l.goal?.trim()) throw "Say what the loop is for.";
      list[at] = { ...list[at], ...l, goal: l.goal.trim(), check_cmd: (l.check_cmd || "").trim(), updated_ms: w.now() };
      const r = runs.find((x) => x.loop_id === l.id && ["working", "checking", "reviewing", "limited", "committing", "paused", "held"].includes(x.status));
      const from_round = r ? r.round + 1 : 0;
      return { loop: list[at], said: r ? `Saved: applies from round ${from_round}` : "Saved: the next run uses it", from_round };
    },
    // The band's rules and notes (src-tauri/src/ipc/loops.rs loop_rules, loop_note, loop_note_del): saved to the loop
    // whatever its run is doing (the run keeps its own copy).
    loop_rules: ({ id, key, text }) => {
      const l = list.find((x) => x.id === id);
      if (key === "on_green" && !["wait", "commit"].includes(text)) throw "On green: wait for you, or commit.";
      // "May do alone" and "asks you first" may be empty (they say what its settings do), and are kept short.
      if (!String(text).trim() && (key === "goal" || key === "done_when")) throw key === "goal" ? "Say what the loop is for." : "Say when it's done, in plain words.";
      if ((key === "alone" || key === "asks") && String(text).trim().length > 500) throw "Keep it under 500 characters: its lead gets it every run.";
      l[key] = String(text).trim();
      return l;
    },
    loop_note: ({ loopId, id, text }) => {
      const l = list.find((x) => x.id === loopId);
      if (!text.trim()) throw "Say what it should keep in mind.";
      if (text.trim().length > 300) throw "Keep a note under 300 characters.";
      l.notes ||= [];
      if (id) l.notes.find((n) => n.id === id).text = text.trim();
      else l.notes.push({ id: `n${++n}`, text: text.trim(), by: "you", run_id: "", at_ms: w.now() });
      return null;
    },
    loop_note_del: ({ loopId, id }) => { const l = list.find((x) => x.id === loopId); l.notes = (l.notes || []).filter((x) => x.id !== id); return null; },
    // A loop pinned or unpinned (ipc/loops.rs loop_pin): kept on it as pinned_ms, as loops_list reads it back.
    loop_pin: ({ id, pinned }) => { const l = list.find((x) => x.id === id); if (l) l.pinned_ms = pinned ? l.pinned_ms || Date.now() : 0; return null; },
    // Close (#1508): a run of it under way stops first, then it's marked closed; open: the mark cleared.
    loop_close: ({ id, open }) => {
      const l = list.find((x) => x.id === id);
      if (!l) throw "that loop is gone";
      if (open) { delete l.closed_ms; w.emit("loop-notes", null); return "Opened it again"; }
      const live = runs.filter((r) => r.loop_id === id && ["working", "checking", "reviewing", "limited", "paused", "committing", "held"].includes(r.status));
      for (const r of live) Object.assign(r, { status: "stopped", stop: "you", why: `You stopped it in round ${r.round}.`, ended_ms: w.now() });
      l.closed_ms = w.now();
      w.emit("loop-runs", runs); w.emit("loop-notes", null);
      return live.length ? "Stopped it and closed it" : "Closed it";
    },
    loop_delete: ({ id }) => { const i = list.findIndex((l) => l.id === id); if (i >= 0) list.splice(i, 1); return "Deleted it"; },
    loop_checks: ({ cwd }) => (cwd.endsWith("/web") ? [{ cmd: "npm test", from: "package.json" }] : cwd.endsWith("/api") ? [{ cmd: "pytest", from: "pytest.ini" }] : []),
  };
});
