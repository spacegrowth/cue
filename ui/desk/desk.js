// Desk IDs are independent of workspace projects. Legacy IPC fields named `project` still carry the Desk ID.
let deskSelected = (() => { try { return localStorage.getItem("cue.deskSelected"); } catch { return null; } })();
let deskAddingSession = null;
function deskSelection() {
  if (deskSelected !== null) return deskSelected;
  if (!projFilter) return "";
  const matches = (state.desk?.projects || []).filter((d) => (d.workspace_project || d.project) === projFilter);
  return matches.find((d) => d.project === projFilter)?.project || (matches.length === 1 ? matches[0].project : matches.length ? "" : projFilter);
}
function deskSelect(id) {
  if (id !== deskSelected) deskAddingSession = null;
  deskSelected = id;
  try { if (id === null) localStorage.removeItem("cue.deskSelected"); else localStorage.setItem("cue.deskSelected", id); } catch {}
}
/** The Desks you opened last, newest first (#274): the header's Desk chips follow it (app/head_view.js). Kept in this
 *  window; a Desk goes first as its head is drawn (deskSessHead). */
let deskRecent = (() => { try { return JSON.parse(localStorage.getItem("cue.deskRecent") || "[]").filter((x) => typeof x === "string"); } catch { return []; } })();
function deskRecentPut(id) {
  deskRecent = [id, ...deskRecent.filter((x) => x !== id)].slice(0, 8);
  try { localStorage.setItem("cue.deskRecent", JSON.stringify(deskRecent)); } catch {}
}
const deskHasSession = (d, sid) => !!sid && (deskLead(d)?.sid === sid || (d.members || []).includes(sid));
const deskWorkspace = (d) => d.workspace_project || d.project;
/** Session `s` is Desk `d`'s to list: of its project, or on it while it works in another folder (an item routed with
 *  repo:, #1820), so its project is that folder's. */
const deskOwns = (d, s) => !!s.session_id && (s.project === deskWorkspace(d) || deskHasSession(d, s.session_id));
const deskName = (d) => d.name || projLabel(d.project);

// Cue UI desk — the Desk view: the Desk's sessions, its items (a bug, a feature, a task), who holds each (a lead and its crew, a
// session on its own, or the add-on's), what each waits on, the chat with the project's lead (desk/lead.js: who runs
// the Desk, Give to…, the quick-add line) and today's decisions. With All projects picked, every project's Desk as a
// card (what waits on you, what got done, what was decided).
// The data is Cue's `state.desk` (hub: items, the lead, holders by session, decisions); the commands are desk_send,
// desk_add, desk_give, desk_set_lead, desk_item_act and desk_undo.

/** What the chat card shows besides the lead's chat: null (the chat, or Decisions), or { kind: "item", id },
 *  { kind: "holder", sid } (a lead or a session), { kind: "crew", lead, agent } (a lead's crew member), or
 *  { kind: "addon", key } (a holder the add-on added), or { kind: "chat", sid } (a session's chat, from the sessions
 *  on the left); each with the `project` it was opened in (another project
 *  picked closes it). Its row in the list lights in place. */
let deskOpen = null;
/** The project whose lead row you clicked on the left (its item lit), till something else is shown. */
/** The chat card's tab while nothing is open: "lead" (its chat), "decisions", "moves" (Activity), "agents", "scripts" or
 *  "away". Kept in the one tab store (chat/tabs.js chatTabOf, by CHAT_TAB_LEAD): read and set as `deskTab` everywhere,
 *  as before. */
Object.defineProperty(globalThis, "deskTab", {
  configurable: true,
  get: () => chatTabOf.get(CHAT_TAB_LEAD) || "lead",
  set: (t) => { chatTabOf.set(CHAT_TAB_LEAD, t || "lead"); },
});
/** The item whose Drop was clicked once: it now reads "Drop it", and a second click drops it. */
let deskDropArm = null;
/** The item whose Send back is open: its own "Why send it back?" box in place of its buttons (deskBackHtml). */
let deskBackFor = null;
/** Where each box on the Desk sends, by its draft key: { project, item } (the lead, naming the item when there is
 *  one) or { sid, mate } (a session, naming its crew member). Kept beside the key, never read back out of it. */
const deskBoxes = new Map();
/** What you wrote to a project's lead that its chat doesn't show yet: project → [{ text, at, sent }] (`sent`: when
 *  the send returned, or 0). */
const deskSent = new Map();
/** The lead's chat was at its end before the draw (it stays there as new messages come). */
let deskChatEnd = true;
/** You just sent from the lead's box: the next draw puts its chat at its end and keeps it there as it settles (#704). */
let deskChatSent = false;
/** A reply's "This turn in …" opened its session here (#306): the time of the reply to bring into view, once. */
let deskTurnAt = 0;
let deskTurnLead = false;   // B2: that turn is in the lead's chat at the left (desk/act.js deskShow), not the right card's

/** Seconds or ms, as the hub stamps them, in ms. */
const deskMs = (t) => (!t ? 0 : t < 1e12 ? t * 1000 : t);
/** Project `p`'s Desk ({ project, lead, items, decisions, members: its sessions' ids }), or an empty one. A dropped item is gone from it. */
const deskOf = (p) => {
  const d = (state.desk?.projects || []).find((x) => x.project === p);
  // While its Items list draws with a search (find_box.js deskFindDraw), only the items that match.
  const shown = (i) => i.state !== "dropped" && (typeof deskFindOn === "undefined" || deskFindOn?.project !== p || deskFindOn.ids.has(i.id));
  return d ? { ...d, items: d.items.filter(shown) } : { project: p, lead: null, items: [], decisions: [] };
};
// An item by its number, or by the tag it had before items were numbered (its alias), so old lines still find it.
const deskIdIs = (i, id) => i.id === id || (!!i.alias && i.alias === id);
// A big feature's piece done days ago is only in its feature's `pieces` (#282): found there too.
const deskItem = (p, id) => {
  const its = deskOf(p).items, old = typeof deskDonePages === "undefined" ? [] : deskDonePages.get(p)?.items || [];
  return its.find((i) => deskIdIs(i, id)) || [...its, ...old].flatMap((i) => i.pieces || []).find((i) => deskIdIs(i, id)) || deskKeptItem(p, id);
};
/** The Desk item `id` is on now (#1730): `hint` (the Desk a link or a record names) or the Desk you're on when it's
 *  there, else the Desk whose list has it: an item moved to another Desk keeps its number, so a link to it made
 *  before the move, or with no Desk at all (a Cue line's chip, Activity), still opens it where it went. */
function deskItemHome(id, hint = "") {
  const cur = deskSelection();
  const at = [hint, cur].find((p) => p && deskItem(p, id)) || (state.desk?.projects || []).find((d) => deskItem(d.project, id))?.project;
  return at || hint || cur;
}
/** A dropped item's kept copy (#608) as an item: its page opens on the item as it was dropped (its holder's chat
 *  with it), `kept` its copy. null when Desk `p` keeps none for `id`. */
const deskKeptItem = (p, id) => {
  const k = (deskOf(p)?.kept || []).find((x) => deskIdIs(x, id));
  return k ? { id: k.id, title: k.title, project: k.project, kind: "task", updated: Math.floor(k.at / 1000), ...(k.item || {}), state: "dropped", kept: k } : null;
};
/** Item `id`, on Desk `p` or another Desk on the same code (an item there may wait on it, #540). */
const deskItemAny = (p, id) => deskItem(p, id) || (state.desk?.projects || []).flatMap((d) => d.items || []).find((i) => deskIdIs(i, id)) || null;
/** What queued item `i` waits for, as its row says it: "#509", or "cue #509" when it's another Desk's (#540; the
 *  hub's waits list names that Desk). */
const deskAfterName = (i) => {
  const d = deskOf(i.project)?.waits?.find((w) => w.item === i.id && w.on === i.after)?.on_desk;
  return d ? `${d} #${i.after}` : `#${i.after}`;
};
/** An item as people name it: its kind and number, "Bug #2", "Task #1"; "#2" while it has no kind yet. */
/** An item's kind as a small line icon in the one theme color (the "Type marks" pick): a checked box, a bug, a
 *  sparkle. The one helper for it: every place an item's kind shows (the item list, the left list, the item page,
 *  the lead's route and new-item cards, Ready to check) takes it from here, styled by .dk-kic. Takes an item or a
 *  kind; "" for none. */
const DESK_KIND_SVG = {
  task: '<rect x="4" y="4" width="16" height="16" rx="4"/><path d="m8.5 12.2 2.4 2.4 4.6-5"/>',
  bug: '<rect x="8" y="7" width="8" height="12" rx="4"/><path d="M12 11v8M8 12H4.5M19.5 12H16M8 16.5l-3 1.5M16 16.5l3 1.5M8.5 9 6 7M15.5 9 18 7M10 7a2 2 0 0 1 4 0"/>',
  feature: '<path d="M12 3.5 13.9 10.1 20.5 12 13.9 13.9 12 20.5 10.1 13.9 3.5 12 10.1 10.1Z"/>',
  tray: '<path d="M4 13l3-7h10l3 7v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z"/><path d="M4 13h4l2 3h4l2-3h4"/>',
  // What a chat is (deskLabel): the Desk's dispatcher (a signpost), a session, a crew member, a lead.
  desk: '<path d="M12 3v18M9 21h6"/><path d="M12 5h6l2.5 2.5L18 10h-6"/><path d="M12 12H6l-2.5 2.5L6 17h6"/>',
  session: '<path d="M5 5h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8l-5 4v-4H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z"/>',
  crew: '<circle cx="12" cy="8" r="4"/><path d="M4.5 20a7.5 7.5 0 0 1 15 0"/>',
  lead: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0M16 4.5a3.5 3.5 0 0 1 0 7M18 14.5a6.5 6.5 0 0 1 3.5 5.5"/>',
};
const deskKindIcon = (i) => ((i = typeof i === "string" ? i : i?.kind), DESK_KIND_SVG[i] ? `<svg class="dk-kic" aria-hidden="true" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${DESK_KIND_SVG[i]}</svg>` : "");
const deskNum = (i) => `${["bug", "feature", "task"].includes(i?.kind) ? `${i.kind[0].toUpperCase()}${i.kind.slice(1)} ` : ""}#${i?.id ?? ""}`;
/** Since midnight, here. */
const deskToday = (t) => deskMs(t) >= new Date(now()).setHours(0, 0, 0, 0);
/** A DONE's (`d.checks`) Cue work not in the installed Cue yet: Cue was installed before its work last changed
 *  (`edited`). A design item's (one with a canvas) is its mocks, nothing to install. */
const deskChkUninstalled = (c) => !!c?.cue && c.finish?.step !== "checked" && !/^https?:\/\//.test(c.designs || "") && !((state.desk?.installed_ms || 0) > (c.edited || c.at));
const deskLatestCheck = (i) => i?.checks?.at(-1) || (state.desk?.projects || []).find((d) => d.project === i?.project)?.checks?.find((c) => c.id === i.id && c.last);
/** Item `i` is done but changes the app, and the installed Cue doesn't have it yet: nothing to try, so it isn't to check
 *  yet; it says "waiting for install" till Cue is installed. */
const deskInstallWait = (i) => i?.state === "to_check" && i.finish?.step !== "checked"
  && !deskFinCommit(i) && !/^https?:\/\//.test(i.designs || "") && deskChkUninstalled(deskLatestCheck(i));
/** The commit Cue made for item `i` when its session said DONE (hub: commit, build, install, then to check), or "". An
 *  item with one went through that, so it's in the installed Cue: never "waiting for install". */
const deskFinCommit = (i) => (i?.finish ? i.finish.commit || i.commit || "" : "");
/** Item `i` to check with its files not committed (its session is on another machine, or Undo put it back): not on
 *  main yet, so no Looks right. Its button commits them to main and closes it (desk/hub/landing/commit.rs, Looks right's
 *  commit). One with no files changed has nothing to land: Looks right as ever. */
const deskUncommitted = (i) => i?.state === "to_check" && !i.finish && !i.commit && (i.files || []).length > 0;
/** Item `i` finished on a way where you check before it lands (#1483): it waits on its own copy for your Looks right,
 *  not on main yet. Yours to try, so it's in Check with the items to check, never landing or at work. */
const deskTrying = (i) => i?.state === "finishing" && i.finish?.step === "try";
/** Item `i` waits for your Looks right or Send back: done and to check, or finished and to try before it lands. */
const deskToCheck = (i) => i?.state === "to_check" || deskTrying(i);
/** An item to try's line: "Try first · ready to try · not on main yet", its way's name first when it has one (the way
 *  it finished by, else the one picked for it; never the Desk's default), and "changed since you looked" when main
 *  moved and it came back to you. `tagged`: where the way already shows as a tag (a row, #1482), no name. */
function deskTryLine(i, tagged = false) {
  const way = tagged ? "" : i.finish?.way || i.way || "";
  return [way, way ? "ready to try" : "Ready to try", "not on main yet", i.finish?.wait || ""].filter(Boolean).join(" · ");
}
/** How many of Desk `d`'s items wait for you to try them before they land, in words ("3 waiting to land"), "" for none.
 *  Each holds its own copy while main moves on; none is at work. */
const deskTryWaitWords = (d) => { const n = (d?.items || []).filter(deskTrying).length; return n ? `${n} waiting to land` : ""; };
/** Item `i`'s DONE on its way into the app: Cue commits, builds and installs it. Nothing for you to do yet. One that
 *  waits for you to try it first isn't on its way in yet (deskTrying). */
const deskFinishing = (i) => i?.state === "finishing" && i.finish?.step !== "try";
/** Cue's mark turning slowly after the words while Cue itself does something (#948, option F of #947): giving an item
 *  out, landing it, waking a session for it. A ring with a gap round a still dot; its colours from where it sits
 *  (desk-c.css .dk-turn), still under reduced motion. Gone once that's done: only the lines that say so draw it. */
const DESK_TURN = '<svg class="dk-turn" width="14" height="14" viewBox="0 0 14 14" fill="none" aria-hidden="true"><g class="dk-turn-r"><circle cx="7" cy="7" r="5.2" stroke="currentColor" stroke-width="1.7" stroke-dasharray="24.5 8.2" stroke-linecap="round" transform="rotate(40 7 7)"/></g><circle class="dk-turn-d" cx="7" cy="7" r="2.1" fill="currentColor"/></svg>';
/** The items Desk `d`'s lead is giving out right now (hub view.rs `giving_out`): "#946" or "#946, #947", else "". */
const deskGivingOut = (d) => (d?.items || []).filter((i) => i.giving_out).map((i) => `#${i.id}`).join(", ");
/** Cue is running a landing step on item `i` right now (committing, checking, building, installing, restarting, its
 *  Desk's own steps), not waiting in the line, for review, for the install or on a question. */
function deskLandMoves(i) {
  if (!deskFinishing(i) || i.finish?.question) return false;
  if (deskNowLineFor(i)) return true;
  const f = i.finish || {};
  return !f.wait && !["line", "review", "landing", "queued", "commit_wait", "check_failed", "checked"].includes(f.step || "commit");
}
/** Item `i` stopped landing on edits in the main folder already on its own branch (#659): Clear and land sets them
 *  back to main (each one's diff saved to work/) and lands it. */
const deskClearable = (i) => (i?.state === "finishing" || i?.state === "needs_you") && !!i.finish?.question && (i.finish?.clear || []).length > 0;
/** Whether a landing-line wait is for another Desk's hold on files the item changed (desk/hold_check.rs): its words
 *  are a whole line already. */
const deskHoldWait = (w) => /^Waits for /.test(w || "");
/** Where a finishing item is, in a short line (HTML): what it's doing and since when ("Checking before it lands · since
 *  8:31pm"); in the next install, that it's on main and when it installs, counting down ("On main · installs at 9:05pm ·
 *  in 12m"), so a finished item never looks stuck while it waits (#339). */
function deskFinStep(i) {
  const f = i.finish || {};
  // Its Desk's own check or after-landing step under way on it (#783): which one, from the line over the Desk.
  const live = deskNowLineFor(i);
  const since = f.at ? ` · since ${clockAt(f.at)}` : "";
  // Its Desk, or it (#1727), is paused (#969): it lands once you press Resume.
  // Being parked (#1727): its landing stops at its next safe point, then it's parked.
  if (deskParking(i)) return `Parking · its landing stops at its next safe point${since}`;
  if (deskPauseHeld(i)) return `Held till you press Resume · ${i.paused ? "paused" : "the Desk is paused"}${since}`;
  // Waiting for the next install: when it goes in, or what holds it, whatever else is under way on main (#999).
  if (f.step === "queued" && !f.now && (!f.wait || f.wait === DESK_FULL_RUN_WAIT)) return deskQueuedLine(i, live);
  if (live) return live;
  // In its own copy, waiting its turn to land (desk/hub/landing/trees.rs): one item lands at a time.
  // A wait for another Desk's hold (#540) already reads "Waits for cue #509's hold on …".
  if (f.step === "line") return `In the landing line${f.wait ? ` · ${deskHoldWait(f.wait) ? esc(f.wait) : `waits: ${esc(f.wait)}`}` : ""}${since}`;
  // Its pull request is open (desk/hub/landing/pr.rs): it lands once that's merged.
  // In GitHub's merge queue (#1541, pr_queue.rs): where it is there, its place or why it isn't in the queue.
  if (f.step === "review" && f.queue) return `${DESK_QUEUE_WORDS[f.queue] || "On GitHub"}${f.wait ? ` · ${esc(f.wait)}` : ""}${since}`;
  if (f.step === "review") return `In review${f.wait ? ` · ${esc(f.wait)}` : ""}${since}`;
  // Committed, and not on main yet: where it is ("on side, not main").
  if (f.step === "landing") return `Committed, not on main yet${f.wait ? ` · ${esc(f.wait)}` : ""}${since}`;
  // Install now said while another install runs (#641): it starts the moment that one ends, and says so.
  if (f.step === "queued" && f.now) return `On main · Install now: ${esc(f.wait || "starting")}`;
  if (f.step === "queued" && f.wait === DESK_HELD_WAIT) return "On main · held: a check fails on main · installs once a full run passes, or with Install now";
  if (f.step === "queued" && f.wait) return `On main · ${esc(f.wait)}`;
  // In its Desk's update after landing (desk/lands.rs APP_STEPS): the step under way, by the name the Desk gives it.
  const app = deskOf(i.project)?.lands?.set?.after_names?.[f.step] || { building: "Build", installing: "Install", starting: "Restart" }[f.step];
  const what = app ? `On main · ${esc(app)}` : { code_check: "Checking its code", checking: "Checking before it lands", check_failed: "Check failed" }[f.step] || "Committing";
  return `${what}${since}`;
}
/** Where an item landing through GitHub's merge queue is (#1541, its finish's `queue`), as its row says it. */
const DESK_QUEUE_WORDS = { testing: "Testing on GitHub", queued: "In GitHub's merge queue", out: "Not in GitHub's merge queue", merged: "Merged on GitHub" };
/** The button that runs item `i`'s Desk's steps after landing (#1264): "Install now", or "<its last step's name> now". */
const deskStepsNowName = (i) => `${deskOf(i.project)?.lands?.set?.after_names?.installing || "Install"} now`;
/** What a queued item waits on when its batch's turn came and the install took only what a full run passed
 *  (install_pick.rs FULL_RUN_WAIT). */
const DESK_FULL_RUN_WAIT = "waiting for the full run";
/** What a queued item waits on while a failed full run holds installs on the last version that passed (#1158,
 *  install_pick.rs HELD_WAIT): it installs once a run passes, or with Install now. */
const DESK_HELD_WAIT = "held: a check fails on main";
/** When item `i`'s install is due (ms): its repository's batch (desk/hub/landing/install.rs install_due, the Desk's wait
 *  after its first item waited), else the soonest of any; 0 when none is. */
const deskInstallDue = (i) => state.desk?.install_due?.[i?.finish?.repo] || state.desk?.install_at || 0;
/** "installs at 9:05pm · in 12m", counting down (window.js ticks data-until); "" once it's due or when none is. */
const deskInstallWhen = (due) => (due > now() ? `installs at ${clockAt(due)} · <span data-until="${due}">${untilIn(due)}</span>` : "");
/** A queued item's line (#339, #999), `live` the full run's line on it ("On main · being tested · Rust tests") or "":
 *  before its wait is up, when it installs, counting down, and that main is being tested meanwhile; after, what
 *  holds the install: tests (only what a full run passed goes in, install_pick.rs) or a session mid-turn (an install
 *  restarts Cue, finish_install_due). */
function deskQueuedLine(i, live) {
  const f = i.finish || {};
  // Waiting for its Desk's own steps after landing (#1264): they run together the Desk's wait (#1550) after the first item waited
  // (#1326, steps_queue.rs steps_due), counting down, or at once on Install now; a paused Desk's only on Install now.
  if (f.steps_wait) {
    const due = state.desk?.steps_due?.[i.project] || 0;
    if (due > now()) return `On main · runs together at ${esc(clockAt(due))} · <span data-until="${esc(due)}">${esc(untilIn(due))}</span>`;
    return due ? "On main · runs together now" : `On main · waits for ${esc(deskStepsNowName(i))}`;
  }
  const due = deskInstallDue(i), when = deskInstallWhen(due);
  const tests = /^On main · being tested\b/.test(live || "") ? live : "";
  if (f.wait === DESK_FULL_RUN_WAIT) return tests ? `${tests} · installs once it passes` : "On main · waiting on tests · installs once a full run on main passes";
  if (when) return `On main · ${when}${tests ? ` · ${tests.slice("On main · ".length)}` : ""}`;
  if (!due) return "On main · waiting for the next install";
  return `On main · due ${clockAt(due)} · installs once no session is mid-turn${tests ? ` · ${tests.slice("On main · ".length)}` : ""}`;
}
/** A dropped item's copy that had work in it (`k`: { id, title, path, branch, at, item }), kept on disk until you
 *  Remove it. A click on it opens its item's page (#608); what it changed, with Diff, sits by Pick up again (the item
 *  back on the Desk with this copy, for the lead to route) and Remove, which takes two clicks: it deletes the copy and
 *  its branch. */
function deskKeptRow(k) {
  const armed = deskDropArm === k.id, files = deskDiffRead({ id: k.id, kept: k });
  const add = (files || []).reduce((n, f) => n + (f.add || 0), 0), del = (files || []).reduce((n, f) => n + (f.del || 0), 0);
  const changed = !files ? `<span class="dk-kept-f">Reading…</span>`
    : files.length ? `<button class="dk-kept-f dk-kept-d" data-desk-diff-file="${esc(k.id)}" data-n="0">${files.length} ${files.length === 1 ? "file" : "files"} <span class="dv-n dv-add">+${add}</span> <span class="dv-n dv-del">−${del}</span> · Diff</button>`
    : `<span class="dk-kept-f">No changes</span>`;
  return `<div class="dk-it dk-kept" data-kept="${esc(k.id)}"><button class="dk-kept-t" data-desk-item="${esc(k.id)}"><b>#${esc(k.id)}</b> ${esc(k.title)}<span class="dk-kept-s">${esc(k.path)} · ${esc(k.branch)} · dropped ${ago(k.at)} ago</span></button>${changed}<button class="btn small" data-desk-act="pickup_kept" data-id="${esc(k.id)}">Pick up again</button><button class="btn small${armed ? " armed" : ""}" data-desk-act="remove_kept" data-id="${esc(k.id)}">${armed ? "Remove it and its work" : "Remove"}</button></div>`;
}
/** Install now on a finishing item in the next install (step "queued"): everything waiting installs at once. Gone once
 *  said (#641): its step says what it waits on instead. */
const deskInstallNow = (i, cls) => (deskFinishing(i) && i.finish?.step === "queued" && !i.finish.now ? `<button class="${cls}" data-desk-act="install_now" data-id="${esc(i.id)}">Install now</button>` : "");
// Skip install (#490): an item waiting to install closed now, with no install of its own (its work stays on main
// for the next one).
const deskSkipInstall = (i, cls) => (deskFinishing(i) && i.finish?.step === "queued" ? `<button class="${cls}" data-desk-act="skip_install" data-id="${esc(i.id)}">Skip</button>` : "");
/** Which lane a finished item waits in (#346, option B of docs/desk-install-lane-plan.md): "landing" from its DONE till
 *  it's on main (committed, in the landing line, checked); "install" once it's on main and waits for the next install
 *  (or is in it); "" for everything else. One that stopped on a question (its check failed, a clash) isn't moving on
 *  its own: it stays with the work, In progress, or Waiting on you. */
const DESK_LANDING_STEPS = ["commit", "code_check", "commit_wait", "line", "checking", "landing"], DESK_INSTALL_STEPS = ["queued", "building", "installing", "starting"];
function deskLane(i) {
  if (deskInstallWait(i)) return "install";
  if (!deskFinishing(i) || i.finish?.question) return "";
  const step = i.finish?.step || "commit";
  return DESK_INSTALL_STEPS.includes(step) ? "install" : DESK_LANDING_STEPS.includes(step) ? "landing" : "";
}
/** The landing line's order (desk/hub/landing/trees.rs desk_land_line): the one being checked first; then those the lead moved
 *  up (LAND FIRST), the latest moved first; then the oldest DONE first. Committed and waiting to be on main from a
 *  shared folder (step "landing", no copy) after them. */
const deskLandRank = (i) => ({ checking: 0, landing: 2 })[i.finish?.step] ?? 1;
const deskLandOrder = (a, b) => deskLandRank(a) - deskLandRank(b) || (!a.finish?.first) - (!b.finish?.first)
  || (b.finish?.first || 0) - (a.finish?.first || 0) || (a.finish?.at || 0) - (b.finish?.at || 0);
const deskItemRequest = (i) => i?.ask?.item_id && state.items.find((it) => it.id === i.ask.item_id && actionableRequest(it));
const deskReadyToReview = (i) => deskToCheck(i) && !deskInstallWait(i);
/** The managed finish flow released a Cue change with a user-facing check. Older review cards can still be optional. */
const deskNeedsVerification = (i) => deskReadyToReview(i) && !deskLooksSoon.has(i.id)
  && i.finish?.step === "checked" && !!deskLatestCheck(i)?.cue && !!(i.see || i.done_when)?.trim() && !i.designs;
/** Whether item `i` is in review waiting on you to act on its pull request on GitHub (#2013). */
const deskPrYours = (i) => i.state === "finishing" && i.finish?.step === "review" && !!i.finish.you && !!i.finish.wait;
const deskWaits = (i) => i.state === "needs_you" && (!i.ask?.item_id || !!deskItemRequest(i))
  // Its holder's turn ended on it with what's left yours (pushed, waiting for your release: desk/item_state.js, #1147).
  || (typeof deskItemNow === "function" && !!deskItemNow(i)?.you)
  // In review with a person to act on GitHub (#2013: merge it, approve it, mark it ready): its row says what.
  || deskPrYours(i)
  || deskNeedsVerification(i) || (deskReadyToReview(i) && !deskLooksSoon.has(i.id) && !!deskPickLine(i));

/** Use the same current request on the list, the item page, and the Desk's counts. */
function deskItemsWithRequests(d, taskApprovals = deskTaskApprovals(d)) {
  return d.items.map((i) => {
    if (deskItemRequest(i)) return i;
    const request = taskApprovals.get(i.id);
    if (request) return { ...i, state: "needs_you", ask: { item_id: request.id, sid: request.session_id, kind: request.kind, text: summary(request) } };
    return i.state === "needs_you" && i.ask?.item_id ? { ...i, state: "working", ask: null } : i;
  });
}
const deskWaitingItems = (d, taskApprovals) => deskItemsWithRequests(d, taskApprovals).filter(deskWaits);
/** Items you've opened since they came back to check: id → its `updated` then (kept across restarts).
 *  SHORTCUT: kept in this window only, so another window or device still shows them as landed; move to a `seen`
 *  stamp on the item (desk/hub/core/desk.rs, a desk_seen command) when the Desk is shown anywhere else. */
const deskSeen = (() => { try { return JSON.parse(localStorage.getItem("cue.deskSeen") || "{}"); } catch { return {}; } })();
/** Item `id` opened: it no longer stands out (only the items still to check are kept). */
function deskSeeItem(id) {
  const i = (state.desk?.projects || []).flatMap((d) => d.items).find((x) => x.id === id);
  if (!i || !deskToCheck(i) || deskSeen[id] === i.updated) return;
  deskSeen[id] = i.updated;
  const open = new Set((state.desk?.projects || []).flatMap((d) => d.items).filter((x) => deskToCheck(x)).map((x) => x.id));
  for (const k of Object.keys(deskSeen)) if (!open.has(k)) delete deskSeen[k];
  try { localStorage.setItem("cue.deskSeen", JSON.stringify(deskSeen)); } catch {}
}
/** A to-check or done item's Files changed, as Looks right commits them (or committed them): item id → { key, files }
 *  (files null while it's read). `key` is what it was read for, so a new check or commit reads it again; `page` the
 *  page it was read for. */
const deskDiffs = new Map();
// A kept copy's (#608) by the copy alone: its row and its page read the same one.
const deskDiffKey = (i) => (i.kept ? `kept|${i.kept.path}|${i.kept.at}` : null) ?? [i.state, i.commit || "", i.updated || "", (i.files || []).length, (i.commit_wait?.files || []).length].join("|");
/** Whether item `i`'s Files are what it changed, all read (to check, done, or a dropped item's kept copy, #608),
 *  rather than what's changed so far. */
/** Item `i`'s place in deskDiffs: a kept copy's apart from a live item of the same number, or the two would each read
 *  theirs over the other's on every draw, and never stop drawing. */
const deskDiffId = (i) => (i.kept ? `kept:${i.id}` : i.id);
/** Item `i`'s files as read (desk_item_diff), asked for when not read yet for what it is now: null while it's read.
 *  Read again each time a page is opened too: its files can change on disk with nothing else about it changing. */
function deskDiffRead(i) {
  const at = deskDiffId(i), key = deskDiffKey(i), got = deskDiffs.get(at);
  if (got?.key !== key || got.page !== deskOpen) {
    deskDiffs.set(at, { key, page: deskOpen, files: got?.files || null });
    // The Desk's list draws a kept copy's files too (#608): it's drawn again once they're read, as its page is.
    // Its holder's page open too: its Files tab lists them (chat/tabs.js chatTabFilesFor).
    const keep = (files) => { if (deskDiffs.get(at)?.key !== key) return; deskDiffs.set(at, { ...deskDiffs.get(at), files }); if (deskOpen?.id === i.id || (view === "desk" && (i.kept || (deskOpen?.kind === "chat" && deskOpen.sid === deskHolderSid(i))))) renderMain(); };
    invoke("desk_item_diff", { id: i.id }).then((r) => keep(diffParse(r?.diff || "").files), () => keep([]));
  }
  return deskDiffs.get(at).files;
}
/** Item `id`'s file `n`, over the Desk (diff_overlay.js): its Files changed on the left, that file's diff on the right.
 *  You stay on the Desk; Esc closes it. */
function deskShowFile(id, n) {
  // A kept copy's (#608): from its Desk's list.
  const i = (state.desk?.projects || []).flatMap((d) => d.items).find((x) => x.id === id) || deskKeptItem(deskSelection(), id);
  if (!i) return;
  deskSeeItem(id);
  diffOverlay(`${deskNum(i)} ${i.title || ""}`.trim(), "Files changed", deskDiffs.get(deskDiffId(i))?.files || [], n);
}
const deskDoneToday = (i) => i.state === "done" && deskToday(i.done_at || i.updated);
const deskMoving = (i) => (i.state === "working" && !i.stopped) || deskFinishing(i);
/** Its holder, at work on it, has done nothing for a while (#285): past the time the hub gave (`act.stalls_at`, 0 while
 *  its helpers are at it). Waiting on you, stopped or waiting on something isn't stalled: those carry no `act`. */
const deskStalled = (i) => !!i.act && i.act.stalls_at > 0 && now() >= i.act.stalls_at;
/** A title cut short for a button or a line ("Search stays centred"): its first few words. */
const deskShort = (t) => { const w = String(t || "").split(/\s+/); return w.length > 3 ? w.slice(0, 3).join(" ") : t; };
