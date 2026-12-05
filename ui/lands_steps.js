"use strict";
/** A Desk's steps in its settings (#1274), beside lands.js: each step one short line by its name (or a plain one
 *  from the scripts it runs), a tap opening it alone in a roomy editor over the settings; and under the calm view's
 *  sentences, the commands they name in a code block, a line each until tapped. Drawn from lands.js's screen state
 *  (`lands`), its step editor in `lands.stepEd`, the open code blocks in `lands.codeOpen`. */
/** A step's line read as desk/lands.rs step_name and step_run read it: "[Build] app:build" is { name: "Build", cmd:
 *  "app:build" }, a line with no name all command. A shell's `[ -f x ]` (a space after the bracket) is a command. */
function landsStepParse(line) {
  const x = (line || "").trim(), r = /^\[([^\s\]][^\]]*)\]\s*(\S.*)$/.exec(x);
  return r ? { name: r[1].trim(), cmd: r[2].trim() } : { name: "", cmd: x };
}
/** A plain name for a step that has none (#1274), from the scripts it runs, as desk/plain.rs step_scripts reads them:
 *  "node scripts/check-window.mjs … tests/html_escape.test.js" is "Check window and html escape". None found: "", and
 *  the list shows the command itself. */
function landsStepGuess(cmd) {
  const names = [];
  for (const word of (cmd || "").split(/[\s"'=;&|()]+/)) {
    const parts = word.split("/"), at = parts.findIndex((p) => ["scripts", "tests", "bin"].includes(p));
    if (at < 0 || at + 1 >= parts.length) continue;
    const stem = parts[parts.length - 1].split(".")[0];
    if (!/^[A-Za-z]/.test(stem)) continue;
    const name = stem.replace(/[-_]+/g, " ").trim().replace(/\s+/g, " ");
    if (name && !names.includes(name)) names.push(name);
  }
  if (!names.length) return "";
  const said = names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
  return said[0].toUpperCase() + said.slice(1);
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
  const where = ldfStepsWay(e.k) ? "" : ldfHelp(m, part, "command");
  return `<div class="scrim ld-scrim ld-step-scrim"><div class="sheet ld-dialog ld-step-ed" role="dialog" aria-labelledby="ld-title">
    <div class="sheet-head"><h3 class="move-title" id="ld-title">${esc(title)}</h3><span class="ld-hint ld-step-of">${e.i < 0 ? "New step" : `Step ${e.i + 1} of ${esc(String(n))}`}</span><span class="grow"></span><kbd class="ld-esc" data-ld-step-act="cancel" role="button" aria-label="Back without changing it">Esc</kbd></div>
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
/** The commands a calm row's sentence names its steps by (#1274), as saved: the check's steps, and after landing your
 *  own (Cue's own build, install and restart are said in words only). */
function landsQaCmds(key) {
  const s = deskOf(lands.desk)?.lands?.set || {};
  const steps = key === "check" ? (s.check === "command" ? s.check_steps : []) : key === "done" && s.after === "command" && !(s.onto || "").trim() ? s.after_steps : [];
  return (steps || []).map((x) => landsStepParse(x).cmd).filter((c) => c && !/^app:(build|install|restart)$/.test(c));
}
/** Under a calm row's sentence: the commands it runs in a code block, a line each and cut to it, all of each shown
 *  on a tap and folded again on another. */
function landsQaCodeHtml(key) {
  const cmds = landsQaCmds(key);
  if (!cmds.length) return "";
  const open = !!lands.codeOpen?.[key];
  return `<button type="button" class="ld-qa-code${open ? " open" : ""}" data-ld-code="${esc(key)}" aria-expanded="${open ? "true" : "false"}" aria-label="${open ? "Fold the commands" : "Show the whole commands"}">${cmds.map((c) => `<code class="ld-qa-cmd">${esc(c)}</code>`).join("")}</button>`;
}
document.addEventListener("click", (e) => {
  const b = lands && e.target.closest?.(".ld-dialog [data-ld-code]");
  if (!b) return;
  e.stopPropagation();
  lands.codeOpen = { ...lands.codeOpen, [b.dataset.ldCode]: !lands.codeOpen?.[b.dataset.ldCode] };
  renderMain();
}, true);
