// Fakes for the Desk's commands (desk_set_lead, desk_start, desk_send, desk_add, desk_give, desk_member, desk_item_act,
// desk_looks_right, desk_commit_undo, desk_item_diff, desk_done, desk_moves, desk_moves_clear, desk_undo, desk_held_answer): `state.desk`,
// one entry a project with its items, its lead, its sessions (members) and today's decisions. Times are seconds; a dropped item stays, as
// "dropped". A lead is a session like any other: desk_set_lead names one (or starts "<project>-lead", hosted), and
// desk_send hands it your message as a session takes one.
CueBridge.area("desk", (w) => {
  const desk = () => (w.state.desk ||= { projects: [] });
  /** Project `p`'s Desk, made empty when it has none yet. */
  const deskOf = (p) => desk().projects.find((d) => d.project === p) || (desk().projects.push({ project: p, lead: null, items: [], decisions: [], members: [] }), desk().projects.at(-1));
  /** Session `sid` on project `p`'s Desk, as the hub joins it. */
  const join = (p, sid) => { const d = deskOf(p); d.members ||= []; if (!d.members.includes(sid)) d.members.push(sid); };
  const itemOf = (id) => desk().projects.flatMap((d) => d.items).find((i) => i.id === id);
  const secs = () => Math.floor(w.now() / 1000);
  /** Pictures sent from an item's page as its session's chat keeps them (desk/hub/core/desk.rs desk_send_out): each
   *  saved, and named by where it is (here its data, which the window shows as it would a saved file). */
  const pics = (images) => (images || []).map((im) => im.data);
  let n = 0;
  /** A project's folder: where a session of it runs (the fake knows none for a project with no session). */
  const folderOf = (p) => deskOf(p).folder || w.state.sessions.find((s) => s.project === (deskOf(p).workspace_project || p) && s.cwd)?.cwd || "";
  return {
    // Who led a Desk before session `sid` (#792): none, unless a test says so.
    desk_lead_before: () => null,
    // Desk settings, Lead runs on (#1719): the Desk's lead from now on that machine ("" for this Mac).
    desk_set_lead_machine: ({ project, machine }) => {
      const d = deskOf(project);
      d.lead_machine = machine || "";
      d.stand_in = null;
      w.changed();
      return d.lead;
    },
    desk_set_lead: ({ project, sid }) => {
      const d = deskOf(project);
      if (sid) {
        const s = w.session(sid);
        if (!s) throw "No such session";
        d.lead = { sid, name: s.name || sid, state: "live" };
      } else {
        const cwd = folderOf(project);
        if (!cwd) throw `no folder known for ${project}: start a session in it first`;
        const name = `${project}-lead`, id = `lead-${project}-${++n}`;
        w.state.sessions.push({ session_id: id, name, project, cwd, harness: "claude", hosted: true, agent_pid: 9000002, state: "idle", since_ms: w.now(), thread: [], team: [], segments: [], queued: null, prompt: "" });
        d.lead = { sid: id, name, state: "live" };
      }
      w.changed();
      return d.lead;
    },
    // + New Desk: the folder's project (its last part, as a folder outside a repository is), and a lead started there.
    desk_delete: ({ id, closeSessions = [] }) => {
      desk().projects = desk().projects.filter((d) => d.project !== id);
      for (const sid of closeSessions) {
        const i = w.state.sessions.findIndex((s) => s.session_id === sid);
        if (i >= 0) (w.state.ended ||= []).unshift(...w.state.sessions.splice(i, 1));
      }
      w.changed(); return { kept: [] };
    },
    // Close Desk (#1144): kept, marked closed, its lead and sessions closed (none here is at work).
    desk_close: ({ id }) => {
      const d = deskOf(id);
      d.closed = true;
      const sids = [d.lead?.sid, ...(d.members || [])].filter(Boolean);
      for (const sid of sids) {
        const i = w.state.sessions.findIndex((s) => s.session_id === sid);
        if (i >= 0) (w.state.ended ||= []).unshift(...w.state.sessions.splice(i, 1));
      }
      if (d.lead) d.lead.state = "ended";
      w.changed(); return { left: [] };
    },
    // New Desk's Reopen (#1183, desk/hub/lead/mod.rs desk_reopen_closed): a closed Desk open again, its name kept, its
    // lead back.
    desk_reopen: ({ id, model }) => {
      const d = desk().projects.find((x) => x.project === id);
      if (!d?.closed) throw "that Desk isn't closed";
      d.closed = false;
      if (model) d.model = model;   // its own model unless one is picked (#1192)
      const sid = `lead-${id}-again`, leadName = `${d.name || id}-lead`;
      w.state.sessions.push({ session_id: sid, name: leadName, project: d.workspace_project || id, cwd: d.folder || "", harness: "claude", hosted: true, agent_pid: 9000003, state: "idle", since_ms: w.now(), thread: [], team: [], segments: [], queued: null, prompt: "" });
      d.lead = { sid, name: leadName, state: "live" }; join(id, sid);
      w.changed();
      return { id, project: id, sid };
    },
    // Old working folders (desk_copies.rs): How work lands lists them (a Desk's `old_copies` in the world, as the
    // hub finds them); yes removes them.
    desk_old_copies_list: ({ desk: id }) => deskOf(id).old_copies || { copies: [], kb: 0 },
    // Build folders (desk/build_files.rs, #1426): a Desk's `build_files` in the world ({ clear, trim, set, suggested }),
    // else nothing suggested; saving sets them, Use the suggested ones puts the suggested back.
    desk_build_files: ({ desk: id }) => deskOf(id).build_files || { clear: [], trim: [], set: false, suggested: { clear: [], trim: [] } },
    desk_build_files_set: ({ desk: id, clear, trim, reset }) => {
      const d = deskOf(id), now = d.build_files || { suggested: { clear: [], trim: [] } };
      d.build_files = reset ? { ...now, clear: [...now.suggested.clear], trim: [...now.suggested.trim], set: false } : { ...now, clear, trim, set: true };
      return d.build_files;
    },
    // What runs (desk/lands_plan.rs, #1128): a Desk's `lands_plan` in the world, as the hub resolves it; else its own
    // way's steps from its setting, each from this Desk's settings, nothing missing.
    // Undo on a change the lead saved at once (#1258, desk/hub/lead/lands.rs desk_lands_undo): the change's words.
    // Only one its Desk still has (`lands_undo`), which then has it no more.
    desk_lands_undo: ({ desk: id, id: change }) => {
      const d = deskOf(id);
      if (!(d.lands_undo || []).includes(change)) throw "That change can't be undone any more.";
      d.lands_undo = d.lands_undo.filter((x) => x !== change);
      w.changed();
      return "undone";
    },
    // A button on the settings card (#1320, desk/hub/lead/lands.rs desk_card_set): the row says its new choice, set by you now.
    desk_card_set: ({ desk: id, key, to }) => {
      const r = (deskOf(id).card?.rows || []).find((x) => x.key === key);
      if (!r?.pick) throw `${key} can't be set from the card`;
      r.pick.on = to;
      r.v = (r.pick.of.find(([v]) => v === to) || [to, to])[1];
      Object.assign(r, { at: Date.now(), how: "set" });
      w.changed();
    },
    desk_lands_plan: ({ desk: id }) => {
      const d = deskOf(id), set = d.lands?.set || {};
      if (d.lands_plan) return d.lands_plan;
      const step = (phase) => (s) => ({ phase, name: (s.match(/^\[([^\]]+)\]/) || [])[1] || s, cmd: s.replace(/^\[[^\]]+\]\s*/, ""), from: "this Desk's settings", kind: "", missing: [] });
      const steps = [...(set.check === "command" ? (set.check_steps || []).map(step("check")) : []), ...(set.after === "command" ? (set.after_steps || []).map(step("after")) : [])];
      return { ways: [{ name: "Standard", own: true, default: true, steps, check_note: set.check === "command" ? "" : "Nothing runs before it lands: it lands as not checked." }],
        onto: "One commit onto main, named after the item.", push: "git push origin main, once you say yes; you're asked each time.", push_from: "Cue's usual for this folder",
        release: "Never: landing doesn't tag, release or publish anything.", missing: 0, read: true };
    },
    desk_old_copies: ({ desk: id, yes }) => {
      const d = deskOf(id), o = d.old_copies;
      if (!yes) return { removed: 0, kb: 0, kept: [] };
      d.old_copies = null; w.changed();
      return { removed: o?.copies?.length || 0, kb: o?.kb || 0, kept: [] };
    },
    desk_rename: ({ id, name }) => {
      const d = deskOf(id); d.name = name.trim(); w.changed(); return null;
    },
    // The project folder in a Desk's settings (desk/hub/core/project_folder.rs): "~/" is /Users/me here. A folder in
    // `w.goneFolders` isn't there. A Desk's `build_by_folder` in the world is what each folder suggests.
    desk_set_folder: ({ id, folder }) => {
      const d = deskOf(id), before = d.folder, now = String(folder).trim().replace(/^~(?=\/)/, "/Users/me").replace(/(.)\/+$/, "$1");
      if ((w.goneFolders || []).includes(now)) throw `no such folder: ${folder}`;
      d.folder = now; d.workspace_project = now.split("/").pop();
      if (d.folder_seems === now) d.folder_seems = "";
      const s = d.build_by_folder?.[now];
      if (s) d.build_files = { ...s, set: false, suggested: s };
      w.changed();
      return { before, folder: now };
    },
    desk_start: ({ folder, name, model, agent }) => {
      const cwd = String(folder || "").replace(/\/+$/, "");
      if (!cwd) throw "no such folder";
      const workspace = w.state.sessions.find((s) => s.cwd === cwd)?.project || cwd.split("/").pop();
      const project = `desk-${++n}`, sid = `lead-${project}`;
      const d = deskOf(project);
      d.id = project; d.independent = true; d.name = name || workspace; d.workspace_project = workspace; d.folder = cwd;
      d.model = model || "";   // the Desk's default model, its lead started on it (#1192)
      const leadName = `${d.name}-lead`;
      // Its lead is the agent picked (#1705: a Pi Desk's settings list Pi's models), as the hub's lead view says.
      const harness = agent || "claude";
      w.state.sessions.push({ session_id: sid, name: leadName, project: workspace, cwd, harness, hosted: true, agent_pid: 9000002, state: "idle", since_ms: w.now(), thread: [], team: [], segments: [], queued: null, prompt: "" });
      d.lead = { sid, name: leadName, state: "live", harness }; join(project, sid);
      w.changed();
      return { id: project, project, sid };
    },
    // New Desk's look at a folder (#927, ipc/desk.rs desk_look): one part a call, each answering after a pause. A spec
    // steers it through `w.lookFake`: `wait` (real ms per part, e.g. { github: 800 }, the preview's own pauses
    // otherwise), `fail` (a part's error, e.g. { sessions: "transcripts unreadable" }), `rowsFail` (desk_look_rows'
    // error) and `plain` (folders that aren't repositories). A folder ending in /cue is Cue's own source.
    desk_look: async ({ folder, part }) => {
      const f = w.lookFake || {}, dir = String(folder || "").replace(/\/+$/, "");
      if (f.wait?.[part] != null) await new Promise((r) => setTimeout(r, f.wait[part]));
      else await w.wait({ files: 300, github: 1400, history: 600, sessions: 1000 }[part] || 300);
      if (!dir) throw "No folder at ";
      if (f.fail?.[part]) throw f.fail[part];
      const repo = !(f.plain || []).includes(dir);
      if (part === "files") return {
        part,
        lines: [{ text: "Read package.json · build, test, lint scripts", file: "package.json" }, { text: "No Makefile", file: "Makefile" },
          ...(repo ? [{ text: "Read .github/workflows/ci.yml · runs lint and test", file: ".github/workflows/ci.yml" }] : []), { text: "Read scripts/ · deploy.sh", file: "scripts/" }],
        found: { scripts: { build: "npm run build", test: "npm test", lint: "npm run lint" }, ci: repo ? { file: ".github/workflows/ci.yml", run: ["npm run lint", "npm test"] } : null, deploy: "scripts/deploy.sh" },
      };
      if (part === "github") return repo
        ? { part, lines: [{ text: "GitHub: main needs a pull request with 1 review" }], found: { reached: true, needs_pr: true, reviews: 1, branch: "main" } }
        : { part, lines: [{ text: "Not a git repository: nothing to ask GitHub" }], found: { reached: false } };
      if (part === "history") return repo
        ? { part, lines: [{ text: "Last 30 changes on main: 28 pull requests, 2 direct" }], found: { count: 30, prs: 28, merges: 0, direct: 2 } }
        : { part, lines: [{ text: "Not a git repository: no changes to count" }], found: { count: 0 } };
      return { part, lines: [{ text: "12 past sessions here: 9 ran tests, 4 pushed" }], found: { count: 12, tests: { cmd: "npm test", names: ["fix-cart", "api-tests", "checkout-flow", "lint-pass", "search-box", "cart-badge", "price-fix", "login-copy", "img-sizes"] }, pushed: 4 } };
    },
    // What the look found as rows (ipc/desk.rs desk_look_rows): files win over sessions; a part missing counts as nothing.
    desk_look_rows: async ({ folder, found = {} }) => {
      const f = w.lookFake || {}, dir = String(folder || "").replace(/\/+$/, "");
      await w.wait(100);
      if (f.rowsFail) throw f.rowsFail;
      const place = /\/cue$/.test(dir) ? "cue" : (f.plain || []).includes(dir) ? "folder" : "repo";
      const lands = {
        cue: { where: "copy", how: "squash", check: "cue", after: "install", push: "ask", tests: "changed", at_once: 3, check_steps: [], after_steps: [] },
        repo: { where: "copy", how: "squash", check: "none", after: "nothing", push: "ask", tests: "all", at_once: 3, check_steps: [], after_steps: [] },
        folder: { where: "shared", how: "owner", check: "none", after: "nothing", push: "ask", tests: "all", at_once: 3, check_steps: [], after_steps: [] },
      }[place];
      const fi = found.files, gh = found.github, hi = found.history, se = found.sessions;
      const rows = [];
      const build = fi?.scripts?.build;
      rows.push(build ? { part: "build", label: "Builds with", tag: "found", steps: [`[Build] ${build}`], sources: [{ kind: "file", file: "package.json" }], why: "From package.json, its build script." }
        : { part: "build", label: "Builds with", tag: "usual", steps: [], sources: [], why: "" });
      if (place === "cue") rows.push({ part: "check", label: "Check first", tag: "usual", choice: "cue", steps: [], sources: [], why: "Cue's own check, as on Cue's own source." });
      else if (fi?.ci) rows.push({ part: "check", label: "Check first", tag: "found", choice: "command", steps: ["[Lint] npm run lint", "[Test] npm test"], sources: [{ kind: "file", file: fi.ci.file }], why: `The same steps your GitHub checks run, from ${fi.ci.file}.` });
      else if (se?.tests) rows.push({ part: "check", label: "Check first", tag: "found", choice: "command", steps: [`[Test] ${se.tests.cmd}`], sources: [{ kind: "sessions", names: se.tests.names, count: se.tests.names.length }], why: "" });
      else rows.push({ part: "check", label: "Check first", tag: "unsure", choice: "none", steps: [], sources: [], why: "Nothing says how it's checked. Until you pick, nothing is run." });
      let how = "squash";
      if (place === "repo") {
        if (gh?.needs_pr || (hi?.prs || 0) * 2 > (hi?.count || 0) && hi?.count) {
          how = "pr";
          rows.push({ part: "how", label: "Lands on main as", tag: "found", choice: "pr", steps: [], sources: [...(gh?.reached ? [{ kind: "github" }] : []), ...(hi ? [{ kind: "history" }] : [])], why: gh?.needs_pr ? "main on GitHub needs a pull request with one review, and your last 30 changes came in as pull requests." : "Your last 30 changes came in as pull requests." });
        } else rows.push({ part: "how", label: "Lands on main as", tag: "unsure", choice: "squash", steps: [], sources: [], why: "Nothing says how changes reach main. Until you pick, each lands as one commit." });
      } else if (place === "cue") rows.push({ part: "how", label: "Lands on main as", tag: "usual", choice: "squash", steps: [], sources: [], why: "As Cue's own source always lands." });
      if (place === "cue") rows.push({ part: "after", label: "Then runs", tag: "usual", choice: "install", steps: [], sources: [], why: "Installs or serves Cue, as on Cue's own source." });
      else if (fi?.deploy) rows.push({ part: "after", label: "Then runs", tag: "unsure", choice: "nothing", steps: [], sources: [{ kind: "file", file: fi.deploy }], why: `Found ${fi.deploy}, but nothing says it runs after each change. Until you pick, nothing runs.` });
      else rows.push({ part: "after", label: "Then runs", tag: "usual", choice: "nothing", steps: [], sources: [], why: "" });
      if (place !== "folder") rows.push(how === "pr"
        ? { part: "push", label: "Send to GitHub", tag: "follows", choice: "after", steps: [], sources: [], why: "A pull request needs the item's work on GitHub, so it's sent as each item finishes." }
        : { part: "push", label: "Send to GitHub", tag: "usual", choice: "ask", steps: [], sources: [], why: "You're asked first." });
      for (const r of rows) if (r.part !== "build") lands[r.part] = r.choice;
      const plainSteps = (r) => (r?.steps || []).map((s) => s.replace(/^\[[^\]]*\]\s*/, ""));
      const chk = rows.find((r) => r.part === "check");
      if (chk.choice !== "cue") { lands.check_steps = [...plainSteps(rows[0]), ...(chk.choice === "command" ? plainSteps(chk) : [])]; lands.check = lands.check_steps.length ? "command" : "none"; }
      const unsure = rows.filter((r) => r.tag === "unsure").length, known = rows.filter((r) => r.tag === "found" || r.tag === "follows").length;
      return { place, summary: `${known} found${unsure ? ` · ${unsure} to pick` : ""}`, rows, lands };
    },
    desk_send: ({ project, text }) => {
      const d = deskOf(project);
      if (!d.lead) throw "no lead";
      if (d.lead.state === "ended") throw "lead ended";
      const s = w.session(d.lead.sid);
      if (!s) throw "no lead";
      // Cue puts a summary of the Desk before what you wrote, as the hub does.
      w.working(s, `<desk project="${project}">\n${d.items.length} items.\n</desk>\n\n${text}`, []);
      w.changed();
      return { sid: s.session_id };
    },
    desk_add: ({ project, kind, title, see, doneWhen, holder }) => {
      const t = secs(), s = holder && w.session(holder);
      const it = { id: `x${++n}`, project, kind, title, see: see || "", done_when: doneWhen || "", state: s ? "working" : "new", holder: s ? { sid: holder, name: s.name || holder, kind: "session" } : null, after: null, after_why: "", latest: "", ask: null, files: [], created: t, updated: t, done_at: null, from: "you" };
      deskOf(project).items.push(it);
      if (s) join(project, holder);
      w.changed();
      return it;
    },
    desk_give: ({ id, sid }) => {
      const it = itemOf(id), s = w.session(sid);
      if (!it) throw "No such item";
      if (!s) throw "No such session";
      const t = secs();
      Object.assign(it, { state: "working", holder: { sid, name: s.name || sid, kind: "session" }, updated: t });
      join(it.project, sid);
      deskOf(it.project).decisions.unshift({ id: `g${++n}`, project: it.project, item_id: id, by: "You", sid: "", text: `Gave it to ${s.name || sid}`, why: "", undo: "none", at: t });
      w.changed();
      return null;
    },
    desk_member: ({ project, sid, on }) => {
      const s = w.session(sid);
      if (on && !s) throw "no such session";
      if (s && s.project !== (deskOf(project).workspace_project || project)) throw `that session isn't of ${project}`;
      if (on) join(project, sid);
      else { const d = deskOf(project); d.members = (d.members || []).filter((m) => m !== sid); if (d.lead?.sid === sid) d.lead = null; }
      w.changed();
      return null;
    },
    // The way an item lands by (#954): one of its Desk's ways, "" for the Desk's default; not once it has gone in.
    desk_item_way: ({ id, way }) => {
      const it = itemOf(id);
      if (!it) throw "No such item";
      if (it.landed_way || it.state === "done") throw "it has already gone in, by the way it had then";
      if (way && !(deskOf(it.project).lands?.ways || []).some((x) => x.name === way)) throw `this Desk has no way to land called ${way}`;
      Object.assign(it, { way: way || "", updated: secs() });
      w.changed();
      return null;
    },
    // An item's preview (#1484): its ports, opened on localhost; a scenario's `preview_stopped` on the item says nothing answers.
    desk_preview: ({ id }) => {
      const it = itemOf(id);
      if (!it) throw "No such item";
      const ports = ["done", "dropped"].includes(it.state) ? [] : it.preview || [];
      return { ports, url: ports.length ? `http://localhost:${ports[0]}/` : "", answering: !!ports.length && !it.preview_stopped, moved: "" };
    },
    desk_item_act: ({ id, act, text, images }) => {
      // A dropped item's kept copy (#608): Remove deletes it; Pick up again puts its item back, new, for the lead,
      // with the copy (desk/hub/turn/act.rs desk_kept_pickup).
      const keptIn = desk().projects.find((d) => (d.kept || []).some((k) => k.id === id));
      if (keptIn && (act === "remove_kept" || act === "pickup_kept")) {
        const k = keptIn.kept.find((x) => x.id === id), t = secs();
        keptIn.kept = keptIn.kept.filter((x) => x.id !== id);
        if (act === "pickup_kept") keptIn.items.push({ ...(k.item || { kind: "task", title: k.title, see: "", done_when: "" }), id, project: k.project, state: "new", holder: null, kept_copy: { ...k, item: undefined }, after: null, ask: null, files: [], updated: t, done_at: null });
        w.changed();
        return act === "pickup_kept" ? itemOf(id) : { id, state: "dropped" };
      }
      const it = itemOf(id);
      if (!it) throw "No such item";
      const t = secs();
      // Where an unstarted item's session starts (#597, desk/hub/landing/remote_item.rs desk_start_on): "" this Mac,
      // or a machine the Desk has a folder on.
      if (act === "start_on") {
        if (it.holder || ["done", "dropped"].includes(it.state)) throw "it has started already: it stays where it is";
        const m = (deskOf(it.project).machines?.machines || []).find((x) => x.name === text);
        if (text && !m?.folder) throw `set the folder of this repository's clone on ${m?.label || text} in the Desk's settings first`;
        Object.assign(it, { start_on: text, on_machine: null, machine: m?.label || "", updated: t });
        w.changed();
        return it;
      }
      // Tell me when it lands on its page or ⋯ (#1761, desk/hub/lead/notify.rs desk_notify_set): on, a notice of yours
      // waits on it; off, every notice on it goes.
      if (act === "notify_on" || act === "notify_off") {
        if (act === "notify_on" && !(it.inbox_when || []).some((x) => x.by_you)) it.inbox_when = [...(it.inbox_when || []), { title: "", body: "", lead_sid: "", at_ms: w.now(), by_you: true }];
        if (act === "notify_off") delete it.inbox_when;
        w.changed();
        return it;
      }
      // Tell me when it's done from its row's ⋯ or ⌘D, and the sign's Stop telling me (#2089, desk/hub/lead/desk_tell_pick.rs):
      // into the set picked last on its Desk (or a new one), out of it, or every Tell me on the Desk off.
      if (act === "tell_done_on" || act === "tell_done_off" || act === "tell_done_stop") {
        const d = deskOf(it.project);
        let ws = d.tell_done || [];
        const named = ws.filter((x) => !x.whole);
        if (act === "tell_done_stop") ws = [];
        else if (act === "tell_done_off") ws = named.some((x) => x.items.includes(id)) ? ws.map((x) => (x.whole ? x : { ...x, items: x.items.filter((i) => i !== id) })).filter((x) => x.whole || x.items.length) : ws.filter((x) => !x.whole);
        else if (["to_check", "done", "dropped", "held"].includes(it.state)) throw `#${id} has nothing left to run, so there's nothing to wait for`;
        else if (!named.some((x) => x.items.includes(id))) {
          const last = named.reduce((a, x) => (!a || x.at > a.at ? x : a), null);
          if (last) last.items = [...last.items, id];
          else ws = [...ws, { id: `set:${w.now()}`, whole: false, items: [id], at: w.now() }];
        }
        // The sign's numbers, as the hub's view counts them.
        for (const x of ws) {
          const its = x.items.map(itemOf);
          Object.assign(x, { of: its.length, done: its.filter((i) => !i || ["to_check", "done"].includes(i.state)).length, asks: its.some((i) => i?.state === "needs_you") });
        }
        d.tell_done = ws;
        w.changed();
        return it;
      }
      // Dismiss on its Needs you row or its Ready to check box (#2072, desk/hub/core/dismiss.rs): kept on it, nothing
      // else changes. The key stands in for the hub's; the window only reads that one is there (and an ask's own id).
      if (act === "dismiss_ask" || act === "dismiss_check") {
        const what = act.slice("dismiss_".length);
        const key = what === "ask" ? (it.ask?.item_id ? `ask:${it.ask.item_id}` : `asks:${it.updated}`) : `check:${it.updated}`;
        it.dismissed = { ...(it.dismissed || {}), [what]: { key, at: w.now() } };
        w.changed();
        return it;
      }
      // A question on an item to check or done (#475): to its holder with Cue's words around it, as asked.rs sends it;
      // the item back at work while it answers.
      if (act === "note" && ["to_check", "done"].includes(it.state) && it.holder && /\?\s*$/.test(text || "")) {
        const sid = it.holder.lead_sid || it.holder.sid, s = w.session(sid);
        const stage = it.state === "done" ? "done" : "with the user to check";
        const message = `${it.holder.kind === "crew" ? `For your teammate ${it.holder.name}: ` : ""}A question about Desk item #${id} (${it.title}), which is ${stage}: ${text.trim()}\nAnswer it. If you change code for it, say DONE: #${id} once that's done; if you don't, the item stays as it was.\nWith your DONE, on a line of its own, write the one line shown to whoever checks it: CHECK: #${id} | Try: <…>, or CHECK: #${id} | Nothing to see: <why>, close it.`;
        deskOf(it.project).decisions.unshift({ id: `w${++n}`, project: it.project, item_id: id, by: "You", sid: "", text: text.trim(), why: `asked ${it.holder.name}`, at: t, undo: "none", call: false, delivery: { session_id: sid, text: message, at_ms: w.now(), went: s ? "sent" : "failed: its session has ended" } });
        Object.assign(it, { state: "working", updated: t });
        if (s) w.working(s, message, pics(images));
        w.changed();
        return it;
      }
      // A note on an item to check sends it back with the note (#437); a quick phrase is a note that never does (#488).
      if (act === "note" && it.state === "to_check" && it.holder) act = "send_back";
      if (act === "phrase") act = "note";
      // Your note to its holder (#437): on its Thread, how it went with it; to the session as about the item.
      if (act === "note") {
        // Nobody holds it yet (#1260, act.rs keep_yours): a step marked waiting, kept on it for whoever takes it.
        if (!it.holder && !["done", "dropped", "needs_you"].includes(it.state)) {
          const step = `w${++n}`;
          deskOf(it.project).decisions.unshift({ id: step, project: it.project, item_id: id, by: "You", sid: "", text: text.trim(), why: "to whoever takes it", at: t, undo: "none", call: false, delivery: { session_id: "", text, at_ms: w.now(), went: "waiting" } });
          it.notes_waiting = [...(it.notes_waiting || []), { from: it.project, by_name: "You", by_sid: "", words: text, step }];
          w.changed();
          return it;
        }
        if (!it.holder || ["done", "dropped"].includes(it.state)) throw "nobody holds it: it goes to the lead";
        const sid = it.ask?.sid || it.holder.lead_sid || it.holder.sid, s = w.session(sid);
        const message = `About #${id} (${it.title})${it.holder.kind === "crew" ? `, for ${it.holder.name}` : ""}: ${text}`;
        const went = !s ? "failed: its session has ended" : s.state === "working" ? "kept" : "sent";
        deskOf(it.project).decisions.unshift({ id: `w${++n}`, project: it.project, item_id: id, by: "You", sid: "", text: text.trim(), why: `to ${it.holder.name}`, at: t, undo: "none", call: false, delivery: { session_id: sid, text: message, at_ms: w.now(), went } });
        if (s?.state === "working") s.held = { role: "you", text: s.held ? `${s.held.text}\n\n${message}` : message, at_ms: s.held?.at_ms || w.now(), images: [...(s.held?.images || []), ...pics(images)], wrapped: [...(s.held?.wrapped || []), { sent: message, words: text }] };
        else if (s) w.working(s, message, pics(images));
        w.changed();
        return it;
      }
      if (act === "retry") {
        const c = deskOf(it.project).decisions.find((x) => x.id === text && x.item_id === id);
        if (!c?.delivery?.went?.startsWith("failed")) throw "it went already";
        c.delivery.went = "sent";
        w.changed();
        return it;
      }
      // Cancel beside Send again (#1657, desk/hub/turn/resend.rs): let go, never sent.
      if (act === "cancel_msg") {
        const c = deskOf(it.project).decisions.find((x) => x.id === text && x.item_id === id);
        if (!c?.delivery?.went?.startsWith("failed")) throw c?.delivery?.went === "sending" ? "it's on its way" : "it went already";
        // Its copy in the session's chat first: taken or on its way, it went after all; one that didn't go goes too.
        const s = w.session(c.delivery.session_id), th = s?.thread || [];
        const k = th.findLastIndex((e) => e.role === "you" && e.at_ms + 60000 >= c.delivery.at_ms && e.text.trim() === c.delivery.text.trim());
        if (k >= 0 && !th[k].unsent) { c.delivery.went = "sent"; w.changed(); throw "it went after all: its session has it"; }
        if (k >= 0) th.splice(k, 1);
        c.delivery.went = "cancelled";
        w.changed();
        return it;
      }
      if (act === "wrote_lead" || act === "wrote_holder") {
        const d = desk().projects.find((x) => x.project === it.project);
        d.decisions.unshift({ id: `w${++n}`, project: it.project, item_id: it.id, by: "You", sid: "", text, why: act === "wrote_lead" ? `to ${d.lead?.name || ""}` : `to ${it.holder?.name || ""}`, at: secs(), undo: "none", call: false });
        w.changed();
        return it;
      }
      // Pause / Resume in its ⋯ (#982, #1727), as the lead's PAUSE: / RESUME: (desk/hub/stall/park.rs): any item not done
      // or parked stops where it is: at work its holder keeps it; not started, it's off the queue (shown paused, where it
      // was kept); finishing or to check, only marked. A paused one carries on from where it was.
      if (act === "pause" || act === "resume") {
        if (act === "pause" && ["done", "dropped", "held"].includes(it.state)) throw `it's ${it.state === "held" ? "parked: only your Start brings it back" : "done already"}`;
        if (act === "pause" && it.paused) throw "it's paused already";
        if (act === "resume" && !it.paused && it.state !== "paused") throw `it isn't paused (it's ${it.state})`;
        if (act === "pause" && ["new", "queued"].includes(it.state)) Object.assign(it, { parked_from: { state: it.state, holder: it.holder, after: it.after }, state: "paused", holder: null, after: null, paused: [t, "you paused it"] });
        else if (act === "pause") Object.assign(it, { paused: [t, "you paused it"] }, it.state === "working" ? { state: "paused", stopped: false, waiting: "" } : {});
        else if (it.parked_from) { const f = it.parked_from; Object.assign(it, { state: f.state, holder: f.holder || null, after: f.after || null, paused: null, parked_from: null, updated: t }); }
        else Object.assign(it, it.state === "paused" ? { state: "working" } : {}, { paused: null, updated: t });
        w.changed();
        return it;
      }
      // Park in its ⋯ (#385, #1727), any item not done: off the queue, where it was kept; Start puts it back there.
      if (act === "park") {
        if (["done", "dropped", "held"].includes(it.state)) throw `it's ${it.state === "held" ? "parked already" : "done already"}`;
        const was = it.parked_from || { state: it.state === "paused" ? "working" : it.state, holder: it.holder, after: it.after, paused: it.state === "paused" ? it.paused : null };
        Object.assign(it, { parked_from: was, state: "held", holder: null, after: null, paused: null, held: [t, "You", text || ""], updated: t });
        w.changed();
        return it;
      }
      if (act === "start_now" && it.state === "held") {
        const f = it.parked_from || { state: "new" };
        Object.assign(it, { state: f.paused ? "paused" : f.state, holder: f.holder || null, after: f.after || null, paused: f.paused || null, parked_from: null, held: null, updated: t });
        w.changed();
        return it;
      }
      if (act === "looks_right") Object.assign(it, { state: "done", done_at: t });
      // Undo on a done item: back to check, its commit kept, a waiting one not made (no code changes).
      else if (act === "reopen") { if (it.state !== "done") throw "It isn't done: nothing to undo"; Object.assign(it, { state: "to_check", done_at: null, commit_wait: null }); }
      else if (act === "send_back") {
        if (!text?.trim()) throw "Say what isn't right first: type it in the box, then Send back";
        // What followed each option was for the round being redone (#619): it goes.
        Object.assign(it, { state: "working", latest: `sent back: ${text}`, next: [] });
        const sid = it.holder?.lead_sid || it.holder?.sid, s = sid && w.session(sid);
        const prefix = it.holder?.kind === "crew" ? `For your teammate ${it.holder.name}: ` : "";
        const message = `${prefix}Desk item #${id} (${it.title}) isn't done: ${text}\nIts fixes stay in #${id}; don't add new items for them. Say DONE: #${id} when it is.`;
        deskOf(it.project).decisions.unshift({ id: `back${++n}`, project: it.project, item_id: id, by: "You", sid: "", text: text.trim(), why: `sent back to ${it.holder?.name}`, at: secs(), undo: "none", delivery: { session_id: sid, text: message, at_ms: w.now() } });
        if (s?.state === "working") s.held = { role: "you", text: s.held ? `${s.held.text}\n\n${message}` : message, at_ms: s.held?.at_ms || w.now(), images: [...(s.held?.images || []), ...pics(images)], wrapped: [...(s.held?.wrapped || []), { sent: message, words: text }] };
        else if (s) w.working(s, message, pics(images));
      }
      // Your drag in Queued (#387): each takes its place.
      else if (act === "reorder") { text.split(" ").forEach((x, k) => { const q = itemOf(x); if (q) q.queue_order = k + 1; }); w.changed(); return it; }
      // At the limit on items at once (#712): refused, as the hub does; Raise and start goes.
      else if (act === "start_now" && it.start_full) throw `${it.start_full.on} already has ${it.start_full.n} of this Desk's items working at once, the most it takes. Raise that number to start it now, or let it wait its turn`;
      else if (act === "start_now_raise" && it.tree_wait && it.holder) { Object.assign(it, { state: "working", tree_wait: false, back_waiting: "" }); delete it.copy_users; delete it.start_full; }
      else if (act === "start_now" && it.tree_wait && it.holder) { Object.assign(it, { state: "working", tree_wait: false, back_waiting: "" }); delete it.copy_users; }
      else if (act === "start_now") Object.assign(it, { state: "working", after: null, after_why: "", latest: "starting in a new session" });
      else if (act === "put_before") { const first = itemOf(it.after); if (first) Object.assign(first, { state: "queued", after: it.id, after_why: it.after_why }); Object.assign(it, { state: "working", after: null, after_why: "" }); }
      else if (act === "drop") {
        it.state = "dropped";
        // A pick's build item dropped: its mocks item can be picked again (#281).
        const m = it.builds && itemOf(it.builds);
        if (m && m.built_as === it.id) { delete m.picked; delete m.built_as; }
      }
      // A pick on any item (#281, #543): done and picked; what its holder said follows that option (IF PICKED:, `next`)
      // filed, linked both ways; named nothing, one with a canvas gets one build item; a pick again makes none.
      else if (act === "pick") {
        if (it.built_as && itemOf(it.built_as)) throw `Option ${it.picked} is picked already: it's being built as #${it.built_as}`;
        if (it.picked) throw `Option ${it.picked} is picked already`;
        const canvas = it.designs || (it.finish?.mocks && (it.made || []).some((m) => /^https?:\/\//.test(m)));
        const option = String(text || "").trim().replace(/^option\s+/i, "").toUpperCase(), d = deskOf(it.project);
        const named = (it.next || []).filter((x) => x.option === "any" || x.option.toUpperCase() === option);
        const filed = named.map((x) => ({ id: `b${++n}`, project: it.project, kind: x.kind, title: x.title, see: x.see || "", done_when: x.done_when || "", state: "new", holder: null, from: "you", builds: it.id, from_pick: option, created: t, updated: t, files: [] }));
        if (!filed.length && canvas) filed.push({ id: `b${++n}`, project: it.project, kind: it.kind || "feature", title: `Build: ${it.title.replace(/^[^:\s]+(?:\s[^:\s]+)?:\s*/, "").replace(/\s\([^)]*\)$/, "")} (option ${option})`, done_when: "", state: "new", holder: null, from: "you", builds: it.id, from_pick: option, created: t, updated: t, files: [] });
        d.items.push(...filed);
        Object.assign(it, { state: "done", done_at: t, picked: option, built_as: filed[0]?.id || "" });
      }
      else throw `Unknown act ${act}`;
      it.updated = t;
      // Its cards in the lead's chat say where it is now, as the hub's view does.
      for (const c of desk().projects.flatMap((d) => d.checks || [])) if (c.id === it.id) Object.assign(c, { state: it.state }, act === "reopen" ? { commit_wait: null } : {});
      // Sent back: why, on its latest card, as the hub keeps it (pictures counted).
      const last = act === "send_back" && desk().projects.flatMap((d) => d.checks || []).filter((c) => c.id === it.id && c.last).at(-1);
      if (last) Object.assign(last, { back: text.trim(), back_pics: (images || []).length, back_by: "You" });
      w.changed();
      return null;
    },
    // Looks right: every file of the item's counts as changed and is committed at once ("abc1234"); when some are named
    // in `state.desk_busy` ([{ path, by }]: another session at work is editing them) it's done and the commit waits
    // (`commit_wait`); an item with no files is just done.
    desk_looks_right: ({ id }) => {
      const it = itemOf(id);
      if (!it) throw "No such item";
      // Tried before it lands (#1483): your Looks right lets it go in, into the landing line.
      if (it.state === "finishing" && it.finish?.step === "try") { it.finish = { ...it.finish, step: "line", at: secs() }; it.updated = secs(); w.changed(); return { commit: "", files: 0, waiting: [], landing: true }; }
      if (it.state !== "to_check") throw "It isn't ready to check";
      const waiting = (w.state.desk_busy || []).filter((b) => it.files.includes(b.path)), files = it.files;
      if (waiting.length) {
        const commit_wait = { files: files.map((f) => ["/repo", f]), busy: waiting };
        Object.assign(it, { state: "done", done_at: secs(), updated: secs(), commit: "", commit_wait });
        for (const c of desk().projects.flatMap((d) => d.checks || [])) if (c.id === it.id) Object.assign(c, { state: "done", commit: "", commit_wait });
        w.changed();
        return { commit: "", files: files.length, waiting };
      }
      const words = w.state.settings?.project?.never?.[it.project] || [];
      const hit = files.length && words.find((x) => it.title.toLowerCase().includes(x.toLowerCase()));
      if (hit) throw `Not committed: "${hit}" is in the message`;
      const commit = files.length ? "abc1234" : "";
      Object.assign(it, { state: "done", done_at: secs(), updated: secs(), commit });
      for (const c of desk().projects.flatMap((d) => d.checks || [])) if (c.id === it.id) Object.assign(c, { state: "done", commit });
      w.changed();
      return { commit, files: files.length, waiting: [] };
    },
    // Clear on Ready to check (#1785): the items the Desk's `clear.ids` names (the hub decides them) done as Looks
    // right does; the rest stay to check. Undo puts the ones it closed back.
    desk_clear_checks: ({ project }) => {
      const d = deskOf(project), ids = (d.clear?.ids || []).filter((id) => itemOf(id)?.state === "to_check");
      for (const id of ids) Object.assign(itemOf(id), { state: "done", done_at: secs(), updated: secs() });
      const kept = d.items.filter((i) => i.state === "to_check").length;
      d.clear = { ids: [], keep: kept, was: ids };
      w.changed();
      return { cleared: ids, kept };
    },
    desk_clear_undo: ({ ids }) => {
      let back = 0;
      for (const id of ids) { const it = itemOf(id); if (it?.state === "done") { Object.assign(it, { state: "to_check", done_at: null, updated: secs() }); back++; } }
      for (const d of desk().projects) if (d.clear?.was) d.clear = { ids: d.clear.was, keep: d.clear.keep };
      w.changed();
      return back;
    },
    // Files changed: a to-check or done item's files, each a small diff (+2 −1); a done item with no commit, none.
    desk_item_diff: ({ id }) => {
      const it = itemOf(id);
      if (!it) throw "no such item";
      // Still being worked on: what's changed so far (every file it's on, here), as the hub reads it (#149).
      const on = it.state === "to_check" || (it.state === "done" && (it.commit || it.commit_wait)) || (it.state !== "done" && !it.unchanged);
      const diff = on ? (it.files || []).map((f) => `diff --git a/${f} b/${f}\n--- a/${f}\n+++ b/${f}\n@@ -1,2 +1,3 @@\n-old ${f}\n+new ${f}\n+more\n same\n`).join("") : "";
      return { diff, machine: "" };
    },
    // Install now on a Desk's group waiting for its update after landing (#911): what waits goes now (the hub's
    // INSTALL: main); with an install under way, nothing starts.
    // The latest install's whole log, its lines as the hub reads them (#991): the fake's `install_log` (raw text).
    desk_install_log: () => String(desk().install_log || desk().install?.log || "").split("\n"),
    desk_install_now: ({ project }) => {
      const d = deskOf(project);
      if (!d) throw "no such Desk";
      if (desk().install?.step) throw "An install is already under way: the Desk shows it. Nothing else started.";
      for (const i of d.items || []) if (i.state === "finishing" && i.finish?.step === "queued") i.finish.now = true;
      w.changed();
      return "Installing now: the Desk shows it.";
    },
    desk_commit_undo: ({ id }) => {
      const it = itemOf(id);
      if (!it) throw "No such item";
      if (it.state !== "done") throw "It isn't done: nothing to undo";
      // Back to check; its commit is taken back (the files stay as they are), or kept when `state.desk_commit_after`
      // (another commit came after it). Never any code change.
      const keep = it.commit && w.state.desk_commit_after, commit = keep ? it.commit : "";
      Object.assign(it, { state: "to_check", done_at: null, updated: secs(), commit, commit_wait: null });
      for (const c of desk().projects.flatMap((d) => d.checks || [])) if (c.id === it.id) Object.assign(c, { state: "to_check", commit, commit_wait: null });
      w.changed();
      return it;
    },
    // A project's done items, newest first, `take` after (beforeMs, beforeId): today's as the state has them and the
    // older ones kept only in Cue's database (`older`, a project each; never in the state).
    desk_done: ({ project, beforeMs, beforeId, take }) => {
      const d = deskOf(project);
      const key = (i) => [i.updated * 1000, i.id];
      const after = (i) => beforeMs == null || key(i)[0] < beforeMs || (key(i)[0] === beforeMs && i.id < beforeId);
      return [...d.items.filter((i) => i.state === "done"), ...(d.older || [])].filter(after)
        .sort((a, b) => b.updated - a.updated || (a.id < b.id ? 1 : -1)).slice(0, take);
    },
    // Every item a project has, or every Desk's with none (#1024, All items), open and done, newest first, as short rows (desk/hub/core/view.rs
    // AllRow): its items as the state has them and the older done ones (`older`); dropped ones left out.
    desk_all: ({ project }) => {
      // No project: every Desk's (All items filters by Desk).
      const ds = project ? [deskOf(project)] : desk().projects;
      const saved = (s) => ({ needs_you: "working", paused: "working", needs_resume: "working", stopped: "working" })[s] || s;
      return ds.flatMap((d) => [...d.items, ...(d.older || [])].map((i) => ({ ...i, project: i.project || d.project }))).filter((i) => i.state !== "dropped").map((i) => ({
        id: String(i.id), title: i.title || "", kind: i.kind || "task", state: saved(i.state), asks: i.state === "needs_you" || !!i.ask,
        machine: !i.machine || i.machine === "This Mac" ? "" : i.machine, from_loop: i.from_loop || "", from_loop_name: i.from_loop_name || "", project: i.project,
        holder: i.holder?.name || "", see: i.see || "", done_when: i.done_when || "", created: i.created || 0, updated: i.updated || 0,
        done_at: i.done_at ?? (i.state === "done" ? i.updated || null : null), steps: i.steps || [], sent_back: (i.backs || []).length,
      })).sort((a, b) => b.created - a.created || +b.id - +a.id);
    },
    // The lead's own moves (#374), newest first, `take` after (beforeMs, beforeId): today's as the state has them and
    // the older ones kept only in Cue's database (`moves`, a project each); none from before the list was cleared.
    desk_moves: ({ project, beforeMs, beforeId, take }) => {
      const d = deskOf(project), from = d.moves_cleared || 0;
      const after = (x) => beforeMs == null || x.at * 1000 < beforeMs || (x.at * 1000 === beforeMs && x.id < beforeId);
      return [...d.decisions.filter((x) => x.act), ...(d.moves || [])].filter((x) => x.at * 1000 > from && after(x))
        .sort((a, b) => b.at - a.at || (a.id < b.id ? 1 : -1)).slice(0, take);
    },
    desk_moves_clear: ({ project }) => {
      const d = deskOf(project);
      d.moves = [];
      d.moves_cleared = Date.now();
      w.changed();
    },
    desk_undo: ({ decisionId }) => {
      const dec = desk().projects.flatMap((d) => d.decisions).find((x) => x.id === decisionId);
      if (!dec) throw "No such decision";
      if (dec.undo !== "can") throw "It can't be undone now";
      dec.undo = "asked";
      w.changed();
      return "Asked its lead to undo it";
    },
    // A step held while you were away (desk/hub/away/away_holds.rs): answered, so it leaves its Desk's list.
    desk_held_answer: ({ id }) => {
      const d = desk().projects.find((x) => (x.held || []).some((h) => h.id === id));
      if (!d) throw "that step was already answered or isn't held any more";
      d.held = d.held.filter((h) => h.id !== id);
      w.changed();
    },
    // A held finding given to a Desk (#1129): kept on both Desks, as desk_view's bands are.
    desk_give_finding: ({ from, at, to }) => {
      const ds = desk().projects, src = ds.find((x) => x.project === from), dst = ds.find((x) => x.project === to);
      const b = (src?.bands || []).find((x) => x.kind === "finding" && x.at === at && !x.to);
      if (!b || !dst) throw "no such finding";
      Object.assign(b, { to, given: w.now() });
      (dst.bands ||= []).push(b);
      w.changed();
    },
    // Keep the calls you leave (desk/hub/away/away_log.rs desk_calls_keep): each open call among ids is marked kept.
    desk_calls_keep: ({ ids }) => {
      for (const p of desk().projects) for (const d of p.decisions || []) if (d.call && !d.kept && ids.includes(d.id)) d.kept = true;
      w.changed();
    },
    // Away (#361): the Desk's away kept in the world, as desk_view has it; Go through the items now sends the lead nothing here.
    desk_away_set: ({ desk: id, away }) => {
      const d = desk().projects.find((x) => x.project === id || x.id === id);
      if (!d) throw "no Desk";
      d.away = { ...away, active: !!away.on, ended: "", since: w.now(), spent: 0 };
      w.changed();
      return structuredClone(d.away);
    },
    desk_away_sweep: () => null,
  };
});
