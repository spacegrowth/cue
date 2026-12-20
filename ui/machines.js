"use strict";
// Cue UI: the Machines window and the one machine dropdown used wherever you pick a machine (#1480, option E).
//
// The window: + New ▾ → New machine, or Edit / Add a machine… in a dropdown. Your machines down the left (a dot and one
// word for how each stands), the one picked on the right. Adding one: its address, name, folder and trust; Cue checks it
// can reach it, and when it needs you once (a new host key to accept, a sign-in) Cue opens Terminal with `ssh` there and
// watches until it answers (sheets.js watchLogin). An added machine's fields save as you leave each; a new address runs
// that first connection again. Machines' state is sheets.js's: machinesList, machineState, checkMachine, machineHooks.
//
// For step 2, the dropdown:
//   machinePick({ id, value, onPick, includeMac = true, exclude = [], placeholder = "", line }) → HTML string
//     id           unique on screen; the control is <span class="mp" data-mp="<id>">, redrawn in place when it opens
//                  or closes (no renderMain needed, so it works in New Desk's own sheet too)
//     value        the machine picked: its name, "" for This Mac, null for none yet (placeholder shown)
//     onPick(name) called with the name picked ("" for This Mac); the caller keeps it and redraws as it likes
//     includeMac   list This Mac first (false for "Add a machine" in Desk settings)
//     exclude      machine names left out of the list (ones already ticked)
//     line(name)   optional: the grey line under a machine instead of its state ("Reachable · ~/code")
//   Each machine row has Edit (opens the window on it); "Add a machine…" at the foot opens it to add one, and the one
//   added there is picked (onPick). A machine Cue can't reach stays pickable, greyed.
//   openMachines(name?)  the window on machine `name` ("" This Mac), or to add one when no name is given.
//   machineStateOf(name) { dot: "ok" | "wait" | "off", word, running } for any machine ("" This Mac).

/** The window while open: the machine picked (`pick`: a name, "" This Mac, null adding one), the new one's fields as
 *  typed (`form`), the one being added once its address was given (`adding`: its name), a Remove waiting for its second
 *  press (`removing`), and who's told of the machine added (`onAdded`). */
let machWin = null;
/** Machines whose first connection Cue started in Terminal: "waiting" while it watches, "gave-up" after 2 minutes. */
const machLogins = new Map();

/** How machine `name` stands: its dot, one word for it, and how many sessions run there. */
function machineStateOf(name) {
  // Running now: at work, not every session ever started there.
  const running = (state.sessions || []).filter((s) => (s.machine || "") === (name || "") && s.state === "working").length;
  if (!name) return { dot: "ok", word: "Ready", running };
  const st = machineState.get(name), login = machLogins.get(name);
  if (!st || st === "checking") return { dot: "wait", word: login === "waiting" ? "Connecting: answer it in Terminal" : "Checking…", running };
  // Its disk full (its watcher can't write there): reached, but Cue can't hear its sessions (#1716).
  if ((state.machines_disk_full || []).includes(name)) return { dot: "wait", word: "Disk full: Cue can't hear its sessions", running };
  if (st.ok) return { dot: "ok", word: "Reachable", running };
  if (login === "waiting") return { dot: "wait", word: "Connecting: answer it in Terminal", running };
  if (st.needs_login) return { dot: "wait", word: "Needs its first connection", running };
  return { dot: "off", word: "Can't reach it", running };
}
const machDotHtml = (dot) => `<span class="mw-dot ${dot}" aria-hidden="true"></span>`;
const machLabelOf = (name) => (name ? machName(name) : "This Mac");

/** Open the window: on machine `name` ("" This Mac), or to add one when there's no name. `onAdded(name)` hears of
 *  the machine added there. */
function openMachines(name, onAdded) {
  if (machinesList === null) loadMachines();
  const known = name === "" || (machinesList || []).some((m) => m.name === name);
  machWin = { pick: name != null && known ? name : null, form: { host: "", label: "", folder: "", trust: false }, adding: null, removing: false, onAdded: onAdded || null };
  if (typeof newMenuOpen !== "undefined") newMenuOpen = false;
  machPickOpen = null;
  renderMain();
  if (machWin.pick === null) queueMicrotask(() => document.getElementById("mw-host")?.focus());
}
/** Closing while a new machine is half added is Cancel: nothing is left behind that you didn't Add. */
function machWinClose() {
  const gone = machWin?.pick === null ? machWin.adding : null;
  machWin = null;
  if (gone) return machRemove(gone).then(renderMain);
  renderMain();
}
/** Esc closes the window (app/keys.js asks first). */
function machWinEscape() {
  if (!machWin) return false;
  machWinClose();
  return true;
}

function machWinHtml() {
  if (!machWin) return "";
  const w = machWin, ms = machinesList || [];
  const rowHtml = (name) => {
    const s = machineStateOf(name), on = w.pick === name;
    const sub = w.adding === name && w.pick === null && s.dot !== "ok" ? "New · connecting" : s.word;
    return `<button type="button" class="mw-li${on ? " on" : ""}" data-mw-pick="${esc(name)}"${on ? ' aria-current="true"' : ""}>${machDotHtml(s.dot)}<span class="mw-li-t"><span class="mw-li-n">${esc(machLabelOf(name))}</span><span class="mw-li-s">${esc(sub)}</span></span></button>`;
  };
  const sideHtml = `<nav class="mw-side" aria-label="Machines">${rowHtml("")}${ms.map((m) => rowHtml(m.name)).join("")}<span class="grow"></span><div class="mw-side-foot"><button class="btn small" data-mw="new">+ New machine</button></div></nav>`;
  const paneHtml = w.pick === null ? machNewPaneHtml() : w.pick === "" ? machMacPaneHtml() : machEditPaneHtml(w.pick);
  return `<div class="scrim mw-scrim" data-mw="scrim"><div class="sheet mw-d" role="dialog" aria-labelledby="mw-title">
    <div class="sheet-head"><h3 id="mw-title">Machines</h3><span class="grow"></span><kbd class="ld-esc" data-mw="close" role="button" aria-label="Close">Esc</kbd></div>
    <div class="mw-cols">${sideHtml}<section class="mw-pane sheet-body">${paneHtml}</section></div></div></div>`;
}

/** Under the Name field: how the Desk's rows will show it, its mark and the name ("On the Desk: ▭ longname"); the
 *  name it has without one (`hint`) while the field is empty. */
const machOnDeskHtml = (label, hint) => `On the Desk: ${machWords(label.trim() || machBare(hint || "") || "machine")}`;
/** The Name field's count and the line under it kept up as you type, without a redraw. */
function machNameShown(label, hint) {
  const count = document.querySelector(".mw-d .mw-count"), line = document.querySelector(".mw-d .mw-ondesk");
  if (count) count.textContent = machCountWords(label);
  if (line) line.innerHTML = machOnDeskHtml(label, hint);
}
/** The four fields: Address, Name, Folder and Trust, from `f` ({ host, label, folder, trust }). */
function machFieldsHtml(f, nameHint) {
  const folder = f.folder.trim();
  const trustOn = !!f.trust && !!folder;
  return `<div class="mw-det">
    <label class="mw-k" for="mw-host">Address</label><input id="mw-host" class="nf-in mono" data-mw-f="host" placeholder="user@host or SSH alias" spellcheck="false" autocomplete="off" value="${esc(f.host)}">
    <label class="mw-k" for="mw-label">Name</label><span class="mw-name"><input id="mw-label" class="nf-in" data-mw-f="label" placeholder="${esc(nameHint || "What Cue calls it")}" spellcheck="false" autocomplete="off" value="${esc(f.label)}"><span class="mw-count">${esc(machCountWords(f.label))}</span></span>
    <span class="mw-k"></span><span class="mw-hint mw-ondesk">${machOnDeskHtml(f.label, nameHint)}</span>
    <label class="mw-k" for="mw-folder">Folder</label><input id="mw-folder" class="nf-in mono" data-mw-f="folder" placeholder="e.g. ~/code" spellcheck="false" autocomplete="off" value="${esc(f.folder)}">
    <span class="mw-k"></span><span class="mw-hint">Where new sessions there start.</span>
    <span class="mw-k">Trust</span><span class="mw-trust"><button type="button" class="toggle${trustOn ? " on" : ""}" role="switch" aria-checked="${trustOn ? "true" : "false"}" aria-label="Trust the folder and every folder in it" data-mw="trust"${folder ? "" : " disabled"}><span></span></button><span>${folder ? `<span class="mono">${esc(folder)}</span> and every folder in it` : "Set a folder first"}</span></span>
    <span class="mw-k"></span><span class="mw-hint">Trusted, Claude Code starts there without asking whether you trust the folder.</span>
  </div>`;
}

/** The first connection, in three steps: Cue opened Terminal, you answer there once, Cue sees it and turns it green. */
function machConnectBoxHtml(name, host) {
  const st = machineState.get(name), login = machLogins.get(name);
  const checking = !st || st === "checking";
  if (!login && checking) return `<div class="mw-box"><b>Connecting</b><div class="mw-hint">Checking Cue can reach ${esc(host)}…</div></div>`;
  if (st?.ok) return `<div class="mw-box"><b>Connected</b>${machAfterHtml(st)}</div>`;
  if (!login && !st?.needs_login) {
    return `<div class="mw-box"><b class="bad">Can't reach it</b>${st?.error ? `<div class="mw-hint mono">${esc(st.error)}</div>` : ""}<div class="mw-hint">Check the address, or that the machine is on. If you connect to it yourself in Terminal, Cue uses that connection.</div><div class="mw-btns"><button class="btn small" data-mw="check">Check again</button><button class="btn small" data-mw="login">Open Terminal</button></div></div>`;
  }
  const stepHtml = (n, cls, bodyHtml) => `<div class="mw-st"><span class="mw-n ${esc(cls)}">${cls === "done" ? "✓" : esc(n)}</span><div>${bodyHtml}</div></div>`;
  const opened = login ? "done" : "now";
  const gaveUp = login === "gave-up";
  const s1Html = login ? `Cue opened Terminal and ran <code>ssh ${esc(host)}</code> for you` : `It needs you once. <button class="btn small" data-mw="login">Open Terminal</button>`;
  const s2Html = `<b>Answer it there once</b><div class="mw-hint">It asks to trust the machine (type yes) or opens a browser to sign in. Cue can't answer these for you.</div>${login ? `<div class="mw-btns"><button class="btn small" data-mw="login">Open Terminal again</button></div>` : ""}`;
  const s3Html = gaveUp ? `Cue stopped waiting. Answered it? <button class="btn small" data-mw="check">Check now</button>` : "Cue sees it answer and turns it green by itself";
  return `<div class="mw-box"><b>Connecting</b><div class="mw-steps">${stepHtml(1, opened, s1Html)}${stepHtml(2, login ? "now" : "", s2Html)}${stepHtml(3, "", s3Html)}</div></div>`;
}
/** What a check found: Reachable, the system, and the agents there. */
function machAfterHtml(st) {
  const hasHtml = Object.entries(TOOL_NAMES).filter(([k]) => st.tools?.[k]).map(([, l]) => `${esc(l)} ✓`).join(" ");
  return `<div class="mw-hint">${machDotHtml("ok")} <span class="ok">Reachable</span>${st.os ? ` · ${esc(st.os)}` : ""}${hasHtml ? ` · ${hasHtml}` : ""}</div>`;
}

function machNewPaneHtml() {
  const w = machWin, f = w.form;
  const host = f.host.trim(), hint = host ? host.replace(/^[^@]*@/, "") : "";
  const boxHtml = w.adding ? machConnectBoxHtml(w.adding, host) : `<div class="mw-box"><b>Connecting</b><div class="mw-hint">Type its address, then Connect. Cue checks it can reach it, and opens Terminal if it needs you once. Cue uses your own SSH and never asks for a password.</div><div class="mw-btns"><button class="btn small" data-mw="connect"${host ? "" : " disabled"}>Connect</button></div></div>`;
  const name = f.label.trim() || hint || "machine";
  return `<h4 class="mw-h">New machine</h4>${machFieldsHtml(f, hint)}${boxHtml}
    <div class="mw-btns end"><button class="btn small" data-mw="cancel">Cancel</button><button class="btn small primary" data-mw="add"${host ? "" : " disabled"}>Add ${esc(name)}</button></div>`;
}

function machMacPaneHtml() {
  return `<h4 class="mw-h">${machDotHtml("ok")}This Mac</h4><div class="mw-hint">Ready</div>${machCapHtml("")}${machUsingHtml("")}`;
}

/** Machine `name`'s limit for every Desk's items together (#1830, desk/hub/turn/all_desks.rs): { n, set, default,
 *  at_work, min, max }, or null before the Desk has said. */
const machCapOf = (name) => (state.desk?.machine_caps || []).find((c) => (c.machine || "") === (name || "")) || null;
/** Its "Items at once" row: − n +, and under it what it counts and the number it has when you haven't set one. */
function machCapHtml(name) {
  const c = machCapOf(name);
  if (!c) return "";
  const label = machLabelOf(name);
  const stepHtml = `<div class="ld-step mw-cap"><button class="btn" data-mw="cap-less" aria-label="Fewer items at once on ${esc(label)}"${c.n <= c.min ? " disabled" : ""}>−</button><b class="ld-n">${esc(c.n)}</b><button class="btn" data-mw="cap-more" aria-label="More items at once on ${esc(label)}"${c.n >= c.max ? " disabled" : ""}>+</button></div>`;
  const zero = c.n === 0 ? "No new items start here; those at work finish. " : "";
  const hint = `${zero}Every Desk's items together, above each Desk's own number. ${c.at_work} at work now.${c.set ? "" : ` Not set by you: ${c.default}, the highest a Desk has here.`}`;
  return `<div class="mw-det"><span class="mw-k">Items at once</span>${stepHtml}<span class="mw-k"></span><span class="mw-hint">${esc(hint)}</span></div>`;
}
/** − or + on machine `name`'s Items at once: saved at once with the numbers set for the other machines kept. */
function machCapStep(name, by) {
  const c = machCapOf(name);
  if (!c) return;
  const n = Math.min(c.max, Math.max(c.min, c.n + by));
  if (n === c.n) return;
  const all = {};
  for (const x of state.desk?.machine_caps || []) if (x.set) all[x.machine || ""] = x.n;
  all[name || ""] = n;
  c.n = n;
  c.set = true;
  renderMain();
  return setSetting("machines.at_once", all);
}

/** The sessions on machine `name` and the Desks that use it: those working now by name, every session there folded
 *  behind its count and, opened, in a box of its own that scrolls; never one long run of names. */
function machUsingHtml(name) {
  const there = (state.sessions || []).filter((s) => (s.machine || "") === name);
  const working = there.filter((s) => s.state === "working");
  const rowsHtml = (list) => list.map((s) => `<li>${esc(nameOf(s.session_id, s.project))}</li>`).join("");
  const count = there.length ? `${working.length} working · ${there.length} in all` : "None now";
  const nowHtml = working.length ? `<ul class="mw-run-now">${rowsHtml(working)}</ul>` : "";
  const allHtml = there.length ? `<details class="mw-run-all"${machWin?.allOpen ? " open" : ""}><summary>All ${there.length} sessions there</summary><ul class="mw-run-list">${rowsHtml(there)}</ul></details>` : "";
  const desks = (state.desk?.projects || []).filter((d) => !d.closed && ((d.machines?.picked || []).includes(name) || (name && d.machines?.lands_on === name))).map((d) => d.name || projLabel(d.project));
  return `<div class="mw-det mw-using">
    <span class="mw-k">Sessions there</span><div class="mw-run"><span class="mw-hint">${esc(count)}</span>${nowHtml}${allHtml}</div>
    <span class="mw-k">Desks using it</span><span>${desks.length ? esc(desks.join(", ")) : `<span class="mw-hint">None</span>`}</span>
  </div>`;
}

function machEditPaneHtml(name) {
  const m = (machinesList || []).find((x) => x.name === name);
  if (!m) return `<div class="mw-hint">That machine isn't added any more.</div>`;
  const s = machineStateOf(name), st = machineState.get(name);
  const at = machineCheckedAt.get(name);
  const stateHtml = `<div class="mw-hint"><span class="${s.dot === "ok" ? "ok" : s.dot === "off" ? "bad" : "warn"}">${esc(s.word)}</span>${st?.ok && st.os ? ` · ${esc(st.os)}` : ""}${at && st !== "checking" ? ` · checked ${ago(at)} ago` : ""}</div>`;
  const removeHtml = machWin.removing
    ? `<button class="btn small deny" data-mw="remove-yes">Remove ${esc(machLabelOf(name))}</button><button class="btn small" data-mw="remove-no">Keep it</button>`
    : `<button class="btn small" data-mw="remove">Remove</button>`;
  const headHtml = `<h4 class="mw-h">${machDotHtml(s.dot)}${esc(machLabelOf(name))}<span class="grow"></span><button class="btn small" data-mw="check"${st === "checking" ? " disabled" : ""}>Check now</button>${removeHtml}</h4>`;
  // What you're typing in a field stays through a redraw until it's saved.
  const ed = machWin.edits || {};
  const f = { host: ed.host ?? m.host, label: ed.label ?? (m.label || ""), folder: ed.folder ?? (m.folder || ""), trust: !!m.trust };
  const connectHtml = st && st !== "checking" && !st.ok ? machConnectBoxHtml(name, m.host) : "";
  return `${headHtml}${stateHtml}${machFieldsHtml(f, m.name)}${connectHtml}${machAgentsHtml(name)}${machCapHtml(name)}${machUsingHtml(name)}<div class="mw-hint mw-foot">Each field saves as you leave it. A new address runs the first connection again.</div>`;
}
/** The agents found there, with how to install a missing one (Pi and Codex with npm there, Claude Code with its own
 *  installer: a button that does it), and
 *  what setting up Cue's hooks did. */
function machAgentsHtml(name) {
  const st = machineState.get(name);
  if (!st?.ok) return "";
  const toolsHtml = Object.entries(TOOL_NAMES).map(([k, l]) => `<span class="mc-tool ${st.tools?.[k] ? "has" : ""}">${st.tools?.[k] ? "✓" : "–"} ${esc(l)}</span>`).join("");
  const missing = ["claude", "codex", "pi"].filter((k) => !st.tools?.[k] && st.help?.[k]);
  const did = machInstalls.get(name);
  const missingHtml = (k) => {
    const nameHtml = esc(TOOL_NAMES[k]), cmdHtml = `<code>${esc(st.help[k])}</code>`;
    if (!(k === "claude" || (MACH_NPM_TOOLS.includes(k) && st.tools?.npm))) return `To add ${nameHtml}, run there: ${cmdHtml}`;
    if (did?.tool === k && did.state === "working") return `<button class="btn small" disabled>Installing ${nameHtml}…</button> Cue is running ${cmdHtml} there; it takes a minute or two`;
    return `<button class="btn small" data-mw="install-${esc(k)}">Install ${nameHtml}</button> Cue runs ${cmdHtml} there for you`;
  };
  const resultHtml = did && did.state !== "working" ? [did.state === "done" ? esc(did.text) : `<span class="bad">Couldn't install ${esc(TOOL_NAMES[did.tool])}:</span> ${esc(did.text)}`] : [];
  const lines = [...(machineHooks.get(name) || []).map(esc), ...resultHtml, ...missing.map(missingHtml)];
  return `<div class="mw-det"><span class="mw-k">Agents there</span><div class="mc-tools">${toolsHtml}</div>${lines.map((lineHtml) => `<span class="mw-k"></span><span class="mw-hint">${lineHtml}</span>`).join("")}</div>`;
}
/** Agents Cue installs for you on a machine with npm there (machines/install.rs). */
const MACH_NPM_TOOLS = ["pi", "codex"];
/** Install Claude Code, Pi or Codex on machine `name`: {tool, state: "working" | "done" | "failed", text} while it runs and after. */
const machInstalls = new Map();
async function machInstall(name, tool) {
  if (machInstalls.get(name)?.state === "working") return;
  machInstalls.set(name, { tool, state: "working" });
  renderMain();
  try {
    const text = await invoke("machine_install", { name, tool });
    machInstalls.set(name, { tool, state: "done", text });
  } catch (e) { machInstalls.set(name, { tool, state: "failed", text: String(e) }); }
  renderMain();
  // Checked again: the agent shows as there, and Cue's hooks (Pi's extension) go on with it.
  await checkMachine(name);
}

/** Check machine `name`; when it needs you once (not plainly out of reach), open Terminal there and watch. */
async function machFirstConnection(name) {
  const st = await checkMachine(name);
  if (!st || st.ok || !st.needs_login) return st;
  return machLogin(name);
}
/** `ssh` in a Terminal tab for machine `name`, then a check every 3 s for 2 minutes until it answers. */
async function machLogin(name) {
  try { await invoke("machine_login", { name }); } catch (e) { toast(`Couldn't open Terminal: ${e}`); return; }
  machLogins.set(name, "waiting");
  renderMain();
  await watchLogin(name);
  machLogins.set(name, machineState.get(name)?.ok ? "done" : "gave-up");
  renderMain();
}

/** New machine → Connect: add it (Cue needs it added to reach it), then its first connection. One at a time: a second
 *  Connect (leaving the field, then the button) waits for the first. */
function machConnect() {
  const w = machWin;
  if (!w) return Promise.resolve();
  if (!w.connecting) w.connecting = machConnectNow(w).finally(() => { w.connecting = null; });
  return w.connecting;
}
async function machConnectNow(w) {
  const f = w.form, host = f.host.trim();
  if (!host) return;
  let name = w.adding;
  try {
    if (w.adding) {
      if ((machinesList || []).find((x) => x.name === w.adding)?.host === host) return;
      const m = await invoke("machine_set", { name: w.adding, changes: { host } });
      machinesList = (machinesList || []).map((x) => (x.name === m.name ? m : x));
      machLogins.delete(m.name);
    } else {
      const m = await invoke("machine_add", { host, name: "", label: f.label.trim() || null, folder: f.folder.trim() || null, trust: !!f.trust });
      machinesList = [...(machinesList || []), m];
      // The window was closed while it was being added: that's Cancel, so it goes again.
      if (machWin !== w) return machRemove(m.name).then(renderMain);
      name = m.name;
      w.adding = m.name;
    }
  } catch (e) { return toast(`Couldn't: ${e}`); }
  renderMain();
  if (name) machFirstConnection(name);
}
/** Add <name>: what you typed saved, and the window on the machine. */
async function machAdd() {
  const w = machWin, f = w.form;
  await machConnect();
  if (!w.adding) return;
  try {
    const m = await invoke("machine_set", { name: w.adding, changes: { label: f.label.trim(), folder: f.folder.trim(), trust: !!f.trust && !!f.folder.trim() } });
    machinesList = (machinesList || []).map((x) => (x.name === m.name ? m : x));
    toast(`Added ${machName(m.name)}`);
    w.onAdded?.(m.name);
    if (machWin === w) { w.pick = m.name; w.adding = null; }
  } catch (e) { toast(`Couldn't: ${e}`); }
  renderMain();
}
/** A field of an added machine, saved as you leave it. A new address runs the first connection again. */
async function machSaveField(name, key, value) {
  const m = (machinesList || []).find((x) => x.name === name);
  if (machWin?.edits) delete machWin.edits[key];
  if (!m) return;
  const was = key === "label" ? m.label || "" : key === "trust" ? !!m.trust : m[key] || "";
  if (was === value) return renderMain();
  try {
    const changes = { [key]: value };
    // A new folder is never trusted by itself: trust stays with the folder it was given for.
    if (key === "folder" && m.trust) changes.trust = false;
    const got = await invoke("machine_set", { name, changes });
    machinesList = (machinesList || []).map((x) => (x.name === name ? got : x));
    if (key === "host") { machLogins.delete(name); machFirstConnection(name); }
  } catch (e) { toast(`Couldn't save it: ${e}`); }
  renderMain();
}
async function machRemove(name) {
  try {
    await invoke("machine_remove", { name });
    machinesList = (machinesList || []).filter((m) => m.name !== name);
    machineState.delete(name);
    machLogins.delete(name);
    toast(`Removed ${machName(name)}`);
  } catch (e) { toast(`Couldn't: ${e}`); }
}

function machWinAct(act) {
  const w = machWin;
  if (act === "close" || act === "scrim") return machWinClose();
  if (act === "new") { w.pick = null; w.removing = false; renderMain(); return queueMicrotask(() => document.getElementById("mw-host")?.focus()); }
  if (act === "connect") return machConnect();
  if (act === "add") return machAdd();
  if (act === "cancel") {
    const gone = w.adding;
    w.adding = null; w.form = { host: "", label: "", folder: "", trust: false };
    return gone ? machRemove(gone).then(renderMain) : renderMain();
  }
  if ((act === "cap-less" || act === "cap-more") && w.pick !== null) return machCapStep(w.pick, act === "cap-more" ? 1 : -1);
  const name = w.pick === null ? w.adding : w.pick;
  if (!name) return;
  if (act === "check") return checkMachine(name);
  if (act === "login") return machLogin(name);
  if (act.startsWith("install-")) return machInstall(name, act.slice("install-".length));
  if (act === "remove") { w.removing = true; return renderMain(); }
  if (act === "remove-no") { w.removing = false; return renderMain(); }
  if (act === "remove-yes") { w.removing = false; w.pick = ""; return machRemove(name).then(renderMain); }
  if (act === "trust") {
    if (w.pick === null) { w.form.trust = !w.form.trust; return renderMain(); }
    const m = (machinesList || []).find((x) => x.name === name);
    return machSaveField(name, "trust", !m?.trust);
  }
}

// ---------- The machine dropdown (step 2 puts it in New session, New Desk and Desk settings) ----------

/** Each dropdown on screen by its id: what it was drawn with. */
const machPickers = new Map();
/** The id of the dropdown that's open, or null. */
let machPickOpen = null;

function machinePick(o) {
  const cfg = { includeMac: true, exclude: [], placeholder: "", ...o };
  machPickers.set(cfg.id, cfg);
  const v = cfg.value, open = machPickOpen === cfg.id;
  const shownHtml = v == null ? `<span class="mp-ph">${esc(cfg.placeholder || "Pick a machine")}</span>` : `${machDotHtml(machineStateOf(v).dot)}<span class="mp-name">${esc(machLabelOf(v))}</span>`;
  const closedHtml = `<button type="button" class="nf-in mp-btn" data-mp-toggle aria-haspopup="listbox" aria-expanded="${open ? "true" : "false"}">${shownHtml}<span class="grow"></span><span aria-hidden="true">▾</span></button>`;
  return `<span class="mp" data-mp="${esc(cfg.id)}">${closedHtml}${open ? machPickListHtml(cfg) : ""}</span>`;
}
function machPickListHtml(cfg) {
  const names = [...(cfg.includeMac ? [""] : []), ...(machinesList || []).map((m) => m.name)].filter((n) => !cfg.exclude.includes(n));
  const rowHtml = (n) => {
    const s = machineStateOf(n), on = cfg.value === n;
    const sub = cfg.line?.(n) || (s.running ? `${s.word} · ${s.running} running` : s.word);
    const editHtml = n ? `<button type="button" class="btn small" data-mp-edit="${esc(n)}">Edit</button>` : "";
    return `<div class="mp-row${on ? " on" : ""}${s.dot === "off" ? " off" : ""}" role="option" aria-selected="${on ? "true" : "false"}" data-mp-pick="${esc(n)}">${machDotHtml(s.dot)}<span class="mw-li-t"><span class="mw-li-n">${esc(machLabelOf(n))}</span><span class="mw-li-s">${esc(sub)}</span></span>${editHtml}</div>`;
  };
  // An extension that adds a place to run (a new container, say) is offered here too; its panel opens (extensions.js).
  const extHtml = typeof extPanels === "function" ? extPanels().filter((x) => x.add).map((x) => `<button type="button" class="mp-add" data-xw="${esc(x.name)}">${esc(x.add)}…</button>`).join("") : "";
  return `<div class="mp-pop" role="listbox">${names.map(rowHtml).join("")}<div class="mp-foot"><button type="button" class="mp-add" data-mp-add>Add a machine…</button>${extHtml}</div></div>`;
}
/** Redraw dropdown `id` in place, as it was drawn last. */
function machPickRedraw(id) {
  const cfg = machPickers.get(id), el = document.querySelector(`[data-mp="${CSS.escape(id)}"]`);
  if (cfg && el) el.outerHTML = machinePick(cfg);
}
function machPickShut() {
  const was = machPickOpen;
  machPickOpen = null;
  if (was != null) machPickRedraw(was);
}

/** A click in a dropdown: open or shut it, pick a row, Edit a machine, or add one. Returns whether it was one. */
function machPickClick(e) {
  const box = e.target.closest?.("[data-mp]");
  if (!box) { if (machPickOpen != null) machPickShut(); return false; }
  e.stopPropagation();
  const id = box.dataset.mp, cfg = machPickers.get(id);
  if (!cfg) return true;
  const edit = e.target.closest("[data-mp-edit]");
  if (edit) { machPickShut(); openMachines(edit.dataset.mpEdit); return true; }
  if (e.target.closest("[data-mp-add]")) { machPickShut(); openMachines(undefined, (n) => cfg.onPick?.(n)); return true; }
  const pick = e.target.closest("[data-mp-pick]");
  if (pick) { machPickShut(); cfg.onPick?.(pick.dataset.mpPick); return true; }
  if (e.target.closest("[data-mp-toggle]")) {
    const was = machPickOpen;
    machPickOpen = was === id ? null : id;
    if (was != null && was !== id) machPickRedraw(was);
    if (machPickOpen === id && machinesList === null) loadMachines();
    machPickRedraw(id);
  }
  return true;
}

if (typeof window !== "undefined") {
  document.addEventListener("click", (e) => {
    if (e.target.closest?.("[data-mw-open]")) { e.stopPropagation(); return openMachines(); }
    if (machPickClick(e)) return;
    if (!machWin) return;
    const pick = e.target.closest?.("[data-mw-pick]");
    if (pick) { e.stopPropagation(); machWin.pick = pick.dataset.mwPick; machWin.removing = false; machWin.edits = {}; machWin.allOpen = false; return renderMain(); }
    const b = e.target.closest?.("[data-mw]:not([data-mw=scrim])") || (e.target.dataset?.mw === "scrim" ? e.target : null);
    if (!b || b.disabled) return;
    e.stopPropagation();
    machWinAct(b.dataset.mw);
  });
  // "All N sessions there" stays open through a redraw (any session's change draws the window again). Kept from the
  // click itself: "toggle" comes a task later, and a redraw in between closed the list you'd just opened.
  document.addEventListener("click", (e) => {
    const sm = machWin && e.target.closest?.(".mw-d .mw-run-all > summary");
    if (sm) machWin.allOpen = !sm.parentElement.open;
  }, true);
  // The new machine's fields are kept as you type; an added one's save as you leave each.
  document.addEventListener("input", (e) => {
    const f = machWin && e.target.closest?.(".mw-d [data-mw-f]");
    if (!f) return;
    if (f.dataset.mwF === "label") machCapField(f);
    if (f.dataset.mwF === "label") machNameShown(f.value, machWin.pick || machWin.form.host.trim());
    if (machWin.pick !== null) { (machWin.edits ||= {})[f.dataset.mwF] = f.value; return; }
    machWin.form[f.dataset.mwF] = f.value;
    // A new machine's Name is filled in from its address as you type it (machFirstWord), till you type a name yourself.
    if (f.dataset.mwF === "label") machWin.form.labelTyped = !!f.value;
    if (f.dataset.mwF === "host" && !machWin.form.labelTyped) {
      const label = machFirstWord(f.value.trim()), box = document.getElementById("mw-label");
      machWin.form.label = label;
      if (box) box.value = label;
      machNameShown(label, f.value.trim());
    }
    const add = document.querySelector('.mw-d [data-mw="add"]'), go = document.querySelector('.mw-d [data-mw="connect"]');
    for (const b of [add, go]) if (b) b.disabled = !machWin.form.host.trim();
    if (add) add.textContent = `Add ${machWin.form.label.trim() || machWin.form.host.trim().replace(/^[^@]*@/, "") || "machine"}`;
  });
  document.addEventListener("change", (e) => {
    const f = machWin && e.target.closest?.(".mw-d [data-mw-f]");
    if (!f) return;
    const key = f.dataset.mwF;
    if (machWin.pick === null) {
      if (key === "host" && f.value.trim()) machConnect();
      else if (key === "folder") renderMain();
      return;
    }
    if (machWin.pick) machSaveField(machWin.pick, key, f.value.trim());
  });
  document.addEventListener("keydown", (e) => {
    // Esc shuts just the open dropdown: nothing under it (New Desk, Desk settings, + New) sees this one.
    if (e.key !== "Escape" || machPickOpen == null) return;
    // Its view may have closed without a click (the form started or shut): then it's just forgotten, and Esc goes on.
    if (!document.querySelector(`[data-mp="${CSS.escape(machPickOpen)}"] .mp-pop`)) { machPickOpen = null; return; }
    e.preventDefault(); e.stopImmediatePropagation(); machPickShut();
  }, true);
}
