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
  const known = typeof machinesList !== "undefined" ? (machinesList || []).find((x) => x.name === m || machName(x.name) === machName(m)) : null;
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
  // The number said once, on this line (#1724): its item's, else the item the Desk started it for (#1722).
  const no = it ? it.id : itemNoOf(sid), pre = no ? `#${no} · ` : "";
  if (dot === "ask" || it?.state === "needs_you") return ["ask", `${pre}<span class="dkn-ask">asks you</span>`];
  // Its turn over while its own work runs on, or a script failed since (#867): what, in quiet words after its item
  // (#1028: no pill, no "your turn", so it fits the row whole).
  // Busy only through them (#1638): what runs, after its item, not its item's step.
  const bg = dot === "idle" || deskSessRunsOn(s) ? deskCBgWords(s) : "";
  if (bg && dot === "") return ["work", esc(pre + bg)];
  if (bg) return ["idle", esc(pre + bg)];
  // Just sent an item and back in a turn with nothing done yet (#948): it's waking up, re-reading where it was.
  if (dot === "" && it?.state === "working" && s.state === "working" && deskProgAt(it) <= 0 && !s.doing && !s.running && !s.compacting_ms) return ["work", `waking up for #${esc(it.id)}${DESK_TURN}`];
  if (dot === "" && it) {
    const st = deskProgStamps(it), at = deskCAt(it), t = at >= 0 ? st[at] : 0;
    return ["work", `${esc(pre)}${esc(DESK_PROG_STEPS[Math.max(0, at)])}${t ? ` · <span data-ago="${t}">${ago(t)}</span>` : ""}`];
  }
  if (dot === "") return ["work", esc(pre + (s.running ? `Running: ${s.running}` : s.doing || "working"))];
  // Idle on an item its turn ended on (#1147): the item's state as its head, its row and its chat's foot say it
  // (desk/item_state.js), not "idle".
  const itNow = it && deskItemNow(it);
  if (itNow) return ["idle", `${esc(pre)}${itNow.sess}`];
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
/** A crew member of `sid` as a line under it, while it works or asks you (deskCMateShown). */
function deskCMate(project, sid, t, o) {
  const key = t.agent_id || t.call;
  const ask = mateNeeds(sid, t), busy = deskMateBusy(t);
  const on = o?.kind === "crew" && o.lead === sid && o.agent === key;
  const word = ask ? `<span class="dkn-ask">asks you</span>` : esc(busy ? "working" : t.state || "");
  const line = t.step || t.what || "";
  return `<button class="dkn-cr${on ? " on" : ""}" data-desk-crew="${esc(key)}" data-lead="${esc(sid)}" aria-label="${esc(t.name)}"><span class="dkn-n"><i class="dkn-d ${ask ? "ask" : busy ? "work" : "idle"}" aria-hidden="true"></i>${DESK_C_CREW}<span class="dkn-nm">${esc(t.name)}</span><span class="dkn-st">${word}</span></span>${line ? `<span class="dkn-s">${esc(line)}</span>` : ""}</button>`;
}
/** The machines the sessions column shows (#1606): This Mac, the Desk's machines as Desk settings has them now (only
 *  ones Cue still has), and any other machine one of `sessions` (the lead and the ones shown) is on. Read from what's
 *  picked, not from every session the Desk ever ran, so adding or removing a machine shows at once, and an old or
 *  closed session somewhere doesn't keep a machine counted. */
function deskCMachines(d, sessions) {
  const picked = d?.machines?.picked || [];
  return [...new Set(["", ...picked, ...sessions.map((s) => s.machine || "")])];
}
/** The Desk's sessions at the left, on the green: its name and how many work on how many machines; the lead pinned on top, a thin line under
 *  it; then Working and Idle, each machine named once over its rows when the Desk uses more than one ("ayla-mac · 3 of
 *  4 busy" under Idle), each row its name whole over #item · how it stands (#1724); each with its crew in play. A click
 *  opens that session's chat in the middle; the lead's brings its chat back. All N sessions › at the foot opens the
 *  full list (add, remove, close the old ones). In a narrow window the column is a strip of dots (styles/desk-c.css). */
function deskCSessions(project) {
  const d = deskOf(project), o = deskOpen, leadSid = deskLead(d)?.sid;
  if (!d) return "";
  const all = (state.sessions || []).filter((s) => deskOwns(d, s));
  const leadS = all.find((s) => s.session_id === leadSid);
  const mine = all.filter((s) => s !== leadS && deskHasSession(d, s.session_id));
  // At work, asking you, holding an open item, or still warm: shown. Cold ones holding nothing (#1604) fold under Cold
  // at the foot with their size: still open, the Desk's to wake, back up with the rest on the update after it does.
  const busy = (s) => deskSessWithHelpers(s)[0] !== "idle";
  // Pinned (#1640): on top, in the order you pinned them, never folded under Cold; out of Working and Idle, which
  // their state puts them back into once unpinned.
  const pinned = mine.filter((s) => s.pinned_ms).sort((a, b) => a.pinned_ms - b.pinned_ms);
  const cold = mine.filter((s) => !s.pinned_ms && sessCold(s)).sort((a, b) => (b.since_ms || 0) - (a.since_ms || 0));
  const shown = mine.filter((s) => !s.pinned_ms && !cold.includes(s));
  // The head's count is Items' Working's, from the same list (#1444): they can't disagree.
  const working = deskAtWorkItems(d).length;
  const machines = deskCMachines(d, [leadS, ...pinned, ...shown].filter(Boolean));
  const lit = (sid) => ((o?.kind === "chat" || o?.kind === "holder") && o.sid === sid) || (o?.kind === "item" && deskHolderSid(deskItem(project, o.id)) === sid);
  // The lead (#878): its name, Lead at the right end, how it stands on a small line under; lit while its chat is what's in the middle.
  let lead = "";
  if (leadSid) {
    // Its live state, on its own line under the name (#884: no hold; with the state below, nothing jumps).
    // Working while its crew is (#1864: it hands quick checks to crew members, listed under it as any session's are).
    const s = sessionOf(leadSid), [dot, word] = s ? deskSessWithHelpers(s) : ["idle", "ended"], giving = deskGivingOut(d);
    const on = !o && deskPick !== project;
    lead = `<button class="dkn-lead${on ? " on" : ""}" data-desk-c-lead aria-label="${esc(deskLeadName(d))}, the Desk lead"><span class="dkn-n">${deskKindIcon("desk")}<span class="dkn-nm">${esc(deskLeadName(d))}</span><span class="dkn-lp">Lead</span>${on ? '<span class="dkn-lo" aria-hidden="true">›</span>' : ""}</span><span class="dkn-ls">${dot === "" ? '<i class="dkn-d work" aria-hidden="true"></i>' : ""}${dot === "" && giving ? `giving out ${esc(giving)}${DESK_TURN}` : esc(dot === "ask" ? "asks you" : word.split(" · ")[0])}${dot === "idle" && s && deskCBgWords(s) ? ` · ${esc(deskCBgWords(s))}` : ""}</span></button>`;
    lead += (s?.team || []).filter((t) => deskCMateShown(leadSid, t)).map((t) => deskCMate(project, leadSid, t, o)).join("");
  }
  // A machine's busy count: its sessions at work (the Working rows from there), of as many as it runs at once (Desk
  // settings, #711). One holding an item that's landing, or waiting on you, sits idle and isn't counted (#1028). 0 is
  // a machine taking no new items (#1667); null, a number not known.
  const atOnce = (m) => (m ? (d.machines?.machines || []).find((x) => x.name === m || machName(x.name) === machName(m))?.at_once : d.lands?.set?.at_once) ?? null;
  // A row (#1724, pick B of #1723): its dot and its name, whole, wrapping if it must; under it #item · how it stands,
  // the number said once. A cold row the same (#1776): its name on one line, "#item · 112k · 4h ago" under it. Idle
  // and cold rows quiet (desk-c.css): idle's name muted, cold's quieter still.
  const row = (s) => {
    const sid = s.session_id, shut = cold.includes(s), [dot, line] = shut ? ["idle", deskCColdWords(sid)] : deskCSessWord(d, s), on = lit(sid);
    const team = (sessionOf(sid)?.team || []).filter((t) => deskCMateShown(sid, t));
    const crew = team.map((t) => deskCMate(project, sid, t, o)).join("");
    return `<button class="dkn-ss${on ? " on" : ""}${shut ? " cold" : dot === "idle" ? " idle" : ""}" data-desk-chat-of="${esc(sid)}" aria-label="${esc(deskHolderName(sid))}"><span class="dkn-n"><i class="dkn-d ${dot}" aria-hidden="true"></i><span class="dkn-nm">${esc(deskHolderName(sid))}</span>${deskCPinHtml(s)}${on ? '<span class="dkn-chev" aria-hidden="true">›</span>' : ""}</span><span class="dkn-s">${line}</span></button>${crew}`;
  };
  // Pinned, Working, then Idle, the one that stopped last first. On a Desk using more than one machine, each machine
  // is named once in each group, on a thin line over its rows (#1724); Idle names only machines with idle sessions,
  // their busy count on that line. On one machine, no machine lines: Idle's heading carries the busy count.
  const atWork = shown.filter(busy), idle = shown.filter((s) => !busy(s)).sort((a, b) => (b.since_ms || 0) - (a.since_ms || 0));
  const onMachines = new Set(atWork.map((s) => s.machine || "")).size, lines = machines.length > 1;
  const busyHtml = (m) => {
    const of = atOnce(m), n = [...atWork, ...pinned.filter(busy)].filter((s) => (s.machine || "") === m).length;
    return `<span class="dkn-busy">· ${of ? `${n} of ${of} busy` : `${n} busy${of === 0 ? " · takes no new items" : ""}`}</span>`;
  };
  const byMachineHtml = (list, extraHtml) => deskCByMachineHtml(lines ? machines : null, list, row, extraHtml);
  const pinGroup = pinned.length ? `<div class="dkn-mg dkn-sg"><b>PINNED</b><span>· ${pinned.length}</span></div>${byMachineHtml(pinned)}` : "";
  const workGroup = atWork.length ? `<div class="dkn-mg dkn-sg"><b>WORKING</b><span>· ${atWork.length}${onMachines > 1 ? ` on ${onMachines} machines` : ""}</span></div>${byMachineHtml(atWork)}` : "";
  const idleGroup = deskCIdleHtml(project, idle.length, lines ? "" : busyHtml(machines[0]), () => byMachineHtml(idle, busyHtml));
  const groups = pinGroup + workGroup + idleGroup;
  const foldsHtml = deskCFoldsHtml(project, d, all, cold, row);
  // How many are at work, and on how many machines; how many sessions in all is on All N sessions at its foot.
  const count = [`${working} working`, deskTryWaitWords(d), machines.length > 1 ? `${machines.length} machines` : ""].filter(Boolean).join(" · ");
  return `<nav class="dkn-side" aria-label="Sessions"><div class="dkn-head"><div class="dkn-dn">${deskKindIcon("tray")}<b>${esc(deskName(d))}</b><button class="dkn-gear" data-desk-c-gear="${esc(project)}" aria-label="Desk settings for ${esc(deskName(d))}">${DESK_C_GEAR}</button></div><div class="dkn-cnt">${esc(count)}</div></div>${lead}<div class="dkn-rule" aria-hidden="true"></div><div class="dkn-list" data-scroll-key="desk-n-sessions:${esc(project)}">${closeAskHtml()}${groups}${foldsHtml}</div><div class="dkn-foot"><button class="dkn-alls" data-desk2b-sessions aria-label="All ${mine.length + (leadS ? 1 : 0)} sessions">All<span class="dkn-w"> ${mine.length + (leadS ? 1 : 0)} sessions</span> ›</button></div></nav>`;
}

/** Sessions `list` drawn with `row` (#1724): with `machines` (the Desk uses more than one), under a thin line naming
 *  each machine once, in the column's order of machines, only those with a row here, `extraHtml(m)` after the name;
 *  with none, just the rows. */
function deskCByMachineHtml(machines, list, row, extraHtml = () => "") {
  const rowsHtml = (l) => l.map((s) => row(s)).join("");
  if (!machines) return rowsHtml(list);
  return machines.map((m) => {
    const here = list.filter((s) => (s.machine || "") === m);
    return here.length ? `<div class="dkn-ml">${deskCMachIcon(m)}<span class="dkn-mln">${esc(m ? machName(m) : "This Mac")}</span>${extraHtml(m)}</div>${rowsHtml(here)}` : "";
  }).join("");
}
/** The IDLE group (#1780): its heading, `n` sessions with `busyHtml` after, folding on a click as COLD does and kept as
 *  you left it, then its rows (`rowsHtml()`) while open. Open till you fold it, so its key in deskOlderOpen marks it
 *  folded. */
function deskCIdleHtml(project, n, busyHtml, rowsHtml) {
  const key = `idle:${project}`, open = !deskOlderOpen.has(key), arrowHtml = DESK_C_ARROW(open);
  return `<button class="dkn-mg dkn-sg dkn-cg" data-desk-older="${esc(key)}" aria-expanded="${open ? "true" : "false"}">${arrowHtml}<b>IDLE</b><span>· ${esc(n)}</span>${busyHtml}</button>${open ? rowsHtml() : ""}`;
}
/** Session `s`'s pin in the column (#1640): on its row's hover, always on a pinned one. A span, as the row is a button. */
const deskCPinHtml = (s) => `<span class="dkn-pin${s.pinned_ms ? " on" : ""}" role="button" tabindex="0" data-desk-pin="${esc(s.session_id)}" aria-label="${s.pinned_ms ? "Unpin" : "Pin"} ${esc(deskHolderName(s.session_id))}" aria-pressed="${!!s.pinned_ms}">${PIN_ICON}</span>`;
/** The column's foot (#1604): COLD (`cold`, drawn with `row`) and CLOSED, each folded shut till you open it (kept). */
function deskCFoldsHtml(project, d, all, cold, row) {
  const kkey = `cold:${project}`, kopen = deskOlderOpen.has(kkey);
  const kArrowHtml = DESK_C_ARROW(kopen), coldRowsHtml = kopen ? cold.map((s) => row(s)).join("") : "";
  const coldHtml = cold.length ? `<div class="dkn-rule" aria-hidden="true"></div><button class="dkn-mg dkn-cg dkn-cold" data-desk-older="${esc(kkey)}" aria-expanded="${kopen ? "true" : "false"}">${kArrowHtml}<b>COLD</b><span>· ${cold.length}</span></button>${coldRowsHtml}` : "";
  // Closed: this Desk's sessions that really ended (by you, or by Cue after days cold); a click opens its chat, where
  // Resume brings it back.
  const live = new Set(all.map((s) => s.session_id));
  if (!closedLoading && (!closedList || now() - closedAt > 60000)) queueMicrotask(loadClosed);
  const ended = closedAll().filter((c) => !live.has(c.session_id) && deskHasSession(d, c.session_id));
  // Its count is every closed session of this Desk's (30 days), though only the newest are listed.
  const nClosed = closedCount(([id]) => deskHasSession(d, id), ended.length);
  const ckey = `closed:${project}`, copen = deskOlderOpen.has(ckey);
  const cArrowHtml = DESK_C_ARROW(copen), endedHtml = copen ? ended.map(deskCClosedRowHtml).join("") : "";
  const closedGroup = ended.length ? `<button class="dkn-mg dkn-cg" data-desk-older="${esc(ckey)}" aria-expanded="${copen ? "true" : "false"}">${cArrowHtml}<b>CLOSED</b><span>· ${esc(nClosed)}</span></button>${endedHtml}` : "";
  return `${coldHtml}${closedGroup}`;
}
/** A cold row's words (#1604): its item's number (#1776, the one it was started for or last put to), its size and how
 *  long ago it last replied, "#1413 · 142k · 3d ago", as the Desk weighs waking it; "cold" till its numbers are in
 *  (asked for here). */
function deskCColdWords(sid) {
  deskInsAsk(sid);
  const c = deskSessNums(sid), no = itemNoOf(sid);
  const size = `${no ? `#${no} · ` : ""}${c?.tokens ? insTok(c.tokens) : "cold"}`;
  return c?.last_ms ? `${esc(size)} · <span data-ago="${c.last_ms}">${ago(c.last_ms)}</span> ago` : esc(size);
}
/** A session of this Desk that really ended, under Closed: its name and when; a click opens its chat (Resume). */
function deskCClosedRowHtml(c) {
  const name = c.name || baseName(c.cwd) || c.project || "session";
  // Laid out as an idle row (#1776): its name on one line, "#item · closed 2h ago" under it, the number as readable.
  const no = itemNoOf(c.session_id, c);
  return `<button class="dkn-ss closed" data-session="${esc(c.session_id)}" aria-label="${esc(name)}"><span class="dkn-n"><i class="dkn-d idle" aria-hidden="true"></i><span class="dkn-nm">${esc(name)}</span></span><span class="dkn-s">${no ? `#${esc(no)} · ` : ""}closed ${ago(c.ended_ms)} ago</span></button>`;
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
  if (deskToCheck(i)) return 5;
  if (deskFinishing(i)) return Math.max(at, 4);
  return i.state === "working" ? Math.max(at, 1) : at;
}
/** What's under its title: the machine it runs on, who has it, its kind, and the way it lands by. */
function deskCSub(i, noMach = false) {
  return [deskCNum(i), i.holder ? esc(deskHolderOf(i)) : "", noMach ? "" : deskCMach(i), deskCWay(i), deskPreviewTag(i), deskCNotOnMain(i)].filter(Boolean).join(" · ");
}
/** An item to try before it lands (#1483) says so on its row (#1586), in place of a heading of its own in Ready to check. */
const deskCNotOnMain = (i) => (deskTrying(i) ? `<span class="dkn-nomain">not on main yet</span>` : "");
/** The way item `i` lands by on its row (#1482, desk-ways.md step 1), plain text as the machine is: the page header's
 *  name (deskWayName); "" on a Desk with one way. */
const deskCWay = (i) => { const n = deskWayName(i); return n ? `<span class="dkn-way">${esc(n)}</span>` : ""; };
/** Its kind as the Desk's small icon (bug, feature, task) before its number, in place of the word; the word is still read out. */
const deskCKind = (i) => (deskKindIcon(i) ? `<span class="dkn-k" role="img" aria-label="${esc(i.kind)}">${deskKindIcon(i)}</span>` : "");
/** Its kind's icon and number, at the head of its second line ("🐞 #586"): rows have no number column, so titles get the room. */
// A space before "from loop": a Working row sets the number inline, where nothing else parts them (a flex row drops it).
const deskCNum = (i) => `<span class="dkn-id">${deskCKind(i)}#${esc(i.id)}${deskTellMarkHtml(i)}</span>${deskRepeatedHtml(i)}${i?.from_loop ? ` ${deskFromLoop(i)}` : ""}`;
/** A check of it failed again after its fix landed (#1405): "Repeated", and the line stops for a review. */
const deskRepeatedHtml = (i) => (i?.repeated?.length ? `<span class="dkn-repeat">Repeated</span>` : "")
  // Its checks passed on two loop runs in a row since its fix (#1406): it counts as fixed.
  + ((i?.good_runs?.length || 0) >= 2 && ["to_check", "done"].includes(i.state) ? `<span class="dkn-passes">Passes again</span>` : "");
/** Filed from a loop's findings (#994): "from loop: <its name>" beside its number, which opens that loop's run. */
const deskFromLoop = (i) => (i?.from_loop ? `<button class="dkn-loop" data-desk-loop="${esc(i.from_loop)}">from loop: ${esc(i.from_loop_name || "a loop")}</button>` : "");
/** The repository item `i` was routed to, when it isn't its Desk's own (#1126): "in <its project>". */
const deskCRepoTag = (i) => (i?.in_repo?.project ? `in <b>${esc(i.in_repo.project)}</b>` : "");
/** The folder item `i` works in (#1126), at the right of its header's quiet line: its own copy, else the repository it
 *  was routed to, until it has its copy there. */
const deskCWorksIn = (i) => { const p = i?.tree?.path || i?.in_repo?.repo || ""; return p ? cwdTag(p) : ""; };
/** Where it runs, only when that isn't this Mac (most items run here, and the sessions column says This Mac once). */
const deskCMach = (i) => (i?.machine === "This Mac" ? "" : deskMachTag(i));
/** The Desk `d` has used more than one machine (#1639): one picked in Desk settings, a session of its own on another,
 *  or any item, done ones too, run on another. Then a Working row says where it runs, "This Mac" too. */
function deskCManyMachines(d) {
  if (!d) return false;
  if ((d.machines?.picked || []).length) return true;
  if ((state.sessions || []).some((s) => s.machine && deskHasSession(d, s.session_id))) return true;
  return (d.items || []).some((i) => deskCMach(i));
}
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
/** Where a landed item's work went when its Desk's finished work goes on another branch (#1190, Desk settings →
 *  When it's done): "Committed on <branch>" on its header's quiet line, once it's to check or done. */
const deskLandsTag = (i) => (i.committed_on && ["to_check", "done"].includes(i.state) ? `<span class="dkw-tag dk-lands">Committed on ${esc(i.committed_on)}</span>` : "");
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
  if (f.step === "review" && f.queue) return { testing: "Testing on GitHub", queued: "In merge queue", out: "Not in queue" }[f.queue] || "On GitHub";
  if (f.step === "review") return "In review";
  if (f.step === "landing") return "Not on main yet";
  if (f.step === "queued") {
    // Install now with nothing ahead of it: the words its install's first step will have, so the line changes once.
    if (f.now) return f.wait ? (f.steps_wait ? esc(f.wait) : "Installs next") : esc(deskCInstallStep(deskOf(i.project), f.steps_wait ? "installing" : "building"));
    // Waiting for its Desk's own steps after landing (#1264): run together once their wait is up (#1326, #1550), or on
    // Install now.
    if (f.steps_wait) { const due = state.desk?.steps_due?.[i.project] || 0; return due > now() ? `Runs ${clockAt(due)}` : esc(deskStepsNowName(i)); }
    if (f.wait === DESK_FULL_RUN_WAIT) return "Tests on main";
    if (f.wait === DESK_HELD_WAIT) return "Held: a check fails";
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
  if (deskFeat(i) && ["work", "q"].includes(deskFeatState(i)) && !deskToCheck(i)) return [deskFeatBar(i), ""];
  // Paused while it's with you to check, or being parked mid-landing (#1727).
  if (deskToCheck(i) && i.paused) return ["Paused · ready to check", ""];
  if (deskParking(i)) return ["Parking at a safe point", ""];
  if (deskToCheck(i)) return [deskTrying(i) ? "Ready to try" : deskInstallWait(i) ? "Waiting for install" : "Not on main yet", ""];
  if (i.state === "done") return [deskB2Status(i)[0], ""];
  if (i.state === "held") return ["Parked", ""];
  if (i.state === "paused") return [deskPausedWithDesk(i) ? "Paused with the Desk" : "Paused", ""];
  const itNow = deskItemNow(i);
  if (itNow) return [itNow.short, itNow.look];
  if (i.state === "needs_resume" || i.stopped) return amber("Stopped");
  if (deskClearable(i)) return amber("Leftover edits");
  if (deskFinishing(i)) { const w = deskCFinShort(i); return [w, w === "Check failed" ? "amber" : ""]; }
  if (i.state === "working") {
    if (i.waiting) return ["Waiting", ""];
    if (i.remote?.quiet_since > 0) return amber(state.offline ? "This Mac is offline" : "Machine not answering");
    if (deskBusyUnseen(i)) return amber("Machine busy");
    if (i.remote?.wait) return [`Waits on ${esc(machName(i.machine || "") || "its machine")}`, ""];
    const s = sessionOf(deskHolderSid(i));   // its session stuck (#2051): retrying (which try), or no new output
    if (deskItemStuck(i)) return amber(s.retry ? esc(s.doing || "No connection") : `No new output · <span data-ago="${s.stuck_ms}">${ago(s.stuck_ms)}</span>`);
    // Its session is back at its prompt while the item still works, nothing of its own running on (#1638): quiet,
    // amber after 5 minutes.
    const runsOn = deskSessRunsOn(s);
    if (s && !s.compacting_ms && !runsOn && deskSessWithHelpers(s)[0] === "idle") {
      const t = s.since_ms || 0;
      return [`Quiet${t ? ` · <span data-ago="${t}">${ago(t)}</span>` : ""}`, t && now() - t >= 5 * 60000 ? "amber" : ""];
    }
    const doing = s?.compacting_ms ? "Compacting" : s?.running ? deskCBgWord(s.running) : runsOn ? deskCBgWords(s) : deskCStepWord(s?.doing || i.act?.now || "");
    const at = s?.compacting_ms || s?.doing_ms || s?.since_ms || i.act?.at_ms || 0;
    return [`${esc(doing)}${at ? ` · <span data-ago="${at}">${ago(at)}</span>` : ""}`, ""];
  }
  if (!i.holder && i.start_failed && (i.state === "new" || i.state === "queued")) return amber("Couldn't start");
  if (deskCopyWaits(i)) return ["Waits for a folder", ""];
  if (i.route_failed && !i.holder && !i.next_for) return amber("Couldn't give it out");
  if (i.state === "queued" && i.slot_wait) return ["Waits for a slot", ""];
  if (i.state === "queued" && i.after) return [esc(`Waits for ${deskAfterName(i)}`), ""];
  if (i.state === "queued" && !i.holder && i.machine_wait) return [i.machine_off ? `Waits for ${esc(i.machine_wait)}` : "Waits for room", ""];
  if (i.state === "queued" && !i.holder && i.next_for) return ["Waits for its session", ""];
  if (!i.holder && i.giving_out) return [`Cue is giving it out${DESK_TURN}`, ""];
  if (!i.holder && i.lead_asks) return ["Waits for your answer to the lead", ""];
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
  if (short && deskItemStuck(i)) return [short, ""];   // its session stuck (#2051): that, in amber, not its step
  // A big feature at work or waiting (#282): how many of its pieces are done, and its thin bar; its pieces are on its page.
  if (deskFeat(i) && ["work", "q"].includes(deskFeatState(i)) && !deskToCheck(i) && i.state !== "needs_you") return [deskFeatBar(i), ""];
  // To try before it lands (#1483): when its row's tag (deskCWay) already names the same way, the line doesn't say it twice.
  // Its row's "not on main yet" tag (deskCNotOnMain, #1586) says that part, so the line doesn't say it twice either.
  if (deskTrying(i)) return [esc(deskTryLine(i, !!deskCWay(i) && deskWayName(i) === (i.finish?.way || i.way)).replace(" · not on main yet", "")), ""];
  const st = deskCWhy(i) || deskB2Status(i)[0];
  const moving = !deskItemNow(i) && (i.state === "working" && !i.waiting && !i.remote?.wait && !(i.remote?.quiet_since > 0) && !deskBusyUnseen(i)) || deskFinishing(i);
  return [st, moving ? DESK_C_NEXT[deskCAt(i)] || "" : ""];
}
/** What item `i`'s session is doing on it now in its own plain words (#1350): its latest step's description or the last
 *  thing it wrote, read by Cue from its log, never asked of it. "" unless it's at work on this item right now. */
const deskCNowWords = (i) => (i.state === "working" && !i.waiting && !deskItemNow(i) && !deskItemStuck(i) ? i.now_words || "" : "");
/** A row's sentence under its title (#810 option B, #896; the Desk's only look, no Now column): where it stands and what's next, in full; what it asks in the asking
 *  colour; Done · Undo right after you press the row's ✓ (deskCOk). */
function deskCLine(i) {
  const check = deskToCheck(i) && !deskInstallWait(i) && !deskUncommitted(i);
  if (check && deskLooksSoon.has(i.id)) return `<div class="dkn-fl"><span class="dk-soon">Done · <button class="dk-undo-c" data-desk-act="looks_undo" data-id="${esc(i.id)}">Undo</button></span></div>`;
  const [st, next] = deskCSays(i);
  const look = i.state === "needs_you" ? "ask" : check ? "ok" : deskCShort(i)[1];
  // Cue landing it now or giving it out (#948): its turning mark after the words, gone once the step is done. With the
  // mark the sentence is one line (#997): its words cut short with … and the mark right after them, never a line of
  // its own, so the row keeps its height as the step's words change ("being tested · Rust tests…").
  const has = st.includes(DESK_TURN), turn = has || deskLandMoves(i);
  // The lead's LAND FIRST while it's still worked on (#1397): it says it lands next once it finishes.
  const first = i.land_next && ["new", "queued", "working", "needs_you"].includes(i.state) ? " · Lands next when it finishes" : "";
  const words = `${has ? st.replace(DESK_TURN, "") : st}${next ? `. Next: ${next}` : ""}${first}`;
  const nw = deskCNowWords(i);
  return `<div class="dkn-fl"><span class="dkn-full${look ? ` ${look}` : ""}${turn ? " turning" : ""}">${turn ? `<span class="dkn-fw">${words}</span>${DESK_TURN}` : words}</span></div>${nw ? `<div class="dkn-now">${esc(nw)}</div>` : ""}`;
}
/** A row's ✓ cell (#915): its own column right of the strip, so every row's ✓ sits in one spot however
 *  long the sentence is; empty on rows not ready to check, and while Done · Undo shows. */
function deskCOk(i) {
  const check = deskToCheck(i) && !deskInstallWait(i) && !deskUncommitted(i) && !deskLooksSoon.has(i.id);
  return `<div class="dkn-okc">${check ? `<button class="dk-ok" data-desk-act="looks_right" data-id="${esc(i.id)}" aria-label="Looks right"></button>` : ""}</div>`;
}
/** One item in the card: its title, its sentence, then its kind, number, who has it and where it runs; then its strip.
 *  Narrow, the strip goes under the title. Lit while its page is open. */
function deskCRow(i, working = false) {
  // Lit while its page is open, or its holder's chat (that session's chat is the item's chat).
  const o = deskOpen, on = (o?.kind === "item" && deskIdIs(i, o.id)) || ((o?.kind === "chat" || o?.kind === "holder") && !!o.sid && deskHolderSid(i) === o.sid);
  // A Working row on a Desk that has used more than one machine (#1639): where it runs, "This Mac" too, on a line of
  // its own under the number and holder, as Done today's machine (#1637). `working` is true only from Working's band.
  const where = working === true && deskCManyMachines(deskOf(i.project));
  const machHtml = where ? deskCMachLineHtml(i) || machWords("This Mac") : "", subHtml = deskCSub(i, where);
  const whereHtml = where ? `<span class="dkn-where">${machHtml}</span>` : "";
  return `<div class="dk-it dkn-row${on ? " on" : ""}${i.state === "needs_you" ? " ask" : ""}${deskCQuietIds.has(i.id) ? " quiet" : ""}${(deskToCheck(i) && deskLooksSoon.has(i.id)) || deskCStays(i) ? " soon" : ""}${deskLeaveStyle(i.id)}" role="button" tabindex="0" data-desk-item="${esc(i.id)}"><div class="dkn-t"><span class="dkn-tt">${deskRowBellHtml(i)}${esc(i.title)}</span>${deskCLine(i)}<span class="dkn-sub">${subHtml}</span>${whereHtml}</div><div class="dkn-pl">${deskTlRowHtml(i)}${deskCStrip(i)}</div>${deskCOk(i)}${deskCRowMore(i)}${deskWaitedHtml(i)}</div>`;
}
/** A row's ⋯ (#839): Start now, Park, Pause or Resume (#982; any state, #1727) and Drop (page.js deskRowMoreItems), without opening the item. Shown as you point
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
  // Its lead's question holds the lead's turn (#2181): it hears of this item once you answer.
  if (i.lead_asks) return "Waits for your answer to the lead's question: it's given out once you answer";
  const nf = i.next_for ? esc(deskHolderOf({ holder: i.next_for })) : "";
  const then = nf ? `, then goes to ${nf}` : "";
  if (i.after) {
    const on = deskAfterName(i);
    // Which point lets it go, by its Desk's setting (#808, desk/lands.rs "waits"): landed, or your Looks right.
    const point = deskOf(i.project)?.lands?.set?.waits === "checked" ? "to be checked first" : "to land first";
    return on.startsWith("#") ? `Waits for ${esc(on)} ${point}${then}` : `Waits for ${esc(on)}${then}`;
  }
  // Nobody has it yet, so no machine of its own (#776): the ones it may start on, each full.
  // None of them takes work now (away, its disk full): why, from Cue's own words.
  if (i.machine_off) return `Waits: ${esc(i.machine_off)}`;
  if (i.machine_wait) return `Waits for room on ${esc(i.machine_wait)}: ${/ or /.test(i.machine_wait) ? "each" : "it"} already runs all the items it can`;
  if (nf) return `Next for ${nf} once it finishes what it's on${i.fresh_at ? `; a fresh session takes it at ${deskQHm(i.fresh_at)} if not` : ""}`;
  if (i.state === "new") return "Not given out yet: the Desk lead hasn't picked it up";
  return "Waits for a free session";
}
function deskCLow(i, line) {
  const on = deskOpen?.kind === "item" && deskIdIs(i, deskOpen.id);
  // Nobody has it yet: no machine, it's picked as the item starts (#776).
  const ended = ["done", "dropped"].includes(i.state), machHtml = i.holder ? deskCMach(i) : "";
  // A done row's machine goes on a line of its own under the number and time (#1637): beside them it squeezed the line.
  const mach = machHtml && !ended ? `<span class="mach-dot" aria-hidden="true">·</span>${machHtml}` : "";
  const machLineHtml = machHtml && ended ? `<div class="dkn-a3">${deskCMachLineHtml(i)}</div>` : "";
  // Its way (#1482), unless it's done: a done item's line already starts with the way it landed by (deskCDoneLine).
  const wayTagHtml = ended ? "" : deskCWay(i), wayHtml = wayTagHtml ? `<span class="mach-dot" aria-hidden="true">·</span>${wayTagHtml}` : "";
  return `<div class="dk-it dkn-nx${on ? " on" : deskQaLandedBand(i)}" role="button" tabindex="0" data-desk-item="${esc(i.id)}"><div class="dkn-a1"><span class="dkn-tx">${deskRowBellHtml(i)}${esc(i.title)}</span></div><div class="dkn-a2">${deskCNum(i)}${mach}${wayHtml}${line ? `<span>${line}</span>` : ""}</div>${machLineHtml}${deskCRowMore(i)}</div>`;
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
  return `<section class="dkn-dr${open ? "" : " fold"}" data-dkn-drawer="${key}"><button class="dkn-dh" data-desk-c-fold="${key}" aria-expanded="${open}">${DESK_C_ARROW(open)}${label} <span class="dkn-dn">${n}</span>${hint && (open || keep) ? `<span class="dkn-hint">· ${hint}</span>` : ""}</button>${open || keep ? `<div class="dkn-dl${anim}" data-dkn-list="${key}"${deskCFitStyle(key)}>${rows || `<div class="dkn-dnone">${none}</div>`}</div>${deskCMoreHtml(key)}${foot}` : ""}</section>`;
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
      // Whole once its "↓ N more" line is gone (#1772: one row under its group's heading came out a line too tall for
      // the room the measuring line left it, and was cut): not cut, no line.
      if (el.scrollHeight <= el.clientHeight + el.nextElementSibling.offsetHeight + 1) return 0;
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
        const bottom = deskCRowEnd(r, el, top);
        if (bottom > el.clientHeight) break;
        // Up next's group headings (#1760) are no place to end: cut there, a heading shows with none of its rows.
        if (!r.matches(".dkn-qgh")) fit = bottom;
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
/** Where row `r` ends inside list `el` (whose content starts at `top` on screen), by layout, not by where it's drawn
 *  (#1772): a row gliding to its new place after a redraw is elsewhere mid-glide (under Up next's new group heading,
 *  21px higher), and measured there the cut fell mid-row, kept till the list changed. The list is its rows' offsetParent
 *  (desk-c.css .dkn-dl); a row in a band, inside Items, still goes by its box. */
const deskCRowEnd = (r, el, top) => (r.offsetParent === el ? el.clientTop + r.offsetTop + r.offsetHeight : r.getBoundingClientRect().bottom - top);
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
    if (!el._dknWheel) { el._dknWheel = true; el.addEventListener("wheel", deskCWorkWheel, { passive: false }); }
  }
}
/** A swipe over Working's capped list with nothing left to scroll that way scrolls Items instead (#1778): WebKit keeps
 *  a trackpad swipe on the list it started on, so at its end Items didn't move, and Working's rows fill most of the card. */
function deskCWorkWheel(e) {
  if (e.ctrlKey || !e.deltaY || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
  const el = e.currentTarget, out = el.closest("[data-dkn-list=items]");
  const dy = e.deltaY * (e.deltaMode === 1 ? 16 : e.deltaMode === 2 ? el.clientHeight : 1);
  const room = dy > 0 ? el.scrollHeight - el.clientHeight - el.scrollTop : el.scrollTop;
  if (!out || room > 1) return;
  e.preventDefault();
  out.scrollTop += dy;
}
/** Each list cut to its measured height (deskCFits), "↓ N more" shown under the ones cut, and each put back where it
 *  was scrolled (`tops`), or on along the slide a "↓ N more" click started. */
function deskCCutLists(lists, tops) {
  lists.forEach((el, k) => {
    el.style.maxHeight = deskCFits[k] && !deskCFills(el.dataset.dknList) ? `${deskCFits[k]}px` : "";
    el.nextElementSibling.hidden = !deskCFits[k];
    // A list not cut keeps no "↓ 0 more" from the measuring above: it holds what a redraw draws there, so the page
    // reads the same before and after the next redraw, whenever that lands (#1591).
    if (!deskCFits[k]) el.nextElementSibling.textContent = deskCMoreBy.get(el.dataset.dknList) || "";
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
/** List `key`'s "↓ N more" as deskCMore left it: shown only when the list is cut, and at the list's end ("↓ 0 more")
 *  keeping its room but showing nothing (#1792: drawn without `end`, a redraw showed "↓ 0 more" till the next frame). */
function deskCMoreHtml(key) {
  const words = deskCMoreBy.get(key) || "";
  return `<button class="dkn-more${words === "↓ 0 more" ? " end" : ""}" data-desk-c-all="${esc(key)}"${deskCFitBy.get(key) ? "" : " hidden"}>${esc(words)}</button>`;
}
function deskCMore() {
  for (const el of document.querySelectorAll("#app .dkn-items [data-dkn-list]")) {
    const more = el.nextElementSibling;
    if (more.hidden) continue;
    // By layout, as the cut (deskCRowEnd): a row mid-glide counts where it's going.
    const top = el.getBoundingClientRect().top - el.scrollTop, edge = el.scrollTop + el.clientHeight;
    const n = [...el.querySelectorAll(":scope > .dk-it, :scope > .dkn-band > .dkn-bb > .dk-it, :scope > .dkn-band > .dkn-bb > .dk-prows")].filter((r) => deskCRowEnd(r, el, top) > edge + 1).length;
    more.textContent = `↓ ${n} more`;
    deskCMoreBy.set(el.dataset.dknList, more.textContent);
    more.classList.toggle("end", !n);
  }
}
window.addEventListener("resize", () => { if (view === "desk") deskCFitLists(); });
document.addEventListener("scroll", (e) => { if (e.target?.dataset?.dknList) deskCMore(); }, true);
/** Items you just sent back, by id: what was open on the Desk then (commit.js deskLooksPlace). Their rows stay where
 *  they were in Waiting on you till you open something else (#791), rather than jump up to Working under you. */
const deskCStay = new Map();
/** Whether item `i` is in Waiting on you only because you just sent it back. */
const deskCStays = (i) => deskCStay.has(i.id) && !deskToCheck(i) && i.state !== "needs_you";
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
/** The step of an install under way as Desk `d`'s waiting group says it (#949), by the Desk's own names: its default
 *  ones in the words of Cue's own install line ("Building Cue", "Installing", "Restarting"), a name it gave its own. */
function deskCInstallStep(d, step) {
  if (step === "retrying") return "Trying again";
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
/** What a stopped install's item waits for while Cue tries it once more by itself (desk/hub/landing/retry.rs RETRYING). */
const DESK_RETRYING = "trying once more";
function deskCInstallRun(d, inst) {
  const g = deskCInstallGoing(d, inst);
  return g ? `<div class="dkn-gbar dkn-grun" role="status"><span><span class="dot-live"></span>${esc(deskCInstallStep(d, g.step))} · <span data-ago="${g.from}">${ago(g.from)}</span></span></div>` : "";
}
/** The install under way on Desk `d` (`inst`: its items waiting for it), as its waiting group and the window's corner
 *  line (deskCInstallFloat) both read it: { step, from }, null when nothing is installing. */
function deskCInstallGoing(d, inst) {
  const x = cueInstallNow();
  // An install for another Desk isn't this one's; one Cue didn't start (./install.sh) is every Cue Desk's.
  // A Desk whose own steps after landing wait to install (#1264) has no app install of its own.
  const own = inst.some((i) => i.finish?.steps_wait);
  const run = x && !own && (!x.project || x.project === d.project) ? x : null;
  const f = inst.map((i) => i.finish).find((f) => ["building", "installing", "starting"].includes(f?.step));
  const asked = deskCInstalling === d.project || inst.some((i) => i.finish?.now && !i.finish.wait);
  // An install that stopped and is tried once more by itself in a moment (#1731, retry.rs RETRYING): still under way
  // for you, so the line stays, saying so, rather than going and coming back half a minute on (#1752).
  const retry = inst.some((i) => i.finish?.wait === DESK_RETRYING && ["failed", "rolled_back"].includes(i.finish.step));
  // Once the Desk says it's going, the Desk's word is the line's: Install now's own stands in only till then.
  if (deskCInstalling === d.project && (run || f || inst.some((i) => i.finish?.now))) deskCInstalling = "";
  if (!run && !f && !asked && !retry) { deskCInstallSince.delete(d.project); return null; }
  if (!deskCInstallSince.has(d.project)) deskCInstallSince.set(d.project, now());
  return { step: run?.step || f?.step || (retry ? "retrying" : "building"), from: run?.began || deskCInstallSince.get(d.project) };
}
/** Every install while it runs (#1161), at the window's bottom right whatever's open: its step in the waiting group's
 *  words ("Building Cue", "Installing", "Restarting") and its time, whoever started it and whether or not an item waits
 *  for it. Read from the same install state as the waiting group (deskCInstallGoing); gone once it has restarted. A
 *  click opens its log while Cue has it (cueInstallSheet). "" when nothing is installing. */
function deskCInstallFloat() {
  const ds = state.desk?.projects || [], x = cueInstallNow();
  // An install for one Desk is read on that Desk first; one Cue didn't start (./install.sh) on any Desk.
  const order = x?.project ? [...ds.filter((d) => d.project === x.project), ...ds.filter((d) => d.project !== x.project)] : ds;
  let d = null, g = null;
  for (const e of order) { g = deskCInstallGoing(e, (e.items || []).filter((i) => i.finish)); if (g) { d = e; break; } }
  if (!g && x) g = { step: x.step, from: x.began || x.at };
  if (!g) return "";
  const what = `<span class="dot-live"></span><span>${esc(deskCInstallStep(d, g.step))}</span><span class="dim">· <span data-ago="${g.from}">${ago(g.from)}</span></span>`;
  return x ? `<button class="cu-float" role="status" data-cue-install-float data-cue-install-why>${what}</button>`
    : `<div class="cu-float" role="status" data-cue-install-float>${what}</div>`;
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
  catch (err) { deskCInstalling = ""; toast(`Didn't start: ${err}`, 6000); renderMain(); return; }
  // Then the Desk's own word, read now, says whether it's going (#1379). Waiting for a state that showed it going
  // hid Install now for good when the next one didn't (the install over already, or the item moved on meanwhile).
  try {
    const s = await fetchState();
    if (deskCInstalling === project) deskCInstalling = "";
    setState(s);
  } catch (e) { console.error(e); }
  renderMain();
}
/** Items: one line at its head (Items, Add an item…, Away, Pause; no tabs: every group is on screen); the white card
 *  with the step names over Waiting on you and Working; then Up next and Done today side by side on the green. */
function deskCList(project, taskApprovals) {
  const g = deskGroups(project, taskApprovals), d = g.d;
  deskNameItDraw(project);
  const s = deskCSorted(g, d, taskApprovals);
  // Working next: it's what's live, and it stays short (the Desk runs only so many at once); Waiting on you under it.
  const w = deskCWaitBands(d, s);
  // Five groups in the card (#1586): Asking you, Working, Landing, Paused, Ready to check; then Kept copies.
  // Working's count is the "N working" at the top left's; its quiet rows are said apart: "WORKING 3 · 1 quiet".
  const quietN = s.quiet.length, workN = quietN ? `${s.working.length} · ${quietN} quiet` : s.working.length;
  const working = deskCBand("working", "WORKING", [...s.working, ...s.quiet], "", workN, "", s.working.length + s.quiet.length + s.landing.length);
  const landing = deskCBand("landing", "LANDING", s.landing, "", s.landing.length, s.instBar);
  const body = w.blocked + working + landing + deskCBand("paused", "PAUSED", s.pausedRows) + w.you + deskCOtherBands(project, d);
  const head = `<div class="dkn-th" aria-hidden="true"><span>Item and now</span><span>Progress</span><span></span><span></span></div>`;
  const low = deskCLowCols(project, d, g, s.heldIds);
  requestAnimationFrame(deskCFitLists);
  return `<div class="dk-items dkn-items"><div class="dk-card dkn-card dkn-strip"><div class="dk2b-ih dkn-ih"><b>Items</b>${deskTellSignHtml(d)}${d.closed ? `<span class="dk-pz-tag dk-closed-tag">Closed</span>` : `${deskQuickAdd()}${deskAwaySwitch(d)}${deskPausedTag(d)}${deskPauseButton(d)}`}</div>${d.closed ? "" : deskPausedLine(d)}${deskFindHeadHtml(d)}${body ? head : ""}<div class="dk-scroll dkn-body" data-scroll-key="desk-items:${esc(project)}" data-dkn-list="items"${deskCFitStyle("items")}>${body || deskFindEmptyHtml("Nothing waits on you and nothing is working.")}</div>${deskCMoreHtml("items")}${d.closed ? "" : deskTlDeskHtml(project)}</div>${low}</div>`;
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
  // By when each began waiting, newest first unless you flipped it (#1437, list.js deskWaitSorted).
  const waits = deskCKeepPlace(deskWaitSorted([...g.asks, ...g.check, ...held]));
  const free = (i) => !heldIds.has(i.id);
  // Working (#1444, #1586): what a holder is at right now, from the list the "N working" counts use (list.js
  // deskAtWork), then the items a session has while it's quiet or its machine doesn't answer, in amber and uncounted
  // (deskCQuiet), so nothing hops out of Working each time its session takes a breath.
  const working = deskAtWorkItems(d).filter(free), atWork = new Set(working.map((i) => i.id));
  const quiet = g.working.filter((i) => free(i) && !atWork.has(i.id));
  deskCQuietIds = new Set(quiet.map((i) => i.id));
  // Landing: finished and on its way in, the landing line, then what's on main waiting for the Desk's steps after
  // landing (#824, #1586) at its end, with Install now at Landing's head when something waits for it.
  const inst = g.install.filter(free);
  const landing = [...g.landing.filter(free), ...inst];
  const instBar = deskCInstallBar(d, inst);
  // Paused (#969, #1586): items paused (by you, the Desk's Pause or its lead) and stopped ones needing a resume. A
  // finishing item stays where finishing goes, even when the Desk's Pause holds its landing (#1322).
  const pausedRows = [...g.paused, ...g.resume].filter(free);
  return { aw, heldIds, waits, asks: new Set(g.asks.map((i) => i.id)), instBar, working, quiet, landing, pausedRows };
}
/** The items in Working only because their session has them (quiet, or its machine not answering): drawn in amber. */
let deskCQuietIds = new Set();

// Each group folds to its heading with a click on it, as Up next and Done today do (remembered with them).
// Option A ("Items: working, waiting, asking", picked 23 Nov): each kind in its own band, the heading with a dot,
// its count and a plain line saying what it means for you; asking you on the soft red, Working on white, the rest on
// the card's grey.
const DESK_C_GRP_SAY = { blocked: "it can't move till you answer", working: "a session has it · nothing for you", landing: "finished · on its way in", paused: "stopped · Resume picks them up", you: "done · yours to look at", kept: "copies of dropped work", away: "what the lead decided while you were away" };

// One band of the list: its heading (folds it) and its rows, `extra` after them and `first` before; `n` its count;
// `asideHtml` at the heading's right (Ready to check's Clear, desk/clear.js).
function deskCBand(key, label, list, extra = "", n = list.length, first = "", shown = n, asideHtml = "") {
  if (!list.length && !extra && !first) return "";
  const open = !deskCFolds.has(key);
  const rows = first + list.map((i) => deskCRow(i, key === "working")).join("") + extra;
  // Working holds at most DESK_C_WORK_ROWS rows and scrolls within, with its own "↓ N more", so Waiting on you stays in sight.
  const body = key === "working" && list.length > DESK_C_WORK_ROWS ? `<div class="dkn-wl" data-dkn-list="working" data-dkn-cap${deskCWorkCap ? ` style="max-height:${deskCWorkCap}px"` : ""}>${rows}</div><button class="dkn-more dkn-wmore" data-desk-c-all="working"></button>` : rows;
  const say = DESK_C_GRP_SAY[key] ? `<em class="dkn-gsay">${DESK_C_GRP_SAY[key]}</em>` : "";
  // Ready to check and Working end with the line into All items, filtered to them (desk/all.js); `shown`, how many of
  // those the card shows (in progress there is Working and Landing together, #1444).
  const all = key === "you" || key === "working" ? allItemsLine(deskSelection(), key, shown) : "";
  // Waiting on you's heading holds its order's arrow (#1437), a button of its own, so that heading is a row-button.
  const tagHtml = key === "you" ? "div" : "button", roleHtml = key === "you" ? ' role="button" tabindex="0"' : "";
  const orderHtml = key === "you" ? deskCOrderArrowHtml() : "";
  return `<section class="dkn-band dkn-b-${key}" data-dkn-band="${key}"><${tagHtml} class="dkn-gh"${roleHtml} data-desk2b-group="${key}" data-desk-c-fold="${key}" aria-expanded="${open}"><i class="dkn-gdot" aria-hidden="true"></i>${label} <span>${n}</span>${orderHtml}${say}${asideHtml}</${tagHtml}>${open ? `<div class="dkn-bb">${body}${all}</div>` : ""}</section>`;
}
/** The small arrow beside Waiting on you's heading (#1437): down while the newest is at the top, up for oldest first;
 *  a click flips it. No hover text. */
const deskCOrderArrowHtml = () => {
  const old = deskWaitOldest();
  return `<button class="dkn-gord" data-desk-c-order aria-label="${old ? "Oldest first" : "Newest first"}" aria-pressed="${old ? "true" : "false"}"><svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${old ? '<path d="M5 8.5V1.5M2 4.5l3-3 3 3"/>' : '<path d="M5 1.5v7M2 5.5l3 3 3-3"/>'}</svg></button>`;
};

// Asking you, which goes first of all, and Ready to check, which shows after Working, Landing and Paused (#1586).
function deskCWaitBands(d, s) {
  const { aw, waits, heldIds, asks } = s;
  // The lead's own ask waits on you too, as the header counts it: one count.
  const ask = d && !deskLeadEnded(d) ? deskLeadAsk(d) : null;
  const leadSays = ask ? esc(deskOneLine(summary(ask) || "Asks you something")) : "";
  const leadAsk = !ask ? "" : `<div class="dk-it dkn-row ask" role="button" tabindex="0" data-desk-c-lead><div class="dkn-t"><span class="dkn-tt">${esc(deskLeadName(d))}</span><div class="dkn-fl"><span class="dkn-full ask">${leadSays}</span></div><span class="dkn-sub">The Desk lead</span></div><div class="dkn-pl"></div><div class="dkn-okc"></div></div>`;
  // What's blocked on you goes first, over Working: nothing moves till you answer. Steps held for your OK, oldest first
  // (#749), with the lead's own one-way ask among them; then the lead asking you, then asks while you were away.
  const hf = deskHeldFirst(aw, waits, deskCRow, ask?.one_way && leadAsk ? [[ask.created_ms || 0, leadAsk]] : []);
  // The items whose session asks you something come up here too (#1586), after the held steps; the rest are to check.
  const asking = hf.rest.filter((i) => asks.has(i.id) && !heldIds.has(i.id)), checks = hf.rest.filter((i) => !asking.includes(i));
  const blockedN = (aw.n || 0) + (ask ? 1 : 0) + (waits.length - hf.rest.length) + asking.length;
  const blocked = deskCBand("blocked", "ASKING YOU", asking, (ask?.one_way ? "" : leadAsk) + (aw.more || ""), blockedN, hf.html);
  // Items to try before they land (#1483) sit among the rest, a "not on main yet" tag on their row (deskCNotOnMain).
  // Clear at its heading's right closes the ones that need nothing more from you (#1785, desk/clear.js).
  const youN = checks.filter((i) => !heldIds.has(i.id)).length;
  const you = deskCBand("you", "READY TO CHECK", checks, "", youN, deskClearLineHtml(d), youN, deskClearHtml(d));
  return { blocked, you };
}

// The bands after Ready to check: Kept copies, and the add-on's holders with their rows.
function deskCOtherBands(project, d) {
  // Kept copies are a band too: its heading sticks and stacks with the rest. The calls made while you're away show in
  // the lead's chat once Away goes off, and in its Away tab (#863), not here.
  const kept = (d?.kept || []).length ? deskCBand("kept", "KEPT COPIES", [], d.kept.map(deskKeptRow).join(""), d.kept.length) : "";
  let extra = [];
  try { extra = addOn.deskHolders?.(project) || []; } catch (e) { console.error(e); }
  const tail = extra.map((h) => deskHolderHead({ ...h, addon: true, key: h.key || h.name }, deskOpen?.kind === "addon" && deskOpen.key === (h.key || h.name)) + (h.items || []).map(deskCRow).join("")).join("");
  return kept + tail;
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
  deskCOrder: () => { deskWaitFlip(); renderMain(); },
  deskCFold: (el) => {
    const k = el.dataset.deskCFold;
    if (k === "next" || k === "parked") return deskCLowFold(k);
    if (!deskCFolds.delete(k)) deskCFolds.add(k);
    else deskCOpened.set(k, Date.now());
    try { localStorage.setItem("cue.deskCFolds", JSON.stringify([...deskCFolds])); } catch { /* kept for this window only */ }
    renderMain();
  },
});
