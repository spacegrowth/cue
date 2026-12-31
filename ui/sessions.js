// Cue UI sessions — the Sessions view, the live pop-up and the + New session form.
/** Folders you've worked in, most recent first: live sessions, then answered history. */
function recentFolders() {
  const seen = new Map();
  const add = (cwd, at) => { if (cwd && !(seen.get(cwd) >= at)) seen.set(cwd, at || 0); };
  for (const s of state.sessions) add(s.cwd, s.since_ms);
  for (const q of state.live || []) add(q.cwd, q.since_ms);
  for (const h of state.history || []) add(h.cwd, h.created_ms);
  return [...seen.entries()].sort((a, b) => b[1] - a[1]).map(([cwd]) => cwd).slice(0, 12);
}
/** What ⌘K finds on the page you're on (#316), or null on the Board: on the Desk its items and its sessions
 *  (deskFindHere), on a view of the add-on's (Loops) what it says (addOn.findHere). { title, rows: [{ html, open }],
 *  sessions: the sessions' heading, sids: the sessions that belong there (null: any), place: "on this Desk", ask: the box's placeholder }. */
let findHereRows = [];
function findHere(q) {
  try {
    if (view === "desk" && typeof deskFindHere === "function") return deskFindHere(q);
    if (addOn.views.some((v) => v.id === view)) return addOn.findHere?.(q) || null;
  } catch (e) { console.error(e); }
  return null;
}
function livePop(rows) {
  // + New: just the form, not the sessions under it.
  if (newOpen) {
    liveShown = [];
    return `<div class="lv-pop nf-pop"><div class="nf-head"><span>New session</span><button class="nf-x" data-lv="cancel" aria-label="Close">×</button></div>${newForm()}</div>`;
  }
  const q = draft("find-live").text.trim().toLowerCase();
  // On the Desk or Loops: what's there first (its items, its loops), and only its own sessions.
  const here = findHere(q);
  findHereRows = here?.rows || [];
  if (here?.sids) rows = rows.filter((r) => here.sids.has(r.sid));
  const hay = (r) => { const ab = svAbout(r); return [r.name, r.cwd, ab.about, ab.now, itemNoWords(r.sid)].join(" ").toLowerCase(); };
  const hits = rows.filter((r) => !q || q.split(/\s+/).every((w) => hay(r).includes(w)));
  // By project: a repository's worktrees share its group, each row saying its branch.
  const groups = new Map();
  for (const r of hits) (groups.get(r.project) || groups.set(r.project, []).get(r.project)).push(r);
  const spread = (rs) => new Set(rs.map((r) => r.cwd)).size > 1;
  const row = (r) => {
    const ab = svAbout(r), unnamed = r.name === baseName(r.cwd) && (ab.about || ab.now);
    const name = unnamed ? ab.about || ab.now : r.name, tip = [ab.about, ab.now].filter(Boolean).join(" · ");
    // No Reply: the row opens it. Answer stays, for what's blocked on you.
    const main = r.it ? (r.st === "asks" ? `<button class="btn primary" data-sv="open" data-sid="${esc(r.sid)}">Answer</button>` : "")
      : !r.quiet || r.harness === "claude" ? `<button class="btn" data-sv="${r.quiet ? "quiet" : "open"}" data-sid="${esc(r.sid)}">Open</button>` : "";
    // The whole row opens its chat in Active (a quiet session has none in Cue yet: its tab instead).
    const sel = liveShown[liveSel] && liveShown[liveSel].sid === r.sid ? "sel" : "";
    const viewing = r.sid === (quietOpen || active?.sid) ? "on" : "";
    return `<div class="lv-row ${sel} ${viewing}" role="button" data-sv="${r.quiet ? "quiet" : "open"}" data-sid="${esc(r.sid)}">${badge(r.harness)}<span class="lv-name">${esc(name)}</span>${itemNoHtml(r.sid)}${r.where ? `<span class="sx-branch">${esc(r.where)}</span>` : ""}${newPill(r.sid)}${viewing ? VIEWING : ""}${svChipState(r)}${placeIcon(r.sid)}<span class="lv-acts">${main}</span></div>`;
  };
  const ordered = [...groups.entries()]
    .map(([p, rs]) => [p, rs.sort((a, b) => svRank(a) - svRank(b) || b.since - a.since)])
    .sort((a, b) => svRank(a[1][0]) - svRank(b[1][0]));
  // Items (loops) named like what you typed first, then the sessions, then those it's only in the words of (`weak`).
  const fhs = (weak) => findHereRows.map((x, fh) => [x, fh]).filter(([x]) => !!x.weak === weak);
  liveShown = [...fhs(false).map(([, fh]) => ({ fh })), ...ordered.flatMap(([, rs]) => rs.map((r) => ({ sid: r.sid, act: r.quiet ? "quiet" : "open" }))), ...fhs(true).map(([, fh]) => ({ fh }))];
  // ↑ ↓ go on past the live sessions into what search found (as many as it showed last time).
  liveSel = Math.min(Math.max(liveSel, 0), Math.max(liveShown.length + (q ? searchVisible.length : 0) - 1, 0));
  const found = q ? searchSections(q, liveSel - liveShown.length, here) : "";
  const hereRows = (rs, title) => rs.length ? `<div class="lv-group"><div class="lv-ghead"><span>${esc(title)}</span></div>${rs.map(([x, fh]) => `<div class="lv-row lv-here ${liveShown[liveSel]?.fh === fh ? "sel" : ""}" role="button" data-fh="${fh}">${x.html}</div>`).join("")}</div>` : "";
  const hereList = fhs(false).length ? hereRows(fhs(false), here.title) : here && q && !hits.length && !findHereRows.length ? `<div class="quiet-line">Nothing ${esc(here.place)} matches “${esc(q)}”.</div>` : "";
  const hereMore = hereRows(fhs(true), `${here?.title || ""} · mentions it`);
  const list = ordered
    .map(([p, rs]) => {
      const many = spread(rs), cwd = many ? projRoot(rs[0].cwd) : rs[0].cwd;
      for (const r of rs) r.where = many ? state.branches?.[r.cwd] || baseName(r.cwd) : "";
      return `<div class="lv-group"><div class="lv-ghead">${here?.sessions && ordered.length === 1 ? `<span>${esc(here.sessions)}</span>` : ""}<span>${esc(p || "(no folder)")}</span><span class="sx-branch">${esc(many ? "" : state.branches?.[cwd] || "")}</span><button class="sx-plus" data-lv="new" data-cwd="${esc(cwd)}" data-machine="${esc(rs[0].machine || "")}" title="New session in ${esc(homeless(cwd))}">+</button></div>${rs.map(row).join("")}</div>`;
    }).join("");
  return `<div class="lv-pop">
    <div class="lv-top"><label class="sv-search">${SEARCH_ICON}<input data-text="find-live" placeholder="${esc(here?.ask || "Find a session, or anything said…")}  ↑ ↓ Enter" spellcheck="false" autocomplete="off" value="${esc(draft("find-live").text)}"/></label><button class="btn primary" data-lv="new" title="New session (⌘N)">+ New</button></div>
    <div class="lv-list">${hereList}${list || (here ? "" : `<div class="quiet-line">${q ? `No live session matches “${esc(q)}”.` : "No live sessions."}</div>`)}${hereMore}${found}</div>
    <div class="lv-foot"><button data-lv="all">All sessions, as tiles →</button><span class="lv-keys"><kbd>↑</kbd><kbd>↓</kbd> move · <kbd>↵</kbd> open · <kbd>⌘K</kbd> open / close</span></div></div>`;
}
/** + New session: agent, folder (recent ones offered), an optional first message (images pasted, dropped or
 *  picked; the mic dictates it), and (Claude) a name. */
/** + New session: how much it may do without asking, per agent (Rust turns these into its flags). */
const PERMS = {
  claude: [["ask", "Ask"], ["auto", "Auto"], ["edits", "Accept edits"], ["plan", "Plan"], ["skip", "Skip all"]],
  codex: [["ask", "Ask"], ["edits", "Edits in folder"], ["skip", "Skip all"]],
  pi: [["ask", "Ask"], ["skip", "Skip all"]],
};
/** The permission you last picked for each agent stays picked for the next + New, until you change it. */
const savedPerm = (a) => { const p = remembered(`newPerm.${a}`); return PERMS[a]?.some(([v]) => v === p) ? p : "ask"; };
let newPerm = savedPerm(newAgent);
/** The model + New starts Claude Code on: one of Claude Code's own list ("default": its pick, no flag),
 *  and whether to ask for its 1M-token context (`opus[1m]`). Both remembered, like the other rows. */
let newModel = remembered("newModel") || "default";
// An early build saved its "Other…" marker as a model ("\uFFFDother"): drop that, wherever it's kept.
for (const k of ["newModel", "newModelOther"]) if (/^\uFFFD?other$/.test(remembered(k) || "")) { remember(k, k === "newModel" ? "default" : ""); if (k === "newModel") newModel = "default"; }
let newModel1m = remembered("newModel1m") === "true";
/** Claude Code's models on each machine ("" this Mac), as last read there: each machine's Claude Code
 *  names them its own way (one behind a proxy may list `claude-opus-5-5[1m]`). Kept until you press
 *  Reload (a new Claude Code, or a changed config, shows up then). Read once per machine, the first
 *  time the row is drawn for it with nothing kept. */
const modelsKey = (m) => (m ? `models.${m}` : "models");
const modelsKept = new Map();
const modelsOf = (m) => {
  if (!modelsKept.has(m)) modelsKept.set(m, (() => { try { return JSON.parse(remembered(modelsKey(m)) || "null"); } catch { return null; } })());
  return modelsKept.get(m);
};
/** The machines whose list is being read now. */
const modelsReadingOn = new Set();
function readModels(fresh, machine = newMachine) {
  if (modelsReadingOn.has(machine)) return;
  modelsReadingOn.add(machine);
  // Reload has Cue read every folder's list again too (one read serves both), so the "/" menus re-read as well.
  if (fresh) { cmdLists.clear(); cmdMissed.clear(); }
  const ask = (again) => invoke("models_list", { fresh: again ? false : fresh, machine }).then(({ models: l, reading }) => {
    // Still being read (a Claude Code start takes a moment): the list Cue had, if any, until the new one's in.
    if (l) { modelsKept.set(machine, l); remember(modelsKey(machine), JSON.stringify(l)); }
    if (!l || reading) { renderMain(); return setTimeout(() => ask(true), 1500); }
    modelsReadingOn.delete(machine); renderMain();
    if (typeof ndModelDraw === "function") ndModelDraw();   // New Desk's Model, open over the window (#1192)
  }, () => { modelsReadingOn.delete(machine); renderMain(); });
  ask(false);
}
/** You typed the model yourself ("Other…"): anything Claude Code's list doesn't name, a full id or a
 *  dated one, `claude-opus-5-5[1m]` included. An empty one is still "Other…", with nothing to pass yet. */
const modelIsOther = () => newModel !== "default" && !(modelsOf(newMachine) || []).some((m) => m.value === newModel);
/** Its flag for the start line ("" for Default, or an Other left empty: Claude Code picks). The 1M
 *  context goes on as `[1m]`, unless the id you typed already carries a bracket. */
const modelFlag = () => newModel === "default" || !newModel ? "" : `--model ${newModel}${newModel1m && !/\[.*\]$/.test(newModel) ? "[1m]" : ""}`;
function modelRow() {
  const modelsReading = modelsReadingOn.has(newMachine);
  if (!modelsOf(newMachine) && !modelsReading) readModels(false);
  const list = modelsOf(newMachine), other = modelIsOther(), pick = other ? OTHER : newModel;
  const opts = [...(list || [{ value: "default", label: "Default" }]), { value: OTHER, label: "Other…" }];
  const cur = opts.find((m) => m.value === pick);
  const hint = modelsReading ? "asking Claude Code…" : !list ? "couldn't read Claude Code's list" : other ? (newModel ? "passed as --model, as typed" : "a full id, an alias, or one with [1m]") : cur?.desc || "";
  const typed = other ? `<input class="nf-in mono nf-model-id" data-text="new-model-id" placeholder="claude-opus-5-5[1m]" spellcheck="false" autocomplete="off" value="${esc(newModel)}"/>` : "";
  const big = !newModel || newModel === "default" || /\[.*\]$/.test(newModel) ? "" : `<div class="seg"><button class="${newModel1m ? "on" : ""}" data-lv="model-1m">1M context</button></div>`;
  const reload = `<button class="nf-reload" data-lv="models-reload" aria-label="Reload the model list" ${modelsReading ? "disabled" : ""}>${RELOAD_ICON}</button>`;
  return `<div class="nf-row"><span class="nf-k">Model</span><div class="nf-where">${cueSelect(`class="nf-in nf-sel" id="new-model" data-model aria-label="Model"`, opts.map((m) => [m.value, m.label || m.value]), pick, { cls: "nf-csel" })}${typed}${big}${reload}<span class="nf-hint">${esc(hint)}</span></div></div>`;
}
/** Pi's model at + New (#1680): "" for Pi's model (Cue starts Pi on Pi's own default, never on a Claude one: #1709),
 *  else one of Pi's list (`provider/id`) or one typed under Other…. Remembered. */
let newPiModel = remembered("newPiModel") || "";
/** Pi's models on each machine ("" this Mac), as Pi lists them there: { models, start, error }. Read the first time
 *  the row is drawn for a machine, and again on Reload. */
const piModelsKept = new Map();
const piReadingOn = new Set();
function readPiModels(fresh, machine = newMachine) {
  if (piReadingOn.has(machine)) return;
  piReadingOn.add(machine);
  const done = (r) => {
    piModelsKept.set(machine, r); piReadingOn.delete(machine); renderMain();
    if (typeof ndModelDraw === "function") ndModelDraw();   // New Desk's Model, open over the window (#1705)
  };
  invoke("models_list", { fresh, machine, agent: "pi" }).then((r) => done(r || { models: [], start: null, error: "Pi said nothing" }), (e) => done({ models: [], start: null, error: String(e) }));
}
const piIsOther = () => !!newPiModel && !(piModelsKept.get(newMachine)?.models || []).some((m) => m.value === newPiModel);
const isClaudeModel = (m) => /anthropic\/|claude|(^|\/)(opus|sonnet|haiku|fable)([-[:]|$)/i.test(m || "");
/** Pi's flag for the start line: none for Pi's model (Cue picks it then). */
const piModelFlag = () => (newPiModel ? `--model ${newPiModel}` : "");
/** Pi's models on `machine` ("" this Mac) for a Model row: + New's, New Desk's and Desk settings' (#1705), one list.
 *  { opts: [[value, label]] with Pi's model ("") first, list, reading, error, warn, hint for `model` ("" Pi's model) }.
 *  Pi's model is the one Cue starts a Pi on when you pick none (#1709): Pi's own default, from any provider. Pi is
 *  asked the first time a row is drawn for the machine. */
function piModelChoices(machine, model) {
  const reading = piReadingOn.has(machine), r = piModelsKept.get(machine);
  if (!r && !reading) readPiModels(false, machine);
  const list = r?.models || [];
  const start = list.find((m) => m.value === r?.start);
  const own = r?.start ? `Pi's model (${r.start.split("/").pop()})` : "Pi's model";
  const cur = list.find((m) => m.value === model);
  const error = reading ? "" : r?.error || "";
  const warn = !reading && !!r && !error && !model && !r.start;
  const hint = reading ? "asking Pi…" : error
    || (warn ? "Pi has no model here but Claude ones: run pi in a terminal and type /login, or add your own in Pi's models.json, or pick a model"
    : isClaudeModel(model) ? "a Claude model" : cur?.desc || (model ? "" : start ? `${start.default ? "Pi's default" : "Pi has no default set: Cue's pick"} · ${start.desc}` : "Pi's own default"));
  return { opts: [["", own], ...list.map((m) => [m.value, m.value])], list, reading, error, warn, hint };
}
function piModelRowHtml() {
  const c = piModelChoices(newMachine, newPiModel);
  const other = piIsOther(), pick = other ? OTHER : newPiModel;
  const hint = other && !c.reading && !c.error ? (newPiModel ? "passed to Pi as --model, as typed" : "provider/model, as pi --list-models names it") : c.hint;
  const typedHtml = other ? `<input class="nf-in mono nf-model-id" data-text="new-pi-model" placeholder="openai-codex/gpt-5.5" spellcheck="false" autocomplete="off" value="${esc(newPiModel)}"/>` : "";
  const reloadHtml = `<button class="nf-reload" data-lv="pi-models-reload" aria-label="Reload Pi's models" ${c.reading ? "disabled" : ""}>${RELOAD_ICON}</button>`;
  const selectHtml = cueSelect(`class="nf-in nf-sel" id="new-pi-model" data-pi-model aria-label="Model"`, [...c.opts, [OTHER, "Other…"]], pick, { cls: "nf-csel" });
  return `<div class="nf-row"><span class="nf-k">Model</span><div class="nf-where">${selectHtml}${typedHtml}${reloadHtml}<span class="nf-hint ${c.warn ? "warn" : ""}">${esc(hint)}</span></div></div>`;
}
/** Codex's model at + New (#1713): "" for Codex's own default (its config.toml, else its catalog's), else one of the
 *  models Codex's app server lists where it starts (`model/list`). Remembered. Passed as --model, which Cue gives the
 *  hosted Codex's thread/start. */
let newCodexModel = remembered("newCodexModel") || "";
/** Codex's models on each machine ("" this Mac): { models, start (Codex's default), error }. Read the first time the
 *  row is drawn for a machine and kept, a failed read too (as Cue keeps it: hosted/codex_models.rs), until Reload,
 *  which clears it here and has Cue read it again (`fresh`). */
const codexModelsKept = new Map();
const codexReadingOn = new Set();
function readCodexModels(fresh, machine = newMachine) {
  if (codexReadingOn.has(machine)) return;
  if (fresh) codexModelsKept.delete(machine);
  codexReadingOn.add(machine);
  const done = (r) => { codexModelsKept.set(machine, r); codexReadingOn.delete(machine); renderMain(); };
  invoke("models_list", { fresh, machine, agent: "codex" }).then((r) => done(r || { models: [], start: null, error: "Codex said nothing" }), (e) => done({ models: [], start: null, error: String(e) }));
}
/** The model picked for Codex where it starts: one Codex lists there (a remembered one it doesn't list is left to
 *  Codex's default), or the remembered one while the list is still being read. */
function codexPicked() {
  const list = codexModelsKept.get(newMachine)?.models;
  return !list || list.some((m) => m.value === newCodexModel) ? newCodexModel : "";
}
const codexModelFlag = () => (codexPicked() ? `--model ${codexPicked()}` : "");
function codexModelRowHtml() {
  const reading = codexReadingOn.has(newMachine), r = codexModelsKept.get(newMachine);
  if (!r && !reading) readCodexModels(false);
  const list = r?.models || [], pick = codexPicked();
  const start = list.find((m) => m.value === r?.start), cur = list.find((m) => m.value === pick);
  const error = reading ? "" : r?.error || "";
  const hint = reading ? "asking Codex…" : error || cur?.desc || (start ? `Codex's default · ${start.desc}` : "Codex's own default");
  const opts = [["", start ? `Codex's default (${start.label})` : "Codex's default"], ...list.map((m) => [m.value, m.label])];
  const selectHtml = cueSelect(`class="nf-in nf-sel" id="new-codex-model" data-codex-model aria-label="Model"`, opts, pick, { cls: "nf-csel" });
  const reloadHtml = `<button class="nf-reload" data-lv="codex-models-reload" aria-label="Reload Codex's models" ${reading ? "disabled" : ""}>${RELOAD_ICON}</button>`;
  return `<div class="nf-row"><span class="nf-k">Model</span><div class="nf-where">${selectHtml}${reloadHtml}<span class="nf-hint ${error ? "warn" : ""}">${esc(hint)}</span></div></div>`;
}
const OTHER = "other…";   // the drop-down's "Other…" entry's value: no model id has an ellipsis
const RELOAD_ICON = `<svg width="13" height="13" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9"/><path d="M13.5 2.5v3h-3"/></svg>`;
const termName = () => state.settings?.sessions?.terminal || "Terminal";
/** + New session: which machine (this Mac, or one from + New → Machine). The one you picked last is remembered
 *  (`newMachineLast`); a project's + starts on that project's machine instead, which isn't (#2093). */
let newMachine = (() => { try { return localStorage.getItem("cue.newMachine") || ""; } catch { return ""; } })();
let newMachineLast = newMachine;
const setNewMachine = (m) => { newMachine = newMachineLast = m; try { localStorage.setItem("cue.newMachine", m); } catch {} };
/** + New → Machine picked (the shared dropdown, machines.js): Folder gets that machine's own folder when it has
 *  one, else the last one used there. */
function nfPickMachine(name) {
  setNewMachine(name || "");
  const own = newMachine ? (machinesList || []).find((m) => m.name === newMachine)?.folder : "";
  draft("new-cwd").text = own || (newMachine ? machineFolders(newMachine)[0] || "" : machineFolders("")[0] || homeless(recentFolders()[0] || ""));
  renderMain();
}
/** Folders you started sessions in on a machine, most recent first (this window keeps them). */
const machineFolders = (m) => { try { return JSON.parse(localStorage.getItem(`cue.folders.${m}`) || "[]"); } catch { return []; } };
const rememberFolder = (m, dir) => { try { localStorage.setItem(`cue.folders.${m}`, JSON.stringify([dir, ...machineFolders(m).filter((d) => d !== dir)].slice(0, 10))); } catch {} };
/** + New's Folder field: Cue's own list of recent folders (a native one can't be picked with ↑ ↓ Enter,
 *  since Enter starts the session, and a redraw closes it). Open: ▾, ↓, or typing (which narrows it). */
let nfFolderOpen = false, nfFolderQ = "", nfFolderSel = -1;
/** + New's Project line: the typed folder's project as Cue works it out (project_for_folder: {name, own, how,
 *  key}), read again when the folder or machine changes; the one you picked instead (null: as it is), kept
 *  for its folder when the session starts; and whether the pick list is open. */
let nfProj = { at: "", info: null, pick: null, open: false };
/** A project you made, picked on the Project line: the session started from this + New goes in it alone. */
let nfNewProj = "";
const NF_HOW = { repo: "its git repository", "repo-says": "its repository says so", put: "you put this folder in it", folder: "this folder" };
function projLine() {
  if (nfNewProj) return `<div class="nf-row"><span class="nf-k">Project</span><div class="nf-fwrap nf-proj"><b>${esc(nfNewProj)}</b><span class="nf-hint">this session only</span><button class="btn small" data-lv="proj-new-off">Change…</button></div></div>`;
  const cwd = draft("new-cwd").text.trim(), at = `${newMachine}|${cwd}`;
  // (On a machine "~" is that machine's home, which Cue only knows once a session's there.)
  if (!(newMachine ? /^\//.test(cwd) : /^[/~]/.test(cwd))) return "";
  if (nfProj.at !== at) {
    nfProj = { at, info: null, pick: null, open: false };
    invoke("project_for_folder", { folder: cwd, machine: newMachine }).then((v) => { if (nfProj.at === at) { nfProj.info = v; renderMain(); } }, () => {});
  }
  const i = nfProj.info;
  if (!i) return "";
  const name = nfProj.pick ?? i.name, how = nfProj.pick != null && nfProj.pick !== i.name ? (nfProj.pick === i.own ? "its own again, from now on" : "every session in this folder, from now on") : NF_HOW[i.how] || "";
  const names = [...new Set([i.own, ...projPins(), ...projectsKnown().map(([p]) => p), ...(state.history || []).map((h) => h.project)])].filter((p) => p && p !== name).slice(0, 12);
  const drop = nfProj.open ? `<div class="nf-drop nf-pdrop">${names.map((p) => `<button class="nf-dopt" data-lv="proj-pick" data-project="${esc(p)}">${esc(projLabel(p))}${p === i.own ? `<span class="nf-hint">its own</span>` : ""}</button>`).join("") || `<div class="nf-hint">No other projects yet</div>`}</div>` : "";
  const change = i.how === "folder" && nfProj.pick == null ? "Put in a project…" : "Change…";
  return `<div class="nf-row"><span class="nf-k">Project</span><div class="nf-fwrap nf-proj"><b>${esc(projLabel(name))}</b><span class="nf-hint">${esc(how)}</span><button class="btn small" data-lv="proj-open" aria-expanded="${nfProj.open}">${change}</button>${drop}</div></div>`;
}
/** Folders on this Mac under the path being typed (folders_under), for the text they were read for. */
let nfDisk = { q: null, list: [] };
const typedPath = (q) => !newMachine && /^(~|\/)/.test(q) && q.includes("/");
function diskFolders(q) {
  if (!typedPath(q)) return [];
  if (nfDisk.q !== q) {
    nfDisk = { q, list: nfDisk.list };
    invoke("folders_under", { typed: q }).then((l) => { if (nfDisk.q === q) { nfDisk.list = l || []; renderMain(); } }, () => {});
  }
  // The last list read, while the new one comes (each keystroke reads again): only what still fits what's typed.
  return nfDisk.list.filter((f) => f.toLowerCase().startsWith(q.toLowerCase()) && f !== q);
}
/** The Folder list: your recent folders that contain what's typed, then the folders on disk under it. */
const folderMatches = (folders) => {
  const q = nfFolderQ.toLowerCase();
  const recent = q ? folders.filter((f) => f.toLowerCase().includes(q) && f !== nfFolderQ) : folders;
  return [...new Set([...recent, ...diskFolders(nfFolderQ)])];
};
const nfFolders = () => newMachine ? machineFolders(newMachine) : recentFolders().map(homeless);
function folderDrop(folders) {
  const m = nfFolderOpen ? folderMatches(folders) : [];
  return m.length ? `<div class="nf-drop">${m.map((f, i) => `<button class="nf-dopt mono ${i === nfFolderSel ? "on" : ""}" data-lv="folder" data-cwd="${esc(f)}">${esc(f)}</button>`).join("")}</div>` : "";
}
const closeFolders = () => { nfFolderOpen = false; nfFolderQ = ""; nfFolderSel = -1; };
function pickFolder(f) {
  draft("new-cwd").text = f;
  closeFolders();
  renderMain();
  const el = document.querySelector('[data-text="new-cwd"]');
  if (el) { el.focus(); el.setSelectionRange(f.length, f.length); }
}
/** Tab in the Folder field: the highlighted folder (else the first), with a "/" so its own folders come next. */
function completeFolder() {
  const m = folderMatches(nfFolders()), f = m[nfFolderSel] || m[0];
  if (!f) return false;
  const t = `${f.replace(/\/+$/, "")}/`;
  draft("new-cwd").text = nfFolderQ = t;
  nfFolderOpen = true; nfFolderSel = -1;
  renderMain();
  const el = document.querySelector('[data-text="new-cwd"]');
  if (el) { el.focus(); el.setSelectionRange(t.length, t.length); }
  return true;
}
/** The folder + New starts from on its machine: the one you last used there. */
const nfLastFolder = () => machineFolders(newMachine)[0] || (newMachine ? "" : homeless(recentFolders()[0] || ""));
/** ↓ / ↑ in the Folder field: open the list, move the highlight. */
function stepFolder(by) {
  if (!nfFolderOpen) { nfFolderOpen = true; nfFolderQ = ""; nfFolderSel = -1; }
  const n = folderMatches(nfFolders()).length;
  if (!n) return;
  nfFolderSel = nfFolderSel < 0 ? (by > 0 ? 0 : n - 1) : (nfFolderSel + by + n) % n;
  renderMain();
  document.querySelector(".nf-dopt.on")?.scrollIntoView({ block: "nearest" });
}
function newForm() {
  if (machinesList === null) loadMachines();
  // Its machine was removed: this Mac, and never that machine's folder here.
  if (newMachine && machinesList !== null && !machinesList.some((m) => m.name === newMachine)) { newMachine = ""; draft("new-cwd").text = nfLastFolder(); }
  const remote = newMachine ? machineState.get(newMachine) : null;
  // On a machine: the agents its check found there (all three until it's been checked).
  const agents = newMachine ? ["claude", "codex", "pi"].filter((a) => !remote?.tools || remote.tools[a]) : agentsAvail || ["claude"];
  // Only once Cue knows what's installed: before that, the agent you last used stays picked.
  if ((newMachine ? remote?.tools : agentsAvail) && agents.length && !agents.includes(newAgent)) { newAgent = agents[0]; newPerm = savedPerm(newAgent); }
  const folders = nfFolders();
  const acts = `<div class="nf-acts">${nfFull ? "" : `<button class="btn" data-lv="nf-more">All options</button><span class="grow"></span>`}<button class="btn" data-lv="cancel">Cancel</button><button class="btn primary" data-lv="start">${bangTyped(draft("new-msg").text) ? "Run" : `Start ${esc(agentName(newAgent))}`}</button></div>`;
  const ran = (ranLog.get("new") || []).length ? `<div class="nf-ran">${(ranLog.get("new") || []).map((e, n) => ranCard("new", e, n)).join("")}</div>` : "";
  // The short form: a name, then what it should start on (images pasted, dropped or picked), both in the same large type.
  if (!nfFull) return `<div class="nf"><input class="nf-in nf-name" data-text="new-name" placeholder="Name it, or just press ↵" spellcheck="false" autocomplete="off" value="${esc(draft("new-name").text)}"/><div class="nf-msg nf-pmsg" data-drop="new-msg"><div class="nf-fwrap"><textarea class="nf-in nf-prompt" data-text="new-msg" rows="1" spellcheck="false" placeholder="What should it start on? (optional)">${esc(draft("new-msg").text)}</textarea><button class="icon-btn nf-attach" data-attach="new-msg" aria-label="${ATTACH_LABEL}">${ATTACH_ICON}</button></div>${draftChips("new-msg")}</div>${nfRecentLine(folders)}${nfMachineLineHtml()}<div class="nf-sum">${esc(nfSummary(false))}</div>${ran}</div>${acts}`;
  return `<div class="nf">
    <div class="nf-row"><span class="nf-k">Machine</span>${machinePick({ id: "new-machine", value: newMachine, onPick: nfPickMachine })}</div>
    <div class="nf-row"><span class="nf-k">Agent</span><div class="seg">${agents.map((a) => `<button class="${newAgent === a ? "on" : ""}" data-lv="agent" data-agent="${a}">${esc(agentName(a))}</button>`).join("")}</div></div>
    <div class="nf-row"><span class="nf-k">Folder</span><div class="nf-fwrap"><input class="nf-in mono" data-text="new-cwd" placeholder="${newMachine ? `~/code/… on ${esc(machName(newMachine))}` : "~/development/…"}" spellcheck="false" autocomplete="off" value="${esc(draft("new-cwd").text)}"/>${folders.length ? `<button class="nf-fbtn" data-lv="folders" aria-label="Recent folders">▾</button>` : ""}${folderDrop(folders)}</div></div>
    ${projLine()}
    ${newAgent === "claude" && !newMachine && draft("new-cwd").text.trim() ? `<div class="nf-row"><span class="nf-k">MCP</span><div class="nf-mcp">${mcpList(`f:${draft("new-cwd").text.trim()}`, true)}</div></div>` : ""}
    ${newAgent === "claude" ? modelRow() : ""}
    ${newAgent === "pi" ? piModelRowHtml() : ""}
    ${newAgent === "codex" ? codexModelRowHtml() : ""}
    ${`<div class="nf-row"><span class="nf-k">Name</span><input class="nf-in" data-text="new-name" placeholder="optional, e.g. fix-login" spellcheck="false" autocomplete="off" value="${esc(draft("new-name").text)}"/></div>`}
    <div class="nf-row top"><span class="nf-k">Message</span><div class="nf-msg" data-drop="new-msg"><div class="nf-fwrap"><textarea class="nf-in" data-text="new-msg" rows="3" placeholder="optional: what it should start on (paste or drop pictures and files too)">${esc(draft("new-msg").text)}</textarea><button class="icon-btn nf-attach" data-attach="new-msg" aria-label="${ATTACH_LABEL}">${ATTACH_ICON}</button><button class="icon-btn nf-attach nf-mic ${dictating?.key === "new-msg" ? "on" : ""}" data-mic="new-msg" aria-label="${dictating?.key === "new-msg" ? "Stop dictating" : "Dictate"}">${MIC_ICON}</button></div>${draftChips("new-msg")}</div></div>
    <div class="nf-row"><span class="nf-k">Permissions</span><div class="nf-where"><div class="seg">${PERMS[newAgent].map(([v, l]) => `<button class="${newPerm === v ? "on" : ""} ${v === "skip" ? "danger" : ""}" data-lv="perm" data-perm="${v}">${esc(l)}</button>`).join("")}</div></div></div>${newPerm === "skip" ? `<div class="nf-row nf-note"><span></span><span class="nf-hint warn">Runs anything without asking you</span></div>` : ""}
    <div class="nf-row"><span class="nf-k">Flags</span><input class="nf-in mono" data-text="new-flags" placeholder="optional, e.g. --effort high" spellcheck="false" autocomplete="off" value="${esc(draft("new-flags").text)}"/></div>
    ${ran}</div>${acts}`;
}
/** + New opens short: a name and a first message, started with what you picked last time (this line says what that is).
 *  All options shows the whole form. */
let nfFull = false;
/** The short form's folder line: "In" and your three most recent folders (on the machine picked), the one it'll
 *  use filled, one click each; … opens All options at the folder field. */
function nfRecentLine(folders) {
  const cur = draft("new-cwd").text.trim();
  // In the order you last used them, so a click never moves them; one typed in All options comes first.
  const top = folders.slice(0, 3), three = !cur || top.includes(cur) ? top : [cur, ...top].slice(0, 3);
  if (!three.length) return "";
  const pill = (f) => `<button class="nf-rf ${f === cur ? "on" : ""}" data-lv="folder-quick" data-cwd="${esc(f)}">${esc(baseName(f))}</button>`;
  return `<div class="nf-recent"><span class="nf-k">In</span>${three.map(pill).join("")}<button class="nf-rf" data-lv="folder-more" aria-label="Another folder">…</button></div>`;
}
/** The short form's machine line: where it starts, changed here; none until you've added a machine (the line under it
 *  says this Mac). */
const nfMachineLineHtml = () => (machinesList || []).length ? `<div class="nf-recent nf-on"><span class="nf-k">On</span>${machinePick({ id: "new-machine", value: newMachine, onPick: nfPickMachine })}</div>` : "";
function nfSummary(withFolder = true) {
  const where = `Runs in Cue on ${newMachine ? machName(newMachine) : "this Mac"}`;
  const codexModel = (codexModelsKept.get(newMachine)?.models || []).find((m) => m.value === codexPicked())?.label || codexPicked();
  const model = newAgent === "pi" ? newPiModel || "Pi's model" : newAgent === "codex" ? codexModel : newAgent !== "claude" ? "" : newModel === "default" || !newModel ? "" : `${(modelsOf(newMachine) || []).find((m) => m.value === newModel)?.label || newModel}${newModel1m && !/\[.*\]$/.test(newModel) ? " 1M" : ""}`;
  const perm = PERMS[newAgent]?.find(([v]) => v === newPerm)?.[1] || "";
  return [agentName(newAgent), withFolder && (draft("new-cwd").text.trim() || "no folder yet"), model, where, perm && `${perm}${newPerm === "skip" ? " (runs anything without asking)" : ""}`].filter(Boolean).join(" · ");
}
/** ↓ / ↑ in the drop-down: move the highlight, keeping it in view. */
function stepLive(by) {
  const n = liveShown.length + (draft("find-live").text.trim() ? searchVisible.length : 0);
  if (!n) return;
  liveSel = (liveSel + by + n) % n;
  renderMain();
  document.querySelector(".lv-row.sel, .lv-pop .sr.sel")?.scrollIntoView({ block: "nearest" });
}
/** Enter: open the highlighted session's chat (a quiet one: its tab), or what search found. */
function pickLive() {
  if (liveSel >= liveShown.length) return pickResult(searchVisible[liveSel - liveShown.length]);
  const r = liveShown[liveSel];
  if (!r) return;
  if (r.fh !== undefined) return openHere(r.fh);
  return openFound(r.sid, r.act);
}
/** An item or a loop ⌘K found on its page: it opens there. */
function openHere(fh) {
  const x = findHereRows[fh];
  liveOpen = newOpen = false;
  if (x) x.open();
  renderMain();
}
/** ⌘K, ⌘F, / and the magnifier: the one place to find a session, live or not, or anything said in one. */
function openFind() {
  sheet = lightbox = null;
  lvAct("toggle", { spot: true });
}
/** The live list opened or closed. Open the other way (⌘K's middle, or under the chip) moves it there rather than
 *  closing it; it shows the sessions, never the New form. Text left from last time is searched again, so what's
 *  found is as it is now; open, it's ready to type a name straight away. */
function lvToggle(d) {
  const spot = !!d.spot;
  liveOpen = !(liveOpen && liveSpot === spot);
  liveSpot = spot;
  liveSel = 0;
  newOpen = false;
  if (liveOpen && draft("find-live").text.trim()) return runSearch(draft("find-live").text), document.querySelector('[data-text="find-live"]')?.focus();
  renderMain();
  if (liveOpen) document.querySelector('[data-text="find-live"]')?.focus();
}
/** + New opened (from the header: in the middle, like ⌘N). On a project you made (one with no folder of its own),
 *  the new session goes in it, as Move to project would. */
function lvNew(d) {
  if (d.spot) { sheet = lightbox = null; liveSpot = true; }
  liveOpen = newOpen = true;
  nfFull = false;
  // A machine list left open when the box last closed doesn't come back open.
  if (typeof machPickOpen !== "undefined") machPickOpen = null;
  nfNewProj = projFilter && madeProject(projFilter) ? projFilter : "";
  // A project's + starts where that project's sessions run, in its folder there; any other + New on the machine you
  // picked last, never in a folder left from another machine (#2093).
  const was = newMachine;
  newMachine = d.cwd ? d.machine || "" : newMachineLast;
  draft("new-cwd").text = d.cwd ? (newMachine ? d.cwd : homeless(d.cwd)) : (newMachine === was && draft("new-cwd").text) || nfLastFolder();
  if (!agentsAvail) invoke("agents_installed").then((a) => { agentsAvail = a?.length ? a : ["claude"]; renderMain(); }, () => {});
  renderMain();
  return document.querySelector('[data-text="new-name"]')?.focus();
}
/** After + New started a session: its project (a project you made: this session alone, and the window goes to
 *  it; else a project picked on its Project line: its folder's from now on, every session there), the form
 *  emptied but for what you set, and the session open here. Cue knows it already (it picked the id); its terminal
 *  stays closed (the strip above the box) until you open it: the reply box comes first. */
function afterNewSession(r) {
  const i = nfProj.info;
  if (nfNewProj && r.session_id) {
    moveToProject(r.session_id, nfNewProj);
    setProjFilter(nfNewProj);
  } else if (i && nfProj.pick != null && nfProj.pick !== i.name) putFolder(i.key, nfProj.pick, i.own);
  nfProj = { at: "", info: null, pick: null, open: false };
  nfNewProj = "";
  toast(r.detail);
  draft("new-msg").text = draft("new-name").text = "";
  draft("new-msg").images = [];
  newOpen = liveOpen = false;
  if (r.session_id) { setActive(null, r.session_id); return; }
  renderMain();
}
/** + New's Start: a "!" line runs in the folder; else the session starts, with the MCP servers you picked for it
 *  (only once you changed a box; else its folder's, unpinned). */
async function lvStart(_d, trust = false) {
  const cwd = draft("new-cwd").text.trim().replace(/(.)\/+$/, "$1");
  if (!cwd) { nfFull = true; renderMain(); return toast("Pick a folder first"); }
  endDictation("new-msg");
  if (isBang(draft("new-msg").text)) { const line = draft("new-msg").text; draft("new-msg").text = ""; return runLine("new", line, cwd); }
  try {
    const typed = draft("new-flags").text.trim();
    const ownFlag = newAgent === "claude" ? modelFlag() : newAgent === "pi" ? piModelFlag() : newAgent === "codex" ? codexModelFlag() : "";
    const extra = ownFlag && !/(^|\s)(--model|--provider)(\s|=)/.test(typed) ? `${ownFlag} ${typed}`.trim() : typed;
    const mk = `f:${cwd}`;
    const mcp = newAgent === "claude" && !newMachine && mcpPick.has(mk) ? [...mcpPick.get(mk)] : null;
    const r = await invoke("new_session", { agent: newAgent, cwd, message: draft("new-msg").text, name: draft("new-name").text, perm: newPerm, extra, machine: newMachine, mcp, images: draft("new-msg").images, trust });
    mcpPick.delete(mk);
    rememberFolder(newMachine, cwd);
    afterNewSession(r);
  } catch (e) {
    // Hosted Claude Code in a folder it hasn't been trusted in: Cue asks, as its terminal would (hub/starting.rs).
    if (String(e).startsWith(UNTRUSTED)) { trustAsk = { dir: String(e).slice(UNTRUSTED.length), machine: newMachine }; return renderMain(); }
    toast(`Couldn't start it: ${e}`);
  }
}
/** Hosted Claude Code never asks "Do you trust the files in this folder?" (it has no terminal), so Cue does, before
 *  its first session in a folder: Trust and start, or not. */
const UNTRUSTED = "untrusted folder: ";
let trustAsk = null;   // { dir, machine }
function trustDialog() {
  const t = trustAsk, where = t.machine ? ` on ${esc(machName(t.machine))}` : "";
  return `<div class="move-scrim"><div class="move-dialog end-dialog" role="alertdialog" aria-labelledby="trust-title">
    <div class="move-title" id="trust-title">Trust this folder?</div>
    <div class="end-text"><span class="mono">${esc(homeless(t.dir))}</span>${where}. Claude Code will read, edit and run files in it, and a folder's own settings can run commands. In a terminal it asks this first; in Cue there's no terminal to ask in, so Cue asks, once per folder.</div>
    <div class="row-btns"><span class="grow"></span><button class="btn" data-act="trust-cancel">Cancel <kbd>Esc</kbd></button><button class="btn primary" data-act="trust-start">Trust and start</button></div>
  </div></div>`;
}
function trustAnswer(yes) {
  trustAsk = null;
  renderMain();
  if (yes) lvStart(null, true);
}
/** The live list's and + New's buttons (data-lv), by name, each with the button's data. */
const LV_ACTS = {
  toggle: lvToggle,
  all: () => { liveOpen = newOpen = false; view = "sessions"; renderMain(); },
  new: lvNew,
  agent: (d) => { newAgent = d.agent; remember("newAgent", newAgent); newPerm = savedPerm(newAgent); renderMain(); },
  perm: (d) => { newPerm = d.perm; remember(`newPerm.${newAgent}`, newPerm); renderMain(); },
  "model-1m": () => { newModel1m = !newModel1m; remember("newModel1m", String(newModel1m)); renderMain(); },
  "models-reload": () => { readModels(true); renderMain(); },
  "pi-models-reload": () => { readPiModels(true); renderMain(); },
  "codex-models-reload": () => { readCodexModels(true); renderMain(); },
  folders: () => { const was = nfFolderOpen && !nfFolderQ; closeFolders(); nfFolderOpen = !was; renderMain(); document.querySelector('[data-text="new-cwd"]')?.focus(); },
  folder: (d) => pickFolder(d.cwd),
  "proj-open": () => { nfProj.open = !nfProj.open; renderMain(); },
  // A project you made in the projects list: this session alone goes in it (a repository's: the whole folder).
  "proj-pick": (d) => { if (madeList().includes(d.project)) nfNewProj = d.project; else nfProj.pick = d.project; nfProj.open = false; renderMain(); },
  "proj-new-off": () => { nfNewProj = ""; renderMain(); },
  cancel: () => { endDictation("new-msg"); liveOpen = newOpen = false; nfNewProj = ""; closeFolders(); renderMain(); },
  start: lvStart,
  "folder-quick": (d) => { draft("new-cwd").text = d.cwd; renderMain(); document.querySelector('[data-text="new-name"]')?.focus(); },
  "folder-more": () => { nfFull = true; closeFolders(); nfFolderOpen = true; renderMain(); document.querySelector('[data-text="new-cwd"]')?.focus(); },
  "nf-more": () => { nfFull = true; renderMain(); document.querySelector('[data-text="new-name"]')?.focus(); },
};
async function lvAct(act, d) {
  if (Object.hasOwn(LV_ACTS, act)) return LV_ACTS[act](d);
}
/** One entry per live session: the ones Cue knows, then the quiet ones (Claude's registry, Pi that only connected). */
function liveRows() {
  const rows = state.sessions.map((s) => {
    const it = state.items.find((i) => i.session_id === s.session_id && i.status === "pending");
    // Its turn over while its crew or its own agents work (#1867): working, as the Desk lists it, saying so.
    const crewWords = it || s.state === "waiting" ? "" : sessCrewWords(s), crew = !!crewWords;
    const st = it && it.kind !== "waiting" ? "asks" : it || s.state === "waiting" ? "yours" : s.state === "working" || crew ? "working" : s.state;
    const what = s.compacting_ms && st !== "asks" ? "Compacting…" : st === "asks" ? plain(summary(it)) : crewWords || (st === "working" ? (s.doing || (chatPromptOf(s) ? `› ${chatPromptOf(s)}` : "")) : plain(firstLine(lastSaid(s))));
    return { sid: s.session_id, harness: s.harness, name: nameOf(s.session_id, s.project), project: s.project || projOf(s.cwd), cwd: s.cwd || "", machine: s.machine || "", st, since: it?.created_ms ?? s.since_ms, what, run: st === "working" && !!(s.doing || crewWords), it, quiet: false, cold: st !== "asks" && !crew && sessCold(s) };
  });
  for (const q of state.live || []) {
    rows.push({ sid: q.session_id, harness: q.harness, name: q.name || baseName(q.cwd) || "session", project: q.project || projOf(q.cwd), cwd: q.cwd || "", machine: q.machine || "", st: q.status === "busy" ? "working" : "idle", since: q.since_ms, what: "", run: false, quiet: true });
  }
  markSeen(rows);
  return rows;
}
// A session that started a moment ago gets a "new" pill, so it's easy to find among the rest. Cue gets
// no start time, so it's when this window first saw it (kept across restarts); the ones already running
// the first time Cue looks don't count.
const NEW_FOR_MS = 2 * 60000;
let firstSeen = null;   // sid -> ms first seen (0: was there before Cue looked)
function markSeen(rows) {
  if (!state.live) return;   // the first snapshot isn't in yet
  if (!firstSeen) {
    let kept = null;
    try { kept = JSON.parse(localStorage.getItem("cue.firstSeen") || "null"); } catch {}
    firstSeen = new Map(Object.entries(kept || {}));
    if (!kept) for (const r of rows) firstSeen.set(r.sid, 0);
  }
  const t = now(), live = new Set(rows.map((r) => r.sid));
  let changed = false;
  for (const r of rows) if (!firstSeen.has(r.sid)) { firstSeen.set(r.sid, t); changed = true; setTimeout(renderMain, NEW_FOR_MS + 500); }
  for (const sid of firstSeen.keys()) if (!live.has(sid)) { firstSeen.delete(sid); changed = true; }
  if (changed) try { localStorage.setItem("cue.firstSeen", JSON.stringify(Object.fromEntries(firstSeen))); } catch {}
}
const isNewSession = (sid) => { const at = firstSeen?.get(sid); return !!at && now() - at < NEW_FOR_MS; };
const newPill = (sid) => isNewSession(sid) ? `<span class="new-pill">new</span>` : "";
const SV_ORDER = { asks: 0, yours: 1, working: 2, limited: 3, agent: 4, stopped: 5, idle: 6 };
const svRank = (r) => SV_ORDER[r.st] ?? 6;
/** Red tile: something there is blocked on you. ("Your turn" isn't blocked.) */
const svHot = (r) => r.st === "asks";
/** A chip's state, in words when it matters (asks you, your turn…), else as a dot. */
function svChipState(r) {
  if (r.st === "asks") return `<span class="sx-st hot">asks you</span>`;
  if (r.st === "yours") return `<span class="sx-st">your turn</span>`;
  if (r.quiet && r.st !== "working") return `<span class="sx-st">quiet</span>`;
  if (r.st === "limited") return `<span class="sx-st">out of usage</span>`;
  return `<i class="sx-dot ${r.st === "working" ? "busy" : "idle"}" title="${r.st === "working" ? "working" : "idle"}"></i>`;
}
/** What a session is about, without a model: your latest request to it (Claude's, else what Cue saw you send). */
function svAbout(r) {
  const a = state.about?.[r.sid];
  const now = a?.prompt || sessionOf(r.sid)?.prompt || "";
  return { label: "About", about: "", now, outcome: "" };
}
/** Close: not while it's working or asking you (you'd lose the turn / the question), not a session Cue can't
 *  reach. Two clicks: Close, Close?. */
let svCloseArm = null, svCloseTimer = null;
/** Close: first click arms it ("Close?", red), a second within 4 s closes. In Sessions and the chat's header. */
function closeBtn(sid) {
  // It ends the session and closes its tab; its conversation is kept (claude --resume brings it back).
  return svCloseArm === sid
    ? `<button class="btn deny sx-close on" data-sv="close" data-sid="${esc(sid)}">Close?</button>`
    : `<button class="btn sx-close" data-sv="close" data-sid="${esc(sid)}">Close</button>`;
}
function svClosable(r) {
  return r.st !== "working" && r.st !== "asks";
}
/** What you can do with a session, right on it: answer or reply when it needs you, open it in Active, or go to
 *  its terminal. A quiet Claude session opens too (Cue takes it in); other quiet ones only have the tab. */
function svActs(r) {
  const acts = [];
  // No Reply: the tile opens it. Answer stays, for what's blocked on you.
  if (r.it && r.st === "asks") acts.push(`<button class="btn primary" data-sv="open" data-sid="${esc(r.sid)}">Answer</button>`);
  if (!r.it && (!r.quiet || r.harness === "claude")) acts.push(`<button class="btn" data-sv="${svOpenAct(r)}" data-sid="${esc(r.sid)}">Open</button>`);
  if (svClosable(r)) acts.push(closeBtn(r.sid));
  return acts.join("");
}
/** What opening a tile does: a quiet session taken in, or its chat. */
const svOpenAct = (r) => r.quiet ? "quiet" : "open";
/** One session, everything visible: name and state, what it's about, what it's on now, and its buttons. */
function svItem(r) {
  const ab = svAbout(r);
  // No name of its own: it's called after its folder, which the tile already says (two such look like
  // duplicates). Call it by what it's about instead.
  const unnamed = r.name === baseName(r.cwd) && (ab.about || ab.now);
  const name = unnamed ? ab.about || ab.now : r.name;
  const lines = [];
  if (!unnamed && ab.about) lines.push(`<div class="sx-l about">${esc(ab.about)}</div>`);
  if (r.st === "working" && r.run) lines.push(`<div class="sx-l run">${esc(r.what)}</div>`);
  else if (r.st === "asks" && r.what) lines.push(`<div class="sx-l ask">${esc(r.what)}</div>`);
  else if (ab.now && !(unnamed && name === ab.now)) lines.push(`<div class="sx-l now">› ${esc(ab.now)}</div>`);
  const hot = r.st === "asks";
  // The whole tile opens it: its chat in Active (a quiet Claude session too: Cue takes it in), else what it's doing.
  const go = ` role="button" data-sv="${svOpenAct(r)}" data-sid="${esc(r.sid)}"`;
  const viewing = r.sid === (quietOpen || active?.sid) ? "on" : "";
  return `<div class="sx-item ${viewing} ${hot ? "hot" : ""} ${r.quiet ? "quiet" : ""}"${go}>
    <div class="sx-iline">${badge(r.harness)}<span class="sx-name">${esc(name)}</span>${itemNoHtml(r.sid)}${r.where ? `<span class="sx-branch">${esc(r.where)}</span>` : ""}${newPill(r.sid)}${viewing ? VIEWING : ""}${svChipState(r)}${agentPill(r.sid)}${r.cold && svColdSize(r.sid) ? `<span class="sx-age">${esc(svColdSize(r.sid))}</span>` : ""}${r.since && !r.quiet ? `<span class="sx-age">${ago(r.since)}</span>` : ""}<span class="sx-acts">${svActs(r)}</span></div>
    ${lines.join("")}</div>`;
}
const svItems = (rs) => rs.sort((a, b) => svRank(a) - svRank(b) || b.since - a.since).map((r) => svItem(r)).join("");
/** Sessions-tab sections you folded (a machine, "parked", "closed"), kept across restarts; and the
 *  Parked / Closed lists you asked to see whole (else they show what fits on screen). */
const svFolded = (() => { try { return new Set(JSON.parse(localStorage.getItem("cue.svFolded") || "[]")); } catch { return new Set(); } })();
const svShowAll = new Set();
function svFold(key) {
  svFolded.has(key) ? svFolded.delete(key) : svFolded.add(key);
  try { localStorage.setItem("cue.svFolded", JSON.stringify([...svFolded])); } catch {}
  renderMain();
}
/** Parked and Closed show the rows that fit on screen below what's above them (at least one row of
 *  them), then "Show N more"; the live tiles always show whole. Runs after each render and on resize. */
function fitSvRest() {
  const sc = document.querySelector(".sv-scroll");
  if (!sc) return;
  const bottom = sc.getBoundingClientRect().bottom;
  for (const list of sc.querySelectorAll(".sx-rest[data-fit]")) {
    const rows = [...list.children], key = list.dataset.fit;
    rows.forEach((r) => r.classList.remove("sx-cut"));
    list.parentElement.querySelector(":scope > .sx-more")?.remove();
    if (svShowAll.has(key)) continue;
    const cols = getComputedStyle(list).gridTemplateColumns.split(" ").length || 1;
    const fits = rows.filter((r) => r.getBoundingClientRect().bottom <= bottom - 34).length;
    const keep = Math.max(cols, fits - (fits % cols || 0) || cols);
    if (keep >= rows.length) continue;
    rows.slice(keep).forEach((r) => r.classList.add("sx-cut"));
    const more = document.createElement("button");
    more.className = "sx-more";
    more.dataset.svAll = key;
    more.textContent = `Show ${rows.length - keep} more`;
    list.after(more);
  }
}
window.addEventListener("resize", () => { if (view === "sessions") fitSvRest(); });
/** "Show N more": the rest of the list shows, and the tab scrolls up once, smoothly, to bring them into
 *  view (as many as fit, the first one just under its pinned heading, never past the list's end). */
function showAllSvRest(btn) {
  const list = btn.previousElementSibling, first = list?.querySelector(".sx-cut");
  svShowAll.add(btn.dataset.svAll);
  fitSvRest();
  const sc = document.querySelector(".sv-scroll");
  if (!sc || !first) return;
  const box = sc.getBoundingClientRect(), head = list.parentElement.querySelector(".sx-sec-h")?.offsetHeight || 0;
  const toFirst = first.getBoundingClientRect().top - box.top - head - 8;
  const toEnd = list.getBoundingClientRect().bottom - box.bottom + 16;
  const by = Math.min(toFirst, toEnd);
  if (by > 0) sc.scrollBy({ top: by, behavior: "smooth" });
}
/** The Sessions view's search: every word of `q` somewhere in a row's name, folder, branch, what it's doing,
 *  or its agent. */
function svMatcher(q) {
  const hay = (r) => { const ab = svAbout(r); return [r.name, r.cwd, homeless(r.cwd), state.branches?.[r.cwd], r.what, ab.about, ab.now, r.harness, itemNoWords(r.sid, r.rec)].join(" ").toLowerCase(); };
  return (r) => !q || q.split(/\s+/).every((w) => hay(r).includes(w));
}
/** Live sessions in tiles by project (a repository and its worktrees). Each machine its own tiles: the same
 *  project on two machines is two tiles. */
function svTiles(all) {
  const tiles = new Map();
  const tile = (r) => { const p = r.project || projOf(r.cwd), k = `${r.machine || ""}\n${p}`; return tiles.get(k) || tiles.set(k, { project: p, cwd: r.cwd, machine: r.machine || "", solo: [] }).get(k); };
  for (const r of all) tile(r).solo.push(r);
  return [...tiles.values()];
}
/** A project's tile, ranked by its most urgent session, then its newest; null when a search leaves nothing in it.
 *  One folder: its branch on the tile. Several (worktrees): each session says its own, and + starts in the main
 *  checkout. */
function svTileCard(t, q, match) {
  const members = t.solo;
  const folders = new Set(members.filter((r) => r.cwd).map((r) => r.cwd)), many = folders.size > 1;
  const cwd = many ? projRoot(t.cwd) : [...folders][0] || t.cwd, br = many ? "" : state.branches?.[cwd];
  for (const r of members) r.where = many && r.cwd ? state.branches?.[r.cwd] || baseName(r.cwd) : "";
  const solo = t.solo.filter(match);
  if (!solo.length) return null;
  const rank = Math.min(...members.map(svRank)), latest = Math.max(0, ...members.map((r) => r.since || 0));
  const html = `<div class="sx-tile ${members.some(svHot) ? "hot" : ""}">
      <div class="sx-thead"><span class="sx-tname">${esc(t.project ? projLabel(t.project) : "(no folder)")}</span>${br ? `<span class="sx-branch">${esc(br)}</span>` : ""}<span class="sx-tcount">${members.length} session${members.length === 1 ? "" : "s"}</span><button class="sx-plus" data-lv="new" data-cwd="${esc(cwd)}" data-machine="${esc(t.machine)}" title="New session in ${esc(homeless(cwd))}">+</button></div>
      <div class="sx-solo">${svItems(solo)}</div></div>`;
  return { machine: t.machine, rank, latest, html };
}
/** A section under its heading, which folds it (kept); a search shows everything. */
function svSection(q, key, label, n, body, cls = "") {
  const open = !!q || !svFolded.has(key);
  return `<div class="sx-sec ${cls} ${open ? "" : "shut"}"><div class="sx-sec-h"><button class="sx-sec-fold" data-sv-fold="${esc(key)}" aria-expanded="${open}"><span class="sx-arrow">${open ? "▾" : "▸"}</span>${label}</button><span>${n}</span></div>${open ? body : ""}</div>`;
}
/** The live sections: This Mac, then each other machine, its tiles and what they add up to. */
function svLiveSections(all, cards, q, match) {
  const machines = [...new Set(["", ...cards.map((c) => c.machine), ...all.filter((r) => r.cold).map((r) => r.machine)])].sort((a, b) => (a !== "") - (b !== "") || machName(a).localeCompare(machName(b)));
  return machines.map((m) => {
    const mine = cards.filter((c) => c.machine === m), rs = all.filter((r) => r.machine === m);
    const coldRs = rs.filter((r) => r.cold);
    if (!mine.length && !coldRs.length && m) return "";
    const asks = rs.filter((r) => r.st === "asks").length, yours = rs.filter((r) => r.st === "yours").length;
    const n = [`${rs.length} live`, asks && `${asks} asks you`, yours && `${yours} your turn`].filter(Boolean).join(" · ");
    return svSection(q, `m:${m}`, m ? esc(machName(m)) : "This Mac", n, (mine.length ? `<div class="sx-tiles">${mine.map((c) => c.html).join("")}</div>` : `<div class="quiet-line">${q ? `Nothing here matches “${esc(q)}”.` : coldRs.length ? "Only cold sessions here." : "No live sessions on this Mac."}</div>`) + svColdSection(q, m, coldRs.filter(match)));
  }).join("");
}
/** A machine's cold sessions (#1604): still open and the Desk's to wake, so under the live tiles, folded shut till you
 *  open it (kept), its count on its heading, each row with its size. Cue closes one after days of this. */
function svColdSection(q, m, rs) {
  if (!rs.length) return "";
  const key = `cold-open:${m}`, open = !!q || svFolded.has(key);
  const rowsHtml = svItems(rs), bodyHtml = open ? `<div class="sx-cold">${rowsHtml}</div>` : "";
  return `<div class="sx-sec sx-cold-sec ${open ? "" : "shut"}"><div class="sx-sec-h"><button class="sx-sec-fold" data-sv-fold="${esc(key)}" aria-expanded="${open ? "true" : "false"}"><span class="sx-arrow">${open ? "▾" : "▸"}</span>Cold</button><span>${rs.length}</span></div>${bodyHtml}</div>`;
}
/** The first-run question (#1604): Cue closes nothing by itself till you answer it once. How many cold sessions would
 *  close now (state.close_due, hub/close_cold.rs), and Close them / Keep them open; Settings → Agents changes it later.
 *  "" once answered, or with none to close. At the top of the Desk column and of Sessions, so no group moves onto it,
 *  and Close takes two clicks (armClose: "Close N?" for 4 s): one click that landed there unseen closed hundreds. */
function closeAskHtml() {
  const n = state.close_due || 0;
  if (!n || state.settings?.hosted?.close_cold != null) return "";
  return `<div class="close-ask" role="group" aria-label="Close old sessions"><div class="close-ask-t"><b>${esc(n)} cold session${n === 1 ? "" : "s"} nobody needs</b><span>Idle 3 days or more (1 day when 200k or bigger), with no open item, not starred, not a Desk's lead. Close ${n === 1 ? "it" : "them"} now, and others like ${n === 1 ? "it" : "them"} from now on? Chats stay under Closed; Resume brings one back.</span></div><div class="close-ask-b">${svCloseArm === "close-ask" ? `<button class="btn deny on" data-close-ask>Yes, close ${esc(n)}</button>` : `<button class="btn primary" data-close-ask>Close ${esc(n)}</button>`}<button class="btn" data-set="hosted.close_cold" data-val="false">Keep them open</button></div></div>`;
}
/** A cold row's size, as the Desk weighs waking it ("142k"); "" till its numbers are in (asked for here). */
function svColdSize(sid) {
  deskInsAsk(sid);
  const c = deskSessNums(sid);
  return c?.tokens ? insTok(c.tokens) : "";
}
/** Parked and Closed: one slim line each, newest first, a machine tag on the ones from elsewhere; Closed folds.
 *  What ended since is read again once a minute. */
function svRestSections(all, q, match) {
  const liveSids = new Set(all.map((r) => r.sid));
  const rest = [...(state.parked || []).map((p) => ({ ...p, kind: "parked", at: p.parked_ms })),
    ...closedAll().filter((c) => !(state.parked || []).some((p) => p.session_id === c.session_id)).map((c) => ({ ...c, kind: "closed", at: c.ended_ms }))]
    .filter((p) => !liveSids.has(p.session_id) && inProj(p.project) && match({ name: p.name || p.project, cwd: p.cwd, harness: p.harness, sid: p.session_id, rec: p }));
  if (!closedLoading && (!closedList || now() - closedAt > 60000)) queueMicrotask(loadClosed);
  const newest = (a, b) => b.at - a.at;
  const ps = rest.filter((p) => p.kind === "parked").sort(newest), cs = rest.filter((p) => p.kind === "closed").sort(newest), on = (sid) => sid === active?.sid;
  const restList = (key, rows) => `<div class="sx-rest" ${q ? "" : `data-fit="${key}"`}>${rows.map((r) => parkedRow(r, on(r.session_id))).join("")}</div>`;
  return (ps.length ? svSection(q, "parked", "Parked", ps.length, restList("parked", ps), "sx-rest-sec") : "")
    + (cs.length ? svSection(q, "closed", "Closed", `${q ? cs.length : closedCount(([, p]) => inProj(p), cs.length)} · last 30 days`, restList("closed", cs), "sx-rest-sec") : "");
}
function sessionsView() {
  const all = liveRows().filter((r) => inProj(r.project));
  const q = draft("find-sessions").text.trim().toLowerCase();
  const match = svMatcher(q);
  const cards = svTiles(all.filter((r) => !r.cold)).map((t) => svTileCard(t, q, match)).filter(Boolean).sort((a, b) => a.rank - b.rank || b.latest - a.latest);
  const liveSecs = svLiveSections(all, cards, q, match);
  const restSecs = svRestSections(all, q, match);
  const n = (st) => all.filter((r) => r.st === st).length, quiet = all.filter((r) => r.quiet).length;
  const counts = [`<b>${all.length} live</b>`, n("asks") && `${n("asks")} asks you`, n("yours") && `${n("yours")} your turn`, n("working") && `${n("working")} working`, quiet && `${quiet} quiet`].filter(Boolean).join(" · ");
  return `<div class="sv">
    <div class="sv-bar"><label class="sv-search">${SEARCH_ICON}<input data-text="find-sessions" placeholder="Find a session: name, folder, branch, what it's doing" spellcheck="false" autocomplete="off" value="${esc(draft("find-sessions").text)}"/></label>
      <button class="btn primary sv-new" data-lv="new">+ New session</button><span class="sv-count">${counts}</span></div>
    <div class="sv-scroll">${closeAskHtml()}${liveSecs}${restSecs}</div></div>`;
}
/** Two clicks for Close: the first arms it (for 4 s), the second goes. True on the second. */
function armClose(key) {
  clearTimeout(svCloseTimer);
  if (svCloseArm !== key) {
    svCloseArm = key;
    svCloseTimer = setTimeout(() => { svCloseArm = null; renderMain(); }, 4000);
    renderMain();
    return false;
  }
  svCloseArm = null;
  renderMain();
  return true;
}
async function svAct(act, sid) {
  if (act === "close") {
    if (!armClose(sid)) return;
    // Its record, name and all, comes with Cue's next update (state.ended) the moment its row goes.
    try { toast(await invoke("close_session", { sessionId: sid })); }
    catch (e) { toast(`Couldn't close it: ${e}`); }
    return;
  }
  if (act === "open") { const it = state.items.find((i) => i.session_id === sid && i.status === "pending"); return openSession(sid, it?.id || null); }
  if (act === "quiet") {
    // A Claude session Cue hasn't heard from (resumed after a restart, say): Cue takes it in, so it opens
    // like any other, with its chat and a box to type in. If it can't, what it can show read-only.
    if ((state.live || []).find((x) => x.session_id === sid)?.harness === "claude") {
      try { await invoke("adopt_session", { sessionId: sid }); setState(await fetchState()); return setActive(null, sid); }
      catch (e) { toast(`Couldn't open it here: ${e}`); }
    }
    setActive(null, null); quietOpen = sid; followProject(sid); loadSteps(sid); return renderMain();
  }
  if (act === "tab") {
    renderMain();
    try { toast(`Jumped to ${await invoke("focus_live", { sessionId: sid })}`); }
    catch (e) { toast(`Couldn't jump: ${e}`); }
  }
}
