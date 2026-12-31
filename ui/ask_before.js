"use strict";
/** Ask me before (desk/one_way.rs, hub/guard.rs): per project, the steps its Desk's lead and sessions stop and ask you
 *  first about. Asked once, as a project's Desk gets a lead (a Desk's `ask_before`: its words, whether it was asked,
 *  what the question ticks, any One-way setting carried over); changed later from where it's shown. The kinds and
 *  their words come from Settings' `project.oneway` (desk/one_way.rs view): only those Cue checks are offered. */
let askBefore = null;              // { project, ticks: [keys], more, change, busy }
const askBeforeSkip = new Set();   // projects answered here, until Cue's next update says so

const askBeforeKinds = () => state.settings?.project?.oneway?.kinds || [];
/** What `project` has now: what you set, else the default. */
function askBeforeNow(project) {
  const ow = state.settings?.project?.oneway || {};
  return Array.isArray(ow.set?.[project]) ? ow.set[project] : ow.default || ["main"];
}
/** A Desk with a lead whose project hasn't been asked: the question, once. */
function askBeforeDue() {
  if (askBefore || !askBeforeKinds().length) return;
  const d = (state.desk?.projects || []).find((x) => x.lead && x.ask_before && !x.ask_before.asked && x.ask_before.project && !askBeforeSkip.has(x.ask_before.project));
  if (d) askBefore = { project: d.ask_before.project, ticks: [...(d.ask_before.ticks || [])], more: false, change: false, busy: false };
}
/** Change it for `project`: on the project's settings screen (lands.js) when a Desk runs it, else its own dialog
 *  (a lead's page on a project with no Desk). */
function askBeforeChange(project) {
  if (!project) return;
  const d = typeof landsDeskFor === "function" && landsDeskFor(project);
  if (d) return landsChange(d.id || d.project, "ask");
  askBefore = { project, ticks: [...askBeforeNow(project)], more: false, change: true, busy: false };
  renderMain();
}
/** The short words for each kind, in a Desk's header line. */
const AB_SHORT = { main: "push to main", push: "any push", release: "release", deploy: "deploy", data: "delete", outside: "outside files" };
/** What a Desk asks before (its `ask_before`, from desk_view), in short words: "push to main, release, delete", or
 *  "nothing". Shown in the Desk's one header line (lands.js deskSettingsLine). */
const askBeforeWords = (ab, skip = []) => (ab.kinds || []).filter((k) => !skip.includes(k.key)).map((k) => AB_SHORT[k.key] || k.label.toLowerCase()).join(", ") || "nothing";
const AB_FIRST = ["main", "release", "data"];
const AB_CHECK = `<svg viewBox="0 0 12 12" width="11" height="11" aria-hidden="true"><path d="M2.5 6.3l2.3 2.3 4.7-5" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
/** Deleting files's middle choice (#2097, desk/one_way.rs REBUILT): ask, except when all a delete removes is build
 *  folders that can be rebuilt. Kept with the kinds as "rebuilt", only while Deleting files is ticked. */
const AB_REBUILT = "rebuilt";
const AB_REBUILT_LABEL = "Except build folders that can be rebuilt";
const AB_REBUILT_HELP = "A delete goes ahead without asking only when all it removes is build folders git ignores, with nothing tracked in them, in the project or an item's copy. Anything else still asks. It's also your yes to Cue clearing build files.";
/** The middle choice, to save with the kinds ticked in `ticks`: ["rebuilt"] or []. */
const askBeforeRebuilt = (ticks) => (ticks.includes("data") && ticks.includes(AB_REBUILT) ? [AB_REBUILT] : []);
/** Kind `k`'s name, with the middle choice when `ticks` has it. */
const askBeforeLabel = (k, ticks) => (k.key === "data" && askBeforeRebuilt(ticks).length ? `${k.label}, except what can be rebuilt` : k.label);
/** Kind `k`'s row, ticked as `st` (this dialog's, or the settings screen's) has it; Deleting files ticked has the
 *  middle choice under it. */
function askBeforeRow(k, st = askBefore) {
  const on = st.ticks.includes(k.key);
  const row = `<button class="ab-row" role="checkbox" aria-checked="${on}" data-ab-kind="${esc(k.key)}"><span class="ab-box${on ? " on" : ""}">${on ? AB_CHECK : ""}</span>${esc(k.label)}</button>`;
  return k.key === "data" && on ? row + askBeforeRebuiltHtml(st, false) : row;
}
/** Deleting files's middle choice under its row: a box (`toggle` false) in this dialog, a switch on the settings screen. */
function askBeforeRebuiltHtml(st, toggle = true) {
  const on = st.ticks.includes(AB_REBUILT);
  const ctlHtml = toggle
    ? `<button type="button" class="toggle${on ? " on" : ""}" role="switch" aria-checked="${esc(String(on))}" aria-label="${esc(AB_REBUILT_LABEL)}" data-ab-kind="${AB_REBUILT}"><span></span></button>`
    : `<button class="ab-row ab-sub" role="checkbox" aria-checked="${esc(String(on))}" data-ab-kind="${AB_REBUILT}"><span class="ab-box${on ? " on" : ""}">${on ? AB_CHECK : ""}</span>${esc(AB_REBUILT_LABEL)}</button>`;
  const headHtml = toggle ? `<div class="ld-ask-row ab-sub" data-ab-rebuilt><span>${esc(AB_REBUILT_LABEL)}</span><span class="grow"></span>${ctlHtml}</div>` : ctlHtml;
  return `${headHtml}<div class="ld-hint ab-sub">${esc(AB_REBUILT_HELP)}</div>`;
}
/** The kinds' rows (less those in `skip`: on the settings screen pushing to main is its own row), ticked as `st` has them (this dialog's state, or the settings screen's in lands.js): the three
 *  first, and another already ticked (carried over) with them; the rest behind a "More:" button until `st.more`, with
 *  those Cue can't check. */
function askBeforeRows(st, skip = []) {
  const kinds = askBeforeKinds().filter((k) => !skip.includes(k.key)), offered = kinds.filter((k) => k.offered);
  const first = offered.filter((k) => AB_FIRST.includes(k.key) || st.ticks.includes(k.key));
  const rest = offered.filter((k) => !first.includes(k));
  const unchecked = kinds.filter((k) => !k.offered);
  const moreLine = [...rest, ...unchecked].map((k) => k.label.toLowerCase()).join(", ");
  const row = (k) => askBeforeRow(k, st);
  const more = !moreLine ? "" : !st.more
    ? `<button class="ab-more" data-ab="more">More: ${esc(moreLine)}</button>`
    : `${rest.map(row).join("")}${unchecked.length ? `<div class="ab-note">Not offered, as Cue can't check them: ${unchecked.map((k) => `${esc(k.label.toLowerCase())} (${esc(k.why)})`).join("; ")}. Sessions on another machine are told, not stopped.</div>` : ""}`;
  return `<div class="ab-rows">${first.map(row).join("")}${more}</div>`;
}
/** A click on a kind's row (ticks it or not) or on More, for `st`: whether it was one. */
function askBeforeClick(st, e) {
  const k = e.target.closest?.("[data-ab-kind]"), more = e.target.closest?.('[data-ab="more"]');
  if (k) {
    const key = k.dataset.abKind;
    st.ticks = st.ticks.includes(key) ? st.ticks.filter((x) => x !== key) : [...st.ticks, key];
    // Not asking before a delete at all: no middle choice left.
    if (key === "data" && !st.ticks.includes("data")) st.ticks = st.ticks.filter((x) => x !== AB_REBUILT);
  } else if (more) st.more = true;
  else return false;
  e.stopPropagation();
  renderMain();
  return true;
}
function askBeforeHtml() {
  askBeforeDue();
  if (!askBefore) return "";
  const name = typeof projLabel === "function" ? projLabel(askBefore.project) : askBefore.project;
  return `<div class="move-scrim"><div class="move-dialog ab-dialog" role="dialog" aria-labelledby="ab-title">
    <div class="move-title" id="ab-title">Ask me before</div>
    <div class="end-text">The lead and its sessions stop and ask you first. In ${esc(name)}.</div>
    ${askBeforeRows(askBefore)}
    <div class="ab-note">Cue reads each command's own words, so a push, tag or delete run inside a script isn't seen, nor a move that throws a file away (mv x /dev/null). A tag pushed by a name that isn't a version (v2-ui-fixes) counts as a plain push. Deleting a branch with git branch -D (or -d --force) counts as deleting.</div>
    <div class="row-btns"><span class="grow"></span><button class="btn" data-ab="${askBefore.change ? "cancel" : "later"}">${askBefore.change ? "Cancel" : "Not now"} <kbd>Esc</kbd></button><button class="btn primary" data-ab="save"${askBefore.busy ? " disabled" : ""}>Save</button></div>
  </div></div>`;
}
/** Your answer: `kinds` ticked, or null for Not now (asked, the setting kept). */
function askBeforeAnswer(kinds) {
  const a = askBefore;
  if (!a || a.busy) return;
  if (!a.change) askBeforeSkip.add(a.project);
  a.busy = true;
  renderMain();
  invoke("ask_before_set", { project: a.project, kinds }).then(
    () => { if (askBefore === a) askBefore = null; renderMain(); },
    (e) => { a.busy = false; toast(`Couldn't save Ask me before: ${e}`); renderMain(); },
  );
}
/** Esc: Not now for the question, Cancel for a change. */
function askBeforeEscape() {
  if (!askBefore) return false;
  if (askBefore.change) { askBefore = null; renderMain(); }
  else askBeforeAnswer(null);
  return true;
}
document.addEventListener("click", (e) => {
  const c = e.target.closest?.("[data-ab-change]");
  if (!c) return;
  e.stopPropagation();
  askBeforeChange(c.dataset.abChange);
}, true);
// This dialog's clicks only: the settings screen (lands.js) handles its own rows with askBeforeClick.
document.addEventListener("click", (e) => {
  if (!askBefore || !e.target.closest?.(".ab-dialog")) return;
  if (askBeforeClick(askBefore, e)) return;
  const act = e.target.closest?.("[data-ab]")?.dataset.ab;
  if (!act) return;
  e.stopPropagation();
  if (act === "cancel") { askBefore = null; return renderMain(); }
  if (act === "later") return askBeforeAnswer(null);
  if (act === "save") return askBeforeAnswer(askBeforeKinds().map((x) => x.key).filter((x) => askBefore.ticks.includes(x)).concat(askBeforeRebuilt(askBefore.ticks)));
}, true);
