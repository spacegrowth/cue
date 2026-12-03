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
  const LANDS_PARTS = [
    ["where", "Where an item works", [["shared", "Shared folder", "Every session works in the project's own folder."], ["copy", "Own copy", "Each item gets its own copy of the project."], ["branch", "A branch"]]],
    ["how", "How it lands", [["squash", "One commit per item", "The Desk puts each item on main as one commit, named after the item. One at a time."], ["merge", "Merge", "The Desk puts each item on main as a merge commit, named after the item, with the item's own commits kept under it. One at a time."], ["pr", "Pull request", "The Desk checks each item, pushes its branch and opens a pull request."], ["owner", "You commit", "The Desk commits nothing."]]],
    ["check", "Check before landing", [["none", "None", "Nothing is run."], ["command", "Your own steps", "Your steps run in order in a clean copy of main plus the item, as in your terminal. The first that fails stops the rest, and nothing reaches main. Up to 15 minutes a step and 30 in all, counting anything a step leaves running in the background."]]],
    ["after", "After landing", [["nothing", "Nothing", "Landed is the last step."], ["command", "Your own steps", "Once the item is on main, your steps run in order in the project's main folder, as in your terminal. Start a line with [Name] to name its step. The first that fails stops the rest, and the item waits for you. Up to 15 minutes a step and 30 in all, counting anything a step leaves running in the background."]]],
    ["push", "Send finished work to GitHub", [["after", "Right away", "Each finished item goes to GitHub as soon as it lands, without asking, so GitHub and your other computers stay current. Nothing there is ever overwritten."], ["ask", "Ask me first", "You're asked first. Sending keeps GitHub and your other computers current."], ["never", "Never", "Nothing is sent. GitHub and your other computers get the work only when you push it yourself."]]],
    ["tests", "Tests", [["all", "All tests", ""], ["changed", "Only what changed", ""], ["changed_full", "Changed, all before done", ""], ["none", "None", ""]]],
    ["waits", "Items waiting on another start", [["landed", "When it lands", ""], ["checked", "When you've checked it", ""]]],
    // Crew (#943): whether a session starts crew members, what happens as their work comes back, its review.
    ["crew_split", "Crew members", [["off", "Never", ""], ["auto", "When the lead decides", ""], ["on", "Always", ""]]],
    ["crew_back", "When crew work comes back", [["auto", "The lead handles it", ""], ["wait", "Ask me", ""]]],
    ["crew_review", "Review crew work", [["code", "If it changed files", ""], ["always", "Always", ""], ["never", "Never", ""], ["commit", "Never, just commit", ""]]],
  ];
  const CREW_DEFAULT = { crew_split: "auto", crew_at_once: 3, crew_back: "auto", crew_review: "code", crew_rounds: 1 };
  const LANDS_DEFAULT = {
    cue: { where: "copy", how: "squash", check: "command", after: "command", push: "ask", tests: "changed", waits: "landed", at_once: 3, check_steps: ["[Window loads] test ! -e scripts/check-window.mjs || node scripts/check-window.mjs ."], after_steps: ["[Build] app:build", "[Install] app:install", "[Restart] app:restart"], after_names: { building: "Build", installing: "Install", starting: "Restart" } },
    repo: { where: "copy", how: "squash", check: "none", after: "nothing", push: "ask", tests: "all", waits: "landed", at_once: 3, check_steps: [], after_steps: [] },
    folder: { where: "shared", how: "owner", check: "none", after: "nothing", push: "ask", tests: "all", waits: "landed", at_once: 3, check_steps: [], after_steps: [] },
  };
  const landsWhy = (part, key, place) => {
    const hint = LANDS_PARTS.find((p) => p[0] === part)[2].find((c) => c[0] === key);
    if (hint[2] == null) return "not yet";
    if (place === "folder" && ((part === "where" && key === "copy") || (part === "how" && (key === "squash" || key === "merge" || key === "pr")))) return "needs a git repository";
    return "";
  };
  const landsView = (project, place, saved) => {
    const set = { ...LANDS_DEFAULT[place], ...CREW_DEFAULT, onto: "", ...saved };
    const short = { shared: "shared folder", copy: "own copy", squash: "one commit per item", owner: "you commit", pr: "pull request", merge: "merge" };
    return {
      project, place, set, summary: `${short[set.where]}, ${set.check === "none" ? "not checked" : "checked"}, ${short[set.how]}`,
      parts: LANDS_PARTS.map(([key, label, cs]) => ({ key, label, now: set[key], choices: cs.map(([k, l, hint]) => { const why = landsWhy(key, k, place); return { key: k, label: l, hint: hint || "", ok: !why, why }; }) })),
      at_once: { min: 1, max: 9 }, crew_at_once: { min: 1, max: 9 }, crew_rounds: { min: 0, max: 5 },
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
      const own = (way_name ?? was.ways?.find((x) => x.base)?.name ?? "Standard").trim() || "Standard";
      const added = ways ?? (was.ways || []).filter((x) => !x.base);
      if (added.length > 5) throw "a Desk holds at most 5 more ways to land";
      const names = [own, ...added.map((x) => (x.name || "").trim())];
      for (const n of names) {
        if (!n || n.length > 24) throw `a way to land's name is 1 to 24 characters${n ? ` (${n} is longer)` : ""}`;
        if (names.filter((x) => x.toLowerCase() === n.toLowerCase()).length > 1) throw `two ways to land are called ${n}`;
      }
      // Which branch finished work goes on (#1190, desk/lands.rs onto_ok): a name git takes, not main, not desk/…; only
      // with own copies Cue lands.
      const onto = (rest.onto ?? was.set?.onto ?? "").trim();
      if (onto && (/\s|\.\.|^-|[~^:?*\[\\]/.test(onto) || onto === "main" || onto === "master" || onto.startsWith("desk/"))) throw `"${onto}" isn't a name git takes for a branch`;
      if (onto && ((rest.where || was.set?.where) !== "copy" || ["pr", "owner"].includes(rest.how || was.set?.how))) throw "Another branch needs each item in its own copy";
      rest.onto = onto;
      const def = way_default ?? was.way_default ?? "";
      if (def && !names.includes(def)) throw `there is no way to land called ${def} to make the default`;
      d.lands = landsView(d.lands.project, place, rest);
      const view = d.lands, steps = (k) => (view.set[k] === "command" ? view.set[`${k}_steps`] || [] : []);
      view.ways = [{ name: own, when: "", check_steps: steps("check"), after_steps: steps("after"), base: true }, ...added.map((x) => ({ name: x.name.trim(), when: x.when || "", check_steps: x.check_steps || [], after_steps: x.after_steps || [], base: false }))];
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
    clipboard_has_picture: () => false,
    copy_text: () => null,
    page_look_said: () => null,
    test_notification: () => "Sent a test notification",
  };
});
