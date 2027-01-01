// Fakes for src-tauri/src/ipc/settings.rs: settings, drafts, the clipboard, links, notifications, updates, and
// connecting an agent's hooks. Drafts the real app keeps in ~/.cue/cue.db are kept in this browser here.
CueBridge.area("settings", (w) => {
  const DRAFTS = "preview.drafts";
  const drafts = () => { try { return JSON.parse(localStorage.getItem(DRAFTS) || "{}"); } catch { return {}; } };
  // A 1×1 PNG: what a pasted or attached image reads as.
  const PIXEL = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";

  /** Each session's project as the scenario had it, before any move. */
  const own = new Map();
  /** The sessions in `moves` shown under the project each was moved to, the rest under their own again, as
   *  hub/mod.rs move_projects builds every snapshot. */
  const moveProjects = (moves) => {
    for (const list of ["items", "history", "sessions", "parked", "ended"]) {
      for (const r of w.state[list] || []) {
        if (!own.has(r.session_id)) own.set(r.session_id, r.folder_project ?? r.project);
        const to = moves[r.session_id];
        r.project = to ?? own.get(r.session_id);
        if (to) r.folder_project = own.get(r.session_id); else delete r.folder_project;
      }
    }
  };

  /** Ask me before as config.rs effective gives it (one_way.rs view), for a scenario recorded before it had it: what
   *  you set per project, the projects asked, the kinds with their words, the defaults. Once, the first time the state is read. */
  const ONE_WAY_KINDS = [["main", "Pushing to main", true], ["push", "Pushing any branch", true], ["release", "Releasing", true], ["deploy", "Deploying", false], ["data", "Deleting files", true], ["outside", "Files outside the project", false]];
  const oneWayFill = () => {
    const p = w.state?.settings && (w.state.settings.project ||= {});
    // A Desk's own view of it (one_way.rs desk_view), for a scenario recorded before Desks had it: already asked.
    for (const d of w.state?.desk?.projects || []) d.ask_before ||= { project: d.workspace_project || d.project, kinds: [{ key: "main", label: "Pushing to main" }], asked: true, ticks: ["main"] };
    if (p && !p.oneway) p.oneway ={ set: {}, asked: [], kinds: ONE_WAY_KINDS.map(([key, label, offered]) => ({ key, label, offered, why: offered ? "" : "Cue can't check it" })), default: ["main"], ask_default: ["main", "release", "data"] };
  };
  /** How work lands as lands.rs desk_view gives it, for `place` (cue, repo or folder) and what's saved. */
  // The Desk's one table of words (desk/lands_words.rs PARTS, #1335): a copy, as plain JSON between the markers, that
  // desk/lands_tests.rs holds to the table itself, so the window's specs see the words the app sends.
  const WORDS = /* words: desk/lands_words.rs PARTS */ {
    "parts": [
      {
        "key": "where",
        "label": "Where an item works",
        "ask": "Each item works in",
        "choices": [
          {
            "key": "shared",
            "label": "Shared folder",
            "help": "The project's own folder. The Desk commits only the item's own files.",
            "hint": "Every session works in the project's own folder. The Desk commits only the item's own files."
          },
          {
            "key": "copy",
            "label": "Own copy",
            "help": "Its own copy of the project, cut from main when it starts.",
            "hint": "Each item gets its own copy of the project, cut from main when it starts. Cue makes it and removes it once the item is on main."
          },
          {
            "key": "branch",
            "label": "A branch",
            "help": "Its own branch in the project's folder, one item at a time.",
            "hint": "Each item works on its own branch in the project's own folder, one item at a time. Cue makes the branch when the item starts and removes it once the item is on main."
          }
        ]
      },
      {
        "key": "how",
        "label": "How it gets onto main",
        "ask": "How does it get onto main?",
        "choices": [
          {
            "key": "squash",
            "label": "One commit",
            "help": "One commit, named after the item.",
            "hint": "The Desk puts each item on main as one commit, named after the item. One at a time."
          },
          {
            "key": "merge",
            "label": "A merge",
            "help": "A merge commit, the item's commits under it.",
            "hint": "The Desk puts each item on main as a merge commit, named after the item, with the item's own commits kept under it. One at a time."
          },
          {
            "key": "pr",
            "label": "A pull request",
            "help": "A pull request per item. It lands once that's merged; Cue never merges it, one already in review included.",
            "hint": "The Desk checks each item, pushes its branch and opens a pull request. It lands once the pull request is merged. Cue never merges it: picked, this covers pull requests already in review too."
          },
          {
            "key": "pr_auto",
            "label": "Pull request, merged when checks pass",
            "help": "A pull request per item. It merges by itself once its checks pass, one already in review included.",
            "hint": "The Desk checks each item, pushes its branch and opens a pull request, which merges by itself as soon as GitHub's checks pass (GitHub's auto-merge, or Cue merging it). Then it lands here as usual. A failed check shows on the item and nothing merges. Picked, this covers pull requests already in review too."
          },
          {
            "key": "merge_queue",
            "label": "GitHub's merge queue",
            "help": "A pull request per item, in GitHub's merge queue. Done once it merges.",
            "hint": "The Desk pushes each item's branch, opens a pull request and puts it in GitHub's merge queue. GitHub tests it and merges it, and the item is done then. Nothing runs on this Mac after it."
          },
          {
            "key": "owner",
            "label": "I commit it",
            "help": "Nothing is committed. You look and commit.",
            "hint": "The Desk commits nothing. A finished item shows its changed files and waits for you."
          }
        ]
      },
      {
        "key": "check",
        "label": "Check before it lands",
        "ask": "Check it before it lands?",
        "choices": [
          {
            "key": "none",
            "label": "No, land it",
            "help": "Nothing is run. It lands as not checked.",
            "hint": "Nothing is run. An item lands and says \"landed, not checked\"."
          },
          {
            "key": "command",
            "label": "Yes, run my checks",
            "help": "Your steps run on main plus the item. One fails, nothing lands.",
            "hint": "Your steps run in order in a clean copy of main plus the item, as in your terminal. The first that fails stops the rest, and nothing reaches main. Up to 15 minutes a step and 30 in all, counting anything a step leaves running in the background."
          }
        ]
      },
      {
        "key": "after",
        "label": "Once it's on main",
        "ask": "Once it's on main?",
        "choices": [
          {
            "key": "nothing",
            "label": "Nothing",
            "help": "An item is done once it's on main.",
            "hint": "Landed is the last step: an item is done when it's on main."
          },
          {
            "key": "command",
            "label": "Run my steps",
            "help": "Your steps, in the main folder, once it's on main.",
            "hint": "Once the item is on main, your steps run in order in the project's main folder, as in your terminal. Start a line with [Name] to name its step. The first that fails stops the rest, and the item waits for you. Up to 15 minutes a step and 30 in all, counting anything a step leaves running in the background."
          }
        ]
      },
      {
        "key": "after_when",
        "label": "When my steps run",
        "ask": "When do they run?",
        "choices": [
          {
            "key": "each",
            "label": "As each item lands",
            "help": "Right after each item is on main.",
            "hint": "Your steps after landing run as soon as an item is on main."
          },
          {
            "key": "queue",
            "label": "Together, in a batch",
            "help": "Items wait at the end of Landing. Your steps run once for all of them a set time after the first one waits (Install after), or at once when you tap Install now or tell the lead.",
            "hint": "Items on main wait at the end of Landing. Your steps run once for all of them a set time after the first one waits (Install after), or at once when you tap Install now or tell the lead to install."
          }
        ]
      },
      {
        "key": "install",
        "label": "Install",
        "ask": "When is it installed?",
        "choices": [
          {
            "key": "now",
            "label": "Right away",
            "help": "As soon as it lands. A change that breaks the full test run is taken back off main and the app goes back to the last version that passed.",
            "hint": "Each item is installed as soon as it's on main. If the full test run then fails on it, Cue takes that change back off main, opens the item again and puts the app back on the last version that passed. A finishing step that stops is tried once more before the lead hears of it."
          },
          {
            "key": "passed",
            "label": "After the full test run passes",
            "help": "Items wait until the full test run passes on main, about 20 minutes.",
            "hint": "Items on main wait until the full test run passes on their commit before they're installed. A run that fails on an item holds the install for up to 4 hours and closes main until a run passes."
          }
        ]
      },
      {
        "key": "check_first",
        "label": "When you check",
        "ask": "When do you check?",
        "choices": [
          {
            "key": "finished",
            "label": "Once it's finished",
            "help": "It lands and its steps after run; then it's with you to check.",
            "hint": ""
          },
          {
            "key": "before",
            "label": "Before it lands",
            "help": "It waits on its own copy for your Looks right; then it lands and its steps after run.",
            "hint": ""
          }
        ]
      },
      {
        "key": "push",
        "label": "Send it to GitHub",
        "ask": "Send it to GitHub?",
        "choices": [
          {
            "key": "after",
            "label": "Right away",
            "help": "As soon as it lands. Nothing there is ever overwritten.",
            "hint": "Each finished item goes to GitHub as soon as it lands, without asking, so GitHub and your other computers stay current. Nothing there is ever overwritten."
          },
          {
            "key": "passed",
            "label": "Once my steps pass",
            "help": "After your steps after landing succeed. One fails, nothing is sent.",
            "hint": "Each finished item goes to GitHub without asking, but only once your steps after landing (an install, a deploy) have passed. If one fails, nothing is sent and the item goes back to its session with why. Nothing there is ever overwritten."
          },
          {
            "key": "ask",
            "label": "Ask me",
            "help": "You're asked each time.",
            "hint": "You're asked first. Sending keeps GitHub and your other computers current."
          },
          {
            "key": "never",
            "label": "Never",
            "help": "You push it yourself.",
            "hint": "Nothing is sent. GitHub and your other computers get the work only when you push it yourself."
          }
        ]
      },
      {
        "key": "tests",
        "label": "Tests",
        "ask": "Should sessions write tests?",
        "choices": [
          {
            "key": "none",
            "label": "No tests",
            "help": "Cue stops any test a session starts. Nothing is tested.",
            "hint": ""
          },
          {
            "key": "changed",
            "label": "What they change",
            "help": "Cue stops a run of the whole suite; tests for what changed run.",
            "hint": ""
          },
          {
            "key": "changed_full",
            "label": "Changed, then all",
            "help": "The tests for what changed as they work, all of them before done.",
            "hint": ""
          },
          {
            "key": "all",
            "label": "All of them",
            "help": "Every test before they say done.",
            "hint": ""
          }
        ]
      },
      {
        "key": "waits",
        "label": "Items waiting on another start",
        "ask": "Items waiting on another start",
        "choices": [
          {
            "key": "landed",
            "label": "When it lands",
            "help": "An item queued after another starts once that one is on main.",
            "hint": ""
          },
          {
            "key": "checked",
            "label": "When you've checked it",
            "help": "An item queued after another starts once you've said that one looks right.",
            "hint": ""
          }
        ]
      },
      {
        "key": "crew_split",
        "label": "Crew members",
        "ask": "May a session start crew members?",
        "choices": [
          {
            "key": "off",
            "label": "Never",
            "help": "Sessions do the work themselves, one at a time.",
            "hint": "Each session does its work itself and starts no teammates."
          },
          {
            "key": "auto",
            "label": "When the lead decides",
            "help": "",
            "hint": "A session hands a task with independent parts to teammates, one per part, and does small ones itself."
          },
          {
            "key": "on",
            "label": "Always",
            "help": "",
            "hint": "Each message to a session is split into its parts, each handed to a teammate of its own."
          }
        ]
      },
      {
        "key": "crew_back",
        "label": "When crew work comes back",
        "ask": "When crew work comes back?",
        "choices": [
          {
            "key": "auto",
            "label": "The lead handles it",
            "help": "The lead sends fixes back or takes it; you're asked only after that.",
            "hint": "A clean review is committed to the teammate's own branch, and findings go back to it by themselves."
          },
          {
            "key": "wait",
            "label": "Ask me",
            "help": "Each piece waits for your Commit or Send fixes.",
            "hint": "Every review waits for you."
          }
        ]
      },
      {
        "key": "crew_review",
        "label": "Review crew work",
        "ask": "Review crew work?",
        "choices": [
          {
            "key": "code",
            "label": "If it changed files",
            "help": "",
            "hint": "Only a teammate whose changes Cue sees in a git repository is reviewed."
          },
          {
            "key": "always",
            "label": "Always",
            "help": "",
            "hint": "Every finished teammate is reviewed."
          },
          {
            "key": "never",
            "label": "Never",
            "help": "",
            "hint": "No review by itself: you review by hand."
          },
          {
            "key": "commit",
            "label": "Never, Cue commits right away",
            "help": "",
            "hint": "No review: each finished teammate's work is committed to its own branch."
          }
        ]
      }
    ],
    "crew_commit": {
      "key": "crew_commit",
      "label": "Who commits crew work",
      "ask": "Who commits crew work?",
      "choices": [
        {
          "key": "review",
          "label": "Cue, after a clean review",
          "help": "Onto the crew member's branch, once its review is clean.",
          "hint": ""
        },
        {
          "key": "commit",
          "label": "Cue, right away",
          "help": "Onto its branch as it finishes, with no review.",
          "hint": ""
        },
        {
          "key": "never",
          "label": "I do",
          "help": "Nothing is committed by itself.",
          "hint": ""
        }
      ]
    },
    "deploy": {
      "key": "deploy",
      "label": "Deploy it",
      "help": ""
    }
  } /* end words */;
  /** Choices the fake shows as not built yet, to test how such a choice looks. */
  const NOT_YET = { where: ["branch"] };
  const LANDS_PARTS = (WORDS.parts || []).map((p) => [p.key, p.label, p.choices.map((c) => [c.key, c.label, NOT_YET[p.key]?.includes(c.key) ? null : c.hint, c.help]), p.ask]);
  // A way's When do you check? (#1483), as desk_view's parts bring it, while the copy of the table above has none.
  if (!LANDS_PARTS.some((p) => p[0] === "check_first")) LANDS_PARTS.push(["check_first", "When do you check?", [
    ["finished", "Once it's finished", "", "It lands and its steps after run; then it's with you to check."],
    ["before", "Before it lands", "", "It waits on its own copy for your Looks right; then it lands and its steps after run."],
  ], "When do you check?"]);
  // Before it lands where it can't wait (#2109, desk/lands_try.rs): its few words and why for each place.
  const CF_OFF = { off_why: "needs each item in its own copy", off_where: {
    branch: "on a branch the waiting item would keep the project's folder and hold up every other item",
    shared: "in the shared folder its changes would wait among everyone else's" } };
  const CREW_DEFAULT = { crew_split: "auto", crew_at_once: 3, crew_back: "auto", crew_review: "code", crew_rounds: 1, install_wait: 5, install: "now" };
  // A Desk's limits (#1551, desk/lands_limits.rs ALL), each at today's value.
  const LIMITS = [
    { key: "new_session_disk_gb", label: "Free disk for a new session", unit: "GB", default: 10, min: 1, max: 200, by: 5, help: "A machine with less free takes no new session; its items go to the next machine or wait." },
    { key: "queue_wait_min", label: "A queued item waits", unit: "minutes", default: 20, min: 1, max: 240, by: 5, help: "For the busy session it's next for; then a fresh session takes it." },
    { key: "cold_max_k", label: "A fresh session is cheaper from", unit: "k", default: 200, min: 50, max: 1000, by: 25, help: "From this size, waking a session costs more than starting a fresh one: one whose cache ran out takes no new work, one holding an item is compacted in place as its cache runs out, and the lead is compacted in place at once." },
    { key: "compact_at_k", label: "A holder is compacted at", unit: "k", default: 400, min: 100, max: 2000, by: 25, help: "A session holding an item is compacted in place once it reaches this size, its cache warm or not." },
    { key: "idle_max", label: "Idle sessions kept open", unit: "sessions", default: 12, min: 3, max: 50, by: 1, help: "Past this many, the longest idle close by themselves (never one at work or asking you); an item to check keeps its place, and Send back reopens its session." },
    { key: "stuck_after_min", label: "Stuck after", unit: "minutes", default: 20, min: 5, max: 240, by: 5, help: "A session at work that writes nothing this long counts as stuck, and the lead is told." },
    { key: "landing_stuck_min", label: "Finishing stuck after", unit: "minutes", default: 15, min: 5, max: 240, by: 5, help: "An item's finishing that hasn't moved this long, with no step of it running, counts as stuck, and the lead is told." },
    { key: "step_cap_min", label: "One step may run", unit: "minutes", default: 15, min: 1, max: 240, by: 5, help: "A step of a check or of what runs after landing that runs longer is stopped." },
    { key: "steps_cap_min", label: "All its steps may run", unit: "minutes", default: 30, min: 1, max: 480, by: 5, help: "All of one check's, or one item's after-landing steps, together; past it the step running is stopped." },
    { key: "full_run_quiet_min", label: "All tests wait for quiet", unit: "minutes", default: 30, min: 0, max: 240, by: 5, help: "The run of every test waits up to this long for nothing to be building or installing, then runs anyway." },
    { key: "full_run_limit_min", label: "All tests on another machine", unit: "minutes", default: 90, min: 15, max: 480, by: 15, help: "With no answer in this long, Cue stops waiting and runs them on this Mac." },
    { key: "copies_cap_gb", label: "Shared build files up to", unit: "GB", default: 30, min: 1, max: 500, by: 5, help: "A shared build cache bigger than this is cleared whole when nothing is building." },
    { key: "copies_low_gb", label: "Clear them when free is under", unit: "GB", default: 20, min: 1, max: 500, by: 5, help: "Under this free on a machine's disk, they're cleared whatever their size." },
  ];
  const LANDS_DEFAULT = {
    cue: { where: "copy", how: "squash", check: "command", after: "command", push: "ask", tests: "changed", waits: "landed", at_once: 3, check_steps: ["[Window loads] test ! -e scripts/check-window.mjs || node scripts/check-window.mjs ."], after_steps: ["[Build] app:build", "[Install] app:install", "[Restart] app:restart"], after_names: { building: "Build", installing: "Install", starting: "Restart" } },
    repo: { where: "copy", how: "squash", check: "none", after: "nothing", push: "ask", tests: "all", waits: "landed", at_once: 3, check_steps: [], after_steps: [] },
    folder: { where: "shared", how: "owner", check: "none", after: "nothing", push: "ask", tests: "all", waits: "landed", at_once: 3, check_steps: [], after_steps: [] },
  };
  const landsWhy = (part, key, place) => {
    const hint = LANDS_PARTS.find((p) => p[0] === part)[2].find((c) => c[0] === key);
    if (hint[2] == null) return "not yet";
    // When it's installed (#1731, desk/lands.rs): only Cue's own source has a full test run to wait for.
    if (part === "install" && key === "passed" && place !== "cue") return "only Cue's own project has a full test run";
    if (place === "folder" && ((part === "where" && key === "copy") || (part === "how" && (key === "squash" || key === "merge" || key === "pr" || key === "pr_auto" || key === "merge_queue")))) return "needs a git repository";
    return "";
  };
  const landsView = (project, place, saved) => {
    const set = { ...LANDS_DEFAULT[place], ...CREW_DEFAULT, onto: "", ...Object.fromEntries(LIMITS.map((x) => [x.key, x.default])), ...saved };
    // As lands.rs `short`: a choice's label, its first letter small ("I" stays I).
    const said = (l) => (/^I( |$)/.test(l) ? l : l.charAt(0).toLowerCase() + l.slice(1));
    const short = (part, k) => said(LANDS_PARTS.find((p) => p[0] === part)[2].find((c) => c[0] === k)[1]);
    const words = (p) => ({ ...p, choices: p.choices.map((c) => ({ ...c, ok: true, why: "" })) });
    return {
      project, place, set, summary: `${short("where", set.where)}, ${set.check === "none" ? "not checked" : "checked"}, ${short("how", set.how)}`,
      parts: LANDS_PARTS.map(([key, label, cs, ask]) => ({ key, label, ask, now: set[key], choices: cs.map(([k, l, hint, help]) => { const why = landsWhy(key, k, place); return { key: k, label: l, help: help || "", hint: hint || "", ok: !why, why, ...(key === "check_first" && k === "before" ? CF_OFF : {}) }; }) })),
      crew_commit: WORDS.crew_commit && words(WORDS.crew_commit), deploy: WORDS.deploy,
      at_once: { min: 1, max: 9 }, install_wait: { min: 0, max: 120 }, limits: LIMITS, crew_at_once: { min: 1, max: 9 }, crew_rounds: { min: 0, max: 5 },
      why: place === "folder" ? "This folder isn't a git repository, so items work in it directly, nothing is checked, and you commit their work yourself." : "",
    };
  };
  // Kept per Desk (#460); Cue's own place by the folder it works in (a Desk with none works in its project's).
  const landsPlace = (d) => d.folder ? (/\/cue$/.test(d.folder) ? "cue" : "repo") : ((d.workspace_project || d.project) === "cue" ? "cue" : "repo");
  const landsFill = () => {
    for (const d of w.state?.desk?.projects || []) d.lands ||= landsView(d.id || d.project, landsPlace(d), {});
  };
  /** A lead's proposed change (desk/hub/lead/lands.rs): its card carries `desk_lands`; your Yes saves it, as the hub does. */
  const plainAnswer = w.answer;
  w.answer = (id, outcome, opts) => {
    const it = plainAnswer(id, outcome, opts);
    const p = it?.tool_input?.desk_lands;
    if (p && outcome === "answered — Yes") {
      landsFill();
      for (const x of w.state.desk?.projects || []) {
        if ((x.id || x.project) !== p.project) continue;
        // The Desk's other settings (#1227, desk/settings_ask.rs): saved where their screen saves them.
        if (p.set.kind === "model") x.model = p.set.model;
        else if (p.set.kind === "away") x.away = { ...(x.away || {}), on: p.set.on, active: p.set.on, budget: p.set.budget, ended: "", since: w.now(), spent: 0 };
        else if (!p.set.kind) x.lands = landsView(p.project, x.lands.place, p.set);
      }
      w.changed(10);
    }
    return it;
  };
  const plainSnapshot = w.snapshot;
  w.snapshot = () => { oneWayFill(); landsFill(); return plainSnapshot(); };

  return {
    // "a.b" sets settings.a.b, as config.rs set does for the keys the window saves; Ask me before's map is its `set`.
    set_setting: ({ key, value }) => {
      const [a, b] = key.split(".");
      if (key === "project.oneway") { oneWayFill(); w.state.settings.project.oneway.set = value; w.changed(10); return null; }
      if (b == null) w.state.settings[a] = value; else (w.state.settings[a] ||= {})[b] = value;
      if (key === "project.moves") moveProjects(value || {});
      w.changed(10);
      return null;
    },
    // Ask me before (hub/guard.rs ask_before_set): the kinds saved, the project asked; null keeps them.
    // `unasked` (a new Desk's usual ticks): a project already asked keeps what it has.
    ask_before_set: ({ project, kinds, unasked }) => {
      oneWayFill();
      const ow = w.state.settings.project.oneway;
      if (unasked && ow.asked.includes(project)) return ow.set[project] || [];
      if (kinds) ow.set = { ...ow.set, [project]: kinds };
      if (!ow.asked.includes(project)) ow.asked = [...ow.asked, project];
      for (const d of w.state.desk?.projects || []) if (d.ask_before?.project === project) d.ask_before.asked = true;
      w.changed(10);
      return Array.isArray(ow.set[project]) ? ow.set[project] : ow.default;
    },
    // How work lands (desk/hub/core/view.rs desk_lands_set): saved for the Desk alone, refusing a choice not built yet or
    // one for Cue's own project on another's.
    desk_lands_set: ({ desk, lands }) => {
      landsFill();
      const d = (w.state.desk?.projects || []).find((x) => x.id === desk || x.project === desk);
      if (!d) throw "no such Desk";
      // Where its new sessions start (#597, desk/machine_pref.rs save): a machine Cue has, with the folder of the
      // clone there (given, or the one it knows); "" for this Mac. Sent on its own.
      // Several ticked (#661, machine_pref.rs save_many): its new items spread over them, each machine with its folder.
      if ("machines" in lands) {
        const ms = d.machines || { machine: "", machines: [] }, list = [...new Set(lands.machines)];
        if (!list.length) throw "where new sessions start: tick at least one place for new sessions to start";
        for (const n of list.filter(Boolean)) {
          const m = ms.machines.find((x) => x.name === n);
          if (!m) throw `where new sessions start: Cue has no machine called ${n}`;
          const folder = (lands.machine_folders?.[n] || "").trim().replace(/(.)\/+$/, "$1") || m.folder || "";
          if (!folder) throw `where new sessions start: give the folder of this repository's clone on ${m.label}`;
          if (!/^[\/~]/.test(folder)) throw `where new sessions start: the folder needs its full path on the machine (${folder} isn't one)`;
        }
        for (const n of list.filter(Boolean)) {
          const m = ms.machines.find((x) => x.name === n);
          m.folder = (lands.machine_folders?.[n] || "").trim().replace(/(.)\/+$/, "$1") || m.folder;
        }
        // How many at once on each (#711, machine_pref.rs save_at_once): 1 to 9.
        for (const [n, k] of Object.entries(lands.machine_at_once || {})) {
          const m = ms.machines.find((x) => x.name === n);
          if (!m) throw `where new sessions start: Cue has no machine called ${n}`;
          if (!(k >= 1 && k <= 9)) throw `where new sessions start: items at once on ${m.label} is 1 to 9`;
          m.at_once = k;
        }
        d.machines = { ...ms, machine: list[0], picked: list };
        w.changed(10);
        return d.lands;
      }
      // Lead hands work off (#1864, desk/hub/lead/lead_guard.rs set_hands_off): on or off, sent on its own.
      if ("lead_hands_off" in lands) {
        if (typeof lands.lead_hands_off !== "boolean") throw "Lead hands work off is on or off";
        d.lands = { ...d.lands, lead_hands_off: lands.lead_hands_off };
        w.changed(10);
        return d.lands;
      }
      // Where its work lands (#1020, machine_pref.rs save_lands_on): This Mac, or a machine the Desk has a folder on.
      if ("lands_on" in lands) {
        const ms = d.machines || { machine: "", machines: [] }, on = lands.lands_on || "";
        const m = on && ms.machines.find((x) => x.name === on);
        if (on && !m) throw `Cue has no machine called ${on}`;
        if (m && !m.folder) throw `give the folder of this repository's clone on ${m.label} first (tick it in Machines)`;
        d.machines = { ...ms, lands_on: on, lands_on_label: m ? m.full || m.label : "This Mac" };
        w.changed(10);
        return d.lands;
      }
      if ("machine" in lands) {
        const ms = d.machines || { machine: "", machines: [] }, m = ms.machines.find((x) => x.name === lands.machine);
        if (lands.machine && !m) throw `where new sessions start: Cue has no machine called ${lands.machine}`;
        const folder = (lands.machine_folder || "").trim().replace(/(.)\/+$/, "$1") || m?.folder || "";
        if (m && !folder) throw `where new sessions start: give the folder of this repository's clone on ${m.label}`;
        if (m && !/^[\/~]/.test(folder)) throw `where new sessions start: the folder needs its full path on the machine (${folder} isn't one)`;
        if (m) m.folder = folder;
        d.machines = { ...ms, machine: lands.machine, picked: [lands.machine] };
        w.changed(10);
        return d.lands;
      }
      const place = d.lands.place;
      for (const [part] of LANDS_PARTS) if (lands[part] && landsWhy(part, lands[part], place)) throw `${part}: ${lands[part]} can't be picked (${landsWhy(part, lands[part], place)})`;
      // Its ways to land (#954): the ones added come as `ways`, with the own way's name and the default's; at most 5
      // added, each name 1 to 24 characters and used once. The view has the own way first, its steps the Desk's own.
      const { ways, way_name, way_default, chosen, ...rest } = lands, was = d.lands;
      // Push changes only when it's among the parts you changed (#1273): otherwise it stays as saved.
      if (!(chosen || []).includes("push")) { if (was.set?.push) rest.push = was.set.push; else delete rest.push; }
      // The own way can come first in `ways` (`base`), giving its name and whether you check before it lands (#1483).
      const listedOwn = ways?.find((x) => x.base), ownCf = listedOwn ? !!listedOwn.check_first : !!was.ways?.find((x) => x.base)?.check_first;
      const own = (way_name ?? listedOwn?.name ?? was.ways?.find((x) => x.base)?.name ?? "Standard").trim() || "Standard";
      const added = ways?.filter((x) => !x.base) ?? (was.ways || []).filter((x) => !x.base);
      if (added.length > 5) throw "a Desk holds at most 5 more ways to land";
      const names = [own, ...added.map((x) => (x.name || "").trim())];
      for (const n of names) {
        if (!n || n.length > 24) throw `a way to land's name is 1 to 24 characters${n ? ` (${n} is longer)` : ""}`;
        if (names.filter((x) => x.toLowerCase() === n.toLowerCase()).length > 1) throw `two ways to land are called ${n}`;
      }
      // Which branch finished work goes on (#1190, desk/lands.rs onto_ok): a name git takes, not main, not desk/…; only
      // with own copies Cue lands, or a pull request onto it (#1540).
      const onto = (rest.onto ?? was.set?.onto ?? "").trim();
      if (onto && (/\s|\.\.|^-|[~^:?*\[\\]/.test(onto) || onto === "main" || onto === "master" || onto.startsWith("desk/"))) throw `"${onto}" isn't a name git takes for a branch`;
      if (onto && ((rest.where || was.set?.where) !== "copy" || (rest.how || was.set?.how) === "owner")) throw "Another branch needs each item in its own copy";
      rest.onto = onto;
      // Install after (#1550, desk/lands_wait.rs): 0 to 120 minutes; not sent, kept as saved.
      if ("install_wait" in rest && !(Number.isInteger(rest.install_wait) && rest.install_wait >= 0 && rest.install_wait <= 120)) throw "Install after is 0 to 120 minutes";
      if (!("install_wait" in rest) && was.set?.install_wait != null) rest.install_wait = was.set.install_wait;
      // When it's installed (#1731): "now" or "passed"; not sent, kept as saved.
      if ("install" in rest && !["now", "passed"].includes(rest.install)) throw `install: ${rest.install} isn't a choice`;
      if (!("install" in rest) && was.set?.install) rest.install = was.set.install;
      // Limits (#1551): each in its range; not sent, kept as saved.
      for (const x of LIMITS) {
        if (x.key in rest && !(Number.isInteger(rest[x.key]) && rest[x.key] >= x.min && rest[x.key] <= x.max)) throw `${x.label} is ${x.min} to ${x.max}`;
        if (!(x.key in rest) && was.set?.[x.key] != null) rest[x.key] = was.set[x.key];
      }
      const def = way_default ?? was.way_default ?? "";
      if (def && !names.includes(def)) throw `there is no way to land called ${def} to make the default`;
      d.lands = landsView(d.lands.project, place, rest);
      const view = d.lands, steps = (k) => (view.set[k] === "command" ? view.set[`${k}_steps`] || [] : []);
      view.ways = [{ name: own, when: "", check_steps: steps("check"), after_steps: steps("after"), base: true, check_first: ownCf }, ...added.map((x) => ({ name: x.name.trim(), when: x.when || "", check_steps: x.check_steps || [], after_steps: x.after_steps || [], base: false, check_first: !!x.check_first }))];
      view.way_default = def === own ? "" : def;
      // Its plain words (desk/plain.rs: the header's lines, Settings' rows) are the hub's; kept as they were here.
      if (was.lines) view.lines = was.lines;
      if (was.qa) view.qa = was.qa;
      w.changed(10);
      return view;
    },
    // A Desk's default model for new sessions (desk/model_pick.rs set_default): "default" is Claude Code's own pick.
    desk_model_set: ({ desk, model }) => {
      const d = (w.state.desk?.projects || []).find((x) => x.id === desk || x.project === desk);
      if (!d) throw "no such Desk";
      d.model = model === "default" ? "" : model;
      w.changed(10);
      return d.model;
    },
    // Pausing a whole Desk (desk/hub/away/pause.rs desk_pause_set): its `paused` view, as the hub returns it.
    desk_pause: ({ desk, on }) => {
      const d = (w.state.desk?.projects || []).find((x) => x.id === desk || x.project === desk);
      if (!d) throw "no such Desk";
      d.paused = on ? { on: true, since: Date.now(), by: "You", held: 0 } : { on: false };
      w.changed(10);
      return d.paused;
    },
    get_drafts: () => drafts(),
    set_draft: ({ key, text, images }) => {
      const all = drafts();
      if (text.trim() || images.length) all[key] = { text, images }; else delete all[key];
      try { localStorage.setItem(DRAFTS, JSON.stringify(all)); } catch {}
      return null;
    },
    agents_installed: () => ["claude", "pi"],
    connect_agent: ({ harness }) => {
      w.state.connections[harness] = { ...(w.state.connections[harness] || {}), ok: true, present: true };
      w.changed();
      return `Connected ${harness}`;
    },
    // Settings rows an add-on adds: none without one.
    ext_settings: () => [],
    ext_set: () => null,
    // Settings → Privacy: what Cue keeps out of pushes by itself (none here; a spec stubs some).
    push_words_found: () => ({ mine: [], projects: [] }),
    // Up to date on stable; a newer build on beta (Settings → Get beta builds), as ipc/updates.rs picks the channel.
    // ?nobeta=1: no beta is published, so a beta check answers from stable and says so.
    update_check: () => {
      if (!w.state.settings.updates?.beta) return { current: "0.1.86" };
      if (w.q.has("nobeta")) return { current: "0.1.86", note: "No beta is out right now, so this is the version everyone gets." };
      return { current: "0.1.86", version: "0.1.87", notes: "A beta build." };
    },
    update_install: () => null,
    open_link: () => null,
    // Music paused while Listen reads (and let go after): nothing to pause here.
    music_hold: () => null,
    music_release: () => null,
    // Read's New docs: none unless a test gives some.
    recent_docs: () => [],
    // Read's Ask (#1016): which session wrote a doc, by its log. None unless a test says.
    doc_writer: () => null,
    // Read's edits saved (ipc/docs.rs write_doc): saved, with a new time. A test says when the file changed meanwhile.
    write_doc: () => ({ modified_ms: w.now() }),
    // A markdown file a reply names, as ipc/docs.rs finds it: any .md under the session's folder, with a short text.
    read_doc: ({ path, cwd }) => {
      if (!/\.(md|markdown)$/i.test(path)) throw "Couldn't find it";
      const full = path.startsWith("/") ? path : `${cwd}/${path}`;
      return { path: full, text: `# ${full.split("/").pop()}\n\nThe plan, in three stages.\n\n## Stage 1\n\nPaper accounts only.`, modified_ms: w.now() - 120000 };
    },
    // Any file a click opens in the pop-up viewer (ipc/docs.rs peek_file): a picture, or a few lines of text.
    peek_file: ({ path, cwd }) => {
      const full = path.startsWith("/") ? path : `${cwd}/${path}`;
      if (/\.(png|jpe?g|gif|webp)$/i.test(full)) return { path: full, kind: "image", text: null, size: 2048, modified_ms: w.now() };
      if (/\/$|\.(zip|dmg)$/i.test(full)) return { path: full, kind: "other", text: null, size: 0, modified_ms: w.now() };
      return { path: full, kind: "text", text: "const a = 1;\nconst b = a + 1;\n", size: 32, modified_ms: w.now() };
    },
    image_data: () => `data:image/png;base64,${PIXEL}`,
    clipboard_image: () => null,
    clipboard_files: () => [],
    clipboard_has_picture: () => false,
    copy_text: () => null,
    page_look_said: () => null,
    hear_needs_sound: () => null,
    test_notification: () => "Sent a test notification",
  };
});
