"use strict";
/** A Desk's settings (#381): how work lands (desk/lands.rs: where a Desk item works, how it lands, its check, what
 *  follows, push, and how many at once), its machines, Ask me before and old working folders. Opened from the Desk
 *  header's Settings (#417). Since #1354 (option D of #1351) six plain questions run down the side, each with its
 *  answer in a few words, and the one picked shows its choices on the right; on a phone the questions are a list and
 *  each opens on its own. Each change saves at once, with Undo; one that sends work off this Mac asks Yes first. A box
 *  at the foot tells the Desk's lead what to change, and a change the lead saves opens its question, the new choice
 *  lit, with Undo. A Desk's `lands` (desk_view) has the setting now, its parts with each choice's words and whether it
 *  can be picked, and why when the folder decides it. Kept in Cue's own settings, never in the project. */
let lands = null;   // { desk, q, set: { where, how, check, after, push, at_once, check_steps, after_steps }, steps, ab, was, busy, undo, lit, old }
// `was`: the settings as last saved ({ set, steps, ticks, mach, model, landsOn, ways }), to tell what you changed;
// `sig`: the Desk's saved settings as last seen, to notice a change made elsewhere (the lead); `undo`: the last change,
// { words, snap } (put `snap` back) or { words, id } (the lead's, desk_lands_undo); `lit`: the settings it changed.
// Remove old working folders (#397, desk/hub/landing/copies.rs): looked at when you press it, listed with their size, removed
// on a second press. `old`: null, { looking }, { list: { copies, kb } }, or { removing }.

/** A Desk's one settings line (#417, #447), under its counts at the top left: where its finished work goes (#1258, the
 *  second of its three lines), then one "Settings" that opens this screen. Without the lines, what it asks before and
 *  how its work lands, as before. Only on a Desk run by a lead. */
function deskSettingsLine(d) {
  if (!d?.lead || !(d.lands || d.ask_before?.project)) return "";
  const l = d.lands, ab = d.ask_before;
  const open = l ? `data-lands-change="${esc(d.id || d.project)}"` : `data-ab-change="${esc(ab.project)}"`;
  const btnHtml = `<button class="dk-ab-change" ${open}>Settings</button>`;
  const goes = l?.lines?.[1];
  if (goes) return `<span class="dk-ab"><span class="dk-ab-words">${esc(goes)}</span><span class="dk-ab-sep"> · </span>${btnHtml}</span>`;
  // Pushing to main is said once, by the push choice, when the Desk has one (#692).
  const push = l?.set?.push, skip = push ? ["main"] : [];
  const asks = ab?.project ? askBeforeWords(ab, skip) : "";
  const sends = LANDS_PUSH_WORDS[push] || "";
  const askWords = asks ? (asks === "nothing" ? (sends ? "" : "Asks nothing first") : `Asks before ${asks}`) : "";
  // Landing on another machine (#1020) is said; This Mac, the usual, isn't.
  const on = d.machines?.lands_on ? `lands on ${d.machines.lands_on_label || d.machines.lands_on}` : "";
  const words = [sends, askWords, l?.summary ? `lands in ${l.summary}` : "", on].filter(Boolean).join(" · ");
  const said = words ? `<span class="dk-ab-words">${esc(words[0].toUpperCase() + words.slice(1))}</span><span class="dk-ab-sep"> · </span>` : "";
  return `<span class="dk-ab">${said}${btnHtml}</span>`;
}
/** The push choice in a Desk's header line (#692). */
const LANDS_PUSH_WORDS = { after: "Sends to GitHub right away", ask: "Asks before sending to GitHub", never: "Doesn't send to GitHub" };
/** The six questions down the side (#1354, option D of #1351). */
const LD_QS = [["run", "Where does work run?"], ["check", "How is it checked?"], ["land", "How does it land?"], ["after", "What happens after?"], ["stop", "When does it stop for you?"], ["crew", "Crew"]];
/** The question each setting is under (crew_… under Crew): a change to it, the lead's too, opens that one. */
const LD_Q_OF = { where: "run", waits: "run", at_once: "run", mach: "run", model: "run", landsOn: "run", tests: "check", check: "check", check_steps: "check", how: "land", onto: "land", ways: "land", way_name: "land", way_default: "land", after: "after", after_steps: "after", after_when: "after", push: "after", ask: "stop" };
const landsQOf = (k) => LD_Q_OF[k] || (k.startsWith("crew_") ? "crew" : "");
/** The question looked at last: it opens next time, as Settings keeps its own tab. */
let landsQLast = "run";
/** A window as narrow as a phone's: the questions are a list, and each opens on its own with a way back. */
const landsNarrow = () => window.innerWidth <= 640;
/** The project Desk `d`'s Ask me before is kept for. */
const landsProject = (d) => d.ask_before?.project || d.workspace_project || d.lands?.project;
/** Desk `d`'s settings as saved, as the screen edits them. */
function landsRead(d) {
  const l = d.lands, project = landsProject(d);
  // Your own steps, one per line while you edit them.
  const steps = { check: (l.set.check_steps || []).join("\n"), after: (l.set.after_steps || []).join("\n") };
  // Pushing to main isn't an Ask me before row here: the push row says what happens (#692). Sessions never push main
  // themselves, so it stays asked; saving keeps it so (landsSaveAsk adds it).
  const now = project && askBeforeKinds().length ? [...askBeforeNow(project)] : null;
  const ab = now ? { project, ticks: now, more: false } : null;
  // Where its new sessions start (#597): this Mac and the machines you ticked (#661, its new items spread over them),
  // each machine with the folder of the Desk's clone there and how many of its items may work there at once (#711).
  const ms = d.machines?.machines || [];
  const picked = (d.machines?.picked || [d.machines?.machine || ""]).filter((n) => !n || ms.some((m) => m.name === n));
  const mach = ms.length ? { list: picked.length ? picked : [""], folders: Object.fromEntries(ms.map((m) => [m.name, m.folder || ""])), at: Object.fromEntries(ms.map((m) => [m.name, m.at_once || 3])) } : null;
  // The machine its work lands on (#1020): "" for This Mac.
  const m = ldfInit({ set: { ...l.set }, steps, ab, mach, model: d.model || "default", landsOn: d.machines?.lands_on ?? "", edit: {} });
  m.ways = ldwInit(l);
  return m;
}
/** A copy of what model `a` has now, to compare and to put back. */
const landsWas = (a) => landsWasCopy({ ...a, ticks: a.ab ? a.ab.ticks : null });
/** A copy of saved settings `w` (landsWas). */
const landsWasCopy = (w) => ({ ways: ldwCopy(w.ways), set: { ...w.set }, steps: { ...w.steps }, ticks: w.ticks ? [...w.ticks] : null, mach: w.mach ? { list: [...w.mach.list], folders: { ...w.mach.folders }, at: { ...w.mach.at } } : null, model: w.model, landsOn: w.landsOn });
/** Saved settings `w` put on the screen (Undo, a No, a change made elsewhere). */
function landsPut(a, w) {
  a.set = { ...w.set }; a.steps = { ...w.steps }; a.ways = ldwCopy(w.ways); a.model = w.model; a.landsOn = w.landsOn;
  if (a.ab && w.ticks) a.ab.ticks = [...w.ticks];
  a.mach = w.mach ? { list: [...w.mach.list], folders: { ...w.mach.folders }, at: { ...w.mach.at } } : null;
  a.afterMode = ldfOneDeploy(a.steps.after) != null ? "deploy" : "command";
  a.ontoOpen = !!a.set.onto;
  a.edit = {};
}
/** Desk `d`'s saved settings in one string: when it changes and the screen didn't change it, someone else did. */
function landsSig(d) {
  const l = d?.lands || {}, m = d?.machines || {}, project = d && landsProject(d);
  const ticks = project && askBeforeKinds().length ? askBeforeNow(project) : null;
  return JSON.stringify([l.set ?? null, l.ways ?? null, l.way_default ?? null, m.picked ?? null, (m.machines || []).map((x) => [x.name, x.folder || "", x.at_once || 0]), d?.model || "", m.lands_on ?? "", ticks]);
}
/** The settings that differ between saved copies `x` and `y` (landsWas): a set's key, "ways", "mach", "model",
 *  "landsOn" or "ask". */
function landsDiff(x, y) {
  const a = { ...landsOut(x.set, x.steps), ...ldwOut(x.ways) }, b = { ...landsOut(y.set, y.steps), ...ldwOut(y.ways) };
  const keys = [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((k) => JSON.stringify(a[k] ?? null) !== JSON.stringify(b[k] ?? null));
  const ws = ["ways", "way_name", "way_default"], out = keys.filter((k) => !ws.includes(k));
  if (keys.some((k) => ws.includes(k))) out.push("ways");
  const mach = (w) => JSON.stringify(w.mach && [w.mach.list, Object.fromEntries(w.mach.list.filter(Boolean).map((n) => [n, (w.mach.folders[n] || "").trim()])), w.mach.at]);
  if (mach(x) !== mach(y)) out.push("mach");
  if ((x.model || "default") !== (y.model || "default")) out.push("model");
  if ((x.landsOn || "") !== (y.landsOn || "")) out.push("landsOn");
  if (JSON.stringify([...(x.ticks || [])].sort()) !== JSON.stringify([...(y.ticks || [])].sort())) out.push("ask");
  return out;
}
/** Settings `keys` in a few words, as the Undo line says them: the choice now for a question's row. */
function landsSaid(a, keys) {
  const names = { mach: "Machines", model: "The model", landsOn: "Lands on", ask: "Stop and ask", ways: "Ways to land", check_steps: "Its steps", after_steps: "Its steps", at_once: "At once", crew_at_once: "Crew at once", crew_rounds: "Fix rounds" };
  // Steps changed with their choice are said by the choice.
  const said = keys.filter((k) => !(k === "check_steps" && keys.includes("check")) && !(k === "after_steps" && keys.includes("after"))).map((k) => {
    if (names[k]) return names[k];
    if (k === "onto") return ldfOntoOn(a) ? `On ${a.set.onto.trim()}` : "On main";
    return ldfPart(a, k).choices.find((c) => c.key === ldfNow(a, k))?.label || "";
  }).filter(Boolean);
  return [...new Set(said)].join(", ");
}
/** Open Desk `desk`'s settings on question `q` ("ask": When does it stop for you?), else the one looked at last. */
function landsChange(desk, q) {
  const d = deskOf(desk);
  if (!d?.lands) return;
  const at = q === "ask" ? "stop" : LD_QS.some(([k]) => k === q) ? q : landsQLast;
  lands = { desk, ...landsRead(d), q: at, listOnly: !q && landsNarrow(), askOpen: true, confirm: "", undo: null, lit: null };
  lands.was = landsWas(lands);
  // Where items worked when it opened, to say what happens to open ones once that's changed.
  lands.whereAtOpen = lands.set.where;
  lands.sig = landsSig(d);
  lands.seen = new Set(d.lands_undo || []);
  landsPlanRead(lands);
  renderMain();
}
/** A change saved elsewhere while the screen is open (the lead's, your yes on its card): shown at once, its question
 *  opened, what changed lit, with Undo. Waits while you're changing something here. */
function landsOutside(d) {
  const a = lands, sig = landsSig(d);
  if (sig === a.sig || a.busy || a.stepEd || a.confirm || landsChanged(a)) return;
  a.sig = sig;
  const before = a.was, ids = d.lands_undo || [], seen = a.seen || new Set(ids);
  const fresh = landsRead(d);
  landsPut(a, landsWas(fresh));
  a.was = landsWas(a);
  const keys = landsDiff(before, a.was), id = ids.filter((x) => !seen.has(x)).pop() || "";
  a.seen = new Set(ids);
  // Undone just now: put back quietly.
  if (!keys.length || Date.now() < (a.quiet || 0)) return;
  a.q = landsQOf(keys[0]) || a.q;
  a.listOnly = false;
  a.lit = new Set(keys);
  a.undo = { words: `${id ? "The lead changed it" : "Changed"}: ${landsSaid(a, keys)}`, id, snap: before };
  landsPlanRead(a);
}
/** How work lands as it's saved: your own steps go with a part only when that part is "Your own steps". */
function landsOut(set, steps) {
  const out = { ...set };
  delete out.check_steps;
  delete out.after_steps;
  for (const k of ["check", "after"]) if (out[k] === "command") out[`${k}_steps`] = (steps[k] || "").split("\n").map((x) => x.trim()).filter(Boolean);
  // Deploy it or Run my steps with nothing typed: nothing runs once it's on main, so it's saved as Nothing.
  if (out.after === "command" && !out.after_steps.length) { out.after = "nothing"; delete out.after_steps; }
  return out;
}
const landsSame = (x, y) => JSON.stringify(Object.keys({ ...x, ...y }).sort().map((k) => [k, x[k] ?? null])) === JSON.stringify(Object.keys({ ...x, ...y }).sort().map((k) => [k, y[k] ?? null]));
/** What you changed on the screen and haven't saved: how work lands, Ask me before. */
const landsSetChanged = (a) => !landsSame({ ...landsOut(a.set, a.steps), ...ldwOut(a.ways) }, { ...landsOut(a.was.set, a.was.steps), ...ldwOut(a.was.ways) });
const landsAskChanged = (a) => !!a.ab && [...a.ab.ticks].sort().join() !== [...a.was.ticks].sort().join();
const landsModelChanged = (a) => (a.model || "default") !== (a.was.model || "default");
const landsMachChanged = (a) => !!a.mach && (a.mach.list.join("\n") !== a.was.mach.list.join("\n") || a.mach.list.some((n) => !!n && (a.mach.folders[n] || "").trim() !== (a.was.mach.folders[n] || "").trim()) || Object.keys(a.mach.at).some((n) => a.mach.at[n] !== a.was.mach.at[n]));
const landsOnChanged = (a) => !!a && a.landsOn !== a.was.landsOn;
const landsChanged = (a) => !!a && (landsSetChanged(a) || landsAskChanged(a) || landsMachChanged(a) || landsModelChanged(a) || landsOnChanged(a));
/** Where an item works changed while items are open: what happens to them, said under it. An item already started
 *  keeps the folder it has (desk/hub/landing/trees.rs gives a copy only as an item starts working). */
function landsWhereNote() {
  const was = lands.whereAtOpen, now = lands.set.where;
  if (was === now) return "";
  const open = (deskOf(lands.desk)?.items || []).filter((i) => !["done", "dropped"].includes(i.state));
  if (!open.length) return "";
  const started = open.filter((i) => !["new", "queued"].includes(i.state)).length, waiting = open.length - started;
  const parts = [];
  if (started) parts.push(`${started} already started ${started === 1 ? "stays where it is and lands" : "stay where they are and land"} from there`);
  if (waiting) parts.push(`${waiting} not started yet ${now === "copy" ? (waiting === 1 ? "works in its own copy when it starts" : "work in their own copies when they start") : (waiting === 1 ? "works in the shared folder when it starts" : "work in the shared folder when they start")}`);
  return `<div class="ld-move" data-ld-move>${open.length} ${open.length === 1 ? "item is" : "items are"} open: ${parts.join("; ")}.</div>`;
}
/** The Desk whose settings show Ask me before for `project`, if any. */
const landsDeskFor = (project) => (state.desk?.projects || []).find((d) => d.lead && d.lands && (d.ask_before?.project || d.workspace_project || d.lands.project) === project);
/** Where does work run?'s choices: those that can be picked, and those not built yet (shown, saying so). One the
 *  folder rules out isn't shown: the Desk's `why` says why. */
function landsSeg(p) {
  const shown = p.choices.filter((c) => c.ok || c.why === "not yet");
  return `<div class="seg ld-seg" role="radiogroup" aria-label="${esc(p.ask || p.label)}">${shown.map((c) => {
    const on = lands.set[p.key] === c.key;
    return c.ok
      ? `<button type="button" role="radio" aria-checked="${on}" class="${on ? "on" : ""}" data-ld-part="${esc(p.key)}" data-ld-pick="${esc(c.key)}">${esc(c.label)}</button>`
      : `<button type="button" role="radio" aria-checked="false" disabled>${esc(c.label)} <span class="ld-not">${esc(c.why)}</span></button>`;
  }).join("")}</div>`;
}
/** One row as Settings' rows are: its name and a line of help on the left, its choice on the right. */
const landsRow = (title, help, control, extra = "", attrs = "") => `<div class="ld-row${extra ? " stack" : ""}"${attrs}><div class="ld-line"><div class="ld-text"><div class="ld-label">${esc(title)}</div>${help ? `<div class="ld-hint">${help}</div>` : ""}</div><div class="ld-ct">${control}</div></div>${extra}</div>`;
/** Where an item works, or when an item waiting on another starts: a row as the others are. */
const landsPart = (p) => ldfRow(p.ask || p.label, landsSeg(p), p.choices.find((c) => c.key === lands.set[p.key])?.help || "", p.key === "where" ? landsWhereNote() : "", ` data-ld-key="${esc(p.key)}"${landsLitHtml(p.key)}`);
/** At once: the most of this Desk's items at work on This Mac together, however they work there (#798: in the
 *  shared folder and on a branch too; in their own copies it's also the most copies). With machines it's theirs too
 *  (landsMach). */
function landsAtOnce(l) {
  if (lands.mach) return "";
  const n = lands.set.at_once, min = l.at_once?.min ?? 1, max = l.at_once?.max ?? 9;
  const more = `More than ${n === 1 ? "one waits" : `${n === 2 ? "two" : n === 3 ? "three" : n} wait`} ${lands.set.where === "copy" ? "for a free copy" : "in Up next and start by themselves as one finishes"}.`;
  return landsRow("At once", more, `<div class="ld-step">
    <button class="btn" data-ld="less" aria-label="Fewer"${n <= min ? " disabled" : ""}>−</button><b class="ld-n">${n}</b><button class="btn" data-ld="more" aria-label="More"${n >= max ? " disabled" : ""}>+</button></div>`, "", ` data-ld-sec="at-once"${landsLitHtml("at_once")}`);
}
/** The model a Desk's new sessions start on (#620). */
const landsModelRow = () => landsRow("New sessions start on", "The model, from Claude Code's list on this Mac.", landsModelPick(), "", ` data-ld-sec="model"${landsLitHtml("model")}`);
/** A size given in KB, as people say it. */
const landsKb = (kb) => (kb >= 1048576 ? `${(kb / 1048576).toFixed(1)} GB` : kb >= 1024 ? `${Math.round(kb / 1024)} MB` : `${kb || 0} KB`);
/** Remove old working folders: the folders of this project whose work is already on main and that nothing uses. */
function landsOld() {
  const o = lands.old, l = o?.list, n = l?.copies?.length || 0;
  const help = "Their work is already on main and nothing uses them. Listed before anything is removed.";
  let ct = "", extra = "";
  if (!o) ct = `<button class="btn" data-ld="old">Remove old working folders</button>`;
  else if (o.looking) ct = `<button class="btn" disabled>Looking…</button>`;
  else if (o.removing) ct = `<button class="btn" disabled>Removing…</button>`;
  else if (!n) extra = `<div class="ld-hint">None: every other folder has work not on main yet, or is in use.</div>`;
  else extra = `<div class="ld-old-list">${l.copies.map((c) => `<div>${esc(c.path)} · ${landsKb(c.kb)}</div>`).join("")}</div>
    <div class="ld-old-b"><button class="btn armed" data-ld="old-yes">Remove ${n} (${landsKb(l.kb)})</button><button class="btn" data-ld="old-no">Keep them</button></div>
    <div class="ld-hint">Any that gets new work or comes into use first stays.</div>`;
  return `<div class="ld-old" data-ld-sec="old">${landsRow("Old working folders", help, ct, extra)}</div>`;
}
/** Remove old working folders pressed: looked at now. */
function landsOldLook() {
  const a = lands;
  a.old = { looking: true };
  renderMain();
  invoke("desk_old_copies_list", { desk: a.desk }).then(
    (list) => { if (lands === a) { a.old = { list }; renderMain(); } },
    (e) => { a.old = null; toast(`Couldn't look for old working folders: ${e}`, 5000); renderMain(); },
  );
}
/** Remove N pressed: each is looked at again, then removed. */
function landsOldRemove() {
  const a = lands;
  a.old = { removing: true };
  renderMain();
  invoke("desk_old_copies", { desk: a.desk, yes: true }).then(
    (r) => {
      const kept = r.kept?.length ? ` · ${r.kept.length} kept: ${r.kept[0].why}` : "";
      toast(`Removed ${r.removed} old working ${r.removed === 1 ? "folder" : "folders"} · ${landsKb(r.kb)} freed${kept}`, 8000);
      if (lands === a) a.old = null;
      renderMain();
    },
    (e) => { a.old = null; toast(`Couldn't remove the old working folders: ${e}`, 5000); renderMain(); },
  );
}
/** The model a Desk's new sessions start on (#620): Claude Code's list on this Mac, Default its own pick. */
function landsModelPick() {
  const list = typeof modelsOf === "function" ? modelsOf("") : null;
  // Asked once per opening: a list that can't be read isn't asked for again on every draw.
  if (!list && !lands.modelsAsked && typeof readModels === "function") { lands.modelsAsked = true; readModels(false, ""); }
  const opts = [...(list || [{ value: "default", label: "Default" }])];
  if (!opts.some((m) => m.value === "default")) opts.unshift({ value: "default", label: "Default" });
  if (!opts.some((m) => m.value === lands.model)) opts.push({ value: lands.model, label: lands.model });
  return cueSelect(`class="nf-in nf-sel ld-model" data-ld-model aria-label="Model new sessions start on"`, opts.map((m) => [m.value, m.label || m.value]), lands.model, { cls: "nf-csel" });
}
/** The Desk's machines (#597, #661, #711, #938): one list, a row per machine: a tick where new items start (several
 *  share them out, the one with fewest at work first), its whole name, how many of the Desk's items may work there at
 *  once (This Mac's is the Desk's Items at once, #798); under a ticked machine, the folder of the project's clone there.
 *  Only when Cue has a machine. */
function landsMach() {
  const m = lands.mach;
  if (!m) return "";
  const ms = deskOf(lands.desk)?.machines?.machines || [];
  const range = deskOf(lands.desk)?.machines?.at_once || {}, min = range.min ?? 1, max = range.max ?? 9;
  const l = deskOf(lands.desk)?.lands, lo = l?.at_once?.min ?? 1, hi = l?.at_once?.max ?? 9;
  const step = (k, a, b, attrs, label) => `<div class="ld-step ld-mach-n"><button class="btn" ${attrs(-1)} aria-label="Fewer at once on ${esc(label)}"${k <= a ? " disabled" : ""}>−</button><b class="ld-n">${k}</b><button class="btn" ${attrs(1)} aria-label="More at once on ${esc(label)}"${k >= b ? " disabled" : ""}>+</button></div>`;
  // A table (#1354): a tick, the machine, the project's folder there, how many at once. Not ticked: none of the last two.
  const row = (key, label, folder, count) => `<div class="ld-mach-row" role="row"><label class="ld-mach-tick" role="cell"><input type="checkbox" data-ld-mach="${esc(key)}"${m.list.includes(key) ? " checked" : ""}><span class="ld-mach-name">${esc(label)}</span></label><span class="ld-mach-f" role="cell">${folder}</span><span class="ld-mach-c" role="cell">${count}</span></div>`;
  const d = deskOf(lands.desk);
  const macFolder = d?.folder || l?.folder || "";
  const mac = row("", "This Mac", macFolder ? `<span class="ld-mono ld-mach-path">${esc(macFolder)}</span>` : "", m.list.includes("") ? step(lands.set.at_once, lo, hi, (by) => `data-ld="${by < 0 ? "less" : "more"}"`, "This Mac") : `<span class="ld-hint">—</span>`);
  const rows = ms.map((x) => {
    const name = x.full || x.label, k = m.at[x.name] || 3, on = m.list.includes(x.name);
    const folder = on ? `<input class="ld-cmd ld-folder ld-mach-folder" type="text" spellcheck="false" aria-label="Folder of the project on ${esc(name)}" placeholder="e.g. ~/code/project" data-ld-folder="${esc(x.name)}" value="${esc(m.folders[x.name] || "")}">` : `<span class="ld-hint">Tick to use it</span>`;
    return row(x.name, name, folder, on ? step(k, min, max, (by) => `data-ld-mach-n="${esc(x.name)}" data-ld-by="${by}"`, name) : `<span class="ld-hint">—</span>`);
  }).join("");
  const headHtml = `<div class="ld-mach-row ld-mach-head" role="row"><span role="columnheader">Machine</span><span role="columnheader">Project folder there</span><span role="columnheader">At once</span></div>`;
  const waitHtml = m.list.some((n) => n && !(m.folders[n] || "").trim()) ? `<div class="ld-hint ld-mach-wait">Type the folder of a ticked machine and it's saved.</div>` : "";
  return `<div class="ld-q" data-ld-sec="machine"${landsLitHtml("mach")}><div class="ld-hint">New items start on the ticked machines, the one with the fewest at work first; more wait their turn.</div><div class="ld-mach-list" role="table" aria-label="Machines">${headHtml}${mac}${rows}</div>${waitHtml}</div>`;
}
/** Lit while a change to setting `k` was just made (the lead's, or yours), so it's seen. */
const landsLitHtml = (k) => (lands?.lit?.has(k) ? " data-lit" : "");
/** Lands on (#1020): the machine each item goes onto main on, and its steps after landing run on; sessions on any
 *  other machine start from its latest main, which Cue sends there itself. This Mac, or a machine the Desk has a
 *  folder on. Only when Cue has a machine. */
function landsOnRow() {
  const d = deskOf(lands.desk), ms = d?.machines?.machines || [];
  if (!ms.length && !lands.landsOn) return "";
  const def = d?.machines?.lands_on_default ?? "";
  const named = (n, label) => `${label}${n === def ? " (its folder's)" : ""}`;
  const opts = [["", named("", "This Mac")], ...ms.filter((m) => m.folder || m.name === lands.landsOn).map((m) => [m.name, named(m.name, m.full || m.label)])];
  const sel = cueSelect(`class="nf-in nf-sel ld-lands-on" data-ld-lands-on aria-label="Lands on"`, opts, lands.landsOn || "", { cls: "nf-csel" });
  const help = "Where each item goes onto main and its steps after landing run. Sessions on other machines start from its latest main, sent there directly.";
  return `<div data-ld-sec="lands-on"${landsLitHtml("landsOn")}>${landsRow("Lands on", help, sel)}</div>`;
}
document.addEventListener("change", (e) => {
  const t = lands && e.target.closest?.(".ld-dialog [data-ld-lands-on]");
  if (!t) return;
  lands.landsOn = t.value;
  landsAuto();
}, true);
/** Option F of #943: each row a question, its choice, and one line of help for the choice picked. They draw from a
 *  model `m`, this screen's `lands` ({ set, steps, edit, ab, l, src }). Every row's question, choices and help are
 *  the Desk's one table of words (#1335, desk/lands_words.rs PARTS), as its `parts` bring them: the lead and the Desk's
 *  header say the same. The window keeps none of its own. */
/** Crew as a Desk has it before you change it (an older Cue's Desk has none of these). */
const LDF_CREW = { crew_split: "auto", crew_at_once: 3, crew_back: "auto", crew_review: "code", crew_rounds: 1 };
const LDF_RANGE = { crew_at_once: { min: 1, max: 9 }, crew_rounds: { min: 0, max: 5 } };
/** The Desk's view of how work lands that model `m` draws from (its parts and ranges). */
const ldfL = (m) => (m === lands ? deskOf(lands.desk)?.lands : m.l) || null;
/** Row `key`'s words from the table: { ask, choices: [{ key, label, help, ok, why }] }. Who commits crew work is
 *  Review's choices again (`crew_commit`), so Review shows its own without "commit"; Deploy it sits between Nothing
 *  and Run my steps. */
function ldfPart(m, key) {
  const l = ldfL(m) || {};
  const p = key === "crew_commit" ? l.crew_commit : (l.parts || []).find((x) => x.key === key);
  if (!p) return { ask: "", choices: [] };
  let cs = p.choices;
  if (key === "crew_review") cs = cs.filter((c) => c.key !== "commit");
  if (key === "after" && l.deploy) { const cmd = cs.find((c) => c.key === "command"); cs = [...cs.filter((c) => c.key !== "command"), { ...l.deploy, ok: cmd?.ok ?? true, why: cmd?.why || "" }, ...(cmd ? [cmd] : [])]; }
  return { ...p, choices: cs };
}
/** The help under row `key` for choice `k`, from the table. */
const ldfHelp = (m, key, k) => ldfPart(m, key).choices.find((c) => c.key === k)?.help || "";
/** Steps that are one step named [Deploy]: its command, else null. */
const ldfOneDeploy = (text) => { const ss = (text || "").split("\n").map((x) => x.trim()).filter(Boolean); const c = ss.length === 1 && /^\[Deploy\]\s*(.*)$/.exec(ss[0]); return c ? c[1] : null; };
/** A model made ready: crew as the Desk has it (else the usual), and whether its steps after landing are a Deploy. */
function ldfInit(m) {
  m.set = { ...LDF_CREW, ...m.set };
  // Which branch finished work goes on (#1190): "" for main; Another branch stays picked while its name is empty.
  m.set.onto = m.set.onto || "";
  m.ontoOpen = !!m.set.onto;
  m.afterMode = ldfOneDeploy(m.steps.after) != null ? "deploy" : "command";
  return m;
}
/** The choice a row shows: Deploy it is steps after landing that are one [Deploy] step; Review and Who commits are
 *  both crew_review (Never on Review for "commit" and "never"). */
function ldfNow(m, key) {
  const s = m.set;
  // On another branch (#1190) nothing runs after it lands and nothing is sent: shown so, whatever is saved.
  if (ldfOntoOn(m) && key === "after") return "nothing";
  if (ldfOntoOn(m) && key === "push") return "never";
  if (key === "check") return s.check === "none" ? "none" : "command";
  if (key === "after") return s.after === "nothing" ? "nothing" : s.after === "command" && m.afterMode === "deploy" ? "deploy" : "command";
  if (key === "after_when") return s.after_when || "each";
  if (key === "crew_review") return s.crew_review === "commit" || s.crew_review === "never" ? "never" : s.crew_review;
  if (key === "crew_commit") return s.crew_review === "commit" ? "commit" : s.crew_review === "never" ? "never" : "review";
  return s[key];
}
/** A row's choices: one the folder rules out isn't shown, one not built yet is, saying so. */
function ldfSeg(m, key) {
  const { ask: q, choices: cs } = ldfPart(m, key), now = ldfNow(m, key);
  const off = ldfOntoOff(m, key);
  const choicesHtml = cs.map((c) => {
    const { key: k, label } = c;
    if (off[k]) return `<button type="button" role="radio" aria-checked="false" disabled>${esc(label)} <span class="ld-not">${esc(off[k])}</span></button>`;
    if (!c.ok && c.why !== "not yet") return "";
    if (!c.ok) return `<button type="button" role="radio" aria-checked="false" disabled>${esc(label)} <span class="ld-not">${esc(c.why)}</span></button>`;
    return `<button type="button" role="radio" aria-checked="${now === k}" class="${now === k ? "on" : ""}" data-ld-part="${key}" data-ld-pick="${k}">${esc(label)}</button>`;
  }).join("");
  return `<div class="seg ld-seg" role="radiogroup" aria-label="${esc(q)}">${choicesHtml}</div>`;
}
/** One row: its question, its choice, the help for the choice picked, then what goes under it. */
const ldfRow = (q, seg, help, extra = "", attrs = "", tag = "") => `<div class="ld-q"${attrs}><div class="ld-label">${esc(q)}${tag}</div>${seg}${help ? `<div class="ld-hint">${esc(help)}</div>` : ""}${extra}</div>`;
/** A question's row; in New Desk, where the look found its answer under it (`m.src`). */
function ldfQ(m, key, extra = "", tag = "") {
  const q = ldfPart(m, key).ask, src = m.src?.[key];
  // Its words name the branch finished work goes on (#1190): "Once it's on next?", "An item is done once it's on next."
  const on = (t) => (ldfOntoOn(m) ? t.replace(/\bmain\b/g, m.set.onto.trim()) : t);
  return ldfRow(on(q), ldfSeg(m, key), on(ldfStepsShown(m, key) ? "" : ldfHelp(m, key, ldfNow(m, key))), `${extra}${src ? `<div class="nd-src ld-src">${src}</div>` : ""}`, ` data-ld-key="${key}"${m === lands ? landsLitHtml(key) : ""}`, tag);
}
/** Deploy it: its one command, saved as the step "[Deploy] <command>"; none yet opens a one-line box. */
function ldfDeploy(m) {
  const cmd = ldfOneDeploy(m.steps.after) ?? "";
  if (!cmd) m.edit.deploy = true;
  const line = m.edit.deploy
    ? `<input class="ld-cmd ld-deploy" type="text" spellcheck="false" aria-label="The command that deploys it" placeholder="The command that deploys it, e.g. npm run deploy" data-ld-deploy value="${esc(cmd)}">`
    : `<div class="ld-steps"><span class="ld-steps-t"><b>Deploy with</b> <span class="ld-mono">${esc(cmd)}</span></span><span class="grow"></span><button type="button" class="ld-lk" data-ld-edit="deploy">Edit</button></div>`;
  return `${line}<div class="ld-hint">Runs in the main folder once it's on main. One fails, the item waits for you.</div>`;
}
/** A number in its range: − n +, with words before and after. */
function ldfNum(m, key, pre, post) {
  const r = ldfL(m)?.[key] || LDF_RANGE[key], n = m.set[key];
  return `<div class="ld-qn"><span class="ld-hint">${esc(pre)}</span><div class="ld-step"><button type="button" class="btn" data-ld-n="${key}" data-ld-by="-1" aria-label="Fewer"${n <= r.min ? " disabled" : ""}>−</button><b class="ld-n">${n}</b><button type="button" class="btn" data-ld-n="${key}" data-ld-by="1" aria-label="More"${n >= r.max ? " disabled" : ""}>+</button></div><span class="ld-hint">${esc(post)}</span></div>`;
}
/** Tests and checks. */
const ldfTests = (m) => ldfQ(m, "tests", "", `<span class="ld-rule">Cue holds to it</span>`) + ldfQ(m, "check", m.set.check === "command" ? ldfStepsHtml(m, "check") : "");
/** What follows once it's in, and GitHub: drawn again alone as the branch's name is typed, so they name it. */
function ldfAfterPush(m) {
  const now = ldfNow(m, "after");
  const extra = m.set.after === "install" && now !== "nothing" ? `<div class="ld-hint">Builds, installs and restarts Cue from main.</div>` : now === "deploy" ? ldfDeploy(m) : now === "command" ? ldfStepsHtml(m, "after") : "";
  return ldfQ(m, "after", extra) + ldfWhen(m, now) + ldfQ(m, "push");
}
/** When the steps after landing run (#1264), under them while there are some of your own: not for Cue's own build,
 *  install and restart, which wait for its own install already. */
function ldfWhen(m, now) {
  if (now === "nothing" || m.set.after === "install" || /\bapp:(build|install|restart)\b/.test(m.steps.after || "")) return "";
  return ldfQ(m, "after_when");
}
/** Whether model `m`'s items land by Cue from copies of their own: only then can finished work go on another branch. */
const ldfOntoCan = (m) => (m.set.where || "copy") === "copy" && m.set.how !== "pr" && m.set.how !== "owner";
/** Whether model `m`'s finished work goes on another branch, named. */
const ldfOntoOn = (m) => ldfOntoCan(m) && !!(m.set.onto || "").trim();
/** The choices of row `key` that don't apply with finished work on another branch, each with why in a few words. */
const ldfOntoOff = (m, key) => (!ldfOntoOn(m) ? {} : key === "after" ? { deploy: "only on main", command: "only on main" } : key === "push" ? { after: "only from main", ask: "only from main" } : {});
/** Which branch finished work goes on (#1190): main, or Another branch with a box for its name. Each item still works
 *  in its own copy, cut from that branch; main isn't touched. Only where Cue lands items from copies of their own. */
function ldfOnto(m) {
  if (!ldfOntoCan(m)) return "";
  const other = m.ontoOpen || !!m.set.onto.trim();
  const btnHtml = (k, label, on) => `<button type="button" role="radio" aria-checked="${esc(String(on))}" class="${on ? "on" : ""}" data-ld-onto-pick="${esc(k)}">${esc(label)}</button>`;
  const segHtml = `<div class="seg ld-seg" role="radiogroup" aria-label="Which branch does finished work go on?">${btnHtml("main", "main", !other) + btnHtml("other", "Another branch", other)}</div>`;
  const boxHtml = other ? `<input class="ld-cmd ld-onto" type="text" spellcheck="false" autocomplete="off" aria-label="The branch's name" placeholder="The branch's name, e.g. next" data-ld-onto value="${esc(m.set.onto)}">` : "";
  // Main needs no words under it: the screen stays short enough for a 900-high window (#447).
  const help = other ? "Each item's work is committed on this branch, made from main if it's new. Main isn't touched." : "";
  return ldfRow("Which branch does finished work go on?", segHtml, help, boxHtml, ` data-ld-key="onto"${m === lands ? landsLitHtml("onto") : ""}`);
}
/** Stop and ask you before: one line of what's on, Change opening a switch per kind in place (ask_before.js has the
 *  kinds and their words). Pushing to main isn't one: Send it to GitHub says what happens (#692). */
function ldfAsk(m, bare = false) {
  if (!m.ab) return "";
  const kinds = askBeforeKinds().filter((k) => k.key !== "main"), offered = kinds.filter((k) => k.offered), unchecked = kinds.filter((k) => !k.offered);
  // Settings' own row (#1263) names it already: only its switches.
  const head = bare ? "" : `<div class="ld-label">Stop and ask you before</div>`;
  if (!m.askOpen) {
    const on = offered.filter((k) => m.ab.ticks.includes(k.key)).map((k) => esc(k.label)).join(" · ") || "Nothing";
    return `<div class="ld-q" data-ld-sec="ask">${head}<div class="ld-steps ld-ask-line"><span class="ld-steps-t">${on}</span><span class="grow"></span><button type="button" class="ld-lk" data-ld-ask-open>Change</button></div></div>`;
  }
  const row = (k) => { const on = m.ab.ticks.includes(k.key); return `<div class="ld-ask-row"><span>${esc(k.label)}</span><span class="grow"></span><button type="button" class="toggle${on ? " on" : ""}" role="switch" aria-checked="${on}" aria-label="${esc(k.label)}" data-ab-kind="${esc(k.key)}"><span></span></button></div>`; };
  return `<div class="ld-q" data-ld-sec="ask"${m === lands ? landsLitHtml("ask") : ""}>${head}${bare ? "" : `<div class="ld-hint">The lead and its sessions stop and ask you first.</div>`}${offered.map(row).join("")}
    ${unchecked.length ? `<div class="ld-hint ld-unchecked">Not offered, as Cue can't check them: ${unchecked.map((k) => `${esc(k.label.toLowerCase())} (${esc(k.why)})`).join("; ")}. Sessions on another machine are told, not stopped.</div>` : ""}</div>`;
}
/** Crew: the rows under a Never are left out. */
function ldfCrew(m) {
  const s = m.set;
  let out = ldfQ(m, "crew_split", s.crew_split === "off" ? "" : ldfNum(m, "crew_at_once", "At most", "at once per session"));
  if (s.crew_split === "off") return out;
  out += ldfQ(m, "crew_back");
  out += ldfQ(m, "crew_review", ldfNow(m, "crew_review") === "never" ? "" : ldfNum(m, "crew_rounds", "Fixes go back up to", "times, then you’re asked"));
  return out + ldfQ(m, "crew_commit");
}
/** A choice picked on model `m`. Review and Who commits share crew_review: a review sets "after a clean review",
 *  right away or I do sets Review to Never. */
function ldfPick(m, part, key) {
  const s = m.set;
  if (part === "after") {
    if (key === "nothing") s.after = "nothing";
    else {
      s.after = "command";
      if (key === "deploy" && ldfOneDeploy(m.steps.after) == null) { if ((m.steps.after || "").trim()) m.keep = m.steps.after; m.steps.after = ""; m.edit.deploy = true; }
      if (key === "command" && m.afterMode === "deploy" && !(m.steps.after || "").trim() && m.keep) m.steps.after = m.keep;
      m.afterMode = key;
    }
  } else if (part === "crew_review") s.crew_review = key !== "never" ? key : (s.crew_review === "commit" || s.crew_review === "never" ? s.crew_review : "commit");
  else if (part === "crew_commit") s.crew_review = key === "review" ? (s.crew_review === "code" || s.crew_review === "always" ? s.crew_review : "code") : key;
  else s[part] = key;
  // You commit works in the shared folder; an own copy is landed by the Desk.
  if (part === "how" && s.how === "owner") s.where = "shared";
  if (part === "where" && s.where !== "shared" && s.how === "owner") s.how = "squash";
  // A pull request is opened from an item's own copy, so it has none in the shared folder.
  if (part === "how" && s.how === "pr") s.where = "copy";
  if (part === "where" && s.where === "shared" && s.how === "pr") s.how = "squash";
  // Merge keeps an item's own commits, so it needs a branch of its own: an own copy, or a branch.
  if (part === "how" && s.how === "merge" && s.where === "shared") s.where = "copy";
  if (part === "where" && s.where === "shared" && s.how === "merge") s.how = "squash";
  // Another branch for finished work needs copies Cue lands (#1190): back to main otherwise.
  if (!ldfOntoCan(m)) { s.onto = ""; m.ontoOpen = false; }
}
/** The model a click or a key in `t` is on: this screen's. */
const ldfOf = (t) => (lands && t.closest?.(".ld-dialog") ? lands : null);
/** Draw model `m` again after a change. */
const ldfDraw = (m) => { if (m === lands) landsAuto(); };
document.addEventListener("click", (e) => {
  const t = e.target, m = ldfOf(t);
  if (!m) return;
  const pick = t.closest("[data-ld-pick]"), ed = t.closest("[data-ld-edit]"), n = t.closest("[data-ld-n]"), ask = t.closest("[data-ld-ask-open]"), onto = t.closest("[data-ld-onto-pick]");
  const was = pick && JSON.stringify(m.set);
  if (onto) {
    // Which branch finished work goes on (#1190): main empties the name; Another branch opens its box.
    if (onto.dataset.ldOntoPick === "main") { m.set.onto = ""; m.ontoOpen = false; } else m.ontoOpen = true;
    e.stopPropagation();
    ldfDraw(m);
    if (m.ontoOpen) { const f = document.querySelector("[data-ld-onto]"); if (f) { f.focus(); f.setSelectionRange?.(f.value.length, f.value.length); } }
    return;
  }
  if (pick) ldfPick(m, pick.dataset.ldPart, pick.dataset.ldPick);
  else if (ed) m.edit[ed.dataset.ldEdit] = true;
  else if (n) { const k = n.dataset.ldN, r = ldfL(m)?.[k] || LDF_RANGE[k]; m.set[k] = Math.min(r.max, Math.max(r.min, (m.set[k] ?? r.min) + Number(n.dataset.ldBy))); m.touched?.add(k); }
  else if (ask) m.askOpen = true;
  else if (m.ab && t.closest("[data-ab-kind]")) askBeforeClick(m.ab, e);
  else return;
  if (pick && m.touched) { const w = JSON.parse(was); for (const k of Object.keys(m.set)) if (m.set[k] !== w[k]) m.touched.add(k); if (pick.dataset.ldPart === "after") m.touched.add("after"); }
  e.stopPropagation();
  ldfDraw(m);
  const f = ed && document.querySelector("[data-ld-deploy]");
  if (f) { f.focus(); f.setSelectionRange?.(f.value.length, f.value.length); }
}, true);
document.addEventListener("input", (e) => {
  const t = e.target.closest?.("[data-ld-deploy], [data-ld-onto]"), m = t && ldfOf(t);
  if (!m) return;
  if (t.matches("[data-ld-onto]")) {
    m.set.onto = t.value;
    m.touched?.add("onto");
    // The questions under it name the branch as you type; only they are drawn again, so the box keeps your caret.
    const rows = [...document.querySelectorAll('.ld-q[data-ld-key="after"], .ld-q[data-ld-key="push"]')].filter((r) => ldfOf(r) === m);
    if (rows.length === 2) { rows[1].remove(); rows[0].outerHTML = ldfAfterPush(m); }
    return;
  }
  m.steps.after = t.value.trim() ? `[Deploy] ${t.value.trim()}` : "";
  m.touched?.add("after");
}, true);
// A box typed in (the deploy command, the branch's name, a machine's folder, a way's name or when): saved as you leave
// it, or on Enter. Nothing is drawn again while you type, so the box keeps your caret. A box left because the screen
// is drawn again tells it from inside that drawing: saved once it's done, not in the middle of it.
document.addEventListener("change", (e) => {
  if (lands && e.target.closest?.(".ld-dialog [data-ld-deploy], .ld-dialog [data-ld-onto], .ld-dialog [data-ld-folder], .ld-dialog [data-ld-way-f]")) queueMicrotask(landsAuto);
}, true);
/** Ways to land (#954): a Desk can hold several named ways, and each item lands by one. The Desk's own way is first:
 *  its steps are the ones Tests and checks and When it's done edit, so here it has only its name. Each way you add
 *  has a name, a sentence saying when to use it, its steps before an item goes in and its steps after. One is the
 *  default. On the screen: { base (the own way's name), def (-1 the own way, else which of `list`), list: [{ name,
 *  when, check, after }] }, the steps one per line while you edit them. */
const LDW_MOST = 5;
function ldwInit(l) {
  const all = l.ways || [], base = all.find((w) => w.base) || null;
  const list = all.filter((w) => w !== base).map((w) => ({ name: w.name || "", when: w.when || "", check: (w.check_steps || []).join("\n"), after: (w.after_steps || []).join("\n") }));
  return { base: base?.name || l.way_name || l.set?.way_name || "Standard", def: list.findIndex((w) => w.name === (l.way_default || "")), list };
}
const ldwCopy = (w) => (w ? { base: w.base, def: w.def, list: w.list.map((x) => ({ ...x })) } : null);
const ldwLines = (text) => (text || "").split("\n").map((x) => x.trim()).filter(Boolean);
/** The ways as they're saved: the ones you added, the own way's name, and the default's name ("" the own way). */
const ldwOut = (w) => (w ? { ways: w.list.map((x) => ({ name: x.name.trim(), when: x.when.trim(), check_steps: ldwLines(x.check), after_steps: ldwLines(x.after) })), way_name: w.base.trim(), way_default: w.def < 0 ? "" : (w.list[w.def]?.name || "").trim() } : {});
/** A new way's name: Quick, else Way 2, Way 3… past the names in use. */
function ldwNewName(w) {
  const used = new Set([w.base, ...w.list.map((x) => x.name)].map((x) => x.trim().toLowerCase()));
  if (!used.has("quick")) return "Quick";
  for (let n = 2; ; n++) if (!used.has(`way ${n}`)) return `Way ${n}`;
}
/** Ways to land: the Desk's own way, then each way you added, Add a way, and how to ask the lead for one. */
function ldwPane(m) {
  const w = m.ways;
  const def = (n) => (w.def === n ? `<span class="dkw-tag ld-way-def">Default</span>` : `<button type="button" class="ld-lk" data-ld-way-act="default">Make default</button>`);
  const name = (n, v) => `<input class="nf-in ld-way-name" type="text" maxlength="24" spellcheck="false" autocomplete="off" aria-label="Name of this way to land" placeholder="Name" data-ld-way-f="name" data-ld-way-n="${n}" value="${esc(v)}">`;
  // Its steps as the Desk's own are (#1274): a short line each, a tap opening the step editor.
  const steps = (n, x, k, label) => `<div class="ld-way-f"><span class="ld-label">${label}</span>${ldfStepsHtml(m, "way:" + n + ":" + k)}</div>`;
  const own = `<div class="ld-q ld-way" data-ld-way="-1"><div class="ld-way-h">${name(-1, w.base)}<span class="grow"></span>${def(-1)}</div><div class="ld-hint">This Desk's own way. Its steps are the ones under How is it checked? and What happens after?</div></div>`;
  const more = w.list.map((x, n) => `<div class="ld-q ld-way" data-ld-way="${n}"><div class="ld-way-h">${name(n, x.name)}<span class="grow"></span>${def(n)}<button type="button" class="ld-lk ld-way-rm" data-ld-way-act="remove">Remove</button></div>`
    + `<label class="ld-way-f"><span class="ld-label">When to use it</span><input class="nf-in" type="text" maxlength="200" autocomplete="off" placeholder="One sentence, e.g. Notes and small text fixes." data-ld-way-f="when" data-ld-way-n="${n}" value="${esc(x.when)}"></label>`
    + `${steps(n, x, "check", "Before it goes in")}${steps(n, x, "after", "After it's in")}<div class="ld-hint">With no steps, nothing runs.</div></div>`).join("");
  const add = w.list.length < LDW_MOST ? `<button type="button" class="btn" data-ld-way-act="add">Add a way</button>` : "";
  return `${own}${more}<div class="ld-q ld-way-foot">${add}<div class="ld-hint">Or tell this Desk's lead what a way should do in plain words: it works out the steps and asks you before saving.</div></div>`;
}
// Make default, Remove and Add a way. A new way starts as a copy of the own way's steps, as the screen has them now.
document.addEventListener("click", (e) => {
  const b = lands?.ways && e.target.closest?.(".ld-dialog [data-ld-way-act]");
  if (!b) return;
  e.stopPropagation();
  const w = lands.ways, act = b.dataset.ldWayAct, n = Number(b.closest("[data-ld-way]")?.dataset.ldWay ?? -1);
  if (act === "default") w.def = n;
  else if (act === "remove" && n >= 0) { w.list.splice(n, 1); w.def = w.def === n ? -1 : w.def > n ? w.def - 1 : w.def; }
  else if (act === "add" && w.list.length < LDW_MOST) w.list.push({ name: ldwNewName(w), when: "", check: lands.set.check === "command" ? ldwLines(lands.steps.check).join("\n") : "", after: lands.set.after === "command" ? ldwLines(lands.steps.after).join("\n") : "" });
  landsAuto();
  // A way just added: its name is ready to type over.
  const f = act === "add" && document.querySelector(`.ld-dialog [data-ld-way-f="name"][data-ld-way-n="${w.list.length - 1}"]`);
  if (f) { f.focus(); f.select(); }
}, true);
// A way's name and when to use it as you type: kept, nothing drawn again, so the box keeps your caret.
document.addEventListener("input", (e) => {
  const t = lands?.ways && e.target.closest?.(".ld-dialog [data-ld-way-f]");
  if (!t) return;
  const n = Number(t.dataset.ldWayN), k = t.dataset.ldWayF;
  if (n < 0) lands.ways.base = t.value;
  else if (lands.ways.list[n]) lands.ways.list[n][k] = t.value;
}, true);
/** What runs (#1128, desk/lands_plan.rs): the landing as saved, each step's exact command and where it comes from,
 *  read when the screen opens. `plan`: null while it's read, { v } once read, { err }. */
function landsPlanRead(a) {
  a.plan = null;
  invoke("desk_lands_plan", { desk: a.desk }).then(
    (v) => { if (lands === a) { a.plan = { v }; renderMain(); } },
    (e) => { if (lands === a) { a.plan = { err: String(e) }; renderMain(); } },
  );
}
/** What a step does beyond checking, in words. */
const LDP_KIND = { production: "Deploys to production", preview: "Dev or preview deploy", release: "Releases", install: "Updates the Cue you're using" };
/** The steps of a Desk's landing that run a script its repository doesn't have. */
const landsPlanMissing = (v) => (v?.ways || []).flatMap((w) => (w.steps || []).filter((s) => s.missing?.length).map((s) => ({ way: w.name, many: v.ways.length > 1, ...s })));
/** A saved choice that can't run where this Desk is (#1336): one line each, what was saved, what runs instead and
 *  why, worded by the Desk (desk/lands_kept.rs). Shown over every question. */
function landsKeptHtml(l) {
  const kept = l?.kept || [];
  return kept.length ? `<div class="ld-kept" role="status" data-ld-kept>${kept.map((t) => `<div>${esc(t)}</div>`).join("")}</div>` : "";
}
/** Over every question while a step runs a script that isn't there: items won't land till it's changed. */
function landsPlanWarn() {
  const ms = landsPlanMissing(lands.plan?.v);
  if (!ms.length) return "";
  const lines = ms.map((s) => `<div>The step <b>${esc(s.name)}</b>${s.many ? ` (${esc(s.way)})` : ""} ${esc(s.missing[0].why)}.</div>`).join("");
  const see = lands.q === "land" ? "" : `<button type="button" class="ld-lk" data-ld-q="land">See what runs</button>`;
  return `<div class="ld-warn" role="alert" data-ld-missing>${lines}<div class="ld-warn-t">No item lands until it's changed or the script is added.</div>${see}</div>`;
}
/** One step: its name, where it comes from and what it does beyond checking on one line (so the tab fits the screen
 *  as every other tab does), then the command it runs. */
function landsPlanStep(s) {
  const kind = LDP_KIND[s.kind] ? `<span class="dkw-tag ld-run-kind" data-ld-kind="${esc(s.kind)}">${esc(LDP_KIND[s.kind])}</span>` : "";
  const miss = (s.missing || []).map((m) => `<div class="ld-run-miss">Missing: ${esc(m.why)}</div>`).join("");
  return `<div class="ld-run" data-ld-run="${esc(s.phase)}"><div class="ld-run-h"><b>${esc(s.name)}</b><span class="ld-hint">From ${esc(s.from)}</span>${kind}</div><div class="ld-mono ld-run-cmd">${esc(s.cmd)}</div>${miss}</div>`;
}
/** What runs, under How does it land?: read again after each save. */
function landsPlanPane() {
  const p = lands.plan;
  if (!p) return `<div class="ld-q"><div class="ld-hint">Reading what runs…</div></div>`;
  if (p.err) return `<div class="ld-q"><div class="ld-hint">Couldn't read what runs: ${esc(p.err)}</div></div>`;
  const v = p.v, many = (v.ways || []).length > 1;
  const sec = (label, body) => `<div class="ld-q"><div class="ld-label">${esc(label)}</div>${body}</div>`;
  const ways = (v.ways || []).map((w) => {
    const of = (ph) => (w.steps || []).filter((s) => s.phase === ph).map(landsPlanStep).join("");
    const check = of("check") || `<div class="ld-hint">${esc(w.check_note || "Nothing runs before it lands.")}</div>`;
    const after = of("after") || `<div class="ld-hint">Nothing runs: it's done once it's on main.</div>`;
    const headHtml = many ? `<div class="ld-q ld-run-way"><div class="ld-label">${esc(w.name)}${w.default ? ` <span class="dkw-tag ld-way-def">Default</span>` : ""}</div></div>` : "";
    return `<div data-ld-plan-way="${esc(w.name)}">${headHtml}${sec("Before it lands", check)}${sec("Once it's on main", after)}</div>`;
  }).join("");
  const away = v.read ? "" : `<div class="ld-hint ld-tabnote">This Desk's folder isn't on this Mac, so its scripts aren't looked at here.</div>`;
  return `${away}${ways}${sec("Onto main", `<div class="ld-hint">${esc(v.onto)}</div>`)}
    ${sec("Sent to GitHub", `<div class="ld-mono ld-run-cmd">${esc(v.push)}</div><div class="ld-hint">From ${esc(v.push_from)}</div>`)}
    ${sec("Released", `<div class="ld-hint" data-ld-release>${esc(v.release)}</div>`)}`;
}
/** The screen (#1354, option D of #1351): the six questions down the side, each with its answer in a few words, and
 *  the one picked with its choices on the right; Old working folders at the foot of the side. Under both, a box to
 *  tell the Desk's lead what to change. As Settings is (sheets.js settingsSheet): a sheet, its title and Esc on one
 *  line; a click outside or Esc closes it (#447). On a phone the questions are a list, and one tapped fills the sheet
 *  with ‹ Settings to go back. */
function landsHtml() {
  if (!lands) return "";
  const d = deskOf(lands.desk), l = d?.lands;
  if (!l) { lands = null; return ""; }
  if (lands.stepEd) return landsStepEdHtml();
  landsOutside(d);
  const a = lands;
  // Named as the Desk is: its settings are its own (#460).
  const name = d.name || (typeof projLabel === "function" ? projLabel(l.project) : l.project);
  const backHtml = `<button type="button" class="ld-back" data-ld="back" aria-label="Back to the questions">‹ Settings</button>`;
  const headHtml = `<div class="sheet-head">${backHtml}<h3 class="move-title" id="ld-title">Settings for ${esc(name)}</h3><span class="grow"></span><kbd class="ld-esc" data-ld="close" role="button" aria-label="Close">Esc</kbd></div>`;
  const qHtml = ([k, q]) => `<button type="button" class="ld-side-q${a.q === k ? " on" : ""}" data-ld-q="${k}"${a.q === k ? ' aria-current="true"' : ""}><span class="ld-side-t">${esc(q)}</span><span class="ld-side-a">${esc(landsAnswer(a, k))}</span><span class="ld-side-go" aria-hidden="true">›</span></button>`;
  const oldHtml = `<button type="button" class="ld-side-old${a.q === "old" ? " on" : ""}" data-ld-q="old"${a.q === "old" ? ' aria-current="true"' : ""}>Old working folders</button>`;
  const diskHtml = `<button type="button" class="ld-side-disk${a.q === "disk" ? " on" : ""}" data-ld-q="disk"${a.q === "disk" ? ' aria-current="true"' : ""}>Disk space</button>`;
  const sideHtml = `<nav class="ld-side" aria-label="Questions">${LD_QS.map(qHtml).join("")}<span class="grow"></span>${diskHtml}${oldHtml}<div class="ld-hint ld-side-note">Kept in Cue, not in the project. Each change saves at once, with Undo.</div></nav>`;
  const title = a.q === "old" ? "Old working folders" : a.q === "disk" ? "Disk space" : LD_QS.find(([k]) => k === a.q)?.[1] || "";
  const paneHtml = `<section class="ld-pane sheet-body" data-ld-pane="${esc(a.q)}" aria-labelledby="ld-pane-h"><h4 class="ld-pane-h" id="ld-pane-h">${esc(title)}</h4>${landsConfirmHtml()}${landsUndoHtml()}${landsPlanWarn()}${landsKeptHtml(l)}${landsPaneHtml(a, l)}</section>`;
  const key = landsTellKey(a.desk);
  const toldHtml = a.told ? `<div class="ld-hint ld-told" role="status">Sent to the lead. What it changes opens here, lit, with Undo.</div>` : "";
  const tellHtml = d.lead ? `<div class="ld-tell-row"><div class="ld-tell"><textarea class="ld-tell-box" data-text="${esc(key)}" rows="1" placeholder="Tell the lead what to change…" aria-label="Tell the lead what to change">${esc(draft(key).text)}</textarea><button class="btn primary" data-ld="tell">Send</button></div>${toldHtml}</div>` : "";
  return `<div class="scrim ld-scrim" data-ld="scrim"><div class="sheet ld-dialog ld-d${a.listOnly ? " list-only" : ""}" role="dialog" aria-labelledby="ld-title">
    ${headHtml}<div class="ld-cols">${sideHtml}${paneHtml}</div>${tellHtml}</div></div>`;
}
/** The settings under question `a.q`. */
function landsPaneHtml(a, l) {
  const why = l.why ? `<div class="ld-why">${esc(l.why)}</div>` : "";
  const part = (k) => { const p = l.parts.find((x) => x.key === k); return p ? landsPart(p) : ""; };
  if (a.q === "run") return `${why}${landsMach()}<div data-ld-sec="lands">${part("where")}</div>${landsOnRow()}${landsAtOnce(l)}${landsModelRow()}<div data-ld-sec="lands">${part("waits")}</div>`;
  if (a.q === "check") return `${why}<div data-ld-sec="lands">${ldfTests(a)}</div>`;
  if (a.q === "land") return `<div data-ld-sec="lands">${ldfQ(a, "how")}${ldfOnto(a)}</div><h5 class="ld-sub">Ways to land</h5><div data-ld-sec="ways"${landsLitHtml("ways")}>${ldwPane(a)}</div><h5 class="ld-sub">What runs</h5><div data-ld-sec="runs">${landsPlanPane()}</div>`;
  if (a.q === "after") return `<div data-ld-sec="lands">${ldfAfterPush(a)}</div>`;
  if (a.q === "stop") return `${ldfAsk(a) || `<div class="ld-q"><div class="ld-hint">This Desk has no project to ask about.</div></div>`}${landsAwayRow()}`;
  if (a.q === "crew") return `<div data-ld-sec="crew">${ldfCrew(a)}</div>`;
  if (a.q === "old") return landsOld();
  if (a.q === "disk") return landsDisk();
  return "";
}
/** Question `k`'s answer in a few words, under it down the side: what's picked now. */
function landsAnswer(a, k) {
  const lab = (key) => ldfPart(a, key).choices.find((c) => c.key === ldfNow(a, key))?.label || "";
  const join = (xs) => xs.filter(Boolean).join(" · ");
  if (k === "run") {
    const ms = deskOf(a.desk)?.machines?.machines || [], list = a.mach?.list || [""];
    const where = list.length > 1 ? `${list.length} machines` : list[0] ? ms.find((x) => x.name === list[0])?.label || list[0] : "This Mac";
    return join([where, lab("where")]);
  }
  if (k === "check") return join([lab("check"), lab("tests")]);
  if (k === "land") return join([lab("how"), ldfOntoOn(a) ? `on ${a.set.onto.trim()}` : ""]);
  if (k === "after") return join([lab("after"), lab("push")]);
  if (k === "stop") {
    const kinds = typeof askBeforeKinds === "function" ? askBeforeKinds().filter((x) => x.key !== "main" && x.offered && a.ab?.ticks.includes(x.key)) : [];
    const asks = kinds.length > 2 ? `${kinds.slice(0, 2).map((x) => x.label).join(", ")} +${kinds.length - 2}` : kinds.map((x) => x.label).join(", ");
    return join([a.ab ? asks || "Nothing" : "", deskOf(a.desk)?.away?.on ? "Away on" : "Away off"]);
  }
  if (k === "crew") return lab("crew_split");
  return "";
}
/** Away, under When does it stop for you?: on or off, and its own sheet to change it (desk/away.js). */
function landsAwayRow() {
  const d = deskOf(lands.desk);
  if (!d?.lead) return "";
  const on = !!d.away?.on;
  const help = on ? "On: the lead decides what its rules let it, and keeps the rest for you." : "Off: the lead and its sessions ask you as usual.";
  return landsRow("Away", help, `<button type="button" class="btn" data-ld="away">${on ? "Change Away" : "Set up Away"}</button>`, "", ` data-ld-sec="away"`);
}
/** A change that sends work off this Mac (to GitHub, or a deploy) asks Yes first, over the question's choices. */
function landsConfirmHtml() {
  const a = lands;
  if (!a.confirm) return "";
  return `<div class="ld-qa-yes" role="alertdialog" aria-label="Send work off this Mac?"><span class="ld-qa-yes-t">${esc(a.confirm)} Save this?</span><span class="grow"></span><button type="button" class="btn" data-ld="qa-no">No</button><button type="button" class="btn primary" data-ld="qa-yes">Yes</button></div>`;
}
/** The last change, saved: what it was and Undo; Saving… while it saves. */
function landsUndoHtml() {
  const a = lands;
  if (a.busy) return `<div class="ld-undo" role="status"><span class="ld-undo-t">Saving…</span></div>`;
  if (!a.undo) return "";
  return `<div class="ld-undo${a.undo.id || a.lit ? " lead" : ""}" role="status"><span class="ld-undo-t">${esc(a.undo.words)}</span><button type="button" class="ld-lk" data-ld="undo">Undo</button></div>`;
}
/** How far model `m`'s finished work goes beyond this Mac, as desk/plain.rs github counts it: 0 nowhere, 1 to GitHub
 *  once you say yes, 2 on its own. */
const landsGithub = (m) => (ldfOntoOn(m) ? 0 : m.set.how === "pr" || m.set.push === "after" ? 2 : m.set.push === "ask" && m.set.how !== "owner" ? 1 : 0);
/** Whether model `m`'s steps after landing deploy (desk/plain.rs deploys). */
const landsDeploys = (set, steps) => { const o = landsOut(set, steps); return o.after === "command" && (o.after_steps || []).some((x) => /deploy/i.test(x)); };
/** What a change sends off this Mac that it didn't before, in a sentence, else "". */
function landsSendsOff(a) {
  const now = landsGithub(a), was = landsGithub({ ...a, set: a.was.set });
  if (now > was) return now === 2 ? (a.set.how === "pr" ? "Each item then goes to GitHub as a pull request." : "Finished work then goes to GitHub on its own.") : "Finished work can then go to GitHub, each time you say yes.";
  if (landsDeploys(a.set, a.steps) && !landsDeploys(a.was.set, a.was.steps)) return "Each finished item is then deployed.";
  return "";
}
/** A change made on the screen: saved at once, unless it sends work off this Mac, which asks Yes first. */
function landsAuto() {
  const a = lands;
  if (!a) return;
  if (a.busy || !landsChanged(a)) return renderMain();
  // One that sends work off this Mac waits for Yes, whatever else is changed while it asks: only Yes saves it.
  const off = landsSendsOff(a);
  if (off) { a.confirm = off; return renderMain(); }
  landsSave();
}
/** No to a change that sends work off this Mac: the choices go back to what's saved. */
function landsQaUndo() {
  const a = lands;
  landsPut(a, a.was);
  a.confirm = "";
  renderMain();
}
/** Undo on the last change: the lead's is put back by Cue (desk_lands_undo, the lead told), yours or one you said yes
 *  to by saving what was there before. */
function landsUndo() {
  const a = lands, u = a?.undo;
  if (!u || a.busy) return;
  a.undo = null;
  a.lit = null;
  if (u.id && typeof deskLandsUndo === "function") {
    // Put back quietly: its change coming in isn't another change to show.
    a.quiet = Date.now() + 8000;
    deskLandsUndo(u.id);
    return renderMain();
  }
  landsPut(a, u.snap);
  landsSave(false, false);
}
/** The box's draft, one per Desk: what you typed stays while the sheet is open again. */
const landsTellKey = (desk) => `ld-tell:${desk}`;
/** Send what's in the box to the Desk's lead, as the lead's own box sends it. The sheet stays: what the lead changes
 *  opens here (landsOutside). */
function landsTell() {
  const a = lands, d = a && deskOf(a.desk), key = a && landsTellKey(a.desk);
  if (!d || !draft(key).text.trim()) return;
  a.told = true;
  deskSendLead({ project: d.project }, key, draft(key).text.trim()).finally?.(() => renderMain());
  renderMain();
}
// Enter in the box sends it, as in the lead's own box; ⇧↵ a new line.
BOX_OWNERS.push({ owns: (key) => key.startsWith("ld-tell:"), send: () => landsTell() });
/** Leave the screen (Esc, its Esc, a click outside). A box still being typed in is saved first; one that sends work
 *  off this Mac asks Yes first and stays. What you typed for the lead stays. */
function landsLeave() {
  const a = lands;
  if (!a || a.busy) return;
  if (landsChanged(a)) {
    const off = landsSendsOff(a);
    if (off) { a.confirm = off; return renderMain(); }
    return landsSave(true);
  }
  lands = null;
  renderMain();
}
/** What was just saved, per Desk: { lands, model, at }. Shown at once, and kept over any update Cue built before the
 *  save that comes in after it (an update and a command's answer come back on their own ways), until one has it. */
const landsHeld = new Map();
const LANDS_HELD_MS = 10000;
/** What was just saved on Desk `desk` (`part` "lands", "model", "machines" or "landsOn"), kept on it from now: the screen opened again
 *  shows it, not what was there before. */
function landsKeep(desk, part, value) {
  landsHeld.set(desk, { ...landsHeld.get(desk), [part]: value, at: Date.now() });
  landsHeldApply(state);
}
/** Each update (app.js setState): what was just saved stays on its Desk until the update has it too. */
function landsHeldApply(s) {
  for (const [desk, h] of landsHeld) {
    const d = (s.desk?.projects || []).find((x) => x.project === desk);
    if (!d || Date.now() - h.at > LANDS_HELD_MS) { landsHeld.delete(desk); continue; }
    if ("model" in h) { if ((d.model || "") === h.model) delete h.model; else d.model = h.model; }
    // Its ways to land count too (#954): a save that changed only those has the same `set`.
    const key = (l) => JSON.stringify([l?.set, l?.ways ?? null, l?.way_default ?? null]);
    if ("lands" in h) { if (key(d.lands) === key(h.lands)) delete h.lands; else d.lands = h.lands; }
    // Its machines too: ticked ones, their folders and how many at once show again when the screen opens before the update has them.
    if ("machines" in h && d.machines) {
      const ms = d.machines.machines || [], m = h.machines;
      const has = JSON.stringify(d.machines.picked || []) === JSON.stringify(m.picked)
        && ms.every((x) => (!(x.name in m.folders) || x.folder === m.folders[x.name]) && (!(x.name in m.at) || x.at_once === m.at[x.name]));
      if (has) delete h.machines;
      else { d.machines.picked = [...m.picked]; for (const x of ms) { if (m.folders[x.name]) x.folder = m.folders[x.name]; if (m.at[x.name]) x.at_once = m.at[x.name]; } }
    }
    // The machine its work lands on (#1020).
    if ("landsOn" in h && d.machines) { if ((d.machines.lands_on ?? "") === h.landsOn) delete h.landsOn; else d.machines.lands_on = h.landsOn; }
    if (!("model" in h) && !("lands" in h) && !("machines" in h) && !("landsOn" in h)) landsHeld.delete(desk);
  }
}
/** landsSave's how-work-lands part: the set with its ways to land (the ways you added, the Desk's own way's name, and
 *  which one items use), and which parts you changed here (#1273): Cue changes push only when it's one of them, never
 *  from a screen that merely shows it. What's saved is what the screen had as it began: a change made meanwhile is
 *  saved next. */
function landsSaveSet(a) {
  const set = { ...landsOut(a.set, a.steps), ...ldwOut(a.ways) }, setNow = { ...a.set }, steps = { ...a.steps }, ways = ldwCopy(a.ways);
  const was = landsOut(a.was.set, a.was.steps);
  const chosen = Object.keys(set).filter((k) => JSON.stringify(set[k]) !== JSON.stringify(was[k]));
  return invoke("desk_lands_set", { desk: a.desk, lands: { ...set, chosen } }).then(
    (view) => { a.was.set = setNow; a.was.steps = steps; a.was.ways = ways; if (view?.set) landsKeep(a.desk, "lands", view); },
    (e) => { throw `how work lands: ${e}`; },
  );
}
/** landsSave's Ask me before part: the kinds ticked (main always), kept in the window's settings once saved. */
function landsSaveAsk(a) {
  const ticks = [...a.ab.ticks], kinds = askBeforeKinds().map((x) => x.key).filter((x) => x === "main" || ticks.includes(x));
  return invoke("ask_before_set", { project: a.ab.project, kinds }).then(
    (kept) => {
      a.was.ticks = ticks;
      const ow = state.settings?.project?.oneway;
      if (ow && Array.isArray(kept)) ow.set = { ...ow.set, [a.ab.project]: kept };
    },
    (e) => { throw `Ask me before: ${e}`; },
  );
}
/** Whether every ticked machine has its folder: a machine ticked waits for its folder before it's saved. */
const landsMachReady = (a) => !a.mach || a.mach.list.every((n) => !n || (a.mach.folders[n] || "").trim());
/** Save what you changed, together; then `close` the screen, else it says what was saved with Undo (`undoable`).
 *  A part that couldn't be saved says so and stays on the screen, changed; one that was saved counts as saved. A
 *  change made while it saved is saved next. */
function landsSave(close = false, undoable = true) {
  const a = lands;
  if (!a || a.busy) return;
  const prev = landsWasCopy(a.was), keys = landsDiff(a.was, landsWas(a)).filter((k) => k !== "mach" || landsMachReady(a));
  const jobs = [];
  if (landsSetChanged(a)) jobs.push(landsSaveSet(a));
  if (landsModelChanged(a)) {
    const model = a.model;
    jobs.push(invoke("desk_model_set", { desk: a.desk, model }).then(
      (saved) => { a.was.model = model; landsKeep(a.desk, "model", typeof saved === "string" ? saved : model === "default" ? "" : model); },
      (e) => { throw `the model: ${e}`; },
    ));
  }
  if (landsMachChanged(a) && landsMachReady(a)) {
    const mach = { list: [...a.mach.list], folders: { ...a.mach.folders }, at: { ...a.mach.at } };
    const machine_folders = Object.fromEntries(mach.list.filter(Boolean).map((n) => [n, (mach.folders[n] || "").trim()]));
    const machine_at_once = Object.fromEntries(Object.keys(mach.at).map((n) => [n, mach.at[n] || 3]));
    jobs.push(invoke("desk_lands_set", { desk: a.desk, lands: { machines: mach.list, machine_folders, machine_at_once } }).then(
      () => { a.was.mach = mach; landsKeep(a.desk, "machines", { picked: mach.list, folders: machine_folders, at: machine_at_once }); },
      (e) => { throw `${e}`; },
    ));
  }
  if (landsOnChanged(a)) {
    const on = a.landsOn;
    const after = jobs.slice();
    jobs.push(Promise.allSettled(after).then(() => invoke("desk_lands_set", { desk: a.desk, lands: { lands_on: on } })).then(
      () => { a.was.landsOn = on; landsKeep(a.desk, "landsOn", on); },
      (e) => { throw `where its work lands: ${e}`; },
    ));
  }
  if (landsAskChanged(a)) jobs.push(landsSaveAsk(a));
  if (!jobs.length) {
    if (close && lands === a) lands = null;
    return renderMain();
  }
  a.busy = true;
  a.undo = null;
  a.lit = null;
  renderMain();
  Promise.allSettled(jobs).then((rs) => {
    a.busy = false;
    a.sig = landsSig(deskOf(a.desk));
    const bad = rs.filter((r) => r.status === "rejected").map((r) => r.reason);
    if (bad.length) toast(`Couldn't save ${bad.join("; ")}`, 6000);
    else {
      a.confirm = "";
      a.edit = {};
      if (undoable) a.undo = { words: `Saved: ${landsSaid(a, keys)}`, snap: prev };
    }
    if (keys.some((k) => k !== "ask" && k !== "model")) landsPlanRead(a);
    if (lands !== a) return renderMain();
    if (close && !bad.length) { lands = null; return renderMain(); }
    if (!bad.length && landsChanged(a) && !close) return landsAuto();
    renderMain();
  });
}
/** Esc: back from the step editor; No while it asks Yes; back to the questions on a phone; else leave. */
function landsEscape() {
  if (!lands) return false;
  // The step editor (#1274): back to the settings, the step as it was.
  if (lands.stepEd) { lands.stepEd = null; renderMain(); }
  else if (lands.confirm) landsQaUndo();
  else landsLeave();
  return true;
}
document.addEventListener("click", (e) => {
  const c = e.target.closest?.("[data-lands-change]");
  if (!c) return;
  e.stopPropagation();
  landsChange(c.dataset.landsChange);
}, true);
/** A click on a question down the side, kept for next time as Settings keeps its tab: opened, true. */
function landsQClick(e) {
  const q = e.target.closest?.(".ld-dialog [data-ld-q]");
  if (!lands || !q) return false;
  e.stopPropagation();
  lands.q = q.dataset.ldQ;
  if (lands.q !== "old") landsQLast = lands.q;
  lands.listOnly = false;
  lands.lit = null;
  lands.undo = null;
  renderMain();
  return true;
}
document.addEventListener("click", (e) => {
  // How many at once on a machine (#711), in the range the Desk allows.
  const mn = e.target.closest?.(".ld-dialog [data-ld-mach-n]");
  if (lands?.mach && mn) {
    e.stopPropagation();
    const r = deskOf(lands.desk)?.machines?.at_once || {}, k = mn.dataset.ldMachN;
    lands.mach.at[k] = Math.min(r.max ?? 9, Math.max(r.min ?? 1, (lands.mach.at[k] || 3) + Number(mn.dataset.ldBy)));
    return landsAuto();
  }
  const mp = e.target.closest?.(".ld-dialog [data-ld-mach]");
  if (lands?.mach && mp) {
    e.stopPropagation();
    // Ticked or not (#661), kept in the screen's order; the last one ticked stays.
    const name = mp.dataset.ldMach, m = lands.mach, order = ["", ...(deskOf(lands.desk)?.machines?.machines || []).map((x) => x.name)];
    const list = m.list.includes(name) ? m.list.filter((n) => n !== name) : [...m.list, name];
    if (!list.length) return e.preventDefault();
    m.list = order.filter((n) => list.includes(n));
    landsAuto();
    // A machine just ticked with no folder yet: its box, ready to type in.
    const f = !m.folders[name] && m.list.includes(name) && document.querySelector(`.ld-dialog [data-ld-folder="${CSS.escape(name)}"]`);
    if (f) f.focus();
    return;
  }
  if (landsQClick(e)) return;
  const b = e.target.closest?.("[data-ld]:not([data-ld=scrim])") || (e.target.dataset?.ld === "scrim" ? e.target : null);
  if (!lands || !b) return;
  e.stopPropagation();
  const s = lands.set;
  const act = b.dataset.ld;
  const range = deskOf(lands.desk)?.lands?.at_once || {};
  if (act === "less" || act === "more") {
    s.at_once = act === "less" ? Math.max(range.min ?? 1, s.at_once - 1) : Math.min(range.max ?? 9, s.at_once + 1);
    return landsAuto();
  }
  else if (act === "old") return landsOldLook();
  else if (act === "old-yes") return landsOldRemove();
  else if (act === "old-no") lands.old = null;
  else if (act.startsWith("build-")) return landsBuildAct(act);
  else if (act === "close" || act === "scrim") return landsLeave();
  else if (act === "tell") return landsTell();
  else if (act === "undo") return landsUndo();
  else if (act === "qa-yes") { lands.confirm = lands.confirm || "yes"; return landsSave(); }
  else if (act === "qa-no") return landsQaUndo();
  else if (act === "back") { lands.listOnly = true; lands.lit = null; }
  else if (act === "away") {
    // Away has its own sheet (desk/away.js): this one closes for it, a box still typed in saved first.
    const d = deskOf(lands.desk);
    if (landsChanged(lands)) landsSave(true); else lands = null;
    if (d && typeof deskAwayOpen === "function") deskAwayOpen(d.project);
  }
  renderMain();
}, true);
document.addEventListener("change", (e) => {
  const t = e.target.closest?.(".ld-dialog [data-ld-model]");
  if (!t || !lands) return;
  lands.model = t.value || "default";
  landsAuto();
}, true);
document.addEventListener("input", (e) => {
  const f = e.target.closest?.(".ld-dialog [data-ld-folder]");
  if (f && lands?.mach) lands.mach.folders[f.dataset.ldFolder] = f.value;
}, true);
