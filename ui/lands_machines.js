"use strict";
// Cue UI: Desk settings → Where does work run? → its machines and Lands on (lands.js draws the screen and saves it).
// Machines are picked with the one machine dropdown (machines.js machinePick, #1480 option E); they're added and
// edited only in the Machines window.

/** The Desk's machines (#597, #661, #711, #938, #1480): a row per machine new items start on (several share them
 *  out, the one with fewest at work first): its whole name, the folder of the project's clone there, how many of the
 *  Desk's items may work there at once (This Mac's is the Desk's Items at once, #798). "Add a machine" under them.
 *  Only when Cue has a machine. */
function landsMach() {
  const m = lands.mach;
  if (!m) return "";
  const ms = deskOf(lands.desk)?.machines?.machines || [];
  const range = deskOf(lands.desk)?.machines?.at_once || {}, min = range.min ?? 0, max = range.max ?? 9;
  const l = deskOf(lands.desk)?.lands, lo = l?.at_once?.min ?? 0, hi = l?.at_once?.max ?? 9;
  const step = (k, a, b, attrs, label) => `<div class="ld-step ld-mach-n"><button class="btn" ${attrs(-1)} aria-label="Fewer at once on ${esc(label)}"${k <= a ? " disabled" : ""}>−</button><b class="ld-n">${k}</b><button class="btn" ${attrs(1)} aria-label="More at once on ${esc(label)}"${k >= b ? " disabled" : ""}>+</button></div>`;
  if (typeof machinesList !== "undefined" && machinesList === null) loadMachines();
  // A table (#1354, #1480 option E): the machines in use, each with its state, Edit (the Machines window) and × to
  // take it off this Desk (not the last one), the project's folder there, how many at once.
  const many = m.list.length > 1;
  const row = (key, label, folder, count, n) => {
    const editHtml = key ? `<button type="button" class="btn small" data-ld-mach-edit="${esc(key)}">Edit</button>` : "";
    const offHtml = many ? `<button type="button" class="ld-mach-x" data-ld-mach-off="${esc(key)}" aria-label="Take ${esc(label)} off this Desk">×</button>` : "";
    // At 0 (#1667): it takes no new items, said under its name.
    const noneHtml = n === 0 ? `<span class="ld-mach-none">Takes no new items</span>` : "";
    return `<div class="ld-mach-row" role="row"><span class="ld-mach-tick" role="cell">${machDotHtml(machineStateOf(key).dot)}<span class="ld-mach-name">${esc(label)}</span>${editHtml}${offHtml}${noneHtml}</span><span class="ld-mach-f" role="cell">${folder}</span><span class="ld-mach-c" role="cell">${count}</span></div>`;
  };
  const d = deskOf(lands.desk);
  const macFolder = d?.folder || l?.folder || "";
  const labelOf = (n) => { const x = ms.find((y) => y.name === n); return x ? x.full || x.label : machName(n); };
  const rows = m.list.map((n) => {
    if (!n) return row("", "This Mac", macFolder ? `<span class="ld-mono ld-mach-path">${esc(macFolder)}</span>` : "", step(lands.set.at_once, lo, hi, (by) => `data-ld="${by < 0 ? "less" : "more"}"`, "This Mac"), lands.set.at_once);
    const name = labelOf(n), k = m.at[n] ?? 3;
    const folder = `<input class="ld-cmd ld-folder ld-mach-folder" type="text" spellcheck="false" aria-label="Folder of the project on ${esc(name)}" placeholder="e.g. ~/code/project" data-ld-folder="${esc(n)}" value="${esc(m.folders[n] || "")}">`;
    return row(n, name, folder, step(k, min, max, (by) => `data-ld-mach-n="${esc(n)}" data-ld-by="${by}"`, name), k);
  }).join("");
  // Under them: the one machine dropdown, its machines not in use yet (This Mac too when it isn't).
  const line = (n) => { const f = (machinesList || []).find((x) => x.name === n)?.folder; return `${machineStateOf(n).word}${f ? ` · ${f}` : ""}`; };
  const addHtml = `<div class="ld-mach-add">${machinePick({ id: "ld-mach-add", value: null, placeholder: "Add a machine", includeMac: !m.list.includes(""), exclude: m.list.filter(Boolean), onPick: landsMachAdd, line })}</div>`;
  const headHtml = `<div class="ld-mach-row ld-mach-head" role="row"><span role="columnheader">Machine</span><span role="columnheader">Project folder there</span><span role="columnheader">At once</span></div>`;
  const waitHtml = m.list.some((n) => n && !(m.folders[n] || "").trim()) ? `<div class="ld-hint ld-mach-wait">Type the project's folder on a machine added and it's saved.</div>` : "";
  return `<div class="ld-q" data-ld-sec="machine"${landsLitHtml("mach")}><div class="ld-hint">New items start on these machines, the one with the fewest at work first; more wait their turn.</div><div class="ld-mach-list" role="table" aria-label="Machines">${headHtml}${rows}</div>${addHtml}${waitHtml}</div>`;
}
/** The machines in use in their order: This Mac first, then Cue's machines as it lists them. */
function landsMachOrder(list) {
  const known = ["", ...(deskOf(lands.desk)?.machines?.machines || []).map((x) => x.name), ...((typeof machinesList !== "undefined" && machinesList) || []).map((x) => x.name)];
  return [...new Set(known)].filter((n) => list.includes(n));
}
/** A machine picked under Desk settings → Machines: on this Desk now. Its project folder starts as the machine's
 *  own folder and the project's folder name, when the machine has a folder; you can change it. */
function landsMachAdd(name) {
  const m = lands?.mach;
  if (!m || m.list.includes(name)) return;
  m.list = landsMachOrder([...m.list, name]);
  if (name && !(m.folders[name] || "").trim()) {
    const own = ((typeof machinesList !== "undefined" && machinesList) || []).find((x) => x.name === name)?.folder?.replace(/\/+$/, "");
    const d = deskOf(lands.desk), base = (d?.folder || d?.lands?.folder || "").replace(/\/+$/, "").split("/").pop();
    if (own && base) m.folders[name] = `${own}/${base}`;
  }
  landsAuto();
  // No folder to start from: its box, ready to type in.
  const f = name && !(m.folders[name] || "").trim() && document.querySelector(`.ld-dialog [data-ld-folder="${CSS.escape(name)}"]`);
  if (f) f.focus();
}
/** Lands on (#1020): the machine each item goes onto main on, and its steps after landing run on; sessions on any
 *  other machine start from its latest main, which Cue sends there itself. This Mac, or a machine the Desk has a
 *  folder on. Only when Cue has a machine. */
function landsOnRow() {
  const d = deskOf(lands.desk), ms = d?.machines?.machines || [];
  if (!ms.length && !lands.landsOn) return "";
  const def = d?.machines?.lands_on_default ?? "";
  // The one machine dropdown (#1480), limited to This Mac and the Desk's machines that have its folder saved.
  const ok = new Set(ms.filter((m) => m.folder || m.name === lands.landsOn).map((m) => m.name));
  const all = [...ms.map((m) => m.name), ...((typeof machinesList !== "undefined" && machinesList) || []).map((m) => m.name)];
  const line = (n) => `${machineStateOf(n).word}${n === def ? " · its folder's" : ""}`;
  const sel = machinePick({ id: "ld-lands-on", value: lands.landsOn || "", exclude: all.filter((n) => !ok.has(n)), onPick: landsOnPicked, line });
  const help = "Where each item goes onto main and its steps after landing run. Sessions on other machines start from its latest main, sent there directly.";
  return `<div data-ld-sec="lands-on"${landsLitHtml("landsOn")}>${landsRow("Lands on", help, sel)}</div>`;
}
/** Lands on picked. A machine just added from its dropdown has no folder of this project yet: it joins the Desk's
 *  machines above, for its folder, and Lands on stays until that's saved. */
function landsOnPicked(name) {
  if (!lands) return;
  const has = !name || (deskOf(lands.desk)?.machines?.machines || []).some((m) => m.name === name && m.folder);
  if (!has) return landsMachAdd(name);
  lands.landsOn = name;
  landsAuto();
}
/** Lead runs on (#1719): the machine this Desk's lead runs on, for a Desk whose folder is on this Mac. Its items,
 *  landing and Inbox stay here. Picking another place asks for the project's copy there (the one known filled in);
 *  Move the lead starts a new lead there, sent the last one's last reply. Only when Cue has a machine. */
function leadOnRowHtml() {
  const d = deskOf(lands.desk), ms = (typeof machinesList !== "undefined" && machinesList) || [];
  if (!d || d.machine || (!ms.length && !d.lead_machine)) return "";
  const now = d.lead_machine || "", v = lands.leadPick ?? now;
  const sel = machinePick({ id: "ld-lead-on", value: v, onPick: leadOnPicked });
  const known = (d.machines?.machines || []).find((m) => m.name === v)?.folder || "";
  const away = d.stand_in?.sid ? ` A lead on this Mac stands in now: ${esc(machLabelOf(d.stand_in.machine))} is away.` : "";
  const help = `Where this Desk's lead runs. Its items, landing and Inbox stay on this Mac; if that machine goes offline or its disk fills, a lead here stands in until it's back.${away}`;
  const moving = v !== now;
  const thereHtml = moving && v ? `<input class="nf-in" data-ld-lead-folder spellcheck="false" autocomplete="off" placeholder="~/path/to/the project there" value="${esc(lands.leadFolder ?? known)}"/>` : "";
  const extra = moving ? `<div class="ld-lead-go">${thereHtml}<button type="button" class="btn small" data-ld-lead-go${lands.leadBusy ? " disabled" : ""}>${lands.leadBusy ? "Moving…" : "Move the lead"}</button></div>` : "";
  const rowHtml = landsRow("Lead runs on", help, sel, extra);
  return `<div data-ld-sec="lead-on">${rowHtml}</div>`;
}
function leadOnPicked(name) {
  if (!lands) return;
  lands.leadPick = name || "";
  lands.leadFolder = undefined;
  renderMain();
}
/** Move the lead: a new lead where it was picked, then the screen as it is. */
async function leadOnMove() {
  const d = deskOf(lands?.desk);
  if (!d || lands.leadBusy) return;
  const folder = document.querySelector(".ld-dialog [data-ld-lead-folder]")?.value.trim() || "";
  lands.leadFolder = folder;
  lands.leadBusy = true;
  renderMain();
  try {
    const r = await invoke("desk_set_lead_machine", { project: d.id || lands.desk, machine: lands.leadPick || "", folder });
    // Claude Code hasn't been trusted in that folder there (#2106): Cue asks you in the lead's chat; nothing moved yet.
    if (r?.asked) toast(`Cue asks you in the lead's chat whether to trust ${r.asked} there. The lead moves only on your yes.`);
    lands.leadPick = undefined;
    lands.leadFolder = undefined;
  } catch (e) { toast(`Couldn't move the lead: ${e}`); }
  if (lands) lands.leadBusy = false;
  renderMain();
}
// What you type in the copy's box is kept across redraws.
document.addEventListener("input", (e) => {
  if (lands && e.target.matches?.(".ld-dialog [data-ld-lead-folder]")) lands.leadFolder = e.target.value;
});
document.addEventListener("click", (e) => {
  if (!e.target.closest?.(".ld-dialog [data-ld-lead-go]")) return;
  e.stopPropagation();
  leadOnMove();
}, true);
