// Cue UI desk — the Desk's layout (#738, "C, reviewed" of the #726 mocks; the only one since #748): three columns on the
// green: at the left the Desk's sessions right on the green, grouped by machine, the lead on top with a thin line under
// it; in the middle the lead's chat (or what's open in its place), its panel only Now and Activity; at the
// right Items, one white card for what waits on you and what's working (a row per item with its progress as a strip,
// or a line along its foot (#751), the step it's at in the Board's waiting stripes), and under it Up next and Done today side by side on the green, each folding to its
// heading. One count everywhere: Waiting on you's heading is the Desk's own. Drawn by desk/view.js deskView;
// everything here sits under `.dk-c` (styles/desk-c.css). Loaded after desk/b2.js (index.html, mini.html).

/** Up next and Done today folded to their headings, by key ("next", "done"); kept across restarts. */
const deskCFolds = (() => { try { return new Set(JSON.parse(localStorage.getItem("cue.deskCFolds") || "[]")); } catch { return new Set(); } })();

const DESK_C_MAC = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="5" width="16" height="11" rx="1.5"/><path d="M2 19h20"/></svg>`;
/** A Linux machine's mark (#1017): a server, two stacked boxes, where a Mac gets DESK_C_MAC. */
const DESK_C_LINUX = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="4" width="16" height="7" rx="1.5"/><rect x="4" y="13" width="16" height="7" rx="1.5"/><path d="M8 7.5h.01"/><path d="M8 16.5h.01"/></svg>`;
/** Machine `m`'s mark ("" is this Mac): Linux by what Cue's check of it found (machine_check's `os`, uname -s), else
 *  the Mac's, also while it hasn't been checked yet. Asks for the machines once, which checks each. */
function deskCMachIcon(m) {
  if (!m) return DESK_C_MAC;
  if (typeof machinesList !== "undefined" && machinesList === null && typeof loadMachines === "function") loadMachines();
  const known = typeof machinesList !== "undefined" ? (machinesList || []).find((x) => x.name === m || machShort(x.name) === machShort(m)) : null;
  const st = typeof machineState !== "undefined" ? machineState.get(known?.name || m) : null;
  return /linux/i.test(st?.os || "") ? DESK_C_LINUX : DESK_C_MAC;
}
const DESK_C_CREW = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="9" cy="8" r="3"/><path d="M3 20a6 6 0 0 1 12 0"/><circle cx="17" cy="9" r="2.4"/><path d="M15.5 14.5A5 5 0 0 1 21 19"/></svg>`;
/** The gear after the Desk's name at the top of the sessions column (#886): Cue's gear (window.js GEAR_ICON) at the
 *  column's icon size, opening the Desk's settings, as Desk settings… in the Desks menu does. */
const DESK_C_GEAR = GEAR_ICON.replace(/width="17" height="17"/, 'width="13" height="13"').replace('stroke-width="1.8"', 'stroke-width="2"');
/** Which of Up next and Parked is open ("next", "parked" or "" for neither): one at a time, Up next to begin with. */
const deskCLowOpen = () => { try { return localStorage.getItem("cue.deskCLow") ?? "next"; } catch { return "next"; } };
/** Up next or Parked folded or opened as the Board's drawers are (board.js foldDrawer, at its DRAWER_SLIDE pace): one
 *  open at a time; the one you click slides, in place, with its rows showing (a folded one keeps its rows in the page,
 *  hidden), and the other, if open, folds at once (#871). Measured as it'll end up, then eased from its height to that,
 *  and the green under the card with it when it grows or shrinks (both folded it's their headings alone). Nothing is drawn
 *  afresh: redraws wait while they slide (`folding`, app/render.js), and on landing they're left as they are, the
 *  lists' cuts measured again; a redraw held meanwhile happens then (#838: the slide ended a frame early, at its
 *  natural heights, then the whole list was drawn again, and a redraw mid-slide jumped it to the end). */
let deskCLowSliding = 0;
function deskCLowFold(name) {
  const to = deskCLowOpen() === name ? "" : name;
  try { localStorage.setItem("cue.deskCLow", to); } catch { /* this window only */ }
  const secs = [...document.querySelectorAll("#app .dkn-lcol > .dkn-dr")], low = document.querySelector("#app .dkn-low");
  const set = (sec, open) => {
    sec.classList.toggle("fold", !open);
    const head = sec.querySelector(".dkn-dh");
    head.setAttribute("aria-expanded", String(open));
    head.firstElementChild.outerHTML = DESK_C_ARROW(open);
  };
  const land = () => { deskCFitKey = ""; deskCFitLists(); };
  if (!secs.length || !low) return renderMain();
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) { secs.forEach((sec) => set(sec, sec.dataset.dknDrawer === to)); return land(); }
  // A slide still going: on from where it has got to.
  const h = (el) => el.getBoundingClientRect().height;
  const from = secs.map(h), lowFrom = h(low);
  for (const el of [low, ...secs]) { el.getAnimations().forEach((a) => a.cancel()); el.style.flex = el.style.overflow = el.style.minHeight = el.style.height = ""; }
  secs.forEach((sec) => set(sec, sec.dataset.dknDrawer === to));
  const end = secs.map(h), lowEnd = h(low);
  // Only the one clicked slides (the other, if it was open, is shut already); folding, it keeps its rows in sight.
  const k = secs.findIndex((sec) => sec.dataset.dknDrawer === name), sec = secs[k];
  if (!sec) return land();
  if (to !== name) sec.classList.remove("fold");
  sec.style.flex = "none"; sec.style.overflow = "hidden";
  const lowMoves = Math.abs(lowEnd - lowFrom) > 0.5;
  if (lowMoves) { low.style.flex = "none"; low.style.minHeight = "0"; }
  const run = ++deskCLowSliding;
  folding = true;
  const done = () => {
    if (run !== deskCLowSliding) return;
    deskCLowSliding = 0;
    folding = false;
    // Landed, in the same frame: the folded one shut, every height its own again, the cuts measured again.
    if (to !== name) sec.classList.add("fold");
    for (const el of [low, ...secs]) { el.getAnimations().forEach((a) => a.cancel()); el.style.flex = el.style.overflow = el.style.minHeight = ""; }
    land();
    if (heldDraw) { heldDraw = false; renderMain(); }
  };
  // Each holds its last frame until done() puts it as it is: no frame at its natural height between.
  const opts = { ...DRAWER_SLIDE, fill: "forwards" };
  const anims = [sec.animate([{ height: `${from[k]}px` }, { height: `${end[k]}px` }], opts)];
  if (lowMoves) anims.push(low.animate([{ height: `${lowFrom}px` }, { height: `${lowEnd}px` }], opts));
  Promise.all(anims.map((a) => a.finished)).then(done, () => {});
  // A redraw that went ahead anyway (the page drawn afresh) drops the animations and their finish.
  setTimeout(done, DRAWER_SLIDE.duration + 200);
}
/** How long a drawer's slide takes, as desk-c.css's dkn-open. */
const DESK_C_OPEN_MS = 260;
/** Drawers you just opened: key -> when, for their rows' slide in (DESK_C_OPEN_MS, as desk-c.css's dkn-open). */
const deskCOpened = new Map();
const DESK_C_ARROW = (open) => `<span class="dkn-fa" aria-hidden="true">${open ? "▾" : "▸"}</span>`;

// ---------- the sessions column, on the green ----------

/** How a session stands in the column: [dot, words]. dot: "ask" (asks you), "work", or "idle". */
function deskCSessWord(d, s) {
  const sid = s.session_id, it = deskSessItem(d, sid), [dot] = deskSessWithHelpers(s);
  const pre = it ? `#${it.id} · ` : "";
  if (dot === "ask" || it?.state === "needs_you") return ["ask", `${pre}<span class="dkn-ask">asks you</span>`];
  // Its turn over while its own work runs on, or a script failed since (#867): what, in quiet words after its item
  // (#1028: no pill, no "your turn", so it fits the row whole).
  const bg = dot === "idle" ? deskCBgWords(s) : "";
  if (bg) return ["idle", esc(pre + bg)];
  // Just sent an item and back in a turn with nothing done yet (#948): it's waking up, re-reading where it was.
  if (dot === "" && it?.state === "working" && s.state === "working" && deskProgAt(it) <= 0 && !s.doing && !s.running && !s.compacting_ms) return ["work", `waking up for #${esc(it.id)}${DESK_TURN}`];
  if (dot === "" && it) {
    const st = deskProgStamps(it), at = deskCAt(it), t = at >= 0 ? st[at] : 0;
    return ["work", `${esc(pre)}${esc(DESK_PROG_STEPS[Math.max(0, at)])}${t ? ` · <span data-ago="${t}">${ago(t)}</span>` : ""}`];
  }
  if (dot === "") return ["work", esc(s.running ? `Running: ${s.running}` : s.doing || "working")];
  // Idle, with or without an item: its number and how long it has sat (#1025, #1028). Where its item stands (on main,
  // installs at…, being tested) is the item's, said once in Items, not again on the session.
  return ["idle", `${esc(pre)}idle${s.since_ms ? ` <span data-ago="${s.since_ms}">${ago(s.since_ms)}</span>` : ""}`];
}
/** What a session whose turn is over still has going (#867), in a few quiet words for its row (#1028, in place of
 *  bgPills): "a script failed", else "1 script running", "2 agents running", "1 script, 2 agents running"; "" for none. */
function deskCBgWords(s) {
  const c = bgCounts(s);
  if (c.failed) return "a script failed";
  const n = (k, w) => (k ? `${k} ${w}${k === 1 ? "" : "s"}` : "");
  const what = [n(c.scripts, "script"), n(c.agents, "agent")].filter(Boolean).join(", ");
  return what ? `${what} running` : "";
}
/** A crew member of `sid` as a line under it, while it's in play. */
function deskCMate(project, sid, t, o) {
  const key = t.agent_id || t.call;
  const ask = mateNeeds(sid, t), busy = deskMateBusy(t);
  const on = o?.kind === "crew" && o.lead === sid && o.agent === key;
  const word = ask ? `<span class="dkn-ask">asks you</span>` : esc(busy ? "working" : t.state || "");
  const line = t.step || t.what || "";
  return `<button class="dkn-cr${on ? " on" : ""}" data-desk-crew="${esc(key)}" data-lead="${esc(sid)}" aria-label="${esc(t.name)}"><span class="dkn-n"><i class="dkn-d ${ask ? "ask" : busy ? "work" : "idle"}" aria-hidden="true"></i>${DESK_C_CREW}<span class="dkn-nm">${esc(t.name)}</span><span class="dkn-st">${word}</span></span>${line ? `<span class="dkn-s">${esc(line)}</span>` : ""}</button>`;
}
/** The Desk's sessions at the left, on the green: its name and how many work on how many machines; the lead pinned on top, a thin line under
 *  it; then Working, every session at work on any machine with where it runs, and Idle, a heading per machine ("THIS
 *  MAC · 3 of 4 busy") over its idle sessions, one line each (#1017); each with its crew in play. A click
 *  opens that session's chat in the middle; the lead's brings its chat back. All N sessions › at the foot opens the
 *  full list (add, remove, close the old ones). In a narrow window the column is a strip of dots (styles/desk-c.css). */
function deskCSessions(project) {
  const d = deskOf(project), o = deskOpen, leadSid = deskLead(d)?.sid;
  if (!d) return "";
  const all = (state.sessions || []).filter((s) => s.project === deskWorkspace(d) && s.session_id);
  const leadS = all.find((s) => s.session_id === leadSid);
  const mine = all.filter((s) => s !== leadS && deskHasSession(d, s.session_id));
  // At work, or holding an open item, or still warm: shown. Cold ones holding nothing are only in All sessions.
  const busy = (s) => deskSessWithHelpers(s)[0] !== "idle";
  // Closed (#834): no process runs it any more, by Cue's own record, and it holds no open item. Under its own heading
  // at the foot, folded till you open it (kept as Older's fold is); one that wakes is back with the rest next update.
  const closed = mine.filter((s) => !busy(s) && deskSessClosed(d, s)).sort((a, b) => (b.since_ms || 0) - (a.since_ms || 0));
  const shown = mine.filter((s) => !closed.includes(s) && (busy(s) || !deskSessOlder(d, s)));
  const working = mine.filter(busy).length;
  const machines = [...new Set(all.map((s) => s.machine || ""))];
  const lit = (sid) => ((o?.kind === "chat" || o?.kind === "holder") && o.sid === sid) || (o?.kind === "item" && deskHolderSid(deskItem(project, o.id)) === sid);
  // The lead (#878): its name, Lead at the right end, how it stands on a small line under; lit while its chat is what's in the middle.
  let lead = "";
  if (leadSid) {
    // Its live state, on its own line under the name (#884: no hold; with the state below, nothing jumps).
    const s = sessionOf(leadSid), [dot, word] = s ? deskSessWithHelpers(s, false) : ["idle", "ended"], giving = deskGivingOut(d);
    const on = !o && deskPick !== project;
    lead = `<button class="dkn-lead${on ? " on" : ""}" data-desk-c-lead aria-label="${esc(deskLeadName(d))}, the Desk lead"><span class="dkn-n">${deskKindIcon("desk")}<span class="dkn-nm">${esc(deskLeadName(d))}</span><span class="dkn-lp">Lead</span>${on ? '<span class="dkn-lo" aria-hidden="true">›</span>' : ""}</span><span class="dkn-ls">${dot === "" ? '<i class="dkn-d work" aria-hidden="true"></i>' : ""}${dot === "" && giving ? `giving out ${esc(giving)}${DESK_TURN}` : esc(dot === "ask" ? "asks you" : word.split(" · ")[0])}${dot === "idle" && s && deskCBgWords(s) ? ` · ${esc(deskCBgWords(s))}` : ""}</span></button>`;
  }
  // A machine's busy count: its sessions at work (the Working rows from there), of as many as it runs at once (Desk
  // settings, #711). One holding an item that's landing, or waiting on you, sits idle and isn't counted (#1028).
  const atOnce = (m) => (m ? (d.machines?.machines || []).find((x) => x.name === m || machShort(x.name) === machShort(m))?.at_once : d.lands?.set?.at_once) || 0;
  // A row: its dot and name; `where`, the machine it runs on after the name, quiet (its mark and name, no pill), for
  // the Working rows that aren't on this Mac; `one`, an idle row on one line, its words at the right (#1017, pick B).
  const row = (s, { where = false, one = false } = {}) => {
    const sid = s.session_id, shut = closed.includes(s), [dot, line] = shut ? ["idle", "closed"] : deskCSessWord(d, s), on = lit(sid);
    const team = (sessionOf(sid)?.team || []).filter((t) => deskMateLive(sid, t));
    const crew = team.map((t) => deskCMate(project, sid, t, o)).join("");
    const m = s.machine || "", mach = where && m ? `<span class="dkn-mach">${deskCMachIcon(m)}<span>${esc(machShort(m))}</span></span>` : "";
    return `<button class="dkn-ss${one ? " one" : ""}${on ? " on" : ""}${shut ? " closed" : ""}" data-desk-chat-of="${esc(sid)}" aria-label="${esc(deskHolderName(sid))}"><span class="dkn-n"><i class="dkn-d ${dot}" aria-hidden="true"></i><span class="dkn-nm">${esc(deskHolderName(sid))}</span>${mach}${on ? '<span class="dkn-chev" aria-hidden="true">›</span>' : ""}</span><span class="dkn-s">${line}</span></button>${crew}`;
  };
  // Pick B of #1000 (#1017): every session at work, on any machine, under one Working heading on top, in their order,
  // each saying where it runs; then Idle, still by machine, each machine's heading keeping its busy count, its idle
  // sessions one line each, the one that stopped last first.
  const atWork = shown.filter(busy), idle = shown.filter((s) => !busy(s)).sort((a, b) => (b.since_ms || 0) - (a.since_ms || 0));
  const onMachines = new Set(atWork.map((s) => s.machine || "")).size;
  const workGroup = atWork.length ? `<div class="dkn-mg dkn-sg"><b>WORKING</b><span>· ${atWork.length}${onMachines > 1 ? ` on ${onMachines} machines` : ""}</span></div>${atWork.map((s) => row(s, { where: true })).join("")}` : "";
  const idleGroup = `<div class="dkn-mg dkn-sg"><b>IDLE</b><span>· ${idle.length}</span></div>` + machines.filter((m) => shown.some((s) => (s.machine || "") === m) || !m).map((m) => {
    const list = idle.filter((s) => (s.machine || "") === m);
    const of = atOnce(m), n = atWork.filter((s) => (s.machine || "") === m).length;
    const head = `<div class="dkn-mg dkn-msub">${deskCMachIcon(m)}<b>${esc(m ? machShort(m).toUpperCase() : "THIS MAC")}</b><span>· ${of ? `${n} of ${of} busy` : `${n} busy`}</span></div>`;
    return head + (list.map((s) => row(s, { one: true })).join("") || `<div class="dkn-none">${shown.some((s) => (s.machine || "") === m) ? "No idle session here" : "No sessions here yet."}</div>`);
  }).join("");
  const groups = workGroup + idleGroup;
  const ckey = `closed:${project}`, copen = deskOlderOpen.has(ckey);
  const closedGroup = closed.length ? `<div class="dkn-rule" aria-hidden="true"></div><button class="dkn-mg dkn-cg" data-desk-older="${esc(ckey)}" aria-expanded="${copen}">${DESK_C_ARROW(copen)}<b>CLOSED</b><span>· ${closed.length}</span></button>${copen ? closed.map(row).join("") : ""}` : "";
  // How many are at work, and on how many machines; how many sessions in all is on All N sessions at its foot.
  const count = [`${working} working`, machines.length > 1 ? `${machines.length} machines` : ""].filter(Boolean).join(" · ");
  return `<nav class="dkn-side" aria-label="Sessions"><div class="dkn-head"><div class="dkn-dn">${deskKindIcon("tray")}<b>${esc(deskName(d))}</b><button class="dkn-gear" data-desk-c-gear="${esc(project)}" aria-label="Desk settings for ${esc(deskName(d))}">${DESK_C_GEAR}</button></div><div class="dkn-cnt">${esc(count)}</div></div>${lead}<div class="dkn-rule" aria-hidden="true"></div><div class="dkn-list" data-scroll-key="desk-n-sessions:${esc(project)}">${groups}${closedGroup}</div><div class="dkn-foot"><button class="dkn-alls" data-desk2b-sessions aria-label="All ${mine.length + (leadS ? 1 : 0)} sessions">All<span class="dkn-w"> ${mine.length + (leadS ? 1 : 0)} sessions</span> ›</button></div></nav>`;
}

// ---------- Items: one white card, then Up next and Done today on the green ----------

/** An item's progress in Items is a strip in its own column (#751, K of #745's canvas): each step's piece as long as
 *  it took, its time on hover. (The Line view and its switch were dropped: Strip won.) */
/** How long each of item `i`'s six steps took, in ms (0: not reached, or no time kept); the one it's at runs till now.
 *  Picked up took till its first round's next step, as deskProgSteps reads it. */
function deskCStepMs(i) {
  const st = deskProgStamps(i), at = deskProgAt(i);
  return st.map((t, k) => {
    if (!t) return 0;
    const next = (k === 0 && i.backs?.length ? i.backs[0].steps || [] : st).slice(k + 1).find(Boolean);
    return Math.max(0, next ? next - t : k === at ? now() - t : 0);
  });
}
/** Item `i`'s six pieces: state ("done", "cur", "todo"), weight (the square root of its seconds: long steps longer, short
 *  ones still seen) and its time (HTML; the one it's at counts up, tickAges). */
function deskCPieces(i) {
  const at = deskCAt(i), ms = deskCStepMs(i), took = deskProgSteps(i);
  return ms.map((m, k) => ({ state: k < at ? "done" : k === at ? "cur" : "todo", w: Math.sqrt(m / 1000), took: took[k].took }));
}
/** What the strip reads out: "Step 3 of 6, Tests", or "Not started". */
const deskCLineSay = (i) => { const at = deskCAt(i); return at < 0 ? "Not started" : `Step ${at + 1} of 6, ${DESK_PROG_STEPS[at]}`; };
/** K: a strip of six pieces, each as long as its step took (done and current never under 18px, steps to come 8px
 *  stubs), the one it's at in the Board's waiting stripes (moving while it's worked on), each time under its piece. */
function deskCStrip(i) {
  const live = deskProgLook(i) === "work";
  const pieces = deskCPieces(i).map((p) => ({ ...p, g: p.state === "todo" ? 0 : p.state === "cur" ? Math.max(p.w, 1) : p.w }));
  // Grows summing under 1 leave part of the strip empty (flex hands out only that share): scaled up, every strip is full width (#915).
  const sum = pieces.reduce((a, p) => a + p.g, 0), by = sum > 0 && sum < 1 ? 1 / sum : 1;
  const ps = pieces.map(({ state, g, took }, k) => {
    const grow = state === "todo" ? "" : ` style="flex-grow:${(g * by).toFixed(3)}"`;
    return `<span class="dkn-kp ${state}${state === "cur" && live ? " live" : ""}"${grow}><i></i><span class="dkn-kt">${state === "todo" ? "" : took || "·"}</span>${deskCStepPop(k, state, took)}</span>`;
  }).join("");
  return `<div class="dkn-ks" role="img" aria-label="${esc(deskCLineSay(i))}">${ps}</div>`;
}
/** A strip piece's card on hover: its step's name and how long it took ("so far" for the one it's at, "not yet" for
 *  one to come). Kept in the piece, shown over the page by the mouseover below (a list scrolls, and would cut it). */
const deskCStepPop = (k, state, took) => `<span class="dkn-kpop" hidden><b>${esc(DESK_PROG_STEPS[k])}</b> ${state === "todo" ? "not yet" : `${took || "under a second"}${state === "cur" ? " so far" : ""}`}</span>`;
if (typeof document !== "undefined") {
  // One small card over the page while the pointer is on a strip's piece: that step and its time (deskCStepPop).
  let pop = null, from = null;
  document.addEventListener("mouseover", (e) => {
    const ks = e.target.closest?.(".dk-c .dkn-kp");
    if (ks === from) return;
    from = ks;
    pop?.remove(); pop = null;
    const src = ks?.querySelector(".dkn-kpop");
    if (!src) return;
    pop = document.createElement("div");
    pop.className = "dkn-steps-pop";
    pop.innerHTML = src.innerHTML;
    document.body.appendChild(pop);
    const r = ks.getBoundingClientRect(), h = pop.offsetHeight, w = pop.offsetWidth;
    const top = r.bottom + 8 + h > innerHeight - 8 ? r.top - 8 - h : r.bottom + 8;
    pop.style.top = `${Math.max(8, top)}px`;
    pop.style.left = `${Math.max(8, Math.min(r.left + r.width / 2 - w / 2, innerWidth - 8 - w))}px`;
  });
}

/** The step item `i` is at on Cue's six (Picked up, Building, Tests, Commit, Landing, To check; -1 not started): the
 *  furthest it stamped, and no less than its state says (at work: building; landing; to check), as today's bar reads
 *  it (b2.js deskB2At). */
function deskCAt(i) {
  const at = deskProgAt(i);
  if (i.state === "to_check") return 5;
  if (deskFinishing(i)) return Math.max(at, 4);
  return i.state === "working" ? Math.max(at, 1) : at;
}
/** What's under its title: the machine it runs on, who has it, its kind. */
function deskCSub(i) {
  return [deskCNum(i), i.holder ? esc(deskHolderOf(i)) : "", deskCMach(i)].filter(Boolean).join(" · ");
}
/** Its kind as the Desk's small icon (bug, feature, task) before its number, in place of the word; the word is still read out. */
const deskCKind = (i) => (deskKindIcon(i) ? `<span class="dkn-k" role="img" aria-label="${esc(i.kind)}">${deskKindIcon(i)}</span>` : "");
/** Its kind's icon and number, at the head of its second line ("🐞 #586"): rows have no number column, so titles get the room. */
const deskCNum = (i) => `<span class="dkn-id">${deskCKind(i)}#${esc(i.id)}</span>${deskFromLoop(i)}`;
/** Filed from a loop's findings (#994): "from loop: <its name>" beside its number, which opens that loop's run. */
const deskFromLoop = (i) => (i?.from_loop ? `<button class="dkn-loop" data-desk-loop="${esc(i.from_loop)}">from loop: ${esc(i.from_loop_name || "a loop")}</button>` : "");
/** The repository item `i` was routed to, when it isn't its Desk's own (#1126): "in <its project>". */
const deskCRepoTag = (i) => (i?.in_repo?.project ? `in <b>${esc(i.in_repo.project)}</b>` : "");
/** The folder item `i` works in (#1126), at the right of its header's quiet line: its own copy, else the repository it
 *  was routed to, until it has its copy there. */
const deskCWorksIn = (i) => { const p = i?.tree?.path || i?.in_repo?.repo || ""; return p ? cwdTag(p) : ""; };
/** Where it runs, only when that isn't this Mac (most items run here, and the sessions column says This Mac once). */
const deskCMach = (i) => (i?.machine === "This Mac" ? "" : deskMachTag(i));
/** The ways to land item `i`'s Desk holds (lands.js, #954), only when it holds more than one: else none, and an item
 *  says nothing of its way. */
const deskWays = (i) => { const ws = deskOf(i?.project)?.lands?.ways || []; return ws.length > 1 ? ws : []; };
/** The way the Desk's items land by unless one is picked: its default, else its own way. */
const deskWayDefault = (i, ws = deskWays(i)) => (ws.find((w) => w.name === deskOf(i.project)?.lands?.way_default) || ws.find((w) => w.base) || ws[0])?.name || "";
/** The way item `i` lands by: the one it used once it's in, else the one picked for it, else the Desk's default. */
function deskWayName(i) {
  const ws = deskWays(i);
  if (!ws.length) return "";
  return i.landed_way || (ws.some((w) => w.name === i.way) ? i.way : deskWayDefault(i, ws));
}
/** An item's way to land on its header's quiet line, outlined as the machine tags are: a button until it has gone
 *  in, opening the ways (each with when to use it) as Give to…'s menu opens; then only its name. "" on a Desk with one way. */
function deskWayTag(i) {
  const name = deskWayName(i);
  if (!name) return "";
  if (i.landed_way || ["done", "dropped"].includes(i.state)) return `<span class="dkw-tag dk-way">${esc(name)}</span>`;
  const id = esc(i.id), open = deskGiveFor?.id === i.id && deskGiveFor.at === "way", ws = deskWays(i), def = deskWayDefault(i, ws);
  if (open) queueMicrotask(deskGivePlace);
  const row = (w) => {
    const sub = [w.name === def ? "Default" : "", w.when || ""].filter(Boolean).join(" · ");
    return `<button role="menuitemradio" aria-checked="${w.name === name}" data-desk-way-to="${esc(w.name)}" data-id="${id}"><span>${esc(w.name)}${w.name === name ? " ✓" : ""}</span>${sub ? `<span class="dk-ls">${esc(sub)}</span>` : ""}</button>`;
  };
  return `<span class="dk-givewrap dk-morewrap dk-waywrap"><button class="dkw-tag dk-way" data-desk-way="${id}" aria-haspopup="menu" aria-expanded="${open}" aria-label="Lands by ${esc(name)}: change">${esc(name)} ▾</button>${open ? `<span class="dk-givemenu dk-waymenu" role="menu">${ws.map(row).join("")}</span>` : ""}</span>`;
}
/** A way picked for item `id` from its menu (desk_item_way): the Desk says no in a sentence when it can't be changed. */
function deskWayPick(id, way) {
  deskGiveFor = null;
  renderMain();
  invoke("desk_item_way", { id, way }).then(() => renderMain(), (e) => toast(`Couldn't change how it lands: ${e}`, 5000));
}
/** A command in a few plain words, by what it does: "Testing", "Building", "Looking at changes"… */
function deskCCmdWord(cmd) {
  const c = String(cmd || "").trim();
  if (/^git\s+(diff|status|log|show)\b/.test(c)) return "Looking at changes";
  if (/^git\s+(add|commit)\b/.test(c)) return "Saving its work";
  if (/^git\s+push\b/.test(c)) return "Pushing";
  if (/\b(playwright|vitest|jest|pytest)\b|\bcargo\s+t(est)?\b|\bnpm\s+(run\s+)?test\b|\btests?\/run\.sh\b|\bnode\s+--test\b/.test(c)) return "Testing";
  if (/install\.sh\b|\b(npm|pnpm|yarn|brew|pip)\s+install\b/.test(c)) return "Installing";
  if (/\b(build|tsc)\b/.test(c)) return "Building";
  return "Running a command";
}
/** A session's step ("Editing c.js", "Running: git diff --stat", "Thinking…") in plain words: a command by what it
 *  does, the rest as it is without its "…". */
const deskCStepWord = (d) => (/^Running: /.test(d) ? deskCCmdWord(d.slice(9)) : d.replace(/…$/, "")) || "Thinking";
/** Its commands running on in the background (sessions/turn.rs running_words: "Running tests…", "Building…"), short. */
const deskCBgWord = (r) => ({ "Running tests…": "Testing", "Building…": "Building", "Installing…": "Installing", "Landing…": "Landing" })[r] || (/^Running in the background: /.test(r) ? "Running a command" : r.replace(/…$/, ""));
/** Its landing or install step in a few words (the full one is deskFinStep's, on the open row). */
function deskCFinShort(i) {
  const f = i.finish || {}, live = deskNowLineFor(i);
  if (deskPauseHeld(i)) return "Held till Resume";
  // Waiting for the next install (#999): when, though main is being tested meanwhile; what holds it once it's due.
  if (f.step === "queued" && !f.now && !f.wait) {
    const due = deskInstallDue(i);
    return due > now() ? `Installs ${clockAt(due)}` : due ? "Waits for a session's turn" : "Waits for install";
  }
  if (live) return /^On main · being tested/.test(live) ? "Tests on main" : /^On main · after landing/.test(live) ? "Updating the app" : "Checking";
  if (f.step === "line") return "Waits to land";
  if (f.step === "review") return "In review";
  if (f.step === "landing") return "Not on main yet";
  if (f.step === "queued") {
    // Install now with nothing ahead of it: the words its install's first step will have, so the line changes once.
    if (f.now) return f.wait ? "Installs next" : esc(deskCInstallStep(deskOf(i.project), "building"));
    if (f.wait === DESK_FULL_RUN_WAIT) return "Tests on main";
    return "On main · waits";
  }
  // Its install's steps in the words the group's line over it has ("Building Cue", or the Desk's own names).
  if (["building", "installing", "starting"].includes(f.step)) return esc(deskCInstallStep(deskOf(i.project), f.step));
  const app = deskOf(i.project)?.lands?.set?.after_names?.[f.step];
  if (app) return esc(app);
  return { checking: "Checking", check_failed: "Check failed" }[f.step] || "Committing";
}
/** Where item `i` stands in a few plain words (html, escaped) and its look ("", or "amber" for stuck or stopped): the
 *  opened item's head, a quiet session's sentence, and the sentence's colour. */
function deskCShort(i) {
  const amber = (t) => [t, "amber"];
  if (i.state !== "done" && deskCircleOf(i)) return amber("Stuck in a circle");
  if (deskFeat(i) && ["work", "q"].includes(deskFeatState(i)) && i.state !== "to_check") return [deskFeatBar(i), ""];
  if (i.state === "to_check") return [deskInstallWait(i) ? "Waiting for install" : "Not on main yet", ""];
  if (i.state === "done") return [deskB2Status(i)[0], ""];
  if (i.state === "held") return ["Parked", ""];
  if (i.state === "paused") return [deskPausedWithDesk(i) ? "Paused with the Desk" : "Paused", ""];
  if (i.state === "needs_resume" || i.stopped) return amber("Stopped");
  if (deskClearable(i)) return amber("Leftover edits");
  if (deskFinishing(i)) { const w = deskCFinShort(i); return [w, w === "Check failed" ? "amber" : ""]; }
  if (i.state === "working") {
    if (i.waiting) return ["Waiting", ""];
    if (i.remote?.quiet_since > 0) return amber("Machine not answering");
    if (i.remote?.wait) return [`Waits on ${esc(machShort(i.machine || "") || "its machine")}`, ""];
    const s = sessionOf(deskHolderSid(i));
    // Its session is back at its prompt while the item still works: quiet, amber after 5 minutes.
    if (s && !s.compacting_ms && deskSessWithHelpers(s)[0] === "idle") {
      const t = s.since_ms || 0;
      return [`Quiet${t ? ` · <span data-ago="${t}">${ago(t)}</span>` : ""}`, t && now() - t >= 5 * 60000 ? "amber" : ""];
    }
    const doing = s?.compacting_ms ? "Compacting" : s?.running ? deskCBgWord(s.running) : deskCStepWord(s?.doing || i.act?.now || "");
    const at = s?.compacting_ms || s?.doing_ms || s?.since_ms || i.act?.at_ms || 0;
    return [`${esc(doing)}${at ? ` · <span data-ago="${at}">${ago(at)}</span>` : ""}`, ""];
  }
  if (!i.holder && i.start_failed && (i.state === "new" || i.state === "queued")) return amber("Couldn't start");
  if (deskCopyWaits(i)) return ["Waits for a folder", ""];
  if (i.route_failed && !i.holder && !i.next_for) return amber("Couldn't give it out");
  if (i.state === "queued" && i.slot_wait) return ["Waits for a slot", ""];
  if (i.state === "queued" && i.after) return [esc(`Waits for ${deskAfterName(i)}`), ""];
  if (i.state === "queued" && !i.holder && i.machine_wait) return ["Waits for room", ""];
  if (i.state === "queued" && !i.holder && i.next_for) return ["Waits for its session", ""];
  if (!i.holder && i.giving_out) return [`Cue is giving it out${DESK_TURN}`, ""];
  if (!i.holder) return ["Not given out yet", ""];
  return ["Queued", ""];
}
/** What comes after the step an item at work is on (deskCAt), for its full line: "Next: tests". */
const DESK_C_NEXT = ["it starts building", "tests", "it commits", "it lands on main", "it's yours to check", ""];
/** Where item `i` stands in full (html, escaped) and what's next while it moves ("" else): every row's sentence. */
function deskCSays(i) {
  // Its session back at its prompt while the item works: Quiet and for how long (deskCShort), never "Thinking…".
  const short = i.state === "working" && !i.waiting ? deskCShort(i)[0] : "";
  if (/^Quiet\b/.test(short)) return [`${short}: its session is back at its prompt; open its chat to nudge it`, ""];
  // A big feature at work or waiting (#282): how many of its pieces are done, and its thin bar; its pieces are on its page.
  if (deskFeat(i) && ["work", "q"].includes(deskFeatState(i)) && i.state !== "to_check" && i.state !== "needs_you") return [deskFeatBar(i), ""];
  const st = deskCWhy(i) || deskB2Status(i)[0];
  const moving = (i.state === "working" && !i.waiting && !i.remote?.wait && !(i.remote?.quiet_since > 0)) || deskFinishing(i);
  return [st, moving ? DESK_C_NEXT[deskCAt(i)] || "" : ""];
}
/** A row's sentence under its title (#810 option B, #896; the Desk's only look, no Now column): where it stands and what's next, in full; what it asks in the asking
 *  colour; Done · Undo right after you press the row's ✓ (deskCOk). */
function deskCLine(i) {
  const check = i.state === "to_check" && !deskInstallWait(i) && !deskUncommitted(i);
  if (check && deskLooksSoon.has(i.id)) return `<div class="dkn-fl"><span class="dk-soon">Done · <button class="dk-undo-c" data-desk-act="looks_undo" data-id="${esc(i.id)}">Undo</button></span></div>`;
  const [st, next] = deskCSays(i);
  const look = i.state === "needs_you" ? "ask" : check ? "ok" : deskCShort(i)[1];
  // Cue landing it now or giving it out (#948): its turning mark after the words, gone once the step is done. With the
  // mark the sentence is one line (#997): its words cut short with … and the mark right after them, never a line of
  // its own, so the row keeps its height as the step's words change ("being tested · Rust tests…").
  const has = st.includes(DESK_TURN), turn = has || deskLandMoves(i);
  const words = `${has ? st.replace(DESK_TURN, "") : st}${next ? `. Next: ${next}` : ""}`;
  return `<div class="dkn-fl"><span class="dkn-full${look ? ` ${look}` : ""}${turn ? " turning" : ""}">${turn ? `<span class="dkn-fw">${words}</span>${DESK_TURN}` : words}</span></div>`;
}
/** A row's ✓ cell (#915): its own column right of the strip, so every row's ✓ sits in one spot however
 *  long the sentence is; empty on rows not ready to check, and while Done · Undo shows. */
function deskCOk(i) {
  const check = i.state === "to_check" && !deskInstallWait(i) && !deskUncommitted(i) && !deskLooksSoon.has(i.id);
  return `<div class="dkn-okc">${check ? `<button class="dk-ok" data-desk-act="looks_right" data-id="${esc(i.id)}" aria-label="Looks right"></button>` : ""}</div>`;
}
/** One item in the card: its title, its sentence, then its kind, number, who has it and where it runs; then its strip.
 *  Narrow, the strip goes under the title. Lit while its page is open. */
function deskCRow(i) {
  // Lit while its page is open, or its holder's chat (that session's chat is the item's chat).
  const o = deskOpen, on = (o?.kind === "item" && deskIdIs(i, o.id)) || ((o?.kind === "chat" || o?.kind === "holder") && !!o.sid && deskHolderSid(i) === o.sid);
  return `<div class="dk-it dkn-row${on ? " on" : ""}${i.state === "needs_you" ? " ask" : ""}${(i.state === "to_check" && deskLooksSoon.has(i.id)) || deskCStays(i) ? " soon" : ""}${deskLeaveStyle(i.id)}" role="button" tabindex="0" data-desk-item="${esc(i.id)}"><div class="dkn-t"><span class="dkn-tt">${esc(i.title)}</span>${deskCLine(i)}<span class="dkn-sub">${deskCSub(i)}</span></div><div class="dkn-pl">${deskCStrip(i)}</div>${deskCOk(i)}${deskCRowMore(i)}</div>`;
}
/** A row's ⋯ (#839): Start now, Park, Pause or Resume (#982) and Drop (page.js deskRowMoreItems), without opening the item. Shown as you point
 *  at the row and on the open one (desk-c.css .dkn-rwrap); "" when nothing fits. */
const deskCRowMore = (i) => deskMore(i, deskRowMoreItems(i), "rmore");
/** A row in Up next or Done today, on the green: #id and title (a grip on the ones you can drag), and a line under it. */
/** Why an Up next item waits, in full plain words (html, escaped): what it waits for and what starts it. "" when it
 *  isn't waiting on anything Cue knows (then its status line says where it stands). */
function deskCWhy(i) {
  if (i.state === "held") return "Parked: press Start to begin it";
  if (i.state !== "queued" && i.state !== "new") return "";
  // Every slot where it would work taken (#798, that machine's at once in Desk settings): it starts as one finishes.
  if (i.slot_wait) return deskSlotWhy(i, true);
  if (i.holder || i.start_failed || deskCopyWaits(i) || (i.route_failed && !i.next_for)) return "";
  // Its lead is giving it out now (#948): said with Cue's turning mark, till it's routed or the lead's turn ends.
  if (i.giving_out) return `Cue is giving it out${DESK_TURN}`;
  const nf = i.next_for ? esc(deskHolderOf({ holder: i.next_for })) : "";
  const then = nf ? `, then goes to ${nf}` : "";
  if (i.after) {
    const on = deskAfterName(i);
    // Which point lets it go, by its Desk's setting (#808, desk/lands.rs "waits"): landed, or your Looks right.
    const point = deskOf(i.project)?.lands?.set?.waits === "checked" ? "to be checked first" : "to land first";
    return on.startsWith("#") ? `Waits for ${esc(on)} ${point}${then}` : `Waits for ${esc(on)}${then}`;
  }
  // Nobody has it yet, so no machine of its own (#776): the ones it may start on, each full.
  if (i.machine_wait) return `Waits for room on ${esc(i.machine_wait)}: ${/ or /.test(i.machine_wait) ? "each" : "it"} already runs all the items it can`;
  if (nf) return `Next for ${nf} once it finishes what it's on${i.fresh_at ? `; a fresh session takes it at ${deskQHm(i.fresh_at)} if not` : ""}`;
  if (i.state === "new") return "Not given out yet: the Desk lead hasn't picked it up";
  return "Waits for a free session";
}
/** Waiting for a free slot (#798), in words: "Waiting for a free slot" and, `full`, the session it goes to and why. */
function deskSlotWhy(i, full) {
  if (!full) return "waiting for a free slot";
  const h = i.holder || i.next_for, to = h ? esc(deskHolderOf({ holder: h })) : "";
  return `Waiting for a free slot${to ? `, then goes to ${to}` : ""}: it starts by itself as one finishes`;
}
function deskCLow(i, line) {
  const on = deskOpen?.kind === "item" && deskIdIs(i, deskOpen.id);
  // Nobody has it yet: no machine, it's picked as the item starts (#776).
  const mach = i.holder ? deskCMach(i) : "";
  return `<div class="dk-it dkn-nx${on ? " on" : deskQaLandedBand(i)}" role="button" tabindex="0" data-desk-item="${esc(i.id)}"><div class="dkn-a1"><span class="dkn-tx">${esc(i.title)}</span></div><div class="dkn-a2">${deskCNum(i)}${mach}${line ? `<span>${line}</span>` : ""}</div>${deskCRowMore(i)}</div>`;
}
/** A done item's line: the way it landed by (on a Desk with more than one), how long it took and when it landed. */
function deskCDoneLine(i) {
  const st = deskProgStamps(i), start = st.find(Boolean), end = deskMs(i.done_at || i.updated);
  return [i.landed_way || "", start && end > start ? `took ${deskProgDur(end - start)}` : "", end ? `landed ${clockAt(end)}` : ""].filter(Boolean).join(" · ");
}
/** A list on the green with the Board's drawer head: the arrow at the left, its name and count; the whole line folds it
 *  to that line. */
/** `keep`: its rows stay in the page while it's folded, hidden, so it can slide open with them (deskCLowFold). */
/** `foot`: after its rows and their "↓ N more", the line into All items (desk/all.js). */
function deskCDrawer(key, label, n, hint, rows, none, open = !deskCFolds.has(key), keep = false, foot = "") {
  // Just opened: its rows slide in, already as far in as the time since (a redraw meanwhile doesn't start it again).
  const since = Date.now() - (deskCOpened.get(key) || 0), anim = open && since < DESK_C_OPEN_MS ? ` dkn-opening" style="animation-delay:-${since}ms` : "";
  return `<section class="dkn-dr${open ? "" : " fold"}" data-dkn-drawer="${key}"><button class="dkn-dh" data-desk-c-fold="${key}" aria-expanded="${open}">${DESK_C_ARROW(open)}${label} <span class="dkn-dn">${n}</span>${hint && (open || keep) ? `<span class="dkn-hint">· ${hint}</span>` : ""}</button>${open || keep ? `<div class="dkn-dl${anim}" data-dkn-list="${key}"${deskCFitStyle(key)}>${rows || `<div class="dkn-dnone">${none}</div>`}</div><button class="dkn-more" data-desk-c-all="${key}"${deskCFitBy.get(key) ? "" : " hidden"}>${deskCMoreBy.get(key) || ""}</button>${foot}` : ""}</section>`;
}
/** Items' card, Up next and Done today each scroll. Up next and Done today, on the green, at rest end on a whole row:
 *  a list's height is cut to the last row that fits (what's left goes below it). Items' card keeps its size, so its
 *  list fills it down to its "↓ N more" (#901: cut to whole rows, the three-line rows of #896 left a white band of up
 *  to a row's height above that line); its last row can show in part. Under each, "↓ N more" says how many rows are below its edge as
 *  you scroll (a click scrolls a page); at the end it shows nothing but keeps its room, so the list doesn't jump.
 *  The cuts are measured once (one layout) and kept while the window's size and the lists' rows stay the same. */
let deskCFitKey = "", deskCFits = [];
/** Each list's cut as last measured, by list ("items", "next", "done"), drawn with it so a redraw lays it out at that
 *  height at once (a list scrolled to its end is put back there, and stays at its end). */
const deskCFitBy = new Map();
const deskCFitStyle = (name) => (deskCFitBy.get(name) && !deskCFills(name) ? ` style="max-height:${deskCFitBy.get(name)}px"` : "");
/** Items' list fills its card to the "↓ N more" line at its foot rather than being cut to whole rows (#901). */
const deskCFills = (name) => name === "items";
/** How many of Working's rows show before it scrolls within (7 to 10 at once happens). */
const DESK_C_WORK_ROWS = 4;
/** Working's cut as last measured, drawn with it: a redraw lays it out at that height at once, as the card's own cut
 *  (deskCFitBy) is, else for a frame it showed every row with the card cut to the shorter Working. */
let deskCWorkCap = 0;
function deskCFitLists() {
  deskCStackHeadings();
  // Working first: cut to its first rows, so the card's own cut below counts it at that height.
  deskCCapWorking();
  const lists = [...document.querySelectorAll("#app .dkn-items [data-dkn-list]:not([data-dkn-cap])")];
  // A folded list (Up next or Parked, kept in the page hidden) counts as folded: opened, it and the card are measured again.
  const key = `${innerWidth}x${innerHeight}|${lists.map((el) => `${el.dataset.dknList}:${el.getClientRects().length ? el.querySelectorAll(".dk-it").length : "-"}`).join(",")}`;
  // Where each list was scrolled, and whether to its end (#791): a row folded shut and gone there must not pull the
  // rows down as the list is cut again.
  const tops = lists.map((el) => el.scrollTop), atEnd = lists.map((el) => el.scrollTop > 0 && el.scrollTop + el.clientHeight >= el.scrollHeight - 1);
  if (key !== deskCFitKey) {
    // "↓ N more" measured with its words in, as it will be drawn (empty, it's a line shorter, and the cut a row too low).
    for (const el of lists) { el.style.maxHeight = ""; el.nextElementSibling.hidden = false; el.nextElementSibling.textContent ||= "↓ 0 more"; }
    deskCFits = lists.map((el) => {
      if (el.scrollHeight <= el.clientHeight + 1) return 0;
      // Items fills its card (not cut): it scrolls, so its "↓ N more" shows, though not one whole row fits.
      if (deskCFills(el.dataset.dknList)) return Math.max(1, Math.floor(el.clientHeight));
      const top = el.getBoundingClientRect().top - el.scrollTop;
      let fit = 0;
      // Row by row, into each group's band (option A wraps a group in one): a cut never falls mid-row. Working's capped
      // list counts by its rows in sight, then as a whole: taller than the room, counted as one, it cut the card to
      // Working's heading alone, the rows under it out of reach behind the stacked headings.
      const rows = [...el.querySelectorAll(":scope > :not(.dkn-band), :scope > .dkn-band > .dkn-gh, :scope > .dkn-band > .dkn-bb > :not(.dkn-allln)")].flatMap((r) => {
        if (!r.matches(".dkn-wl")) return [r];
        const edge = r.getBoundingClientRect().bottom;
        return [...[...r.children].filter((c) => c.getBoundingClientRect().bottom <= edge + 1), r];
      });
      for (const r of rows) {
        const bottom = r.getBoundingClientRect().bottom - top;
        if (bottom > el.clientHeight) break;
        fit = bottom;
      }
      return Math.floor(fit);
    });
    // Scrolled to its end and a row fewer: its cut as it was. A taller one would show more above, the rows coming down.
    deskCFits = deskCFits.map((fit, k) => {
      const was = deskCFitBy.get(lists[k].dataset.dknList);
      return atEnd[k] && was && (fit > was || !fit) && lists[k].scrollHeight > was ? was : fit;
    });
    deskCFitKey = key;
    deskCFitBy.clear();
    lists.forEach((el, k) => deskCFitBy.set(el.dataset.dknList, deskCFits[k]));
  }
  deskCCutLists(lists, tops);
  deskCMore();
}
/** The bands' headings stack as they stick: each under the ones above it (desk-c.css .dkn-band > .dkn-gh). */
function deskCStackHeadings() {
  for (const list of document.querySelectorAll("#app .dkn-items [data-dkn-list=items]")) {
    let top = 0;
    for (const gh of list.querySelectorAll(":scope > .dkn-band > .dkn-gh")) { gh.style.top = `${top}px`; top += gh.offsetHeight; }
  }
}
/** Working cut to its first DESK_C_WORK_ROWS rows, kept in deskCWorkCap. */
function deskCCapWorking() {
  for (const el of document.querySelectorAll("#app .dkn-items [data-dkn-cap]")) {
    const r = el.children[DESK_C_WORK_ROWS - 1];
    if (!r) continue;
    deskCWorkCap = Math.floor(r.getBoundingClientRect().bottom - el.getBoundingClientRect().top + el.scrollTop);
    el.style.maxHeight = `${deskCWorkCap}px`;
  }
}
/** Each list cut to its measured height (deskCFits), "↓ N more" shown under the ones cut, and each put back where it
 *  was scrolled (`tops`), or on along the slide a "↓ N more" click started. */
function deskCCutLists(lists, tops) {
  lists.forEach((el, k) => {
    el.style.maxHeight = deskCFits[k] && !deskCFills(el.dataset.dknList) ? `${deskCFits[k]}px` : "";
    el.nextElementSibling.hidden = !deskCFits[k];
    // On its way after "↓ N more": a redraw meanwhile made it afresh where it had got to (its start, in the slide's
    // first frame), so it goes on from there to where the click sent it.
    const go = deskCGoing.get(el.dataset.dknList);
    if (go && Date.now() < go.until && Math.abs(el.scrollTop - go.top) > 1) el.scrollTo({ top: go.top, behavior: "smooth" });
    else deskCGoing.delete(el.dataset.dknList);
    if (!go && el.scrollTop !== tops[k]) el.scrollTop = tops[k];
  });
}
/** Where a list's "↓ N more" is sending it, by list, for as long as its slide takes (deskCAll, deskCFitLists). */
const deskCGoing = new Map(), DESK_C_GOING_MS = 1000;
/** "↓ N more" under each list that scrolls: the rows still below its edge. Kept by list, and drawn with it next time,
 *  so a redraw doesn't show it empty for a frame. */
const deskCMoreBy = new Map();
function deskCMore() {
  for (const el of document.querySelectorAll("#app .dkn-items [data-dkn-list]")) {
    const more = el.nextElementSibling;
    if (more.hidden) continue;
    const edge = el.getBoundingClientRect().bottom;
    const n = [...el.querySelectorAll(":scope > .dk-it, :scope > .dkn-band > .dkn-bb > .dk-it, :scope > .dkn-band > .dkn-bb > .dk-prows")].filter((r) => r.getBoundingClientRect().bottom > edge + 1).length;
    more.textContent = `↓ ${n} more`;
    deskCMoreBy.set(el.dataset.dknList, more.textContent);
    more.classList.toggle("end", !n);
  }
}
window.addEventListener("resize", () => { if (view === "desk") deskCFitLists(); });
document.addEventListener("scroll", (e) => { if (e.target?.dataset?.dknList) deskCMore(); }, true);
/** A session's state in a word or two for its header ("Working", "Asks you", "Idle"). */
const deskHeadWord = (s) => { const w = s ? deskSessWithHelpers(s)[1] : "idle"; return w ? w[0].toUpperCase() + w.slice(1) : ""; };
/** An opened item's state in a few words, for its head between its number and its title ("Ready to check", "Pick
 *  one", "Asks you"…): the Now column's words, plain. */
function deskCHeadState(i) {
  if (deskPickOptions(i).length) return "Pick one";
  if (i.state === "to_check") return deskInstallWait(i) ? "Waiting for install" : deskUncommitted(i) ? "Not on main yet" : "Ready to check";
  if (i.state === "needs_you") return "Asks you";
  if (i.state === "done") return "Done";
  if (i.giving_out) return "Cue is giving it out";
  if (i.state === "queued" || i.state === "new") return "Up next";
  const w = deskCShort(i)?.[0] || "";
  return /</.test(w) ? "" : w;
}
/** The head of an opened item (#865, the headers' option B with #851's D3): its kind's icon and word, its number, where it
 *  stands and its title on one line at the Dispatcher's size, what you can do with it at that line's right (Looks right
 *  and Send back when it's ready to check; else its own buttons: Give to…, what it waits on and what clears it, Start,
 *  its ⋯), then a line of what it is. Under that, only when there is one: how a finished item went, where its work is
 *  kept, its mocks, Send back's box, what it waits for before it starts, a failed build's output. What to try (and the
 *  options to pick) sit at the chat's foot instead (deskCHowTo). With no session (`bare`) also Drop this item, or for a
 *  dropped item's kept copy Pick up again and Remove. The class stays dkn-ib: what's under it is the item's bar. */
function deskCItemBar(i, bare = false) {
  const id = esc(i.id), check = i.state === "to_check" && !deskInstallWait(i), backing = deskBackFor === i.id, armed = deskDropArm === i.id;
  const drop = i.state !== "done" && i.state !== "dropped" ? `<button class="btn small dk-drop${armed ? " armed" : ""}" data-desk-act="drop" data-id="${id}">${armed ? "Drop it" : "Drop this item"}</button>` : "";
  // Done (just now, from Looks right, or before): how it went on a line under the head, and only Reopen at its right,
  // so the head keeps its height as it turns done and the chat under it stays put (#791).
  const done = i.state === "done" && !i.picked && !backing;
  const mocksBtn = deskCanvas(i) && !backing && !done ? `<a class="btn small primary dk-dlink" href="#" data-href="${esc(deskCanvas(i))}">Open the mocks ↗</a>` : "";
  // Reopen and Pick up again are at the foot, in the box's place (#955: desk/view.js deskClosedFoot).
  const acts = backing || done ? "" : i.kept && bare ? `<button class="btn small dk-drop${armed ? " armed" : ""}" data-desk-act="remove_kept" data-id="${id}">${armed ? "Remove it and its work" : "Remove"}</button>`
    : !check ? mocksBtn + deskItemActs(i, bare) + (bare && i.state !== "held" ? drop : "") : deskLooksSoon.has(i.id) ? deskLooksSoonHtml(i.id)
    : mocksBtn && deskPickOptions(i).length ? `${mocksBtn}<button class="btn small" data-desk-act="send_back" data-id="${id}">Send back</button>`
    // Ready to check: Looks right and Send back are in the Try bar at the chat's foot (#883), so the title has the width.
    : "";
  const see = done ? `<div class="dkn-ibsee">${deskCommitLine(i)}</div>` : "";
  const back = backing ? `<div class="dkn-ibback">${deskBackHtml(i.id)}</div>` : "";
  // Queued for its session, which is still on something else: what it waits for and Start now, over that chat.
  const log = deskFinLog(i), ns = bare ? "" : deskNotStarted(i);
  const kept = i.kept ? `<div class="dkn-ibkept">Its work is kept in ${esc(i.kept.path)} on ${esc(i.kept.branch)}. Reopen puts it back on the Desk with this copy, for ${esc(deskLeadName(deskOf(i.project)) || "the lead")} to give out.</div>` : "";
  const kind = ["bug", "feature", "task"].includes(i.kind) ? `${i.kind[0].toUpperCase()}${i.kind.slice(1)} ` : "";
  // Who has it, on the header's quiet line; its session's Stop with the item's own buttons while it works.
  const sid = deskHolderSid(i), hs = sid && sessionOf(sid), d = deskOf(i.project);
  const meta = hs ? `with ${deskChatLink(sid, deskHolderName(sid), d)} · ${esc(deskHeadWord(hs).toLowerCase())}` : i.holder?.name ? `with <b>${esc(i.holder.name)}</b>` : bare ? deskB2Status(i)[0] : "";
  const stop = hs?.state === "working" && !bare ? `<button class="btn small deny" data-act="interrupt" data-sid="${esc(sid)}">Stop</button>` : "";
  // Its way to land after that, on a Desk with more than one (#954).
  const head = deskHead({ kind: i.kind || "task", mark: `${kind}#${id}`, name: esc(i.title), state: check && !backing && !deskLooksSoon.has(i.id) && !deskPickOptions(i).length ? "" : deskCHeadState(i), turn: !!i.giving_out || deskLandMoves(i), meta: chatMetaLine(hs ? sid : "", [deskFromLoop(i), meta, deskCRepoTag(i), deskWayTag(i)].filter(Boolean).join(" · ")), side: done ? "" : deskCWorksIn(i), acts: acts + stop });
  // What's under the header, only when there is some: how a finished item went, where its work is kept, Send back's
  // box, what it waits for before it starts, a failed build's output. Its words and you'll-see aren't here: what to try
  // is the bar at the chat's foot (deskCHowTo), what it was added with in its Activity.
  const more = `${see}${kept}${back}${ns}${log ? `<div class="dkn-iblog">${log}</div>` : ""}`;
  return head + (more ? `<div class="dkn-ib${check ? " check" : ""}">${more}</div>` : "");
}
/** Items whose How to check you folded (true) or opened (false) at the chat's foot; unset, it's open, folded at the
 *  smallest window. */
const deskCHowFold = (() => {
  // Kept across reloads and restarts (#883): a bar you folded, or that folded as you sent a message, stays folded.
  let kv = [];
  try { kv = Object.entries(JSON.parse(localStorage.getItem("cue.deskHowFold") || "{}")); } catch { /* none kept */ }
  const map = new Map(kv), put = map.set.bind(map);
  map.set = (id, v) => { put(id, v); try { localStorage.setItem("cue.deskHowFold", JSON.stringify(Object.fromEntries([...map].slice(-200)))); } catch { /* this window only */ } return map; };
  return map;
})();
/** Items you wrote to while they were to check (#883): their How to check stays (folded) though their session works
 *  on your words, till Looks right or Send back. */
const deskCHowKeep = (() => {
  // Kept across reloads and restarts (an install restarts Cue), so the bar never goes while the item is still to check.
  let ids = [];
  try { ids = JSON.parse(localStorage.getItem("cue.deskHowKeep") || "[]"); } catch { /* none kept */ }
  const set = new Set(ids), save = () => { try { localStorage.setItem("cue.deskHowKeep", JSON.stringify([...set])); } catch { /* this window only */ } };
  const add = set.add.bind(set), del = set.delete.bind(set);
  set.add = (id) => { const had = set.has(id); add(id); if (!had) save(); return set; };
  set.delete = (id) => { const had = del(id); if (had) save(); return had; };
  return set;
})();
const deskCHowFolded = (id) => deskCHowFold.get(id) ?? (typeof matchMedia !== "undefined" && matchMedia("(max-height: 680px)").matches);
/** What to try on an item ready to check, or its options to pick, in a bar at the foot of its chat over the box (#865,
 *  #851's D3): it stays there as the chat goes on until you answer. How to check: Where, Do (its steps) and Expect as
 *  its session gave them, else its one line to try; folds to a line (Fold / Open). Nothing to try: one line, why. Pick
 *  one: each option with what it is and Pick. "" when there's nothing to say. */
function deskCHowTo(i) {
  if (!i || deskBackFor === i.id || deskLooksSoon.has(i.id)) return "";
  // A stopped landing (#1142): its bar here, one line and one button that opens to its steps; every step passed, a quiet
  // "Landed ✓" line over whatever else the foot shows.
  const wo = deskWaitsOn(i);
  if (wo.includes("dk-landbar")) return wo;
  return deskLandedLine(i) + deskCHowBar(i);
}
/** deskCHowTo's bar: what to try, or the options to pick. */
function deskCHowBar(i) {
  const id = esc(i.id), opts = deskPickOptions(i), folded = deskCHowFolded(i.id);
  const fold = (open) => `<button class="dkn-hcf" data-desk-c-how="${id}" aria-expanded="${open}">${open ? "Fold ▾" : "Open ▴"}</button>`;
  // The whole bar's line (folded) or heading row (open) folds or opens it (#888); a button in it is its own click.
  const line = (cap, rest, btn = true) => `<div class="dkn-hc fold" data-desk-how="${id}"${btn ? ` data-desk-c-how="${id}"` : ""}><span class="dkn-hcw"><b>${cap}</b><span>${rest}</span></span>${btn ? fold(false) : ""}</div>`;
  if (opts.length) {
    if (folded) return line("Pick one", esc(opts.join(", ")));
    const words = deskOptionWords(i), named = (o) => (i.next || []).find((n) => String(n.option) === o)?.title || "";
    const row = (o) => `<li><b class="dk-optk">${esc(o)}</b><span class="dk-optw">${esc(words.get(o) || named(o) || `Option ${o}`)}</span><button class="btn small" data-desk-act="pick" data-id="${id}" data-on="${esc(o)}" aria-label="Pick ${esc(o)}">Pick</button></li>`;
    return `<div class="dkn-hc" data-desk-how="${id}"><div class="dkn-hct" data-desk-c-how="${id}"><span class="dkn-hcc">Pick one · ${opts.length} options</span>${fold(true)}</div><ul class="dk-opts dkn-hco">${opts.map(row).join("")}</ul></div>`;
  }
  if (["done", "dropped"].includes(i.state)) deskCHowKeep.delete(i.id);
  const kept = deskCHowKeep.has(i.id) && ["working", "finishing", "needs_you"].includes(i.state);
  if ((i.state !== "to_check" && !kept) || deskInstallWait(i)) return "";
  // Ready to check (#883): the bar says so and carries Looks right and Send back, out of the header.
  const btns = `<span class="dkn-hcb"><button class="btn small dkn-hok" data-desk-act="looks_right" data-id="${id}">${deskUncommitted(i) ? "Commit to main" : "Looks right"}</button><button class="btn small dkn-hsb" data-desk-act="send_back" data-id="${id}">Send back</button></span>`;
  // Folded: one slim line, "How to check ▸" opening it, what to try, then Looks right and Send back.
  const chk = (cap, rest, btn = true) => `<div class="dkn-hc fold" data-desk-how="${id}"${btn ? ` data-desk-c-how="${id}"` : ""}>${btn ? `<button class="dkn-hcw dkn-hco2" data-desk-c-how="${id}" aria-expanded="false"><b>${cap} ▸</b><span>${rest}</span></button>` : `<span class="dkn-hcw"><b>${cap}</b><span>${rest}</span></span>`}${btns}</div>`;
  const cl = deskToCheckLine(i);
  if (cl.kind === "nothing" || cl.kind === "unsaid") return chk(`Ready to check · ${esc(DESK_CHECK_LABEL[cl.kind].replace(/:$/, ""))}`, esc(cl.text), false);
  // Its Do as the steps it wrote ("1. … 2. …"), else as one.
  const dos = cl.steps ? cl.steps[1].split(/(?:^|\s)\d+[.)]\s+/).map((t) => t.trim()).filter(Boolean) : [];
  if (folded) return chk("How to check", cl.steps ? `Where, ${dos.length > 1 ? `${dos.length} steps` : "Do"}, Expect` : esc(cl.text));
  const row = (k, v) => `<div class="dkn-hcl"><span class="dkn-hck">${k}</span>${v}</div>`;
  const body = cl.steps ? row("Where", `<span>${esc(cl.steps[0])}</span>`) + row("Do", dos.length > 1 ? `<ol>${dos.map((t) => `<li>${esc(t)}</li>`).join("")}</ol>` : `<span>${esc(cl.steps[1])}</span>`) + row("Expect", `<span>${esc(cl.steps[2])}</span>`)
    : row("Try", `<span>${esc(cl.text)}</span>`);
  return `<div class="dkn-hc" data-desk-how="${id}"><div class="dkn-hct" data-desk-c-how="${id}"><span class="dkn-hcc">Ready to check · How to check</span>${btns}${fold(true)}</div>${body}</div>`;
}
/** An item opened: its session's chat (the same as clicking the session on the left), not a page of its own (#560's
 *  plan A, finished in #744: one item per session until it's done, so that chat is its story), its bar over the chat.
 *  null when no session has it (deskCItemBare instead). */
function deskCItemChat(i, d, foot) {
  const sid = deskHolderSid(i);
  // A dropped item's kept copy is off the Desk: its own view, with Pick up again and Remove.
  if (!sid || !sessionOf(sid)) return null;
  // A dropped item's kept copy (#608): the chat of the session that held it, which you can still write to; its bar
  // says where the work is kept, with Pick up again and Remove.
  return deskCSessChat(sid, null, d, foot, deskCItemBar(i, !!i.kept), i);
}
/** An item no session has (Up next, parked, a dropped one's kept copy, or one whose session has ended): back, its
 *  kind, number and title, where it stands, its bar, then what it was added with (its words, pictures, what you'll
 *  see) and, given out but not started, what it waits for; the box at the foot. */
function deskCItemBare(i, d, foot) {
  const pics = thumbs(i.images), pts = deskDoneWhenPoints(i.see);
  const words = `<div class="dk-md">${deskMd(i.words || i.title)}</div>${pics ? `<div class="dk-tpics">${pics}</div>` : ""}`;
  const see = pts.length ? deskSec("You'll see", `<ul class="dkn-isee">${pts.map((p) => `<li>${linkify(esc(p))}</li>`).join("")}</ul>`) : "";
  // What you sent about it from this box, on its way to the lead (or that couldn't go): as a chat's outbox rows.
  const ls = deskLead(d) && !deskLeadEnded(d) ? deskLeadSession(d) : null;
  const sent = ls ? deskCItemPending(i, ls).map((o) => outboxRow(o, ls, o.key)).join("") : "";
  // Its head is the item's own (deskCItemBar): kind, number, where it stands and title on one line, its buttons beside.
  return `<div class="dkn-sp" data-desk-page="item"><div class="dkn-sback">${deskBack("")}</div>${deskCItemBar(i, true)}<div class="dkn-spm"><div class="dk-pane dkn-ibare" data-scroll-key="item:${esc(i.id)}">${i.state === "needs_you" ? deskChain(i) : ""}${deskNotStarted(i)}${deskSec("Couldn't start", !i.holder && i.start_failed ? `<p>Cue couldn't start a new session for it: ${esc(i.start_failed)}</p>` : "")}${deskSec("Couldn't give it out", i.route_failed && !i.holder ? `<p>${esc(i.route_failed)}</p>` : "")}${deskSec("Added with", words)}${see}${deskCItemNotes(i, d)}${deskCItemActs(i, d)}${sent ? `<div class="dkn-isent">${sent}</div>` : ""}</div>${foot}</div></div>`;
}
/** An item no session has: the notes on it from another Desk (#1123), as bands, oldest first; "" for none. */
function deskCItemNotes(i, d) {
  const notes = deskItemNotes(d, i);
  return notes.length ? deskSec("From another Desk", `<div class="dkn-inotes">${notes.map((n) => n.html).join("")}</div>`) : "";
}
/** An item no session has: its Activity (#789), what the Desk did with it so far, newest first; "" for none. */
function deskCItemActs(i, d) {
  const rows = deskItemActivity(d, i);
  return rows.length ? deskSec("Activity", `<div class="dk-moves dkn-iact">${rows.map((r) => deskActRowHtml(r, d)).join("")}</div>`) : "";
}
/** Each session's open tab on the new layout ("chat" | "activity" | "agents" | "scripts" | "files"), by session: Chat unless you picked another.
 *  The one row's store (chat/tabs.js chatTabOf), which the crew page reads by its own key too. */
const deskCSessTabs = chatTabOf;
/** A session's chat on the new layout (a session clicked on the left, or the item it's on): back, then the Board's own
 *  top bar for it (its name, state, chips, Commit, ⋯, btw, Stop: chat/head.js deskHead), the item it's on, the item's
 *  bar when there is one, then its tabs (Files: every chat's Files page, diff.js, with a section per item), and the box.
 *  No panel: Stop and the rest are in the bar, the files in their tab. */
/** A crew member's page in the new layout (desk/thread.js deskCrewPane), built from every chat's parts (#1027): back,
 *  the one header (its name with its state, Stop it and ⋯; on the quiet line its model and tokens, chatMetaLine, then
 *  whose crew and what it's on); the one tab row in the Desk's order, Chat (its steps), Activity (its lead's Desk lines),
 *  Decisions (its own DECIDED lines) and Files (what it changed); and the box to its lead. No panel. */
function deskCCrewPage({ lead, key, t, it, leadName, back, word, dot, acts, h, main, files, d, foot }) {
  const k = `crew:${lead}:${key}`;
  // The one tab row (chat/tabs.js), its pages the member's own: its steps, its lead's Desk lines, its calls, what it changed.
  const { row: tabs, page } = chatTabs(k, [{ id: "chat", page: () => main },
    { id: "activity", page: () => { const rows = dkActivityOf(lead); return `<div class="dk-pane dkn-sfiles" data-scroll-key="cact:${esc(k)}">${rows.length ? `<div class="dk-prows">${rows.map((r) => deskActPanelRow({ at: r.at, line: r }, d)).join("")}</div>` : `<div class="dk-quiet">Nothing yet.</div>`}</div>`; } },
    "decisions", "files"], { files, sid: k, d, calls: () => chatTabSessCalls({ sid: lead, d, item: null }).filter((x) => x.by === t.name) });
  const body = page();
  // The Desk's one header (deskHead, #865), its quiet line as every chat's (chatMetaLine, #1007): model and tokens first.
  const head = deskHead({ kind: "crew", mark: "Crew", name: esc(t.name), state: word, acts,
    meta: chatMetaLine(null, `in <b>${esc(leadName)}</b>'s crew${it ? ` · on ${deskItemLink(it)} · ${esc(it.title)}` : t.what ? ` · on ${esc(t.what)}` : ""}`, crewMetaParts(lead, h)) });
  return `<div class="dkn-sp dkn-crew" data-desk-page="crew"><div class="dkn-sback">${back}</div>${head}${tabs}<div class="dkn-spm">${body}${foot}</div></div>`;
}
/** The items session `sid` worked on, newest first: a section each in its Files tab (chat/tabs.js chatTabFilesFor). */
const deskCSessTasks = (d, sid) => (d.items || []).filter((i) => i.holder && i.holder.kind !== "crew" && i.holder.sid === sid).sort((a, b) => (b.updated ?? 0) - (a.updated ?? 0));
/** The files item `i` says it's on, by path (its commit's while that waits). */
const deskCFilesOn = (i) => (i.commit_wait?.files || i.files || []).map((f) => (Array.isArray(f) ? f[1] : f));
/** What you sent from an opened item's box that its session's chat doesn't show yet (deskPend), as the chat's own
 *  outbox rows under the item's head: Sending till it's there, a send-back said so, red with Send again if it couldn't
 *  go. */
function deskCItemPending(i, s, d = deskOf(i.project)) {
  const thread = s.thread || [], said = (p) => p.text.trim();
  // Gone by the hub's own record (#525): a step of yours with the same words that it says went.
  const steps = [...(d?.older || []), ...(d?.decisions || [])].filter((c) => c.item_id === i.id && c.by === "You" && !c.call);
  const after = (c, p) => Math.max(deskMs(c.at), c.delivery?.at_ms || 0) >= p.at - 1000;
  // A note to the lead is kept with no delivery: in, it has gone. One to a holder has gone once the hub says so.
  const went = (p) => p.failed == null && said(p) && steps.some((c) => String(c.text || "").trim() === said(p) && after(c, p) && (!c.delivery || !["", "sending"].includes(c.delivery.went || "")));
  const sent = (p) => went(p) || p.failed == null && ([s.held, s.queued].some((w) => said(p) && String(w?.text || "").includes(said(p)))
    || outbox.some((o) => o.sid === s.session_id && o.text === p.text)
    || thread.some((e) => e.role === "you" && e.at_ms >= p.at - 60000 && (said(p) ? String(e.text || "").includes(said(p)) : true)));
  const head = deskAboutBtn(i.id, i, i.title);
  // What the hub says didn't reach it (#437: Cue stopped, the session was gone): red with why and Send again, kept
  // across restarts as the hub keeps it; a copy of it waiting here is shown by it.
  const lost = steps.filter((c) => (c.delivery?.went || "").startsWith("failed"));
  const lostOf = (p) => lost.some((c) => String(c.text || "").trim() === said(p) && after(c, p));
  const failedRows = lost.map((c) => ({ text: c.text, at: deskMs(c.at), key: `lost:${c.id}`, head, m: { st: "failed", why: esc(c.delivery.went.replace(/^failed:?\s*/, "") || "it didn't go"), to: i.holder?.name, item: i.id,
    acts: sendAgainBtn(`data-desk-act="msg_retry" data-id="${esc(i.id)}" data-step="${esc(c.id)}"`) } }));
  return failedRows.concat((deskPending.get(i.id) || []).filter((p) => !sent(p) && !(p.failed == null && lostOf(p))).map((p) => {
    const failed = p.failed != null;
    const acts = failed ? sendAgainBtn(`data-desk-act="msg_retry" data-id="${esc(i.id)}" data-at="${esc(String(p.at))}"`) : "";
    const picsHtml = !p.images?.length && p.pics ? `<div class="dk-tpn">${p.pics === 1 ? "1 picture" : `${p.pics} pictures`}</div>` : "";
    const m = { ...(failed ? { st: "failed", why: esc(p.failed), retry: p.at } : i.state === "queued" && i.tree_wait ? { st: "sending", note: "Waiting: sent back, it starts when a working folder is free" } : { st: "sending" }), to: p.why === "lead" ? deskLeadName(d) : i.holder?.name, item: i.id, acts, extra: p.why === "back" ? ' · <span class="ml-back">sent back</span>' : "" };
    return { text: p.text, images: p.images, picsHtml, at: p.at, key: `p:${p.at}`, head, m };
  }));
}
function deskCSessChat(sid, from, d, foot, itemHead = "", item = null) {
  const s = sessionOf(sid);
  if (!s) return null;
  // Its header is the one header (chat/head.js deskHead, #865): its kind and name, its state, the session's own buttons
  // as the Board has them; what it's on (else its folder) on the quiet line. On an item's page the item's header stands
  // in for it.
  const on = !item && deskSessItems(d, sid)[0], k = deskSessKind(sid, d);
  const head = item ? "" : deskHead({ kind: k, mark: DESK_MARKS[k], name: esc(deskHolderName(sid)), state: deskHeadWord(s), sid, s,
    meta: chatMetaLine(sid, on ? `on ${deskItemLink(on)} · ${esc(on.title)}` : ""), side: s?.cwd ? cwdTag(s.cwd) : "" });
  // No strip under it (#865): the header is all, as the lead's chat; where it stands is the header's state word.
  const track = "";
  // Chat · Activity · Decisions · Agents · Scripts · Files, the one tab row (chat/tabs.js) in the Board's order:
  // Activity is the item's moves, or the session's (#789); Decisions its judgment calls (the item's, on an item's page); Agents and Scripts its background work, as the Board's tabs list it
  // (background.js bgPage); Files counts this turn's files and each of its items' (its tab lists them all). Chat is its
  // chat, built below.
  const chat = () => {
    const lead = (state.desk?.projects || []).some((x) => deskLead(x)?.sid === sid);
    const pending = item ? deskCItemPending(item, s) : [];
    // Not started on the item yet (its card is in the bar, #626): its holder's own line only when it really asks you.
    const notYet = item && deskNotStarted(item), asks = ["waiting", "deciding"].includes(s.state) && waitingFor(null, s) !== "your reply";
    // Notes on the item from another Desk (#1123): bands in its chat, at the time each came.
    // The lead's questions about it that you answered (#1124): each stays in its chat, with your answer.
    const notes = item ? deskItemNotes(d, item).concat(deskItemAsked(d, item)) : [];
    const drawn = deskChatRows(s, { ...(lead ? { you: deskLeadNote } : { chat: item ? "item" : "session" }), ...(pending.length ? { pending } : {}), ...(notes.length ? { extra: notes } : {}) });
    const rows = (s.thread || []).length ? drawn : notes.map((n) => n.html).join("") + drawn, where = !notYet || asks ? statusLine(null, s) : "";
    const empty = !rows && !where ? `<div class="dk-empty" data-key="empty">Nothing said yet.</div>` : "";
    // By the way's panel over the chat, as on the Board (its button is in the head above, #832); the status line under
    // it as on the Board too: a hand-off on its way, not just where it is. Its agents are on the box (below).
    return `${btwPanel(sid)}<div class="dk-chat" data-desk-chat="${esc(sid)}">${empty}${rows}${where ? keyed(where, "where") : ""}</div>`;
  };
  const { id: tab, row: tabs, page } = chatTabs(sid, [{ id: "chat", page: chat }, "activity", "decisions", chatTabDeskPane("agents"), chatTabDeskPane("scripts"), "files"], { sid, s, d, item, calls: chatTabSessCalls });
  const main = page();
  // Its agents on the box, as on the Board (chat/pane.js paneFoot, agents.js boardAgents, step 5 of
  // docs/chat-surfaces-inventory.md): out of the chat's scroll, so they stay put however far up you read. Not while its
  // Agents or Scripts tab is open: that lists them.
  const strip = ["agents", "scripts"].includes(tab) ? "" : boardAgents(sid);
  // An item's page (its holder's chat under its bar) goes back to the list as an item without a holder does; a session
  // opened from the left has no back (deskChatBack).
  // An item's page: the item's head first, then its session's (#865); what to try at the chat's foot, over the box.
  return item
    ? `<div class="dkn-sp" data-desk-page="session"><div class="dkn-sback">${deskBack("")}</div>${itemHead}${track}${tabs}<div class="dkn-spm">${main}${tab === "chat" ? deskCHowTo(item) : ""}${strip}${foot}</div></div>`
    // Opened from an item (#865): no ‹ back to it, the item list beside it is the way back.
    : `<div class="dkn-sp" data-desk-page="session"><div class="dkn-sback">${from?.kind === "item" ? "" : deskChatBack(from, d)}</div>${head}${track}${tabs}<div class="dkn-spm">${main}${strip}${foot}</div></div>`;
}
/** Items you just sent back, by id: what was open on the Desk then (commit.js deskLooksPlace). Their rows stay where
 *  they were in Waiting on you till you open something else (#791), rather than jump up to Working under you. */
const deskCStay = new Map();
/** Whether item `i` is in Waiting on you only because you just sent it back. */
const deskCStays = (i) => deskCStay.has(i.id) && i.state !== "to_check" && i.state !== "needs_you";
/** Waiting on you's order as it was last drawn. */
let deskCWaitOrder = [];
/** Rows you just said Looks right to stay where they were while "Done · Undo" shows and they fold shut, and rows you
 *  sent back till you open something else (#791): that moment moves them from asking to ready to check (list.js
 *  deskGroups), or out to Working, which would otherwise send them to the list's end or out of it under you. */
function deskCKeepPlace(list) {
  const stay = (i) => deskLooksSoon.has(i.id) || deskCStay.has(i.id);
  const out = list.filter((i) => !stay(i));
  list.filter(stay).map((i) => [deskCWaitOrder.indexOf(i.id), i]).sort((a, b) => a[0] - b[0])
    .forEach(([at, i]) => out.splice(at < 0 ? out.length : Math.min(at, out.length), 0, i));
  deskCWaitOrder = out.map((i) => i.id);
  return out;
}
/** The heading of Desk `d`'s group of items on main waiting for its update after landing (#824), from its own step
 *  names: Cue's "Waiting to install"; a single step X, "Waiting for X"; "" when it has no such steps (no group). */
function deskCInstallHead(d) {
  const n = d?.lands?.set?.after_names || {}, name = n.installing || Object.values(n).at(-1);
  if (!name) return "";
  return /^install$/i.test(name) ? "WAITING TO INSTALL" : `WAITING FOR ${esc(name.toUpperCase())}`;
}
/** The step of an install under way as Desk `d`'s waiting group says it (#949), by the Desk's own names: its default
 *  ones in the words of Cue's own install line ("Building Cue", "Installing", "Restarting"), a name it gave its own. */
function deskCInstallStep(d, step) {
  const name = d?.lands?.set?.after_names?.[step], plain = { building: "Build", installing: "Install", starting: "Restart" }[step];
  if (name && name !== plain) return name;
  return step === "building" ? "Building Cue" : CUE_INSTALL_STEPS[step] || name || "Installing";
}
/** What Desk `d`'s waiting group shows while an install runs, in place of Install now (#949): the step under way and
 *  how long it's been going ("● Building Cue · 5m"), whoever started it (Cue, Install now, the lead, ./install.sh).
 *  Right after Install now, before the install says its first step, already "Building Cue" (#966): the line changes
 *  once and then only its step word. Its time counts from when the install began (the installer's `began`), else from
 *  when this window first saw it going, never from each step's start. "" when nothing is installing. */
const deskCInstallSince = new Map();   // project → when this window first saw its install going (ms)
function deskCInstallRun(d, inst) {
  const x = cueInstallNow();
  // An install for another Desk isn't this one's; one Cue didn't start (./install.sh) is every Cue Desk's.
  const run = x && (!x.project || x.project === d.project) ? x : null;
  const f = inst.map((i) => i.finish).find((f) => ["building", "installing", "starting"].includes(f?.step));
  const asked = deskCInstalling === d.project || inst.some((i) => i.finish?.now && !i.finish.wait);
  // Once the Desk says it's going, the Desk's word is the line's: Install now's own stands in only till then.
  if (deskCInstalling === d.project && (run || f || inst.some((i) => i.finish?.now))) deskCInstalling = "";
  if (!run && !f && !asked) { deskCInstallSince.delete(d.project); return ""; }
  if (!deskCInstallSince.has(d.project)) deskCInstallSince.set(d.project, now());
  const from = run?.began || deskCInstallSince.get(d.project);
  const step = run?.step || f?.step || "building";
  return `<div class="dkn-gbar dkn-grun" role="status"><span><span class="dot-live"></span>${esc(deskCInstallStep(d, step))} · <span data-ago="${from}">${ago(from)}</span></span></div>`;
}
/** Install now at the top of Desk `d`'s group waiting for its update after landing (#911): runs that Desk's own steps
 *  after landing at once (desk_install_now, the lead's INSTALL: main), named by them ("Install now", "Deploy now").
 *  While an install runs, or was just asked for, its step instead (deskCInstallRun); "" when the Desk has no such
 *  steps (no group). */
let deskCInstalling = "";
function deskCInstallBar(d, inst) {
  const n = d?.lands?.set?.after_names || {}, names = Object.values(n);
  const name = n.installing || names.at(-1);
  if (!name || !inst.length) return "";
  const running = deskCInstallRun(d, inst);
  if (running) return running;
  const steps = names.map(esc).join(" · ");
  return `<div class="dkn-gbar"><span>${steps} · runs now instead of waiting</span><button class="btn small" data-desk-install-now="${esc(d.project)}">${esc(name)} now</button></div>`;
}
async function deskCInstallGo(project) {
  deskCInstalling = project;
  renderMain();
  // Kept on a yes till the Desk shows the install going (deskCInstallRun lets it go then): let go at the reply, a draw
  // between the reply and the Desk's next word showed Install now again for a moment (#966).
  try { await invoke("desk_install_now", { project }); }
  catch (err) { deskCInstalling = ""; toast(`Didn't start: ${err}`, 6000); }
  renderMain();
}
/** Items: one line at its head (Items, Add an item…, Away, Pause; no tabs: every group is on screen); the white card
 *  with the step names over Waiting on you and Working; then Up next and Done today side by side on the green. */
function deskCList(project, taskApprovals) {
  const g = deskGroups(project, taskApprovals), d = g.d;
  const s = deskCSorted(g, d, taskApprovals);
  // Working next: it's what's live, and it stays short (the Desk runs only so many at once); Waiting on you under it.
  const w = deskCWaitBands(d, s);
  const body = w.blocked + deskCBand("working", "WORKING", s.working) + deskCBand("paused", "PAUSED", s.pausedRows) + w.you + deskCOtherBands(project, d, s);
  const head = `<div class="dkn-th" aria-hidden="true"><span>Item and now</span><span>Progress</span><span></span><span></span></div>`;
  const low = deskCLowCols(project, d, g, s.heldIds);
  requestAnimationFrame(deskCFitLists);
  return `<div class="dk-items dkn-items"><div class="dk-card dkn-card dkn-strip"><div class="dk2b-ih dkn-ih"><b>Items</b>${d.closed ? `<span class="dk-pz-tag dk-closed-tag">Closed</span>` : `${deskQuickAdd()}${deskAwaySwitch(d)}${deskPausedTag(d)}${deskPauseButton(d)}`}</div>${d.closed ? "" : deskPausedLine(d)}${body ? head : ""}<div class="dk-scroll dkn-body" data-scroll-key="desk-items:${esc(project)}" data-dkn-list="items"${deskCFitStyle("items")}>${body || `<div class="dk-empty">Nothing waits on you and nothing is working.</div>`}</div><button class="dkn-more" data-desk-c-all="items"${deskCFitBy.get("items") ? "" : " hidden"}>${deskCMoreBy.get("items") || ""}</button></div>${low}</div>`;
}

// The Desk's items sorted into the list's bands: what waits on you (asks and checks, with the rows kept in place),
// what's on main waiting for the update, Working, and Paused.
function deskCSorted(g, d, taskApprovals) {
  const aw = deskAwayWaiting(d, taskApprovals);
  // Looks right sent and done: its shut row goes (commit.js deskLooksLetGo). Sent back: kept till you open something else.
  deskLooksLetGo(d?.items || []);
  for (const [id, at] of deskCStay) if (at !== deskLooksPlace()) deskCStay.delete(id);
  const inWait = new Set([...g.asks, ...g.check].map((i) => i.id));
  const held = (d?.items || []).filter((i) => !inWait.has(i.id) && deskCStays(i)), heldIds = new Set(held.map((i) => i.id));
  const waits = deskCKeepPlace([...g.asks, ...g.check, ...held]);
  // On main and waiting for the Desk's update after landing (#824): a group of its own under Waiting on you, named by
  // that Desk's own steps; a Desk with none keeps them with Working.
  const instHead = deskCInstallHead(d), inst = instHead ? g.install.filter((i) => !heldIds.has(i.id) && !deskPauseHeld(i)) : [];
  // Paused (#969): what the Desk's Pause stopped, the lead's paused items and landings held for Resume, apart from
  // Working so nothing paused reads as at work.
  const working = [...g.landing, ...(instHead ? [] : g.install), ...g.working, ...g.resume].filter((i) => !heldIds.has(i.id) && !deskPauseHeld(i));
  const pausedRows = [...g.paused, ...[...g.landing, ...g.install, ...g.working].filter(deskPauseHeld)].filter((i) => !heldIds.has(i.id));
  return { aw, heldIds, waits, instHead, inst, working, pausedRows };
}

// Each group folds to its heading with a click on it, as Up next and Done today do (remembered with them).
// Option A ("Items: working, waiting, asking", picked 23 Nov): each kind in its own band, the heading with a dot,
// its count and a plain line saying what it means for you; asking you on the soft red, Working on white, the rest on
// the card's grey.
const DESK_C_GRP_SAY = { blocked: "nothing moves till you answer", working: "at work · nothing for you", paused: "stopped at a safe point · Resume picks them up", you: "done · ready for you to check", kept: "copies of dropped work", install: "on main · nothing for you", away: "what the lead decided while you were away" };

// One band of the list: its heading (folds it) and its rows, `extra` after them and `first` before; `n` its count.
function deskCBand(key, label, list, extra = "", n = list.length, first = "") {
  if (!list.length && !extra && !first) return "";
  const open = !deskCFolds.has(key);
  const rows = first + list.map(deskCRow).join("") + extra;
  // Working holds at most DESK_C_WORK_ROWS rows and scrolls within, with its own "↓ N more", so Waiting on you stays in sight.
  const body = key === "working" && list.length > DESK_C_WORK_ROWS ? `<div class="dkn-wl" data-dkn-list="working" data-dkn-cap${deskCWorkCap ? ` style="max-height:${deskCWorkCap}px"` : ""}>${rows}</div><button class="dkn-more dkn-wmore" data-desk-c-all="working"></button>` : rows;
  const say = DESK_C_GRP_SAY[key] ? `<em class="dkn-gsay">${DESK_C_GRP_SAY[key]}</em>` : "";
  // Waiting on you and Working end with the line into All items, filtered to them (desk/all.js).
  const all = key === "you" || key === "working" ? allItemsLine(deskSelection(), key, n) : "";
  return `<section class="dkn-band dkn-b-${key}" data-dkn-band="${key}"><button class="dkn-gh" data-desk2b-group="${key}" data-desk-c-fold="${key}" aria-expanded="${open}"><i class="dkn-gdot" aria-hidden="true"></i>${label} <span>${n}</span>${say}</button>${open ? `<div class="dkn-bb">${body}${all}</div>` : ""}</section>`;
}

// Blocked on you, which goes first of all, and Waiting on you, which shows after Working and Paused.
function deskCWaitBands(d, s) {
  const { aw, waits, heldIds } = s;
  // The lead's own ask waits on you too, as the header and the strip count it (deskB2WaitN): one count.
  const ask = d && !deskLeadEnded(d) ? deskLeadAsk(d) : null;
  const leadSays = ask ? esc(deskOneLine(summary(ask) || "Asks you something")) : "";
  const leadAsk = !ask ? "" : `<div class="dk-it dkn-row ask" role="button" tabindex="0" data-desk-c-lead><div class="dkn-t"><span class="dkn-tt">${esc(deskLeadName(d))}</span><div class="dkn-fl"><span class="dkn-full ask">${leadSays}</span></div><span class="dkn-sub">The Desk lead</span></div><div class="dkn-pl"></div><div class="dkn-okc"></div></div>`;
  // What's blocked on you goes first, over Working: nothing moves till you answer. Steps held for your OK, oldest first
  // (#749), with the lead's own one-way ask among them; then the lead asking you, then asks while you were away.
  const hf = deskHeldFirst(aw, waits, deskCRow, ask?.one_way && leadAsk ? [[ask.created_ms || 0, leadAsk]] : []);
  const blockedN = (aw.n || 0) + (ask ? 1 : 0) + (waits.length - hf.rest.length);
  const blocked = deskCBand("blocked", "BLOCKED ON YOU", [], (ask?.one_way ? "" : leadAsk) + (aw.more || ""), blockedN, hf.html);
  const you = deskCBand("you", "WAITING ON YOU", hf.rest, "", hf.rest.filter((i) => !heldIds.has(i.id)).length);
  return { blocked, you };
}

// The bands after Waiting on you: on main waiting for the update, Kept copies, and the add-on's holders with their rows.
function deskCOtherBands(project, d, s) {
  const install = s.instHead ? deskCBand("install", s.instHead, s.inst, "", s.inst.length, deskCInstallBar(d, s.inst)) : "";
  // Kept copies are a band too: its heading sticks and stacks with the rest. The calls made while you're away show in
  // the lead's chat once Away goes off, and in its Away tab (#863), not here.
  const kept = (d?.kept || []).length ? deskCBand("kept", "KEPT COPIES", [], d.kept.map(deskKeptRow).join(""), d.kept.length) : "";
  let extra = [];
  try { extra = addOn.deskHolders?.(project) || []; } catch (e) { console.error(e); }
  const tail = extra.map((h) => deskHolderHead({ ...h, addon: true, key: h.key || h.name }, deskOpen?.kind === "addon" && deskOpen.key === (h.key || h.name)) + (h.items || []).map(deskCRow).join("")).join("");
  return install + kept + tail;
}

// ---------- clicks ----------

deskClicks({
  // "from loop: <name>" on an item filed from a loop's findings (#994): that run, in Loops.
  deskLoop: (el) => lpGoto(el.dataset.deskLoop),
  // An item's way to land (#954): its tag opens the ways, a way in the menu picks it.
  deskWay: (el) => { deskGiveFor = deskGiveFor?.id === el.dataset.deskWay && deskGiveFor.at === "way" ? null : { id: el.dataset.deskWay, at: "way" }; renderMain(); },
  deskWayTo: (el) => deskWayPick(el.dataset.id, el.dataset.deskWayTo),
  // The lead (its block in the sessions column, its ask in Items, the header's count): its chat, whatever was open,
  // All sessions too.
  deskCLead: () => { deskPick = null; deskTab = "lead"; readerView = null; deskShow(null); },
  deskCGear: (el) => deskSettingsOpen(el.dataset.deskCGear),
  deskCStab: (el) => { deskCSessTabs.set(el.dataset.sid, el.dataset.deskCStab); helperView = null; renderMain(); },
  // How to check at an item's chat's foot (#865): Fold to its line, Open to its steps; kept by item.
  deskCHow: (el) => { const id = el.dataset.deskCHow; deskCHowFold.set(id, !deskCHowFolded(id)); renderMain(); },
  deskCAll: (el) => {
    const list = el.previousElementSibling;
    if (!list) return;
    const top = Math.min(list.scrollTop + list.clientHeight, list.scrollHeight - list.clientHeight);
    deskCGoing.set(list.dataset.dknList, { top, until: Date.now() + DESK_C_GOING_MS });
    list.scrollTo({ top, behavior: "smooth" });
  },
  deskInstallNow: (el) => deskCInstallGo(el.dataset.deskInstallNow),
  deskCFold: (el) => {
    const k = el.dataset.deskCFold;
    if (k === "next" || k === "parked") return deskCLowFold(k);
    if (!deskCFolds.delete(k)) deskCFolds.add(k);
    else deskCOpened.set(k, Date.now());
    try { localStorage.setItem("cue.deskCFolds", JSON.stringify([...deskCFolds])); } catch { /* kept for this window only */ }
    renderMain();
  },
});
