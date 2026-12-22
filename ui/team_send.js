// ---------- how work goes out to a hosted lead's team (hub/team/out.rs; docs/dev/cue-teams.md §6) ----------
// The crew's mode on its tray ("Handle it ▾" / "Ask me ▾", team.js crewTray), opening its three settings (split work:
// Auto, the lead decides; Always; Never; which finished members are reviewed by themselves; and what happens once a
// review comes back), Cue's own /crew (Always for one message), and a task handed out by drag: text dropped on a hosted
// lead's card under Sessions shows the files it names, with who already changes each, before it goes as a new
// teammate. Cue adds the words; the lead does the rest.

/** Cue's own command: the message after it goes with the Team switch On, this once (hub/team/out.rs with_team). */
const TEAM_CMD = { name: "crew", kind: "cue", hint: "[what to do]", desc: "Split this message among the crew: each independent part to its own" };
/** The agents whose hosted session leads a crew: Claude Code's teammates are its own Agent calls; a Pi or Codex lead's
 *  are sessions of their own that Cue starts on its `CREW: <name> | <what to do>` line (each row's `session`). */
const TEAM_LEAD_HARNESSES = ["claude", "pi", "codex"];
/** A hosted Claude Code, Pi or Codex session: the kinds that lead a crew. */
const isTeamLead = (sid) => { const s = sid && sessionOf(sid); return !!s?.hosted && TEAM_LEAD_HARNESSES.includes(s.harness); };
/** /team in a lead's command list (compose.js cmdList), unless its own list has one. */
const teamCmds = (sid, list) => isTeamLead(sid) && !list.some((c) => c.name === "crew") ? [TEAM_CMD] : [];

/** A switch you just clicked, until Cue's state says so too. */
const teamModeNow = new Map();
function teamMode(sid) {
  const was = sessionOf(sid)?.team_mode || "auto", now_ = teamModeNow.get(sid);
  if (now_ === was) teamModeNow.delete(sid);
  return now_ ?? was;
}
/** A crew setting you just clicked (`now`, per lead), until Cue's state says so too (`was`). */
function crewPicked(now, sid, was) {
  const picked = now.get(sid);
  if (picked === was) now.delete(sid);
  return picked ?? was;
}
/** The commit setting: "wait", every review waits for you; anything else (the default): Cue handles it. */
const crewCommitNow = new Map();
const crewCommit = (sid) => crewPicked(crewCommitNow, sid, sessionOf(sid)?.crew_commit === "wait" ? "wait" : "auto");
/** The review setting (hub/team/review.rs no_review): "always", "never", "commit" (none: committed as it finishes), or "code" (the default: only a member whose
 *  files Cue sees changed in a git repo is reviewed by itself). */
const crewReviewNow = new Map();
const crewReview = (sid) => crewPicked(crewReviewNow, sid, ["always", "never", "commit"].includes(sessionOf(sid)?.crew_review) ? sessionOf(sid).crew_review : "code");
const TEAM_MODES = [["auto", "Auto"], ["on", "Always"], ["off", "Never"]];
const CREW_REVIEWS = [["code", "Only if it changed files"], ["always", "Always"], ["never", "Never"], ["commit", "Never, just commit"]];
const CREW_COMMITS = [["auto", "Handle it"], ["wait", "Ask me"]];
/** Where the crew mode menu is open: the lead's id (on its tray's line), or "head:<lead>" (in its head). */
let crewMenuFor = null;
/** The crew's three settings: split work into the crew, which finished members are reviewed by themselves, and what
 *  happens once a review comes back. */
function crewMenuHtml(sid) {
  const commit = crewCommit(sid), review = crewReview(sid);
  const seg = (list, cur, attrs) => `<span class="team-sw" role="group">${list.map(([v, label]) => `<button class="${cur === v ? "on" : ""}" ${attrs(v)} aria-pressed="${cur === v}">${label}</button>`).join("")}</span>`;
  // Kept short: the menu opens upward over the chat, and a long foot pushes its top out of the pane.
  const reviewed = review === "never" ? "Nothing is committed by itself: Commit and Review are in each member's menu."
    : review === "commit" ? "Each member's work is committed to its branch as it finishes, with no review." : "";
  const after = commit === "wait" ? "Each review waits for your Commit or Send fixes. Pushing stays yours."
    : "Fixes go back once; clean work is committed to its branch. Then you're asked. Pushing stays yours.";
  return `<div class="crew-menu"><div class="crew-q">Split work into the crew</div>${seg(TEAM_MODES, teamMode(sid), (v) => `data-team-sw="${esc(sid)}" data-team-mode="${v}"`)}`
    + `<div class="crew-q">Review crew members' work</div>${seg(CREW_REVIEWS, review, (v) => `data-crew-review="${esc(sid)}" data-crew-mode="${v}"`)}`
    + `<div class="crew-q">When a review comes back</div>${seg(CREW_COMMITS, commit, (v) => `data-crew-commit="${esc(sid)}" data-crew-mode="${v}"`)}`
    + `<div class="crew-foot">${[reviewed, after].filter(Boolean).join(" ")}</div></div>`;
}
/** The mode's word: "Handle it" or "Ask me". */
const crewModeWord = (sid) => (CREW_COMMITS.find(([v]) => v === crewCommit(sid)) || CREW_COMMITS[0])[1];
/** On the crew's tray line, beside its caret: "Handle it ▾" or "Ask me ▾", opening (upward) the crew's settings. */
function crewMode(sid) {
  if (!isTeamLead(sid)) return "";
  const open = crewMenuFor === sid;
  return `<span class="crew-pick"><button class="crew-mode ${open ? "on" : ""}" data-crew-menu="${esc(sid)}" aria-expanded="${open}">${crewModeWord(sid)} <span class="tm-sub">▾</span></button>${open ? crewMenuHtml(sid) : ""}</span>`;
}
/** In the session's head (chat/head.js, the one header): "Crew settings ▾", opening (downward) the same settings. Only for a hosted lead that has a crew; one with none sets them from ⋯. */
function crewHead(sid) {
  if (!isTeamLead(sid) || !(sessionOf(sid)?.team || []).length) return "";
  const open = crewMenuFor === `head:${sid}`;
  return `<span class="crew-pick crew-in-head"><button class="tm-chip crew-mode ${open ? "on" : ""}" data-crew-menu="head:${esc(sid)}" aria-expanded="${open}"><i class="stx-ic k-team crew-gear">${PERSON_ICON}</i><span class="tm-n">Crew settings</span> <span class="tm-sub">▾</span></button>${open ? crewMenuHtml(sid) : ""}</span>`;
}
/** ⋯ → "Cue Crew: Handle it" for a hosted lead (isTeamLead): one plain row, its current choice in words, opening the
 *  same settings in a pop-up (crewPopHtml), so a lead with no crew yet (no tray) can set them too. "" for any other session. */
function crewMoreItem(sid) {
  if (!isTeamLead(sid)) return "";
  return `<button data-crew-pop="${esc(sid)}">Cue Crew: ${crewModeWord(sid)}</button>`;
}
/** The lead whose crew settings are open in their pop-up (from ⋯), or null. */
let crewPopFor = null;
/** The crew settings' pop-up (#1869): the dialog look, its one-line explanation, the three settings, each saved as it's
 *  picked; Esc, a click on Esc or outside closes it. */
function crewPopHtml() {
  const sid = crewPopFor;
  if (!sid || !isTeamLead(sid)) { crewPopFor = null; return ""; }
  return `<div class="move-scrim crew-scrim" data-crew-scrim><div class="move-dialog crew-dialog" role="dialog" aria-labelledby="crew-pop-title">
    <div class="move-title" id="crew-pop-title">Cue Crew<span class="grow"></span><kbd data-crew-close role="button" aria-label="Close">Esc</kbd></div>
    <div class="end-text">How work splits into the crew, what gets reviewed, and what happens when a review comes back.</div>
    ${crewMenuHtml(sid)}</div></div>`;
}
const crewPopClose = () => { crewPopFor = null; renderMain(); };
/** A crew setting picked: shown at once (`now`), then set through `cmd` ("crew_commit", "crew_review"). */
async function setCrewSetting(now, cmd, sid, mode) {
  now.set(sid, mode);
  renderMain();
  try { await invoke(cmd, { sessionId: sid, mode }); }
  catch (e) { now.delete(sid); toast(`Couldn't: ${e}`); renderMain(); }
}
async function setTeamMode(sid, mode) {
  teamModeNow.set(sid, mode);
  renderMain();
  try { await invoke("team_mode", { sessionId: sid, mode }); }
  catch (e) { teamModeNow.delete(sid); toast(`Couldn't: ${e}`); renderMain(); }
}

// ---------- drag a task onto a lead ----------
/** The task dropped on a lead's card, until it's sent or cancelled: its lead, its words, and what Cue says about the
 *  files it names (null while that's read). */
let handOut = null;   // { sid, text, preview: { files: [{ path, by }], overlap } | null, err }

/** Under the lead's card while a task dropped on it waits: where it goes, the files it would likely touch (amber: a
 *  teammate, or the add-on's work there, already changes it), Hand out (Send anyway when one is taken) and Cancel. */
function handOutHtml(s) {
  if (!handOut || handOut.sid !== s.session_id) return "";
  const p = handOut.preview, files = p?.files || [];
  const task = handOut.text.length > 160 ? `${handOut.text.slice(0, 160)}…` : handOut.text;
  const list = !p ? `<div class="ho-dim">${handOut.err ? esc(handOut.err) : "Reading what it would touch…"}</div>`
    : files.length ? `<div class="ho-cap">Files it would likely touch</div>${files.map((f) => `<div class="ho-f"><span class="mono">${esc(f.path)}</span>${f.by ? `<span class="ho-by">${esc(f.by)}</span>` : `<span class="ho-dim">free</span>`}</div>`).join("")}`
    : `<div class="ho-dim">It names no files: the lead settles what it touches.</div>`;
  const go = p?.overlap ? "Send anyway" : "Hand out";
  return `<div class="ho" data-ho="${esc(s.session_id)}"><div class="ho-title">Hand to ${esc(nameOf(s.session_id, s.project))}'s crew</div><div class="ho-task">${esc(task)}</div>${list}<div class="ho-acts"><button class="btn primary" data-ho-go ${p ? "" : "disabled"}>${go}</button><button class="btn" data-ho-cancel>Cancel</button></div></div>`;
}

/** The lead card under the pointer, while something with text is dragged: its session, when it's a hosted lead. */
function leadUnder(e) {
  const card = e.target.closest?.(".working[data-session], .working .team-top[data-session]");
  const sid = card?.dataset.session;
  if (!sid || !isTeamLead(sid) || !(e.dataTransfer?.types || []).includes("text/plain")) return null;
  return { sid, card: card.closest(".working") };
}
let handOver = null;   // the card lit while a drag is over it
const unlight = () => { handOver?.classList.remove("ho-over"); handOver = null; };

async function dropOnLead(sid, text) {
  handOut = { sid, text, preview: null, err: "" };
  renderMain();
  try { const preview = await invoke("team_hand_out_preview", { sessionId: sid, text }); if (handOut?.sid === sid && handOut.text === text) handOut.preview = preview; }
  catch (e) { if (handOut?.sid === sid) handOut.err = `Couldn't read it: ${e}`; }
  renderMain();
}
async function sendHandOut() {
  const h = handOut;
  if (!h) return;
  handOut = null;
  renderMain();
  try { toast(await invoke("team_hand_out", { sessionId: h.sid, text: h.text })); }
  catch (e) { handOut = h; toast(`Couldn't hand it out: ${e}`); renderMain(); }
}

if (typeof document !== "undefined") {
  document.addEventListener("dragover", (e) => {
    const at = leadUnder(e);
    if (!at) return unlight();
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
    if (handOver !== at.card) { unlight(); handOver = at.card; handOver.classList.add("ho-over"); }
  });
  document.addEventListener("dragleave", (e) => { if (handOver && !handOver.contains(e.relatedTarget)) unlight(); });
  document.addEventListener("drop", (e) => {
    const at = leadUnder(e);
    unlight();
    if (!at) return;
    e.preventDefault();
    const text = (e.dataTransfer.getData("text/plain") || "").trim();
    if (text) dropOnLead(at.sid, text);
  });
  document.addEventListener("click", (e) => {
    // ⋯ → Cue Crew opens the pop-up (and closes ⋯); a click on its Esc or outside it closes it.
    const pop = e.target.closest?.("[data-crew-pop]");
    if (pop) { e.stopPropagation(); moreFor = null; crewPopFor = pop.dataset.crewPop; return renderMain(); }
    if (crewPopFor && (e.target.closest?.("[data-crew-close]") || e.target.matches?.("[data-crew-scrim]"))) { e.stopPropagation(); return crewPopClose(); }
    // The crew mode menu closes on a click anywhere outside it.
    if (crewMenuFor && !e.target.closest?.(".crew-pick")) { crewMenuFor = null; renderMain(); }
    const el = e.target.closest?.("[data-crew-menu], [data-crew-commit], [data-crew-review], [data-team-sw], [data-ho-go], [data-ho-cancel], [data-ho]");
    if (!el) return;
    e.stopPropagation();
    if (el.dataset.crewMenu) { crewMenuFor = crewMenuFor === el.dataset.crewMenu ? null : el.dataset.crewMenu; return renderMain(); }
    if (el.dataset.crewCommit) return setCrewSetting(crewCommitNow, "crew_commit", el.dataset.crewCommit, el.dataset.crewMode);
    if (el.dataset.crewReview) return setCrewSetting(crewReviewNow, "crew_review", el.dataset.crewReview, el.dataset.crewMode);
    if (el.dataset.teamSw) return setTeamMode(el.dataset.teamSw, el.dataset.teamMode);
    if (el.matches("[data-ho-go]")) return sendHandOut();
    if (el.matches("[data-ho-cancel]")) { handOut = null; return renderMain(); }
    // A click elsewhere in the panel doesn't open the lead under it.
  }, true);
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !crewPopFor) return;
    e.stopPropagation(); e.preventDefault();
    crewPopClose();
  }, true);
}
