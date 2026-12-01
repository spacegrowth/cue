// Desk home (All projects on the Desk): every Desk as a row of one table, the "B" pick. A row: the Desk's name and
// what it's about, its project and people, its open tasks, bugs and features (working and to check under each), and
// who's on it; a click opens that Desk. + New → New Desk (and the table's foot) asks a project and a name, then Cue
// starts a lead there and opens the Desk. The sheet is drawn on its own element over the window, apart from
// renderMain, so a redraw under it keeps what you typed.

/** What a Delete Desk here took away: the Desk and the sessions it closed, gone from the window as the delete comes
 *  back (the hub has dropped them by then), not when Cue's next update does. An update sent before the delete can't
 *  bring them back; each is let go once an update comes without it. */
const deskGoneNow = { desks: new Set(), sessions: new Set() };
function deskGoneApply(s) {
  const ds = s.desk?.projects || [], ss = s.sessions || [];
  for (const id of deskGoneNow.desks) if (!ds.some((d) => d.project === id)) deskGoneNow.desks.delete(id);
  for (const sid of deskGoneNow.sessions) if (!ss.some((x) => x.session_id === sid)) deskGoneNow.sessions.delete(sid);
  if (deskGoneNow.desks.size && s.desk) s.desk.projects = ds.filter((d) => !deskGoneNow.desks.has(d.project));
  if (deskGoneNow.sessions.size) s.sessions = ss.filter((x) => !deskGoneNow.sessions.has(x.session_id));
}

/** A Desk's sessions (its lead among them) and their crew still in play. */
function deskPeople(d) {
  const ss = (state.sessions || []).filter((s) => s.project === deskWorkspace(d) && deskHasSession(d, s.session_id));
  const crew = ss.reduce((n, s) => n + (sessionOf(s.session_id)?.team || []).filter((t) => deskMateLive(s.session_id, t)).length, 0);
  return { sessions: ss, crew };
}
/** One line on what a Desk is about: the item at work (else the newest open one, else the latest done). */
function deskAbout(d) {
  const open = d.items.filter((i) => i.state !== "done"), by = (a, b) => deskMs(b.updated) - deskMs(a.updated);
  const at = open.filter(deskMoving).sort(by)[0], next = [...open].sort(by)[0];
  const last = d.items.filter((i) => i.state === "done").sort((a, b) => deskMs(b.done_at || b.updated) - deskMs(a.done_at || a.updated))[0];
  const it = at || next || last;
  if (!it) return "Nothing on it yet.";
  return `${it === at ? "On" : it === next ? "Next" : "Last done"}: ${deskKindIcon(it)}${esc(deskNum(it))} ${esc(it.title)}`;
}
/** A kind's cell: "3 open", and under it how many are working, finishing and waiting on your check (or "none moving"). */
function deskKindCell(d, kind) {
  const open = deskItemsWithRequests(d).filter((i) => i.kind === kind && i.state !== "done");
  const icon = deskKindIcon(kind);
  if (!open.length) return `<span class="dh-cell z"><span class="dh-big">${icon}–</span></span>`;
  // Finishing (committed, being built and installed) is moving too, said apart from working.
  const working = open.filter((i) => i.state === "working" && !i.stopped).length, fin = open.filter(deskFinishing).length;
  const need = open.filter(deskWaits).length, review = open.filter((i) => deskReadyToReview(i) && !deskWaits(i)).length;
  const resume = open.filter((i) => i.state === "needs_resume").length, paused = open.filter((i) => i.state === "paused").length, held = open.filter((i) => i.state === "held").length;
  // Each piece whole on its line; the line wraps between them, so it stays in its column (#440).
  const sub = [working ? `${working} working` : "", resume ? `${resume} to resume` : "", paused ? `${paused} paused` : "", held ? `${held} parked` : "", fin ? `${fin} finishing` : "", need ? `<span class="dh-ck">${need} need you</span>` : "", review ? `${review} to review` : ""].filter(Boolean).map((x) => `<span class="dh-pc">${x}</span>`).join(" · ") || "none moving";
  return `<span class="dh-cell"><span class="dh-big">${icon}${open.length} open</span><span class="dh-sm dh-sub">${sub}</span></span>`;
}
/** Who's on a Desk: its lead, then the sessions and crew at work. */
function deskOnIt(d, ss) {
  const leadSid = deskLead(d)?.sid, lead = deskLeadName(d);
  const busy = ss.filter((s) => s.session_id !== leadSid && deskSessState(s)[1] === "working").map((s) => deskHolderName(s.session_id));
  for (const s of ss) for (const t of sessionOf(s.session_id)?.team || []) if (deskMateBusy(t)) busy.push(t.name);
  return `${lead ? `<b>${esc(lead)}</b>` : `<span class="dh-none">no lead yet</span>`}${busy.length ? ` · ${esc(busy.join(", "))}` : ""}`;
}
/** Live sessions explicitly on this Desk, with shared and busy ones kept open. */
function deskDeleteSessions(d) {
  const belongs = (desk, sid) => desk.lead?.sid === sid || (desk.members || []).includes(sid) || (desk.items || []).some((i) => i.state !== "done" && i.state !== "dropped" && (i.holder?.sid === sid || i.holder?.lead_sid === sid));
  return (state.sessions || []).filter((s) => belongs(d, s.session_id)).map((s) => {
    const sid = s.session_id;
    const shared = (state.desk?.projects || []).some((other) => other.project !== d.project && belongs(other, sid));
    const busy = ["working", "deciding", "agent"].includes(s.state) || (state.items || []).some((i) => i.session_id === sid && i.status === "pending" && i.kind !== "waiting");
    return { sid, name: deskHolderName(sid), shared, busy };
  });
}
function deskDeleteConfirmation(d) {
  if (deskDeleteAsk !== d.project) return "";
  const closeRows = deskDeleteSessions(d);
  const closeHtml = closeRows.map((s) => `<label class="dh-close-row"><input type="checkbox" data-desk-close-session="${esc(s.sid)}" ${deskCloseSelected.has(s.sid) && !s.shared && !s.busy ? "checked" : ""} ${s.shared || s.busy || deskDeleting ? "disabled" : ""}><span>${esc(s.name)}</span>${s.shared ? `<span class="dim">Shared with another Desk · stays open</span>` : s.busy ? `<span class="dim">Working or needs you · stays open</span>` : ""}</label>`).join("");
  return `<div class="set-confirm dh-confirm"><div class="end-text">Delete ${esc(deskName(d))} and its items and decisions permanently? Conversations and files stay.</div>${closeHtml ? `<div class="dh-close-title">Close these sessions <span class="dim">· uncheck any to keep open</span></div><div class="dh-close-list">${closeHtml}</div>` : ""}<div class="row-btns"><span class="grow"></span><button class="btn small" data-desk-delete-cancel ${deskDeleting ? "disabled" : ""}>Cancel</button><button class="btn small deny" data-desk-delete-confirm ${deskDeleting ? "disabled" : ""}>${deskDeleting ? "Deleting…" : "Delete Desk"}</button></div></div>`;
}
function deskHomeRow(d) {
  const { sessions, crew } = deskPeople(d), n = sessions.length;
  const people = `${n} session${n === 1 ? "" : "s"} · ${crew ? `${crew} crew` : "no crew"}`;
  return `<div class="dh-tr dk-desk" role="button" tabindex="0" data-desk-project="${esc(d.project)}">
    <span class="dh-cell"><b class="dh-nm">${esc(deskName(d))}${d.closed ? ` <span class="dk-pz-tag dk-closed-tag">Closed</span>` : ""}</b><span class="dh-sm dh-ab">${deskAbout(d)}</span></span>
    <span class="dh-cell"><span class="dh-pj">${esc(projLabel(deskWorkspace(d)))}</span><span class="dh-sm">${people}</span></span>
    ${["task", "bug", "feature"].map((k) => deskKindCell(d, k)).join("")}<span class="dh-on">${deskOnIt(d, sessions)}</span><span class="dh-go"><button class="btn small" data-desk-delete="${esc(d.project)}" aria-label="Delete ${esc(deskName(d))}">Delete…</button></span></div>${deskDeleteConfirmation(d)}`;
}
/** Every Desk, those with the most waiting on you first. */
const deskSorted = () => (state.desk?.projects || []).map((x) => {
  const d = deskOf(x.project);
  return { d, need: deskWaitingItems(d).length };
}).sort((a, b) => !!a.d.closed - !!b.d.closed || b.need - a.need || deskName(a.d).localeCompare(deskName(b.d))).map(({ d }) => d);
/** The Desks still open (#1144): what the top bar, the Desks menu and the Desk tab offer; a closed one is in All Desks only. */
const deskOpenSorted = () => deskSorted().filter((d) => !d.closed);
/** Whether All Desks' "Closed · N" is open (#1144): folded to begin with. */
let deskClosedShown = false;
function deskAll() {
  const all = deskSorted(), ds = all.filter((d) => !d.closed);
  // Closed Desks (#1144) after the open ones, folded under "Closed · N", the newest closed first.
  const closed = all.filter((d) => d.closed).sort((a, b) => (b.closed_at || 0) - (a.closed_at || 0));
  const head = `<div class="dh-tr dh-hd" aria-hidden="true"><span>Desk</span><span>Project · people</span><span>Tasks</span><span>Bugs</span><span>Features</span><span>On it</span><span></span></div>`;
  const fold = closed.length ? `<button class="dh-closed" data-desk-closed-fold aria-expanded="${deskClosedShown}">${DESK_C_ARROW(deskClosedShown)}Closed <span class="dh-n">· ${closed.length}</span></button>${deskClosedShown ? closed.map(deskHomeRow).join("") : ""}` : "";
  return `<div class="board dk-board all"><div class="dk-desks" data-scroll-key="desks"><div class="dk-hh">Desks <span class="dh-n">· ${ds.length}</span></div>
    <div class="dh-tbl">${ds.length || closed.length ? head + ds.map(deskHomeRow).join("") : `<div class="dh-empty">No Desks yet.</div>`}<button class="dh-add" data-desk-new-desk>+ New Desk</button>${fold}</div></div></div>`;
}

// ---------- The Desk tab: a Desk, not this list ----------

/** The Desk last open (kept across launches): the Desk tab goes back to it; Desk home is behind ‹ Desks. */
let deskLast = (() => { try { return localStorage.getItem("cue.deskLast") || ""; } catch { return ""; } })();
function deskLastSet(p) {
  // Most recently used first in the Desks menu (#1144).
  if (deskRecent[0] !== p && (state.desk?.projects || []).some((d) => d.project === p)) deskRecentPut(p);
  if (p === deskLast || !(state.desk?.projects || []).some((d) => d.project === p)) return;
  deskLast = p;
  try { localStorage.setItem("cue.deskLast", p); } catch {}
}
/** The Desk tab with All projects picked: the Desk last open, else the first on Desk home; none yet, Desk home. */
function deskTabOpen() {
  if (deskSelection()) return;
  const ds = deskOpenSorted(), p = ds.some((d) => d.project === deskLast) ? deskLast : ds[0]?.project;
  if (!p) return;
  deskSelect(p); deskOpen = null; deskTab = "lead"; deskChatEnd = true;
}

// ---------- + New: New session or New Desk ----------

let newMenuOpen = false;
/** + New in the header: a menu of New session (⌘N goes straight there), New Desk and New loop (Loops' ask, ui/loops/list.js). */
const newChip = () => `<span class="nw-wrap"><button class="hchip new-chip ${newMenuOpen ? "on" : ""}" data-new-menu aria-haspopup="menu" aria-expanded="${newMenuOpen}">+ New ▾</button>${newMenuOpen
  ? `<div class="nw-pop" role="menu"><button role="menuitem" data-lv="new" data-spot="1">New session<kbd>⌘N</kbd></button><button role="menuitem" data-desk-new-desk>New Desk</button><button role="menuitem" data-lp-ask-open>New loop</button></div>` : ""}</span>`;

// ---------- New Desk: a project and a name ----------

let ndEl = null, ndBusy = false, ndBack = null, ndAgent = "claude";
/** The model the Desk's lead and its new sessions start on (#1192): "default" is the agent's own pick, as Desk
 *  settings' "New sessions start on" names it. */
let ndModel = "default";
/** The machine the new Desk's folder is on (#1020): "" for This Mac. A Desk made there lands there. */
let ndMachine = "";
/** Option F of #943: four steps, then Ready. Step 1 is the folder, its name, the agent and the look at the folder;
 *  steps 2 to 4 are Desk settings' Tests and checks, When it's done and Crew (lands.js draws their rows from `ndF`,
 *  filled from what the look found); 5 is Ready, what the Desk will do, each line going back to its step. */
let ndStep = 1, ndF = null;
const ND_STEPS = ["Folder and name", "Tests and checks", "When it's done", "Crew"];
/** The usual settings, as a Desk in a git repository starts with (desk/lands.rs) when the look found nothing. */
const ND_USUAL = { where: "copy", how: "squash", check: "none", after: "nothing", push: "ask", tests: "all", waits: "landed", at_once: 3 };
/** Folder's suggestions, Cue's own list under the box (#1183): your recent folders, whether the list is open, what
 *  it was opened for, the row the arrow keys are on (-1 none), and whether you typed a Name of your own. */
let ndCs = [], ndDrop = false, ndQ = "", ndSel = -1, ndRefocus = false;
/** The project folder a folder belongs to (#1145): one of Cue's copies (a Desk item's or an agent's, under
 *  <checkout>/.claude/worktrees/<name>, or a landing's inside <checkout>/.git/) is its checkout's; any other folder is
 *  itself. */
function ndRealFolder(f) {
  for (const cut of ["/.claude/worktrees/", "/.git/"]) {
    const i = f.indexOf(cut);
    if (i > 0) return f.slice(0, i);
  }
  return f.replace(/\/\.(claude\/worktrees|git)$/, "");
}
/** A temp or scratch folder (#1192): /tmp, macOS's temp folders (/var/folders, $TMPDIR's home), an agent's
 *  scratchpad or one of Cue's copies. Never offered as a Desk's folder; what's gone from this Mac is dropped too
 *  (ndDropGone), as Cue finds it. */
const ND_TEMP = /^\/(private\/)?(tmp|var\/folders)(\/|$)|\/scratchpad(\/|$)|\/\.claude\/worktrees(\/|$)/;
const ndTempFolder = (f) => ND_TEMP.test(String(f || ""));
/** Recent folders to reuse, each project's own folder once, never one of Cue's copies (#1145), a temp or scratch
 *  folder, or one only another machine's sessions worked in (#1192). A folder can have any number of Desks. */
function ndChoices() {
  const seen = new Set(), out = [], here = new Set(), away = new Set();
  for (const s of [...state.sessions, ...(state.live || []), ...(state.history || [])]) if (s.cwd) (s.machine ? away : here).add(s.cwd);
  for (const f of recentFolders().filter((c) => here.has(c) || !away.has(c)).map(ndRealFolder)) {
    const p = projOf(f);
    if (seen.has(f) || ndTempFolder(f)) continue;
    seen.add(f); out.push({ folder: f, project: p });
  }
  return out;
}
function deskNewOpen() {
  newMenuOpen = false;
  const cs = ndCs = ndChoices();
  ndSel = -1; ndDrop = false; ndQ = ""; ndDisk = { q: null, list: [] };
  ndAgent = newAgent;
  ndModel = "default";
  ndMachine = "";
  if (typeof machinesList !== "undefined" && machinesList === null && typeof loadMachines === "function") loadMachines();
  ndStep = 1; ndF = null;
  ndBack = document.activeElement;
  ndEl ||= Object.assign(document.createElement("div"), { className: "move-scrim nd-scrim" });
  ndEl.innerHTML = `<form class="move-dialog nd" role="dialog" aria-modal="true" aria-labelledby="nd-title">
    <div class="nd-head"><b id="nd-title">New Desk</b><span class="grow"></span><button type="button" class="nd-x" data-nd-close aria-label="Close">×</button></div>
    <div class="nd-prog"></div>
    <div class="nd-s1"><div class="nd-mach"></div>
    <label class="nd-l" for="nd-folder">Folder</label><div class="nd-fwrap"><input class="nd-f" id="nd-folder" required spellcheck="false" autocomplete="off" placeholder="~/path/to/folder" role="combobox" aria-autocomplete="list" aria-controls="nd-sugs" aria-expanded="false" value="${esc(cs[0] ? homeless(cs[0].folder) : "")}"/></div>
    <div class="nd-reopen"></div>
    <label class="nd-l" for="nd-name">Name</label><input class="nd-f" id="nd-name" required maxlength="80" spellcheck="false" autocomplete="off" placeholder="${esc(ndNameHint(cs[0]?.folder))}" value=""/>
    <span class="nd-l" id="nd-agent-label">Agent</span><div class="nd-agent" role="group" aria-labelledby="nd-agent-label"></div>
    <div class="nd-model"></div>
    <div class="nd-look-at"></div></div>
    <div class="nd-sn" hidden></div>
    <div class="nd-acts"></div></form>`;
  document.body.append(ndEl);
  ndAgentDraw();
  ndMachDraw();
  ndReopenDraw();
  ndLookStart(cs[0] ? homeless(cs[0].folder) : "");
  ndDraw();
  ndDropGone();
  if (!agentsAvail) invoke("agents_installed").then((a) => { agentsAvail = a?.length ? a : ["claude"]; if (ndEl?.isConnected) ndAgentDraw(); }, () => {});
  renderMain();
  ndEl.querySelector("#nd-name")?.select();
  ndEl.querySelector("#nd-name")?.focus();
}
/** Recent folders no longer on this Mac (or in its $TMPDIR) dropped once Cue answers (folders_existing, #1192); the
 *  folder filled in, when it was one of them, becomes the next one left. */
function ndDropGone() {
  const asked = ndCs.map((c) => c.folder);
  if (!asked.length) return;
  invoke("folders_existing", { folders: asked }).then((kept) => {
    if (!ndEl?.isConnected || !Array.isArray(kept)) return;
    const keep = new Set(kept), first = asked[0];
    ndCs = ndCs.filter((c) => keep.has(c.folder));
    const box = ndEl.querySelector("#nd-folder");
    if (box && !keep.has(first) && ndNorm(box.value) === ndNorm(first)) {
      box.value = ndCs[0] ? homeless(ndCs[0].folder) : "";
      ndFolderChanged();
      if (!ndMachine) ndLookStart(ndFolder());
    }
    if (ndDrop) ndSugDraw();
  }, () => {});
}
/** The same installed-agent choices and segmented control as New session. */
function ndAgentDraw() {
  const agents = agentsAvail || [ndAgent];
  if (!agents.includes(ndAgent)) ndAgent = agents[0];
  const row = ndEl?.querySelector(".nd-agent");
  if (row) row.innerHTML = `<div class="seg">${agents.map((a) => `<button type="button" class="${ndAgent === a ? "on" : ""}" data-nd-agent="${esc(a)}" aria-pressed="${ndAgent === a}">${esc(agentName(a))}</button>`).join("")}</div>`;
  ndModelDraw();
}
/** Claude Code's models cut to the newest of each family (#1192): Default, then one Opus, Sonnet, Haiku, Fable…, the
 *  highest version its label or id names, a plain alias over a 1M or dated one of the same version. */
function ndNewest(list) {
  const fam = (m) => (/^claude-([a-z]+)/i.exec(m.value)?.[1] || String(m.label || m.value).split(/[\s\-\[]/)[0]).toLowerCase();
  const ver = (m) => (/(\d+(?:[.-]\d+)*)/.exec(String(m.label || "")) || /(\d+(?:-\d+)*)/.exec(m.value) || [, ""])[1].split(/[.-]/).map(Number);
  const newer = (a, b) => { const x = ver(a), y = ver(b); for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); return /\[|\d{8}/.test(b.value) && !/\[|\d{8}/.test(a.value); };
  const best = new Map();
  for (const m of list) {
    if (!m?.value || m.value === "default") continue;
    const f = fam(m), had = best.get(f);
    if (!had || newer(m, had)) best.set(f, m);
  }
  const label = (m) => String(m.label || m.value).replace(/\s*\(.*\)$/, "");
  return [{ value: "default", label: "Default" }, ...[...best.values()].map((m) => ({ value: m.value, label: label(m) }))];
}
/** Model, under Agent (#1192). Claude Code: its list on the folder's machine, the one Desk settings' "New sessions
 *  start on" picks from, Default first. Codex and Pi: Cue can't read their lists before a session of them runs, so
 *  their model is typed, empty for their own pick. */
function ndModelDraw() {
  const box = ndEl?.querySelector(".nd-model");
  if (!box) return;
  if (ndAgent !== "claude") {
    if (box.dataset.for === ndAgent) return;   // drawn already: redrawing would drop the cursor
    box.dataset.for = ndAgent;
    box.innerHTML = `<label class="nd-l" for="nd-model-typed">Model</label><input class="nd-f" id="nd-model-typed" maxlength="80" spellcheck="false" autocomplete="off" placeholder="${esc(agentName(ndAgent))}'s own pick" value="${esc(ndModel === "default" ? "" : ndModel)}"/>`;
    return;
  }
  box.dataset.for = "claude";
  const list = typeof modelsOf === "function" ? modelsOf(ndMachine) : null;
  if (!list && typeof readModels === "function") readModels(false, ndMachine);
  const opts = ndNewest(list || []);
  if (!opts.some((m) => m.value === ndModel)) ndModel = "default";
  box.innerHTML = `<span class="nd-l" id="nd-model-label">Model</span><div class="seg nd-models" role="group" aria-labelledby="nd-model-label">${opts.map((m) => `<button type="button" class="${ndModel === m.value ? "on" : ""}" data-nd-model="${esc(m.value)}" aria-pressed="${ndModel === m.value ? "true" : "false"}">${esc(m.label)}</button>`).join("")}</div>`;
}
/** A suggestion's line: the folder's path, nothing else (#1183): never a Desk or its name. */
const ndOpt = (c) => `<span class="nd-pp">${esc(homeless(c.folder))}</span>`;
/** The folder in Folder, as the Desk uses it: no spaces around it, no slash at its end. */
const ndFolder = () => (ndEl?.querySelector("#nd-folder")?.value.trim() || "").replace(/(.)\/+$/, "$1");
const ndNorm = (p) => homeless(String(p || "").trim()).replace(/(.)\/+$/, "$1");
/** Name's hint for a folder (#1183): "<its last part>-feature". Name itself starts empty and is only what you type. */
function ndNameHint(folder) {
  const last = ndNorm(folder).split("/").filter(Boolean).pop();
  return last && last !== "~" ? `${last}-feature` : "my-feature";
}
/** The closed Desks on the folder in the box, on the machine picked (#1183): each one's Reopen, the only way New Desk
 *  opens a closed Desk again; Next always makes a new one. */
function ndClosedHere() {
  const f = ndFolder() && ndNorm(ndFolder());
  return f ? (state.desk?.projects || []).filter((d) => d.closed && d.folder && ndNorm(d.folder) === f && (d.machine || "") === ndMachine) : [];
}
function ndReopenDraw() {
  const box = ndEl?.querySelector(".nd-reopen");
  if (!box) return;
  const ds = ndClosedHere();
  box.innerHTML = ds.length ? `<span class="nd-ro-t">${ds.length === 1 ? "A closed Desk is on this folder." : "Closed Desks are on this folder."} Next starts a new one.</span>${ds.map((d) => `<button type="button" class="btn small" data-nd-reopen="${esc(d.project)}"${ndBusy ? " disabled" : ""}>Reopen ${esc(deskName(d))}</button>`).join("")}` : "";
}
/** Reopen: that closed Desk opens again as it was, its name kept, its lead back. */
async function ndReopen(id) {
  if (ndBusy || deskStarting) return;
  ndBusy = true; deskStarting = true;
  ndReopenDraw(); ndLookFoot();
  let r = null;
  try {
    r = await invoke("desk_reopen", { id, agent: ndAgent, ...(ndModel !== "default" && { model: ndModel }) });
    if (r?.project) { view = "desk"; deskSelect(r.id || r.project); deskOpen = null; deskTab = "lead"; deskChatEnd = true; }
  } catch (e) { toast(`Couldn't reopen the Desk: ${e}`); }
  ndBusy = false; deskStarting = false;
  if (r?.project) deskNewClose(); else { ndReopenDraw(); ndLookFoot(); }
  renderMain();
}
/** Folders under the path typed, on this Mac only (folders_under, as + New session's Folder does): never another
 *  machine's, which aren't on this Mac. The last list read stays while the next comes, only what still fits. */
let ndDisk = { q: null, list: [] };
function ndDiskFolders(q) {
  if (ndMachine || !/^(~|\/)/.test(q) || !q.includes("/")) return [];
  if (ndDisk.q !== q) {
    ndDisk = { q, list: ndDisk.list };
    invoke("folders_under", { typed: q }).then((l) => { if (ndDisk.q === q && ndEl?.isConnected) { ndDisk.list = l || []; ndSugDraw(); } }, () => {});
  }
  return ndDisk.list.filter((f) => f.toLowerCase().startsWith(q.toLowerCase()) && f !== q);
}
/** Folder's suggestions (#1183): your recent folders (on the machine picked) holding what's typed, then the folders
 *  under the path typed. Just clicked into, all your recent folders. */
function ndSuggest() {
  const recent = (ndMachine ? machineFolders(ndMachine).filter((f) => !ndTempFolder(f)) : ndCs.map((c) => c.folder)).map((folder) => ({ folder }));
  const q = ndQ.trim().toLowerCase(), qn = ndNorm(ndQ);
  const out = q ? recent.filter((c) => (c.folder.toLowerCase().includes(q) || homeless(c.folder).toLowerCase().includes(q)) && ndNorm(c.folder) !== qn) : recent;
  const seen = new Set(out.map((c) => ndNorm(c.folder)));
  for (const f of ndDiskFolders(ndQ.trim())) if (!seen.has(ndNorm(f))) { seen.add(ndNorm(f)); out.push({ folder: f }); }
  return out;
}
function ndSugHtml() {
  const list = ndDrop ? ndSuggest() : [], now = ndNorm(ndEl?.querySelector("#nd-folder")?.value);
  if (!list.length) return "";
  return `<div class="nf-drop nd-drop" role="listbox" id="nd-sugs" aria-label="Folders">${list.map((x, i) => `<button type="button" role="option" tabindex="-1" aria-selected="${esc(String(ndNorm(x.folder) === now))}" class="nf-dopt ${i === ndSel ? "on" : ""}" data-nd-at="${i}">${ndOpt(x)}</button>`).join("")}</div>`;
}
function ndSugDraw() {
  const w = ndEl?.querySelector(".nd-fwrap");
  if (!w) return;
  w.querySelector(".nd-drop")?.remove();
  w.insertAdjacentHTML("beforeend", ndSugHtml());
  const box = w.querySelector("#nd-folder"), open = !!w.querySelector(".nd-drop");
  box?.setAttribute("aria-expanded", String(open));
  w.querySelector(".nf-dopt.on")?.scrollIntoView({ block: "nearest" });
}
/** Opens Folder's suggestions for `q` ("" for all your recent folders), none highlighted. */
function ndSugOpen(q) { ndDrop = true; ndQ = q; ndSel = -1; ndSugDraw(); }
function ndSugClose() { if (!ndDrop) return; ndDrop = false; ndSel = -1; ndSugDraw(); }
/** The name typed in Name: the Desk's name, never filled in for you (#1183). */
const ndNameTyped = () => (ndEl?.querySelector("#nd-name")?.value || "").trim();
/** The folder changed: Name's hint and the closed Desks' Reopen follow it. */
function ndFolderChanged() {
  const name = ndEl?.querySelector("#nd-name");
  if (name) name.placeholder = ndNameHint(ndFolder());
  ndReopenDraw();
}
/** Folder holds `f` now: Name's hint and Reopen follow it; the look starts again. */
function ndFolderSet(f, look = true) {
  const box = ndEl?.querySelector("#nd-folder");
  if (!box) return;
  const was = ndFolder();
  box.value = f;
  ndFolderChanged();
  ndRefocus = true; box.focus(); ndRefocus = false;
  box.setSelectionRange(f.length, f.length);
  if (look && ndFolder() !== was) ndLookStart(ndFolder());
}
/** Clicking (or Enter on) suggestion `i`: Folder holds it, and the list closes. */
function ndPick(i) {
  const c = ndSuggest()[i];
  if (!c) return;
  ndSugClose();
  ndFolderSet(homeless(c.folder));
}
/** Tab in Folder: the highlighted suggestion (else the first), with a "/" so its own folders are suggested next. */
function ndComplete() {
  const l = ndSuggest(), c = l[ndSel] || l[0];
  if (!c) return false;
  const t = `${homeless(c.folder).replace(/\/+$/, "")}/`;
  ndFolderSet(t);
  ndSugOpen(t);
  return true;
}
function deskNewClose() {
  if (!ndEl?.isConnected) return;
  ndLookGen++; clearTimeout(ndLookTimer); ndLook = null; ndF = null; ndStep = 1;
  ndEl.remove();
  if (ndBack?.isConnected) ndBack.focus({ preventScroll: true });
}
/** The machine the folder is on, when Cue has any machine (#1020): This Mac, or one of them. */
function ndMachDraw() {
  const box = ndEl?.querySelector(".nd-mach");
  const ms = (typeof machinesList !== "undefined" && machinesList) || [];
  if (!box) return;
  if (!ms.length) { box.innerHTML = ""; return; }
  const opts = [["", "This Mac"], ...ms.map((m) => [m.name, m.label || m.name])];
  box.innerHTML = `<span class="nd-l">On</span>${cueSelect(`class="nf-in nf-sel nd-f" id="nd-machine" aria-label="Machine the folder is on"`, opts, ndMachine, { cls: "nf-csel" })}`;
}
/** Start a separate named Desk in the chosen folder: with every choice of steps 2 to 4, or with the usual settings
 *  (`usual`: Skip). Skip ends a look still going: the box goes back to its hint. With no look to go by, only what you
 *  changed is sent, so the folder's own usual settings stay. Then what it stops and asks you before. */
async function deskNewStart(usual = false) {
  const name = ndEl?.querySelector("#nd-name")?.value.trim().replace(/\s+/g, " ").slice(0, 80) || "";
  const folder = ndFolder();
  if (!folder || !name || ndBusy) return;
  const m = usual ? null : ndF;
  let lands = null;
  if (m) {
    const out = landsOut(m.set, m.steps);
    lands = m.look ? out : Object.fromEntries(Object.entries(out).filter(([k]) => m.touched.has(k.replace(/_steps$/, ""))));
    if (!Object.keys(lands).length) lands = null;
  }
  if (usual) { ndLookGen++; clearTimeout(ndLookTimer); ndLook = null; }
  ndBusy = true;
  ndLookDraw();
  const r = await deskStartIn(folder, name, ndAgent, ndMachine, ndModel);
  if (r && lands) {
    try { await invoke("desk_lands_set", { desk: r.id || r.project, lands }); }
    catch (e) { toast(`The Desk started with the usual settings: ${e}`); }
  }
  if (r && m?.ab) {
    const kinds = askBeforeKinds().map((k) => k.key).filter((k) => k === "main" || m.ab.ticks.includes(k));
    try { await invoke("ask_before_set", { project: r.project, kinds }); } catch (e) { toast(`Couldn't save Ask me before: ${e}`); }
  }
  ndBusy = false;
  if (!r) return ndLookFoot();
  deskNewClose();
}
/** Steps 2 to 4 filled from the look at the folder (its rows' choices and steps, where each came from under its row),
 *  else the usual; once per look, so Back and Next keep what you changed. */
function ndPrefill() {
  const folder = ndFolder();
  const L = ndLook?.look && ndLook.folder === folder ? ndLook : null, from = L ? `look ${L.gen}` : `usual ${folder}`;
  if (ndF?.from === from) return;
  const row = (p) => L?.rows.find((r) => r.part === p), text = (r) => (r ? ndStepsOf(r.text) : []);
  const set = L ? ndLookLands() : { ...ND_USUAL };
  const steps = L ? { check: [...text(row("build")), ...(row("check")?.choice === "command" ? text(row("check")) : [])].join("\n"), after: row("after")?.choice === "command" ? text(row("after")).join("\n") : "" } : { check: "", after: "" };
  if (L && steps.check && set.check === "none") set.check = "command";
  const src = {};
  if (L) {
    const said = (...rs) => rs.filter(Boolean).map((r) => `${r.tag === "unsure" ? "Couldn't tell. " : ""}${ndLookSrc(r)}`).filter((x) => x.trim()).join(" ");
    Object.assign(src, { check: said(row("build"), row("check")), how: said(row("how")), after: said(row("after")), push: said(row("push")) });
  }
  const ow = state.settings?.project?.oneway;
  const ab = askBeforeKinds().length ? { ticks: [...(ow?.ask_default || ow?.default || ["main"])] } : null;
  ndF = ldfInit({ from, look: !!L, set, steps, edit: {}, src, ab, touched: new Set(), l: null });
}
/** Ready: what this Desk will do, a line per choice, each Change going back to its step. */
function ndReady() {
  const m = ndF, s = m.set, name = ndEl.querySelector("#nd-name")?.value.trim() || "", folder = ndFolder();
  // Steps with nothing typed are saved as Nothing (landsOut), so Ready says so.
  const run = (k) => { const ns = landsStepNames(m.steps[k]); return ns.length ? `Run ${ns.join(" · ")}` : k === "after" ? "Nothing" : "Run my steps"; };
  const line = (k, t, step) => `<div class="nd-kv" data-nd-kv="${esc(k)}"><b>${esc(k)}</b><span class="nd-kv-t">${esc(t)}</span>${step ? `<button type="button" class="nd-lk" data-nd-goto="${step}">Change</button>` : ""}</div>`;
  const tests = { none: "Write none; Cue stops test runs", changed: "What they change; Cue stops whole-suite runs", changed_full: "What they change, then all before done", all: "All of them before done" }[s.tests] || ldfLabel(m, "tests");
  const after = ldfNow(m, "after"), then = s.after === "install" ? "Build, install and restart Cue" : after === "deploy" ? (ldfOneDeploy(m.steps.after) ? `Deploy: ${ldfOneDeploy(m.steps.after)}` : "Nothing") : after === "command" ? run("after") : "Nothing";
  const where = `${{ copy: "Its own copy", shared: "The project's own folder", branch: "Its own branch" }[s.where] || s.where}, ${s.at_once} at once`;
  const crew = s.crew_split === "off" ? line("Crew members", "Never", 4) : [
    line("Crew members", `${ldfLabel(m, "crew_split")}, up to ${s.crew_at_once}`, 4),
    line("Comes back", ldfLabel(m, "crew_back"), 4),
    line("Review", ldfNow(m, "crew_review") === "never" ? "Never" : `${ldfLabel(m, "crew_review")}, fixes up to ${s.crew_rounds} ${s.crew_rounds === 1 ? "time" : "times"}`, 4),
    line("Commits", ldfLabel(m, "crew_commit"), 4)].join("");
  return `<div class="nd-who">${esc(name)} · ${esc(homeless(folder))} · ${esc(agentName(ndAgent))}${ndModel !== "default" ? ` · ${esc(ndEl?.querySelector(`[data-nd-model="${CSS.escape(ndModel)}"]`)?.textContent || ndModel)}` : ""}</div><div class="nd-grp">This Desk will</div>
    ${line("Tests", tests, 2)}${line("Before it lands", s.check === "none" ? "Check nothing" : s.check === "command" ? run("check") : "Cue's own check", 2)}${line("Onto main as", ldfLabel(m, "how"), 2)}
    ${line("Then", then, 3)}${line("GitHub", { after: "Send right away", ask: "Ask me first", never: "Never send" }[s.push] || s.push, 3)}${line("Works in", where)}
    <div class="nd-grp">Its crew</div>${crew}`;
}
/** The sheet as step `ndStep` has it: the progress line, step 1's fields or a later step's rows, the foot. */
function ndDraw() {
  if (!ndEl?.isConnected) return;
  const s1 = ndEl.querySelector(".nd-s1"), sn = ndEl.querySelector(".nd-sn"), name = ndEl.querySelector("#nd-name")?.value.trim() || "";
  s1.hidden = ndStep !== 1; sn.hidden = ndStep === 1;
  ndEl.querySelector("#nd-title").textContent = ndStep > 1 && name ? `New Desk: ${name}` : "New Desk";
  ndEl.querySelector(".nd-prog").innerHTML = `${[1, 2, 3, 4].map((i) => `<span class="nd-bar${i <= ndStep ? " on" : ""}"></span>`).join("")}<span class="nd-prog-t">${ndStep > 4 ? "Ready" : `Step ${ndStep} of 4 · ${ND_STEPS[ndStep - 1]}`}</span>`;
  if (ndStep > 1 && ndF) sn.innerHTML = [ldfTests, ldfDone, ldfCrew, ndReady][ndStep - 2](ndF);
  ndLookFoot();
}
/** Go to step `n` (Next, Back, a Ready line's Change). */
function ndGo(n) {
  if (n > 1) ndPrefill();
  ndStep = Math.max(1, Math.min(5, n));
  ndDraw();
  const f = ndEl?.querySelector("form.nd, .nd");
  if (f) f.scrollTop = 0;
  ndEl?.querySelector(ndStep === 1 ? "#nd-name" : ".nd-acts [type=submit]")?.focus({ preventScroll: true });
}

// ---------- New Desk: how the folder builds, checks and lands (#927) ----------

/** The look at the folder picked: Cue reads its files, asks GitHub, counts how its last changes came in and reads its
 *  past sessions, each part ticked as it answers; then what it found as rows you can change. A newer look (another
 *  folder) throws an older one's answers away by its `gen`. */
let ndLook = null, ndLookGen = 0, ndLookTimer = 0;
const ND_LOOK_PARTS = [
  ["files", "Reading the project's files…"],
  ["github", "Asking GitHub whether main needs a pull request…"],
  ["history", "Your last 30 changes on main: how they came in"],
  ["sessions", "Reading past sessions here…"],
];
const ndIcTick = `<svg class="nd-ic nd-tick" viewBox="0 0 16 16" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
const ndIcSpin = `<span class="nd-ic nd-spin" aria-hidden="true"></span>`;
/** The folder typed: the look waits until you stop typing (half a second), and Start waits for it. Until then the box
 *  under Agent keeps what it said, dimmed, so the sheet doesn't jump with each key (#1146). */
function ndLookSoon() {
  const folder = ndFolder();
  clearTimeout(ndLookTimer);
  const gen = ++ndLookGen;
  ndLook = folder ? { gen, folder, parts: {}, found: {}, look: null, err: "", rows: [] } : null;
  ndEl?.querySelector(".nd-look-at")?.classList.add("nd-stale");
  ndLookFoot();
  ndLookTimer = setTimeout(() => { if (ndLookGen === gen) ndLookStart(folder); }, 500);
}
/** Starts a look at `folder`: its four parts at once, then the rows from all they found. */
function ndLookStart(folder) {
  if (ndMachine) folder = "";
  clearTimeout(ndLookTimer);
  const gen = ++ndLookGen;
  ndLook = folder ? { gen, folder, parts: {}, found: {}, look: null, err: "", rows: [] } : null;
  ndLookDraw();
  if (!folder) return;
  const mine = () => ndLook?.gen === gen && ndLookGen === gen;
  const part = (p) => invoke("desk_look", { folder, part: p }).then((r) => {
    if (!mine() || ndLook.err) return;
    ndLook.parts[p] = r?.lines || [];
    ndLook.found[p] = r?.found ?? null;
    ndLookDraw();
  });
  Promise.all(ND_LOOK_PARTS.map(([p]) => part(p)))
    .then(() => mine() ? invoke("desk_look_rows", { folder, found: ndLook.found }) : null)
    .then((look) => {
      if (!mine() || !look) return;
      ndLook.look = look;
      ndLook.rows = (look.rows || []).map((r) => ({ ...r, text: (r.steps || []).join("\n"), mine: false, open: r.tag === "unsure" }));
    }, (e) => { if (mine()) ndLook.err = String(e?.message || e); })
    .then(() => { if (mine()) ndLookDraw(); });
}
/** A line of the ticked list: the file it names in mono. */
function ndLookLine(l) {
  const t = esc(l?.text || ""), f = l?.file ? esc(l.file) : "";
  return f && t.includes(f) ? t.replace(f, `<span class="nd-mono">${f}</span>`) : t;
}
/** A step as shown: its label ("[Lint] npm run lint" → Lint), else the command in mono. */
const ndStepLabel = (s) => { const m = /^\[([^\s\]][^\]]*)\]\s+/.exec(s); return m ? esc(m[1]) : `<span class="nd-mono">${esc(s)}</span>`; };
/** A step without its "[Word] " name, as desk/lands.rs reads one: a command that starts with "[ " (a test) keeps it. */
const ndStepPlain = (s) => s.replace(/^\[[^\s\]][^\]]*\]\s+/, "");
const ndStepsOf = (text) => (text || "").split("\n").map((x) => x.trim()).filter(Boolean);
/** Where a row's answer came from: its words, the files in them in mono, and the past sessions it went by. */
function ndLookSrc(r) {
  const files = (r.sources || []).filter((s) => s.kind === "file" && s.file).map((s) => s.file);
  let why = esc(r.why || "");
  if (!why && files.length) why = `From ${files.map(esc).join(", ")}.`;
  for (const f of [...new Set(files)].sort((a, b) => b.length - a.length)) why = why.split(esc(f)).join(`\u0000${esc(f)}\u0001`);
  why = why.replace(/\u0000/g, '<span class="nd-mono">').replace(/\u0001/g, "</span>");
  const ss = (r.sources || []).find((s) => s.kind === "sessions");
  if (ss && !/past session/.test(r.why || "")) {
    const names = ss.names || [], n = ss.count || names.length, shown = names.slice(0, 2);
    const more = n - shown.length;
    why += `${why ? " " : ""}From ${n} past session${n === 1 ? "" : "s"}${shown.length ? `: ${shown.map(esc).join(", ")}${more > 0 ? `, +${more}` : ""}` : ""}.`;
  }
  return why;
}
/** The look's name for the folder: the Desk's name as typed, else the folder's last part. */
const ndLookName = () => ndEl?.querySelector("#nd-name")?.value.trim() || (ndLook?.folder || "").replace(/\/+$/, "").split("/").pop() || "this folder";
/** Why the look couldn't, in plain words (#1192): the folder gone, a folder that isn't a project, or anything else. */
const ND_GONE = "That folder isn't there anymore. Pick another one.", ND_NOT_PROJECT = "That folder isn't a project (no git repository).";
function ndLookWhy(err) {
  const e = String(err || "");
  if (/^No folder at |no such folder/i.test(e)) return { head: ND_GONE, sub: "", gone: true };
  if (/not a git repository|isn't a copy of a project/i.test(e)) return { head: ND_NOT_PROJECT, sub: "The Desk starts with the usual settings; you can change them in Desk settings." };
  return { head: "Couldn't read how this project builds; it starts with the usual settings.", sub: "You can change them in Desk settings." };
}
/** The box under Agent: the look going (its lines ticking), what it found, or why it couldn't. */
function ndLookDraw() {
  const at = ndEl?.querySelector(".nd-look-at");
  if (!at) return;
  const L = ndLook, name = esc(ndLookName());
  at.classList.remove("nd-stale");
  if (!L) at.innerHTML = `<div class="nd-hint">Cue starts a lead in this folder. Several Desks can share a folder.</div>`;
  else if (L.err) { const w = ndLookWhy(L.err); at.innerHTML = `<div class="nd-look nd-look-err" role="status"><div class="nd-lk-hd"><span>${esc(w.head)}</span></div>${w.sub ? `<div class="nd-src">${esc(w.sub)}</div>` : ""}</div>`; }
  // What it found is in steps 2 to 4, each row with where it came from (#943); here the lines it ticked stay.
  else if (L.look) at.innerHTML = `<div class="nd-look nd-look-found"><div class="nd-lk-hd">${ndIcTick}<span>${L.look.place === "folder" ? ND_NOT_PROJECT : `How ${name} builds, checks and lands`}</span><span class="grow"></span><span class="nd-lk-sum">${esc(L.look.summary || "")}</span></div>
    <div class="nd-lk-lines">${ND_LOOK_PARTS.map(([p]) => (L.parts[p] || []).map((l) => `<div class="nd-lk-ln nd-done" data-nd-part="${p}">${ndIcTick}<span>${ndLookLine(l)}</span></div>`).join("")).join("")}</div></div>`;
  else at.innerHTML = `<div class="nd-look nd-looking" aria-live="polite"><div class="nd-lk-hd">${ndIcSpin}<span>Working out how ${name} builds, checks and lands…</span></div>
    <div class="nd-lk-lines">${ND_LOOK_PARTS.map(([p, wait]) => L.parts[p]
      ? L.parts[p].map((l) => `<div class="nd-lk-ln nd-done" data-nd-part="${p}">${ndIcTick}<span>${ndLookLine(l)}</span></div>`).join("")
      : `<div class="nd-lk-ln nd-wait" data-nd-part="${p}">${ndIcSpin}<span>${wait}</span></div>`).join("")}</div></div>`;
  ndLookFoot();
}
/** The sheet's foot: on step 1 Skip while the look goes (Next waits for it), Cancel and Next; then Back and Next, and
 *  Start Desk on Ready. */
function ndLookFoot() {
  const f = ndEl?.querySelector(".nd-acts");
  if (!f) return;
  const L = ndLook, looking = !!L && !L.look && !L.err;
  if (ndStep === 1) {
    const left = looking ? `<button type="button" class="nd-lk" data-nd-skip${ndBusy ? " disabled" : ""}>Skip, use the usual settings</button>` : "";
    f.innerHTML = `${left}<span class="grow"></span><button type="button" class="btn" data-nd-close>Cancel</button><button class="btn primary" type="submit"${looking || ndBusy || !ndNameTyped() || (L?.err && ndLookWhy(L.err).gone) ? " disabled" : ""}>${ndBusy ? "Starting…" : "Next"}</button>`;
  } else f.innerHTML = `<button type="button" class="btn" data-nd-back${ndBusy ? " disabled" : ""}>Back</button><span class="grow"></span><button class="btn primary" type="submit"${ndBusy ? " disabled" : ""}>${ndStep > 4 ? (ndBusy ? "Starting…" : "Start Desk") : "Next"}</button>`;
}
/** The settings to start with: the look's, with each row's current choice and steps folded in. A step's "[Lint] "
 *  is only for showing: lands steps are plain commands. */
function ndLookLands() {
  const L = ndLook.look, out = { ...L.lands }, row = (p) => ndLook.rows.find((r) => r.part === p);
  const plain = (r) => ndStepsOf(r?.text).map(ndStepPlain).filter(Boolean);
  for (const p of ["how", "push"]) if (row(p)) out[p] = row(p).choice;
  // As Desk settings does: You commit works in the shared folder; a pull request or a merge needs an item's own copy.
  if (row("how")) out.where = out.how === "owner" ? "shared" : out.how === "pr" || out.how === "merge" ? "copy" : out.where;
  const b = row("build"), c = row("check"), a = row("after");
  if (c?.choice === "cue") out.check = "cue";
  else if (b || c) {
    out.check_steps = [...plain(b), ...(c?.choice === "command" ? plain(c) : [])];
    out.check = out.check_steps.length ? "command" : "none";
  }
  if (a) {
    out.after_steps = a.choice === "command" ? plain(a) : [];
    out.after = a.choice === "command" && !out.after_steps.length ? "nothing" : a.choice;
  }
  return out;
}

let deskStarting = false;   // a Desk starting, until Cue answers
/** Start a Desk in `folder`, then open it. Cue's answer ({ project, sid }), or null when it couldn't. */
async function deskStartIn(folder, name = undefined, agent = undefined, machine = "", model = "default") {
  if (!folder || deskStarting) return null;
  deskStarting = true;
  let r = null;
  try {
    r = await invoke("desk_start", { folder, ...(name && { name }), ...(agent && { agent }), ...(machine && { machine }), ...(model && model !== "default" && { model }) });
    if (r?.project) { view = "desk"; deskSelect(r.id || r.project); deskOpen = null; deskTab = "lead"; deskChatEnd = true; }
  } catch (e) { toast(`Couldn't start the Desk: ${e}`); }
  deskStarting = false; renderMain();
  return r;
}

if (typeof window !== "undefined") {
  // The menu and the sheet answer their own clicks and keys before the window does.
  document.addEventListener("click", (e) => {
    if (e.target.closest?.("[data-new-menu]")) { e.stopPropagation(); newMenuOpen = !newMenuOpen; return renderMain(); }
    if (e.target.closest?.("[data-desk-new-desk]")) { e.stopPropagation(); return deskNewOpen(); }
    if (ndEl?.isConnected && ndEl.contains(e.target)) {
      e.stopPropagation();
      if (e.target === ndEl || e.target.closest("[data-nd-close]")) return deskNewClose();
      const agent = e.target.closest("[data-nd-agent]");
      if (agent) { if (ndAgent !== agent.dataset.ndAgent) ndModel = "default"; ndAgent = agent.dataset.ndAgent; ndAgentDraw(); return; }
      const model = e.target.closest("[data-nd-model]");
      if (model) { ndModel = model.dataset.ndModel; ndModelDraw(); return; }
      if (e.target.closest("[data-nd-skip]")) return deskNewStart(true);
      const ro = e.target.closest("[data-nd-reopen]");
      if (ro) return ndReopen(ro.dataset.ndReopen);
      const go = e.target.closest("[data-nd-goto], [data-nd-back]");
      if (go) return ndGo(go.dataset.ndGoto ? +go.dataset.ndGoto : ndStep - 1);
      const at = e.target.closest("[data-nd-at]");
      if (at) return ndPick(+at.dataset.ndAt);
      if (ndDrop && !e.target.closest(".nd-fwrap")) ndSugClose();
      // A click in Folder with nothing listed under it: your recent folders.
      if (e.target.id === "nd-folder" && !ndEl.querySelector(".nd-drop")) ndSugOpen("");
      return;
    }
    // Anything else (New session too) closes the menu, then does what it does.
    if (newMenuOpen) { newMenuOpen = false; queueMicrotask(renderMain); }
  }, true);
  document.addEventListener("change", (e) => {
    const input = e.target.closest?.("[data-desk-close-session]");
    if (!input) return;
    if (input.checked) deskCloseSelected.add(input.dataset.deskCloseSession); else deskCloseSelected.delete(input.dataset.deskCloseSession);
  });
  // Typing a folder starts a new look once you stop; the name typed is the Desk's, and Next waits for one.
  document.addEventListener("input", (e) => {
    if (!ndEl?.isConnected || !ndEl.contains(e.target)) return;
    if (e.target.id === "nd-folder") {
      ndSugOpen(e.target.value);
      ndFolderChanged();
      if (!ndMachine) ndLookSoon();
    } else if (e.target.id === "nd-model-typed") {
      ndModel = e.target.value.trim() || "default";
    } else if (e.target.id === "nd-name") {
      ndLookFoot(); const hd = ndEl.querySelector(".nd-look:not(.nd-look-err) .nd-lk-hd span:not(.nd-ic)"); if (hd && ndLook) hd.textContent = ndLook.look ? `How ${ndLookName()} builds, checks and lands` : `Working out how ${ndLookName()} builds, checks and lands…`; }
  });
  document.addEventListener("change", (e) => {
    if (!ndEl?.isConnected || e.target.id !== "nd-machine") return;
    ndMachine = e.target.value;
    ndReopenDraw();
    ndModelDraw();
    ndLookStart(ndFolder());
  });
  // Clicking into Folder: your recent folders under it. Clicking a suggestion leaves the cursor in Folder.
  document.addEventListener("focusin", (e) => { if (ndEl?.isConnected && e.target.id === "nd-folder" && !ndDrop && !ndRefocus) ndSugOpen(""); });
  document.addEventListener("mousedown", (e) => { if (ndEl?.isConnected && e.target.closest?.(".nd-drop")) e.preventDefault(); }, true);
  document.addEventListener("submit", (e) => { if (ndEl?.contains(e.target)) { e.preventDefault(); ndStep > 4 ? deskNewStart() : ndGo(ndStep + 1); } }, true);
}
/** The sheet's keys, and Esc for the menu, before the window's (app/keys.js KEY_FIRST): while the sheet is open it
 *  takes every key (typing in its fields goes on as usual: only these keys are kept from their default). */
function deskHomeKey(e) {
  if (ndEl?.isConnected) {
    // In Folder: ↓ ↑ open its suggestions and move through them, Tab completes, Enter takes the highlighted one
    // (with none highlighted it's Next, as ever), Esc closes just the list.
    if (e.target.id === "nd-folder") {
      const open = ndDrop && !!ndEl.querySelector(".nd-drop");
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        if (!ndDrop) ndSugOpen("");
        const n = ndSuggest().length;
        if (n) { ndSel = ndSel < 0 ? (e.key === "ArrowDown" ? 0 : n - 1) : (ndSel + (e.key === "ArrowDown" ? 1 : -1) + n) % n; ndSugDraw(); }
        return true;
      }
      if (e.key === "Tab" && !e.shiftKey && open && ndComplete()) { e.preventDefault(); return true; }
      if (e.key === "Tab") { ndSugClose(); return true; }
      if (e.key === "Enter" && open && ndSel >= 0) { e.preventDefault(); ndPick(ndSel); return true; }
      if (e.key === "Enter") ndSugClose();
    }
    if (e.key === "Escape" && ndDrop && ndEl.querySelector(".nd-drop")) { e.preventDefault(); ndSugClose(); return true; }
    if (e.key === "Escape") { e.preventDefault(); deskNewClose(); }
    return true;
  }
  if (newMenuOpen && e.key === "Escape") { newMenuOpen = false; renderMain(); return true; }
  return false;
}
