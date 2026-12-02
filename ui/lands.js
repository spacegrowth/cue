"use strict";
/** A project's settings (#381): how work lands (desk/lands.rs: where a Desk item works, how it lands, its check, what
 *  follows, push, and how many at once), Ask me before and old working folders, on one screen. Opened from the
 *  Desk header's Settings (#417). Changes wait on the screen until you press Save (#600), which applies them together;
 *  Cancel drops them, and leaving with some unsaved asks first. Away is on the Desk's own switch, not here. A Desk's `lands` (desk_view) has the setting now,
 *  its parts with each choice's words and whether it can be picked, and why when the folder decides it. Kept in Cue's
 *  own settings, never in the project. The lead can propose a change too (a LANDS: line): asked of you, saved on yes. */
let lands = null;   // { desk, set: { where, how, check, after, push, at_once, check_steps, after_steps }, steps, ab, was, leaving, busy, old }
// `was`: the settings as saved when the screen opened ({ set, steps, ticks }), to tell what you changed; `leaving`: you
// asked to leave with changes unsaved, and the screen asks first.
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
/** Open Desk `desk`'s settings (#1258): its three lines and a box to tell its lead what to change, with All settings
 *  under them for every tab. On tab `tab` (else the last one looked at), every tab at once; so too on a Desk without
 *  its lines. */
function landsChange(desk, tab) {
  const d = deskOf(desk), l = d?.lands;
  if (!l) return;
  const project = d.ask_before?.project || d.workspace_project || l.project;
  // Your own steps, one per line while you edit them.
  const steps = { check: (l.set.check_steps || []).join("\n"), after: (l.set.after_steps || []).join("\n") };
  // Pushing to main isn't an Ask me before row here: the push row says what happens (#692). Sessions never push main
  // themselves, so it stays asked; saving the screen keeps it so (landsSave adds it). Not added here: opening the
  // screen on a project asked without it would count as a change, and leaving would ask first (#1258).
  const now = project && askBeforeKinds().length ? [...askBeforeNow(project)] : null;
  const ab = now ? { project, ticks: now, more: false, stored: now } : null;
  // Where its new sessions start (#597): this Mac and the machines you ticked (#661, its new items spread over them),
  // each machine with the folder of the Desk's clone there and how many of its items may work there at once (#711).
  const ms = d.machines?.machines || [];
  const picked = (d.machines?.picked || [d.machines?.machine || ""]).filter((n) => !n || ms.some((m) => m.name === n));
  const mach = ms.length ? { list: picked.length ? picked : [""], folders: Object.fromEntries(ms.map((m) => [m.name, m.folder || ""])), at: Object.fromEntries(ms.map((m) => [m.name, m.at_once || 3])) } : null;
  const model = d.model || "default";
  // The machine its work lands on (#1020): "" for This Mac.
  const landsOn = d.machines?.lands_on ?? "";
  // Ask me first is on When it's done now (#943), opened in place.
  lands = ldfInit({ desk, all: !!tab || !(l.qa || l.lines || []).length, open: null, confirm: "", tab: tab === "ask" ? "done" : tab || landsTabLast, askOpen: tab === "ask", edit: {}, set: { ...l.set }, steps, ab, mach, model, landsOn });
  lands.ways = ldwInit(l);
  landsPlanRead(lands);
  lands.was = { ways: ldwCopy(lands.ways), set: { ...lands.set }, steps: { ...steps }, ticks: ab ? [...ab.stored] : null, mach: mach ? { list: [...mach.list], folders: { ...mach.folders }, at: { ...mach.at } } : null, model, landsOn };
  renderMain();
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
/** Where an item works changed while items are open: what happens to them, said before it's saved. An item already
 *  started keeps the folder it has (desk/hub/landing/trees.rs gives a copy only as an item starts working). */
function landsWhereNote() {
  const was = lands.was.set.where, now = lands.set.where;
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
/** The tabs, New Desk's steps after its first (#943 option F); the last one looked at opens next time. */
const LD_TABS = [["tests", "Tests and checks"], ["done", "When it's done"], ["ways", "Ways to land"], ["runs", "What runs"], ["crew", "Crew"], ["where", "Where it works"], ["more", "More"]];
let landsTabLast = "tests";
/** Where it works' and More's choices: those that can be picked, and those not built yet (shown, saying so). One the
 *  folder rules out isn't shown: the Desk's `why` says why. */
function landsSeg(p) {
  const shown = p.choices.filter((c) => c.ok || c.why === "not yet");
  return `<div class="seg ld-seg" role="radiogroup" aria-label="${esc(LD_TITLES[p.key] || p.label)}">${shown.map((c) => {
    const on = lands.set[p.key] === c.key;
    return c.ok
      ? `<button type="button" role="radio" aria-checked="${on}" class="${on ? "on" : ""}" data-ld-part="${esc(p.key)}" data-ld-pick="${esc(c.key)}">${esc(c.label)}</button>`
      : `<button type="button" role="radio" aria-checked="false" disabled>${esc(c.label)} <span class="ld-not">${esc(c.why)}</span></button>`;
  }).join("")}</div>`;
}
/** One row as Settings' rows are: its name and a line of help on the left, its choice on the right. */
const landsRow = (title, help, control, extra = "", attrs = "") => `<div class="ld-row${extra ? " stack" : ""}"${attrs}><div class="ld-line"><div class="ld-text"><div class="ld-label">${esc(title)}</div>${help ? `<div class="ld-hint">${help}</div>` : ""}</div><div class="ld-ct">${control}</div></div>${extra}</div>`;
/** A step's line read as desk/lands.rs step_name and step_run read it: "[Build] app:build" is { name: "Build", cmd:
 *  "app:build" }, a line with no name all command. A shell's `[ -f x ]` (a space after the bracket) is a command. */
function landsStepParse(line) {
  const x = (line || "").trim(), r = /^\[([^\s\]][^\]]*)\]\s*(\S.*)$/.exec(x);
  return r ? { name: r[1].trim(), cmd: r[2].trim() } : { name: "", cmd: x };
}
/** A plain name for a step that has none (#1274), from the first script it runs: "node scripts/check-window.mjs …"
 *  is "Check window". None found: "", and the list shows the command itself. */
function landsStepGuess(cmd) {
  const s = /(?:^|[\s"'/=])(?:scripts|tests|bin)\/(?:[\w.-]+\/)*([A-Za-z][\w-]*)/.exec(cmd || "")?.[1];
  if (!s) return "";
  const w = s.replace(/[-_]+/g, " ").trim();
  return w ? w[0].toUpperCase() + w.slice(1) : "";
}
/** Where an item works, or when an item waiting on another starts: a row as the others are. */
const landsPart = (p) => ldfRow(LD_TITLES[p.key] || p.label, landsSeg(p), LD_HELP[p.key]?.[lands.set[p.key]] || "", p.key === "where" ? landsWhereNote() : "", ` data-ld-key="${esc(p.key)}"`);
/** At once: the most of this Desk's items at work on This Mac together, however they work there (#798: in the
 *  shared folder and on a branch too; in their own copies it's also the most copies). With machines it's theirs too
 *  (landsMach). */
function landsAtOnce(l) {
  if (lands.mach) return "";
  const n = lands.set.at_once, min = l.at_once?.min ?? 1, max = l.at_once?.max ?? 9;
  const more = `More than ${n === 1 ? "one waits" : `${n === 2 ? "two" : n === 3 ? "three" : n} wait`} ${lands.set.where === "copy" ? "for a free copy" : "in Up next and start by themselves as one finishes"}.`;
  return landsRow("At once", more, `<div class="ld-step">
    <button class="btn" data-ld="less" aria-label="Fewer"${n <= min ? " disabled" : ""}>−</button><b class="ld-n">${n}</b><button class="btn" data-ld="more" aria-label="More"${n >= max ? " disabled" : ""}>+</button></div>`, "", ` data-ld-sec="at-once"`);
}
/** The model a Desk's new sessions start on (#620). */
const landsModelRow = () => landsRow("New sessions start on", "The model, from Claude Code's list on this Mac.", landsModelPick(), "", ` data-ld-sec="model"`);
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
  const row = (key, label, count, folder) => `<div class="ld-mach-row"><label class="ld-mach-tick"><input type="checkbox" data-ld-mach="${esc(key)}"${m.list.includes(key) ? " checked" : ""}><span class="ld-mach-name">${esc(label)}</span></label>${count}</div>${folder}`;
  const mac = row("", "This Mac", step(lands.set.at_once, lo, hi, (by) => `data-ld="${by < 0 ? "less" : "more"}"`, "This Mac"), "");
  const rows = ms.map((x) => {
    const name = x.full || x.label, k = m.at[x.name] || 3;
    const folder = m.list.includes(x.name) ? `<input class="ld-cmd ld-folder ld-mach-folder" type="text" spellcheck="false" aria-label="Folder of the project on ${esc(name)}" placeholder="Project folder there, e.g. ~/code/project" data-ld-folder="${esc(x.name)}" value="${esc(m.folders[x.name] || "")}">` : "";
    return row(x.name, name, step(k, min, max, (by) => `data-ld-mach-n="${esc(x.name)}" data-ld-by="${by}"`, name), folder);
  }).join("");
  const help = "Tick where new items start. The number is how many work there at once; more wait their turn.";
  return `<div data-ld-sec="machine">${landsRow("Machines", help, "", `<div class="ld-mach-list" role="group" aria-label="Machines">${mac}${rows}</div>`)}</div>`;
}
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
  return `<div data-ld-sec="lands-on">${landsRow("Lands on", help, sel)}</div>`;
}
document.addEventListener("change", (e) => {
  const t = lands && e.target.closest?.(".ld-dialog [data-ld-lands-on]");
  if (!t) return;
  lands.landsOn = t.value;
  lands.leaving = false;
  const f = document.querySelector(".ld-dialog .ld-foot");
  if (f) f.outerHTML = landsFoot();
}, true);
/** Option F of #943: each row a question, its choice, and one line of help for the choice picked. They draw from a
 *  model `m`, this screen's `lands` ({ set, steps, edit, ab, l, src }). Where it works and More keep their own words. */
const LD_TITLES = { where: "Each item works in", waits: "Items waiting on another start" };
const LD_HELP = {
  where: { shared: "The project's own folder. The Desk commits only the item's own files.", copy: "Its own copy of the project, cut from main when it starts.", branch: "Its own branch in the project's folder, one item at a time." },
  waits: { landed: "An item queued after another starts once that one is on main.", checked: "An item queued after another starts once you've said that one looks right." },
};
/** Crew as a Desk has it before you change it (an older Cue's Desk has none of these). */
const LDF_CREW = { crew_split: "auto", crew_at_once: 3, crew_back: "auto", crew_review: "code", crew_rounds: 1 };
const LDF_RANGE = { crew_at_once: { min: 1, max: 9 }, crew_rounds: { min: 0, max: 5 } };
/** A row's question, its choices and the help for each. Tests' help says what Cue stops (desk/test_runs.rs, #942):
 *  with No tests any test run, with What they change a run of the whole suite; the other two it only asks for. */
const LDF = {
  tests: ["Should sessions write tests?", [["none", "No tests"], ["changed", "What they change"], ["changed_full", "Changed, then all"], ["all", "All of them"]],
    { none: "Cue stops any test a session starts. Nothing is tested.", changed: "Cue stops a run of the whole suite; tests for what changed run.", changed_full: "The tests for what changed as they work, all of them before done.", all: "Every test before they say done." }],
  check: ["Check it before it lands?", [["none", "No, land it"], ["command", "Yes, run my checks"]],
    { none: "Nothing is run. It lands as not checked.", command: "Your steps run on main plus the item. One fails, nothing lands." }],
  how: ["How does it get onto main?", [["squash", "One commit"], ["merge", "A merge"], ["pr", "A pull request"], ["owner", "I commit it"]],
    { squash: "One commit, named after the item.", merge: "A merge commit, the item's commits under it.", pr: "A pull request per item. It lands once that's merged.", owner: "Nothing is committed. You look and commit." }],
  after: ["Once it's on main?", [["nothing", "Nothing"], ["deploy", "Deploy it"], ["command", "Run my steps"]],
    { nothing: "An item is done once it's on main.", command: "Your steps, in the main folder, once it's on main." }],
  // When the steps after landing run (#1264): as each item lands, or gathered under Waiting to install till Install now.
  after_when: ["When do they run?", [["each", "As each item lands"], ["queue", "When I say install"]],
    { each: "Right after each item is on main.", queue: "Items wait under Waiting to install. Your steps run once for all of them when you tap Install now or tell the lead." }],
  push: ["Send it to GitHub?", [["after", "Right away"], ["ask", "Ask me"], ["never", "Never"]],
    { after: "As soon as it lands. Nothing there is ever overwritten.", ask: "You're asked each time.", never: "You push it yourself." }],
  crew_split: ["May a session start crew members?", [["off", "Never"], ["auto", "When the lead decides"], ["on", "Always"]],
    { off: "Sessions do the work themselves, one at a time." }],
  crew_back: ["When crew work comes back?", [["auto", "The lead handles it"], ["wait", "Ask me"]],
    { auto: "The lead sends fixes back or takes it; you're asked only after that.", wait: "Each piece waits for your Commit or Send fixes." }],
  crew_review: ["Review crew work?", [["code", "If it changed files"], ["always", "Always"], ["never", "Never"]], {}],
  crew_commit: ["Who commits crew work?", [["review", "Cue, after a clean review"], ["commit", "Cue, right away"], ["never", "I do"]],
    { review: "Onto the crew member's branch, once its review is clean.", commit: "Onto its branch as it finishes, with no review.", never: "Nothing is committed by itself." }],
};
/** The Desk's view of how work lands that model `m` draws from (its parts and ranges). */
const ldfL = (m) => (m === lands ? deskOf(lands.desk)?.lands : m.l) || null;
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
const ldfLabel = (m, key) => LDF[key][1].find(([k]) => k === ldfNow(m, key))?.[1] || "";
/** A row's choices: one the folder rules out isn't shown, one not built yet is, saying so. */
function ldfSeg(m, key) {
  const [q, cs] = LDF[key], now = ldfNow(m, key), part = (ldfL(m)?.parts || []).find((p) => p.key === key);
  const off = ldfOntoOff(m, key);
  const choicesHtml = cs.map(([k, label]) => {
    if (off[k]) return `<button type="button" role="radio" aria-checked="false" disabled>${esc(label)} <span class="ld-not">${esc(off[k])}</span></button>`;
    const c = part?.choices.find((x) => x.key === (k === "deploy" ? "command" : k));
    if (c && !c.ok && c.why !== "not yet") return "";
    if (c && !c.ok) return `<button type="button" role="radio" aria-checked="false" disabled>${esc(label)} <span class="ld-not">${esc(c.why)}</span></button>`;
    return `<button type="button" role="radio" aria-checked="${now === k}" class="${now === k ? "on" : ""}" data-ld-part="${key}" data-ld-pick="${k}">${esc(label)}</button>`;
  }).join("");
  return `<div class="seg ld-seg" role="radiogroup" aria-label="${esc(q)}">${choicesHtml}</div>`;
}
/** One row: its question, its choice, the help for the choice picked, then what goes under it. */
const ldfRow = (q, seg, help, extra = "", attrs = "", tag = "") => `<div class="ld-q"${attrs}><div class="ld-label">${esc(q)}${tag}</div>${seg}${help ? `<div class="ld-hint">${esc(help)}</div>` : ""}${extra}</div>`;
/** A question's row; in New Desk, where the look found its answer under it (`m.src`). */
function ldfQ(m, key, extra = "", tag = "") {
  const [q, , help] = LDF[key], src = m.src?.[key];
  // Its words name the branch finished work goes on (#1190): "Once it's on next?", "An item is done once it's on next."
  const on = (t) => (ldfOntoOn(m) ? t.replace(/\bmain\b/g, m.set.onto.trim()) : t);
  return ldfRow(on(q), ldfSeg(m, key), on(ldfStepsShown(m, key) ? "" : help[ldfNow(m, key)] || ""), `${extra}${src ? `<div class="nd-src ld-src">${src}</div>` : ""}`, ` data-ld-key="${key}"`, tag);
}
/** The steps text `k` names: "check" or "after" (the Desk's own), or "way:<n>:check|after" (a way you added, #954). */
const ldfStepsWay = (k) => /^way:(\d+):(check|after)$/.exec(k);
function ldfStepsGet(m, k) {
  const w = ldfStepsWay(k);
  return (w ? m.ways?.list[+w[1]]?.[w[2]] : m.steps[k]) || "";
}
function ldfStepsPut(m, k, text) {
  const w = ldfStepsWay(k);
  if (!w) m.steps[k] = text;
  else if (m.ways?.list[+w[1]]) m.ways.list[+w[1]][w[2]] = text;
}
/** Steps `k` (#1274): one short line per step, its name (or a plain one for a step with none), the command folded away.
 *  A step tapped opens it alone in the step editor (landsStepEdHtml); Add a step opens it empty. */
function ldfStepsHtml(m, k) {
  const rowsHtml = ldwLines(ldfStepsGet(m, k)).map((x, i) => {
    const s = landsStepParse(x), t = s.name || landsStepGuess(s.cmd);
    return `<button type="button" class="ld-step-row" data-ld-step="${esc(k)}" data-ld-i="${esc(String(i))}"><span class="ld-step-i">${i + 1}</span><span class="ld-step-t${t ? "" : " ld-mono"}">${esc(t || s.cmd)}</span><span class="ld-step-go">Edit</span></button>`;
  }).join("");
  return `<div class="ld-steplist" data-ld-steps-list="${esc(k)}">${rowsHtml ? `<div class="ld-step-rows">${rowsHtml}</div>` : `<div class="ld-hint ld-step-none">No steps yet.</div>`}<button type="button" class="ld-lk ld-step-add" data-ld-step-add="${esc(k)}">Add a step</button></div>`;
}
/** Whether row `key` shows your steps' list (#1274): its choice's help ("Your steps run on main plus the item…") is
 *  then in the step editor, so the tab stays short enough for a 900-high window (#447). */
const ldfStepsShown = (m, key) => (key === "check" || key === "after") && ldfNow(m, key) === "command";
/** The step editor's title and the part whose help it shows. */
function ldfStepsWhat(m, k) {
  const w = ldfStepsWay(k);
  if (!w) return k === "check" ? ["A step before it lands", "check"] : ["A step once it's on main", "after"];
  const name = (m.ways?.list[+w[1]]?.name || "").trim() || "This way";
  return [w[2] === "check" ? `${name}: a step before it goes in` : `${name}: a step after it's in`, w[2]];
}
/** One step, alone and roomy (#1274): its name, its whole command in a large box that wraps, the help for steps, and
 *  Done (back to the settings, the step changed), Cancel, or Remove step. Over the settings, in the same sheet. */
function landsStepEdHtml() {
  const m = lands, e = m.stepEd, n = ldwLines(ldfStepsGet(m, e.k)).length;
  const [title, part] = ldfStepsWhat(m, e.k);
  const help = (ldfL(m)?.parts || []).find((p) => p.key === part)?.choices.find((c) => c.key === "command")?.hint || "";
  // Where your steps run, the help the row shows for its choice when it has no list (ldfStepsShown).
  const where = ldfStepsWay(e.k) ? "" : LDF[part][2].command || "";
  return `<div class="scrim ld-scrim ld-step-scrim"><div class="sheet ld-dialog ld-step-ed" role="dialog" aria-labelledby="ld-title">
    <div class="sheet-head"><h3 class="move-title" id="ld-title">${esc(title)}</h3><span class="ld-hint ld-step-of">${e.i < 0 ? "New step" : `Step ${e.i + 1} of ${n}`}</span><span class="grow"></span><kbd class="ld-esc" data-ld-step-act="cancel" role="button" aria-label="Back without changing it">Esc</kbd></div>
    <div class="sheet-body">
      <label class="ld-step-f"><span class="ld-label">Name</span><input class="nf-in" type="text" maxlength="60" spellcheck="false" autocomplete="off" placeholder="${esc(landsStepGuess(e.cmd) || "e.g. Build")}" data-ld-step-f="name" value="${esc(e.name)}"></label>
      <div class="ld-hint" data-ld-step-name-hint>${esc(landsStepNameHint(e.cmd))}</div>
      <label class="ld-step-f"><span class="ld-label">Command</span><textarea class="ld-cmd ld-step-cmd" rows="12" spellcheck="false" autocomplete="off" autocorrect="off" autocapitalize="off" placeholder="e.g. npm test" data-ld-step-f="cmd">${esc(e.cmd)}</textarea></label>
      <div class="ld-hint">One command. A long one wraps here; Enter is Done.${where ? ` ${esc(where)}` : ""}</div>
      ${help ? `<div class="ld-hint ld-steps-help">${esc(help)}</div>` : ""}
    </div>
    <div class="ld-foot">${e.i >= 0 ? `<button class="btn deny" data-ld-step-act="remove">Remove step</button>` : ""}<span class="grow"></span><button class="btn" data-ld-step-act="cancel">Cancel</button><button class="btn primary" data-ld-step-act="done">Done</button></div>
  </div></div>`;
}
/** Under the name: how the list shows the step when its name is left empty. */
const landsStepNameHint = (cmd) => { const g = landsStepGuess(cmd); return g ? `Shown in the list. Left empty, it shows as “${g}”.` : "Shown in the list. Left empty, it shows the command."; };
/** Open step `i` of steps `k` (-1: a new one) in the editor. */
function landsStepOpen(m, k, i) {
  const s = i < 0 ? { name: "", cmd: "" } : landsStepParse(ldwLines(ldfStepsGet(m, k))[i]);
  m.stepEd = { k, i, name: s.name, cmd: s.cmd, orig: s };
}
/** Done in the step editor: the step written back in its place, the others as they were. A step not changed keeps its
 *  line exactly; one left with no command, or Remove step, is taken out. */
function landsStepDone(m, remove = false) {
  const e = m.stepEd, lines = ldwLines(ldfStepsGet(m, e.k));
  const cmd = e.cmd.replace(/\s*\n\s*/g, " ").trim(), name = e.name.replace(/[[\]\n]/g, "").trim();
  m.stepEd = null;
  if (!remove && e.i >= 0 && name === e.orig.name && cmd === e.orig.cmd) return;
  const line = remove || !cmd ? "" : name ? `[${name}] ${cmd}` : cmd;
  if (e.i < 0) { if (line) lines.push(line); } else if (line) lines[e.i] = line; else lines.splice(e.i, 1);
  ldfStepsPut(m, e.k, lines.join("\n"));
}
document.addEventListener("click", (e) => {
  if (!lands) return;
  const t = e.target;
  // Outside the step editor: nothing, so a long command typed isn't lost to a stray click.
  if (lands.stepEd && t.matches?.(".ld-step-scrim")) { e.stopPropagation(); return; }
  const row = t.closest?.(".ld-dialog [data-ld-step], .ld-dialog [data-ld-step-add]"), act = t.closest?.(".ld-step-ed [data-ld-step-act]");
  if (!row && !act) return;
  e.stopPropagation();
  if (row) landsStepOpen(lands, row.dataset.ldStep || row.dataset.ldStepAdd, row.dataset.ldStepAdd ? -1 : Number(row.dataset.ldI));
  else if (act.dataset.ldStepAct === "cancel") lands.stepEd = null;
  else landsStepDone(lands, act.dataset.ldStepAct === "remove");
  lands.leaving = false;
  renderMain();
  const f = lands?.stepEd && document.querySelector(".ld-step-ed [data-ld-step-f=\"cmd\"]");
  if (f) { f.focus(); f.setSelectionRange(f.value.length, f.value.length); }
}, true);
// Typing in the step editor: kept as you type, nothing drawn again, so the box keeps your caret.
document.addEventListener("input", (e) => {
  const t = lands?.stepEd && e.target.closest?.(".ld-step-ed [data-ld-step-f]");
  if (!t) return;
  lands.stepEd[t.dataset.ldStepF] = t.value;
  if (t.dataset.ldStepF !== "cmd") return;
  const name = document.querySelector('.ld-step-ed [data-ld-step-f="name"]'), hint = document.querySelector(".ld-step-ed [data-ld-step-name-hint]");
  if (name) name.placeholder = landsStepGuess(t.value) || "e.g. Build";
  if (hint) hint.textContent = landsStepNameHint(t.value);
}, true);
// Enter is Done: a step is one line, so the box never takes a new line.
document.addEventListener("keydown", (e) => {
  if (e.key !== "Enter" || e.shiftKey || e.isComposing || !lands?.stepEd || !e.target.closest?.(".ld-step-ed [data-ld-step-f]")) return;
  e.preventDefault();
  e.stopPropagation();
  landsStepDone(lands);
  renderMain();
}, true);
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
const ldfTests = (m) => ldfQ(m, "tests", "", `<span class="ld-rule">Cue holds to it</span>`) + ldfQ(m, "check", m.set.check === "command" ? ldfStepsHtml(m, "check") : "") + ldfQ(m, "how");
/** When it's done: which branch it goes on, what follows on main, GitHub, and what the lead and its sessions stop
 *  and ask you before. */
function ldfDone(m) {
  return ldfOnto(m) + ldfAfterPush(m) + ldfAsk(m);
}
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
  return ldfRow("Which branch does finished work go on?", segHtml, help, boxHtml, ` data-ld-key="onto"`);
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
  return `<div class="ld-q" data-ld-sec="ask">${head}${bare ? "" : `<div class="ld-hint">The lead and its sessions stop and ask you first.</div>`}${offered.map(row).join("")}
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
const ldfDraw = (m) => { if (m === lands) { lands.leaving = false; renderMain(); } };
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
  const was = m === lands && landsChanged(lands);
  if (t.matches("[data-ld-onto]")) {
    m.set.onto = t.value;
    m.touched?.add("onto");
    // The questions under it name the branch as you type; only they are drawn again, so the box keeps your caret.
    const rows = [...document.querySelectorAll('.ld-q[data-ld-key="after"], .ld-q[data-ld-key="push"]')].filter((r) => ldfOf(r) === m);
    if (rows.length === 2) { rows[1].remove(); rows[0].outerHTML = ldfAfterPush(m); }
    if (m === lands && was !== landsChanged(lands)) { const f = document.querySelector(".ld-dialog .ld-foot"); if (f) f.outerHTML = landsFoot(); }
    return;
  }
  m.steps.after = t.value.trim() ? `[Deploy] ${t.value.trim()}` : "";
  m.touched?.add("after");
  // The foot says "Unsaved changes" and Save comes on; only it is drawn again, so the box keeps your caret.
  if (m === lands && was !== landsChanged(lands)) { const f = document.querySelector(".ld-dialog .ld-foot"); if (f) f.outerHTML = landsFoot(); }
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
/** The tab: the Desk's own way, then each way you added, Add a way, and how to ask the lead for one. */
function ldwPane(m) {
  const w = m.ways;
  const def = (n) => (w.def === n ? `<span class="dkw-tag ld-way-def">Default</span>` : `<button type="button" class="ld-lk" data-ld-way-act="default">Make default</button>`);
  const name = (n, v) => `<input class="nf-in ld-way-name" type="text" maxlength="24" spellcheck="false" autocomplete="off" aria-label="Name of this way to land" placeholder="Name" data-ld-way-f="name" data-ld-way-n="${n}" value="${esc(v)}">`;
  // Its steps as the Desk's own are (#1274): a short line each, a tap opening the step editor.
  const steps = (n, x, k, label) => `<div class="ld-way-f"><span class="ld-label">${label}</span>${ldfStepsHtml(m, "way:" + n + ":" + k)}</div>`;
  const own = `<div class="ld-q ld-way" data-ld-way="-1"><div class="ld-way-h">${name(-1, w.base)}<span class="grow"></span>${def(-1)}</div><div class="ld-hint">This Desk's own way. Its steps are the ones on Tests and checks and When it's done.</div></div>`;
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
  lands.leaving = false;
  renderMain();
  // A way just added: its name is ready to type over.
  const f = act === "add" && document.querySelector(`.ld-dialog [data-ld-way-f="name"][data-ld-way-n="${w.list.length - 1}"]`);
  if (f) { f.focus(); f.select(); }
}, true);
// A way's name, when to use it and its steps as you type: only the foot is drawn again, so the box keeps your caret.
document.addEventListener("input", (e) => {
  const t = lands?.ways && e.target.closest?.(".ld-dialog [data-ld-way-f]");
  if (!t) return;
  const was = landsChanged(lands), n = Number(t.dataset.ldWayN), k = t.dataset.ldWayF;
  if (n < 0) lands.ways.base = t.value;
  else if (lands.ways.list[n]) lands.ways.list[n][k] = t.value;
  if (was !== landsChanged(lands)) { const f = document.querySelector(".ld-dialog .ld-foot"); if (f) f.outerHTML = landsFoot(); }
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
/** Over every tab while a step runs a script that isn't there: items won't land till it's changed. */
function landsPlanWarn() {
  const ms = landsPlanMissing(lands.plan?.v);
  if (!ms.length) return "";
  const lines = ms.map((s) => `<div>The step <b>${esc(s.name)}</b>${s.many ? ` (${esc(s.way)})` : ""} ${esc(s.missing[0].why)}.</div>`).join("");
  const see = lands.tab === "runs" ? "" : `<button type="button" class="ld-lk" data-ld-tab="runs">See what runs</button>`;
  return `<div class="ld-warn" role="alert" data-ld-missing>${lines}<div class="ld-warn-t">No item lands until it's changed or the script is added.</div>${see}</div>`;
}
/** One step: its name, where it comes from and what it does beyond checking on one line (so the tab fits the screen
 *  as every other tab does), then the command it runs. */
function landsPlanStep(s) {
  const kind = LDP_KIND[s.kind] ? `<span class="dkw-tag ld-run-kind" data-ld-kind="${esc(s.kind)}">${esc(LDP_KIND[s.kind])}</span>` : "";
  const miss = (s.missing || []).map((m) => `<div class="ld-run-miss">Missing: ${esc(m.why)}</div>`).join("");
  return `<div class="ld-run" data-ld-run="${esc(s.phase)}"><div class="ld-run-h"><b>${esc(s.name)}</b><span class="ld-hint">From ${esc(s.from)}</span>${kind}</div><div class="ld-mono ld-run-cmd">${esc(s.cmd)}</div>${miss}</div>`;
}
/** The What runs tab. */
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
    const head = many ? `<div class="ld-q ld-run-way"><div class="ld-label">${esc(w.name)}${w.default ? ` <span class="dkw-tag ld-way-def">Default</span>` : ""}</div></div>` : "";
    return `<div data-ld-plan-way="${esc(w.name)}">${head}${sec("Before it lands", check)}${sec("Once it's on main", after)}</div>`;
  }).join("");
  const note = landsSetChanged(lands) ? `<div class="ld-hint ld-tabnote">As saved: Save to see your changes here.</div>` : "";
  const away = v.read ? "" : `<div class="ld-hint ld-tabnote">This Desk's folder isn't on this Mac, so its scripts aren't looked at here.</div>`;
  return `${note}${away}${ways}${sec("Onto main", `<div class="ld-hint">${esc(v.onto)}</div>`)}
    ${sec("Sent to GitHub", `<div class="ld-mono ld-run-cmd">${esc(v.push)}</div><div class="ld-hint">From ${esc(v.push_from)}</div>`)}
    ${sec("Released", `<div class="ld-hint" data-ld-release>${esc(v.release)}</div>`)}`;
}
function landsHtml() {
  if (!lands) return "";
  const d = deskOf(lands.desk), l = d?.lands;
  if (!l) { lands = null; return ""; }
  if (lands.stepEd) return landsStepEdHtml();
  // Named as the Desk is: its settings are its own (#460).
  const name = d.name || (typeof projLabel === "function" ? projLabel(l.project) : l.project);
  const headHtml = `<div class="sheet-head"><h3 class="move-title" id="ld-title">Settings for ${esc(name)}</h3><span class="grow"></span><kbd class="ld-esc" data-ld="close" role="button" aria-label="Close">Esc</kbd></div>`;
  // The calm view (#1258): a row per subject, its answer in a full sentence and Change opening its choices in place
  // (#1263, option A of #1262), a box to tell the lead anything else, and All settings, quiet, under it.
  if (!lands.all) {
    const key = landsTellKey(lands.desk);
    const rowsHtml = (l.qa || []).length ? `<div class="ld-intro-calm">How this Desk handles each item you add.</div><div class="ld-qas">${l.qa.map(landsQaRowHtml).join("")}</div>`
      : `<div class="ld-lines">${(l.lines || []).map((t) => `<div class="ld-ln">${esc(t)}</div>`).join("")}</div>`;
    return `<div class="scrim ld-scrim" data-ld="scrim"><div class="sheet ld-dialog ld-calm" role="dialog" aria-labelledby="ld-title">${headHtml}
      ${rowsHtml}
      <div class="ld-tell"><textarea class="ld-tell-box" data-text="${esc(key)}" rows="2" placeholder="Something else? Tell the lead…" aria-label="Tell the lead what to change">${esc(draft(key).text)}</textarea><button class="btn primary" data-ld="tell">Send</button></div>
      <div class="ld-all-row"><button class="ld-all" data-ld="all">All settings</button></div></div></div>`;
  }
  const part = (k) => { const p = l.parts.find((x) => x.key === k); return p ? landsPart(p) : ""; };
  const tabs = LD_TABS;
  const tab = tabs.some(([k]) => k === lands.tab) ? lands.tab : "tests";
  const why = l.why ? `<div class="ld-why">${esc(l.why)}</div>` : "";
  const pane = {
    tests: `${why}<div data-ld-sec="lands">${ldfTests(lands)}</div>`,
    done: `<div data-ld-sec="lands">${ldfDone(lands)}</div>`,
    ways: `<div data-ld-sec="ways">${ldwPane(lands)}</div>`,
    runs: `<div data-ld-sec="runs">${landsPlanPane()}</div>`,
    crew: `<div data-ld-sec="crew">${ldfCrew(lands)}</div>`,
    where: `${why}<div data-ld-sec="lands">${part("where")}</div>${landsMach()}${landsOnRow()}${landsAtOnce(l)}${landsModelRow()}`,
    more: `<div data-ld-sec="lands">${part("waits")}</div>${landsOld()}`,
  }[tab];
  // As Settings is (sheets.js settingsSheet): a sheet, its title and Esc on one line, its tabs under it; a click
  // outside or Esc closes it (#447). Option A of #904 (#913).
  return `<div class="scrim ld-scrim" data-ld="scrim"><div class="sheet ld-dialog" role="dialog" aria-labelledby="ld-title">
    ${headHtml}
    <div class="set-tabs seg ld-tabs" role="tablist">${tabs.map(([k, t]) => `<button role="tab" class="${tab === k ? "on" : ""}" aria-selected="${tab === k}" data-ld-tab="${k}">${t}</button>`).join("")}</div>
    <div class="ld-hint ld-intro">Kept in Cue, not in the project. Save keeps what you changed on every tab.</div>
    <div class="sheet-body" data-ld-pane="${tab}">${landsPlanWarn()}${pane}</div>${landsFoot()}</div></div>`;
}
/** One of the calm view's rows (#1263): its subject, its answer, and Change; opened, its choices under the answer and
 *  Done, which saves them. A choice that sends work off this Mac (to GitHub, or a deploy) asks Yes first, in the row. */
function landsQaRowHtml(r) {
  const open = lands.open === r.key;
  const yesHtml = open && lands.confirm ? `<div class="ld-qa-yes" role="alertdialog" aria-label="Send work off this Mac?"><span class="ld-qa-yes-t">${esc(lands.confirm)} Save this?</span><span class="grow"></span><button type="button" class="btn" data-ld="qa-no">No</button><button type="button" class="btn primary" data-ld="qa-yes">Yes</button></div>` : "";
  const btnHtml = lands.busy && open ? `<span class="ld-lk ld-qa-busy">Saving…</span>` : `<button type="button" class="ld-lk" data-ld-qa="${esc(r.key)}">${open ? "Done" : "Change"}</button>`;
  return `<div class="ld-qa${open ? " open" : ""}" data-ld-qa-row="${esc(r.key)}"><div class="ld-qa-q">${esc(r.q)}</div><div class="ld-qa-a"><div class="ld-qa-t">${esc(r.a)}</div>${open ? `<div class="ld-qa-ch">${landsQaChoicesHtml(r.key)}</div>${yesHtml}` : ""}</div>${btnHtml}</div>`;
}
/** Row `key`'s choices, as All settings has them. */
function landsQaChoicesHtml(key) {
  const m = lands, hint = (k) => { const h = !ldfStepsShown(m, k) && LDF[k][2][ldfNow(m, k)]; return h ? `<div class="ld-hint">${esc(h)}</div>` : ""; };
  if (key === "check") return ldfSeg(m, "check") + hint("check") + (m.set.check === "command" ? ldfStepsHtml(m, "check") : "");
  if (key === "done") {
    const now = ldfNow(m, "after");
    const extra = m.set.after === "install" && now !== "nothing" ? `<div class="ld-hint">Builds, installs and restarts Cue from main.</div>` : now === "deploy" ? ldfDeploy(m) : now === "command" ? ldfStepsHtml(m, "after") : "";
    return ldfQ(m, "how") + ldfQ(m, "after", extra);
  }
  if (key === "push") return ldfSeg(m, "push") + hint("push");
  if (key === "ask") return ldfAsk(m, true) || `<div class="ld-hint">This Desk has no project to ask about.</div>`;
  if (key === "at_once") return m.mach ? `<div class="ld-hint">Each machine has its own number, under All settings, Where it works.</div>` : ldfNum(m, "at_once", "Up to", "at the same time; more wait in Up next.");
  return "";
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
/** The calm view's Change (open `key`) or Done (save what changed, closing the row). Opening another row saves the
 *  open one first. Nothing changed: it just closes. */
function landsQaToggle(key) {
  const a = lands;
  if (!a || a.busy) return;
  if (a.open && landsChanged(a)) {
    const off = landsSendsOff(a);
    if (off && !a.confirm) { a.confirm = off; return renderMain(); }
    a.next = a.open === key ? null : key;
    return landsSave(true);
  }
  a.open = a.open === key ? null : key;
  a.confirm = "";
  if (a.open === "ask") a.askOpen = true;
  renderMain();
}
/** No to a change that sends work off this Mac: the row's choices go back to what's saved. */
function landsQaUndo() {
  const a = lands, w = a.was;
  a.set = { ...w.set }; a.steps = { ...w.steps }; a.ways = ldwCopy(w.ways); a.model = w.model; a.landsOn = w.landsOn;
  if (a.ab) a.ab.ticks = [...w.ticks];
  if (a.mach) a.mach = { list: [...w.mach.list], folders: { ...w.mach.folders }, at: { ...w.mach.at } };
  a.afterMode = ldfOneDeploy(a.steps.after) != null ? "deploy" : "command";
  a.ontoOpen = !!a.set.onto;
  a.edit = {};
  a.confirm = "";
  renderMain();
}
/** The calm view's box, one per Desk: what you typed stays while the sheet is open again. */
const landsTellKey = (desk) => `ld-tell:${desk}`;
/** Send what's in the box to the Desk's lead, as the lead's own box sends it; the sheet closes on the lead's chat. */
function landsTell() {
  const a = lands, d = a && deskOf(a.desk), key = a && landsTellKey(a.desk);
  if (!d || !draft(key).text.trim()) return;
  lands = null;
  view = "desk"; deskSelect(d.id || d.project); deskOpen = null; deskPick = null; deskTab = "lead"; deskChatEnd = true;
  deskSendLead({ project: d.project }, key, draft(key).text.trim());
}
// Enter in the box sends it, as in the lead's own box; ⇧↵ a new line.
BOX_OWNERS.push({ owns: (key) => key.startsWith("ld-tell:"), send: () => landsTell() });
/** Save and Cancel under the screen; leaving with changes unsaved asks there first. */
function landsFoot() {
  const a = lands, changed = landsChanged(a);
  const save = `<button class="btn primary" data-ld="save"${a.busy || !changed ? " disabled" : ""}>${a.busy ? "Saving…" : "Save"}</button>`;
  if (a.leaving && changed) return `<div class="ld-foot ld-leaving" role="alertdialog" aria-label="Unsaved changes"><span class="ld-foot-t">Leave without saving your changes?</span><span class="grow"></span>
    <button class="btn" data-ld="stay">Keep editing</button><button class="btn deny" data-ld="discard">Discard</button>${save}</div>`;
  return `<div class="ld-foot"><span class="ld-foot-t" aria-live="polite">${changed ? "Unsaved changes" : ""}</span><span class="grow"></span>
    <button class="btn" data-ld="cancel">Cancel</button>${save}</div>`;
}
/** Leave the screen (Esc, its Esc, a click outside): at once with nothing changed, else it asks first. The calm view
 *  (#1258) changes nothing itself and has nowhere to ask, so it always closes; what you typed for the lead stays. */
function landsLeave() {
  if (!lands) return;
  if (lands.all && landsChanged(lands) && !lands.busy) lands.leaving = true;
  else if (!lands.busy) lands = null;
  renderMain();
}
/** What was just saved, per Desk: { lands, model, at }. Shown at once, and kept over any update Cue built before the
 *  save that comes in after it (an update and a command's answer come back on their own ways), until one has it. */
const landsHeld = new Map();
const LANDS_HELD_MS = 10000;
/** What was just saved on Desk `desk` (`part` "lands" or "model"), kept on it from now: the screen opened again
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
    if (!("model" in h) && !("lands" in h) && !("machines" in h)) landsHeld.delete(desk);
  }
}
/** landsSave's how-work-lands part: the set with its ways to land (the ways you added, the Desk's own way's name, and
 *  which one items use), and which parts you changed here (#1273): Cue changes push only when it's one of them, never
 *  from a screen that merely shows it. */
function landsSaveSet(a) {
  const set = { ...landsOut(a.set, a.steps), ...ldwOut(a.ways) }, steps = { ...a.steps }, ways = ldwCopy(a.ways);
  const was = landsOut(a.was.set, a.was.steps);
  const chosen = Object.keys(set).filter((k) => JSON.stringify(set[k]) !== JSON.stringify(was[k]));
  return invoke("desk_lands_set", { desk: a.desk, lands: { ...set, chosen } }).then(
    (view) => { a.was.set = { ...a.set }; a.was.steps = steps; a.was.ways = ways; if (view?.set) landsKeep(a.desk, "lands", view); },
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
/** Save: what you changed, applied together, then the screen closes. A part that couldn't be saved says so and
 *  stays on the screen, changed; one that was saved counts as saved. */
function landsSave(stay = false) {
  const a = lands;
  if (!a || a.busy || !landsChanged(a)) return;
  const jobs = [];
  if (landsSetChanged(a)) jobs.push(landsSaveSet(a));
  if (landsModelChanged(a)) {
    const model = a.model;
    jobs.push(invoke("desk_model_set", { desk: a.desk, model }).then(
      (saved) => { a.was.model = model; landsKeep(a.desk, "model", typeof saved === "string" ? saved : model === "default" ? "" : model); },
      (e) => { throw `the model: ${e}`; },
    ));
  }
  if (landsMachChanged(a)) {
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
      () => { a.was.landsOn = on; },
      (e) => { throw `where its work lands: ${e}`; },
    ));
  }
  if (landsAskChanged(a)) jobs.push(landsSaveAsk(a));
  a.busy = true;
  a.leaving = false;
  renderMain();
  Promise.allSettled(jobs).then((rs) => {
    a.busy = false;
    const bad = rs.filter((r) => r.status === "rejected").map((r) => r.reason);
    if (bad.length) toast(`Couldn't save ${bad.join("; ")}`, 6000);
    // Done on one of the calm view's rows (#1263): the sheet stays, that row closes, the next one opened.
    else if (stay) { a.open = a.next || null; a.next = null; a.confirm = ""; a.edit = {}; if (a.open === "ask") a.askOpen = true; }
    else if (lands === a) lands = null;
    renderMain();
  });
}
/** Esc: back to editing while it asks, else leave. */
function landsEscape() {
  if (!lands) return false;
  // The step editor (#1274): back to the settings, the step as it was.
  if (lands.stepEd) { lands.stepEd = null; renderMain(); }
  else if (lands.leaving) { lands.leaving = false; renderMain(); }
  else landsLeave();
  return true;
}
document.addEventListener("click", (e) => {
  const c = e.target.closest?.("[data-lands-change]");
  if (!c) return;
  e.stopPropagation();
  landsChange(c.dataset.landsChange);
}, true);
document.addEventListener("click", (e) => {
  // How many at once on a machine (#711), in the range the Desk allows.
  const mn = e.target.closest?.("[data-ld-mach-n]");
  if (lands?.mach && mn) {
    e.stopPropagation();
    const r = deskOf(lands.desk)?.machines?.at_once || {}, k = mn.dataset.ldMachN;
    lands.mach.at[k] = Math.min(r.max ?? 9, Math.max(r.min ?? 1, (lands.mach.at[k] || 3) + Number(mn.dataset.ldBy)));
    lands.leaving = false;
    return renderMain();
  }
  const mp = e.target.closest?.("[data-ld-mach]");
  if (lands?.mach && mp) {
    e.stopPropagation();
    // Ticked or not (#661), kept in the screen's order; the last one ticked stays.
    const name = mp.dataset.ldMach, m = lands.mach, order = ["", ...(deskOf(lands.desk)?.machines?.machines || []).map((x) => x.name)];
    const list = m.list.includes(name) ? m.list.filter((n) => n !== name) : [...m.list, name];
    if (!list.length) return e.preventDefault();
    m.list = order.filter((n) => list.includes(n));
    lands.leaving = false;
    return renderMain();
  }
  // A calm row's Change or Done (#1263).
  const qa = e.target.closest?.("[data-ld-qa]");
  if (lands && qa) {
    e.stopPropagation();
    return landsQaToggle(qa.dataset.ldQa);
  }
  // A tab, kept for next time as Settings keeps its own.
  const tb = e.target.closest?.("[data-ld-tab]");
  if (lands && tb) {
    e.stopPropagation();
    lands.tab = landsTabLast = tb.dataset.ldTab;
    return renderMain();
  }
  const b = e.target.closest?.("[data-ld]:not([data-ld=scrim])") || (e.target.dataset?.ld === "scrim" ? e.target : null);
  if (!lands || !b) return;
  e.stopPropagation();
  const s = lands.set;
  const act = b.dataset.ld;
  const range = deskOf(lands.desk)?.lands?.at_once || {};
  if (act === "less" || act === "more") {
    s.at_once = act === "less" ? Math.max(range.min ?? 1, s.at_once - 1) : Math.min(range.max ?? 9, s.at_once + 1);
    lands.leaving = false;
  }
  else if (act === "old") return landsOldLook();
  else if (act === "old-yes") return landsOldRemove();
  else if (act === "old-no") lands.old = null;
  else if (act === "close" || act === "scrim") return landsLeave();
  else if (act === "save") return landsSave();
  else if (act === "tell") return landsTell();
  else if (act === "qa-yes") { lands.confirm = lands.confirm || "yes"; return landsQaToggle(lands.open); }
  else if (act === "qa-no") return landsQaUndo();
  else if (act === "all") lands.all = true;
  else if (act === "cancel" || act === "discard") { if (!lands.busy) lands = null; }
  else if (act === "stay") lands.leaving = false;
  renderMain();
}, true);
document.addEventListener("change", (e) => {
  const t = e.target.closest?.("[data-ld-model]");
  if (!t || !lands) return;
  lands.model = t.value || "default";
  lands.leaving = false;
  renderMain();
}, true);
document.addEventListener("input", (e) => {
  const f = e.target.closest?.("[data-ld-folder]");
  if (f && lands?.mach) {
    const was = landsChanged(lands);
    lands.mach.folders[f.dataset.ldFolder] = f.value;
    if (was !== landsChanged(lands)) { const foot = document.querySelector(".ld-dialog .ld-foot"); if (foot) foot.outerHTML = landsFoot(); }
    return;
  }
}, true);
