// Cue UI desk — All items (#1024, option C of the "All items" mock): every item the Desk has had, open and done, in a
// layer over the Desk. A search, a rail of filters with live counts (State, Kind, Machine, Started by week, From a
// loop) and the rows under week heads, each with its steps and their times; a row opens in place.
// Opened from the line at the end of a Desk list that has more than it shows ("All 818 done →", as the Board's All
// history →), filtered to that list. Its rows come from Cue (desk/hub/core/view.rs desk_all), fetched when the Desk is shown
// (for the counts), when the layer opens and again as the Desk changes while it's open.
// Drawn on its own element over the window, apart from renderMain, so a redraw under it doesn't touch it.
// Loaded after desk/c.js (index.html, mini.html); its keys go first while it's open (app/keys.js KEY_FIRST).

/** Every Desk's rows as Cue last gave them (All items filters by Desk), under AI_ALL, and when (ms). */
const allItemsRows = new Map(), allItemsAt = new Map();
/** Fetches under way, by project, and the refetch waiting to go (one at a time, at least 2s apart). */
const allItemsLoading = new Set();
/** When a fetch last failed, by project: the Desk doesn't ask again on every redraw, only after a while. */
const allItemsFailed = new Map();
let allItemsTimer = 0;
/** The Desk's items as last seen, by project: when they change, the rows are fetched again (the lines' totals too). */
const allItemsSigs = new Map();
const ALL_ITEMS_GAP_MS = 2000, ALL_ITEMS_PAGE = 60, ALL_ITEMS_WEEKS = 12;

/** What's open: { project (the Desk it was opened from), q, pick: { state (one at most), kind, mach, desk (one at most,
 *  that Desk to begin with), loop } (Sets), weeks ([from, to] bar indexes) or null,
 *  today (done today only), open (the row opened in place), shown (rows drawn), back (the element to give the cursor
 *  back to) }, or null. */
let ai = null;
let aiEl = null;

const AI_ALL = "";
/** Desk `project`'s rows, of every Desk's: its lines' counts. */
const aiRowsOf = (project) => allItemsRows.get(AI_ALL)?.filter((r) => r.project === project);
async function allItemsFetch(project = AI_ALL) {
  project = AI_ALL;
  if (allItemsLoading.has(project)) return;
  allItemsLoading.add(project);
  let changed = true;
  try {
    const rows = await invoke("desk_all", { project });
    const was = allItemsTotals(allItemsRows.get(project));
    allItemsRows.set(project, Array.isArray(rows) ? rows : []);
    changed = was !== allItemsTotals(allItemsRows.get(project));
    allItemsAt.set(project, Date.now());
  } catch (e) {
    console.error(e);
    allItemsFailed.set(project, Date.now());
  } finally {
    allItemsLoading.delete(project);
  }
  if (ai) aiDraw();
  // The Desk's lines say the totals once they're in, and again only when they change.
  if (changed && view === "desk" && !ai) renderMain();
}
/** What the Desk's lines count from the rows: how many in each state. */
function allItemsTotals(rows) {
  if (!rows) return "";
  const m = {};
  for (const r of rows) { const k = `${r.project}|${r.state}${r.asks ? "?" : ""}${r.done_at && deskToday(r.done_at) ? "t" : ""}`; m[k] = (m[k] || 0) + 1; }
  return JSON.stringify(m);
}
/** Fetch again, no sooner than 2s after the last one. */
function allItemsSoon(project) {
  if (allItemsTimer) return;
  const wait = Math.max(300, (allItemsAt.get(AI_ALL) || 0) + ALL_ITEMS_GAP_MS - Date.now());
  allItemsTimer = setTimeout(() => { allItemsTimer = 0; allItemsFetch(project); }, wait);
}
/** Called as the Desk draws (deskCLowCols below): its rows fetched the first time it's shown, and again when its
 *  items change, so the lines' totals keep up (a fetch whose totals are the same draws nothing, so this can't loop). */
function allItemsWant(project, d) {
  if (!project) return;
  const sig = (d?.items || []).map((i) => `${i.id}:${i.state}:${i.updated}`).join(",");
  if (!allItemsRows.has(AI_ALL)) { if (Date.now() - (allItemsFailed.get(AI_ALL) || 0) > 30000) { allItemsSigs.set(project, sig); allItemsFetch(); } return; }
  if (sig !== allItemsSigs.get(project)) { allItemsSigs.set(project, sig); allItemsSoon(project); }
}
const allItemsFmt = (n) => Number(n || 0).toLocaleString("en-US");

// ---------- the lines at the end of the Desk's lists ----------

// The Desk's list foot (desk/c.js deskCList): Up next and Parked in the left column, Done today beside them, each
// ending with its line into All items. Here with those lines, so c.js stays its size.
function deskCLowCols(project, d, g, heldIds) {
  const queued = new Set(g.queued);
  const doneToday = deskB2DoneToday(d).filter((i) => !heldIds.has(i.id));
  // Where it stands, in words only (deskB2Status is html, escaped already).
  const said = (i) => deskB2Status(i)[0].replace(/<(?!\/?span\b)[^>]*>/g, "");
  const why = (i) => deskCWhy(i) || said(i);
  // Up next's rows under the heading of what they wait for (#1760), so each says no reason of its own; Parked's rows
  // say nothing under the number either: its heading already says "press Start to begin one".
  const qRow = deskQRow((i) => deskCLow(i, deskCUpLine(i, said))), lowRow = (i) => (queued.has(i) ? qRow(i) : deskCLow(i, i.state === "held" ? "" : why(i)));
  // Up next and Parked share the left column, one open at a time, as the Board's Starred and Recently answered do:
  // opening one folds the other (deskCLowFold slides it). Parked stays folded till you open it.
  // What you just added and isn't here yet (#940): "Adding…" at Up next's foot, where its item lands.
  const nq = g.queued, adding = deskQaPendingOf(project, d?.items), addN = adding.filter((p) => !p.failed).length;
  // Each ends with the line into All items, filtered to it, when there's more than it shows (#1024): the full list is
  // fetched the first time the Desk shows, for their counts.
  allItemsWant(project, d);
  const up = deskCDrawer("next", "UP NEXT", nq.length + addN, nq.length > 1 ? "drag to reorder" : "", deskCUpRows(nq, lowRow, adding.map(deskQaPendingRow).join("")), "Nothing up next.", deskCLowOpen() === "next", true, allItemsLine(project, "next", nq.length));
  const parked = g.held.length ? deskCDrawer("parked", "PARKED", g.held.length, "press Start to begin one", g.held.map(lowRow).join(""), "", deskCLowOpen() === "parked", true, allItemsLine(project, "parked", g.held.length)) : "";
  const done = deskCDrawer("done", "DONE TODAY", doneToday.length, "", doneToday.map((i) => deskCLow(i, esc(deskCDoneLine(i)))).join(""), "Nothing done today.", undefined, false, allItemsLine(project, "done", doneToday.length));
  return `<div class="dkn-low"><div class="dkn-lcol">${up}${parked}</div>${done}</div>`;
}

// ---------- Up next grouped by what it waits for (#1760, option C of the Up next mock) ----------

/** What an Up next item waits for, as its group: { key, labelHtml (escaped) }. Items waiting for the same thing share
 *  a key, so five waiting for one slot say it once. key "" for one Cue knows no wait for (it keeps its status line). */
function deskCUpGroup(i) {
  if (i.slot_wait) return { key: "slot", labelHtml: "Waiting for a free slot" };
  if (i.holder || i.start_failed || deskCopyWaits(i) || (i.route_failed && !i.next_for)) return { key: "", labelHtml: "" };
  if (i.giving_out) return { key: "giving", labelHtml: "Cue is giving these out" };
  // Its lead's question holds its turn (#2181): given out once you answer it.
  if (i.lead_asks) return { key: "lead_asks", labelHtml: "Waiting for your answer to the lead" };
  if (i.after) {
    const on = deskAfterName(i), checked = deskOf(i.project)?.lands?.set?.waits === "checked";
    return { key: `after:${i.after}`, labelHtml: on.startsWith("#") ? `After ${esc(on)} ${checked ? "is checked" : "lands"}` : `Waits for ${esc(on)}` };
  }
  if (i.machine_wait) return { key: `${i.machine_off ? "off" : "room"}:${i.machine_wait}`, labelHtml: `Waits for ${i.machine_off ? "" : "room on "}${esc(i.machine_wait)}` };
  if (i.next_for) {
    const to = deskHolderOf({ holder: i.next_for });
    return { key: `next:${i.next_for.sid || to}`, labelHtml: `Next for ${esc(to)}` };
  }
  return DESK_C_UP_NEW_OR_FREE(i.state === "new");
}
/** The group of an item nobody has picked up yet (`isNew`; a row you've just added waits under it too, deskCUpRows),
 *  or of one any free session can take. */
const DESK_C_UP_NEW_OR_FREE = (isNew) => (isNew ? { key: "new", labelHtml: "Not given out yet" } : { key: "free", labelHtml: "Waits for a free session" });
/** The line under an Up next row's number, its group's heading having said why it waits: only what's its own (the
 *  session it then goes to, when its fresh session starts), or, in no group, where it stands (`said`). */
function deskCUpLine(i, said) {
  const g = deskCUpGroup(i);
  if (!g.key) return deskCWhy(i) || said(i);
  const nf = i.next_for && !g.key.startsWith("next:") ? `then ${esc(deskHolderOf({ holder: i.next_for }))}` : "";
  const fresh = g.key.startsWith("next:") && i.fresh_at ? `a fresh session takes it at ${deskQHm(i.fresh_at)} if not` : "";
  return nf || fresh;
}
/** Up next's rows (`nq`, in queue order) under their groups' headings: the groups in the order their first row comes,
 *  rows in queue order within each. Each row carries its group (data-desk-qgrp), so a drag stays inside it
 *  (desk/list.js deskQMeasure). Rows in no group go first, without a heading. */
/** `addingHtml`: the rows you've just added ("Adding…", lead.js deskQaPendingRow), at the foot under "Not given out yet",
 *  the group a new item joins, so it takes the row's place without a jump. */
function deskCUpRows(nq, lowRow, addingHtml = "") {
  const groups = new Map();
  for (const i of nq) {
    const g = deskCUpGroup(i);
    if (!groups.has(g.key)) groups.set(g.key, { labelHtml: g.labelHtml, rows: [] });
    groups.get(g.key).rows.push(i);
  }
  const loose = groups.get("");
  groups.delete("");
  const tag = (i, key) => lowRow(i).replace("<div data-desk-qg", `<div data-desk-qgrp="${esc(key)}" data-desk-qg`);
  const out = loose ? loose.rows.map((i) => tag(i, "")) : [];
  for (const [key, g] of groups) out.push(`<div class="dkn-qgh">${g.labelHtml}</div>`, ...g.rows.map((i) => tag(i, key)));
  // Under "Not given out yet" when that's the last group; else that heading again over them.
  const newHeadHtml = [...groups.keys()].at(-1) === "new" ? "" : `<div class="dkn-qgh">${esc("Not given out yet")}</div>`;
  if (addingHtml) out.push(newHeadHtml + addingHtml);
  return out.join("");
}


/** Where each Desk list's line takes you: the filters the layer opens with. */
const ALL_ITEMS_FROM = {
  next: { state: ["queue"] },
  parked: { state: ["parked"] },
  done: { state: ["done"] },
  you: { state: ["you"] },
  working: { state: ["work"] },
  all: {},
};
/** "All 818 done →" at the end of list `key`, as the Board's Recently answered ends with All history →: only when
 *  Cue's full list has more of them than the list shows (`n`), so a list showing all it has ends on its rows. */
function allItemsLine(project, key, n) {
  const rows = aiRowsOf(project);
  const st = { next: "queue", parked: "parked", done: "done", you: "you", working: "work" }[key];
  if (!rows || !st) return "";
  const all = rows.filter((r) => aiStateOf(r) === st).length;
  if (all <= n) return "";
  const say = { next: "in the queue", parked: "parked", done: "done", you: "waiting on you", working: "in progress" }[key];
  return `<button class="link dkn-allln" data-desk-all-open="${key}">All ${allItemsFmt(all)} ${say} →</button>`;
}

// ---------- the filters ----------

/** Where an item stands, as the State filter has it. */
function aiStateOf(r) {
  // What waits on you as the Desk counts it (desk/desk.js deskWaits), a pushed item waiting for your release too (#1147).
  const live = r.project && r.id ? deskItem(r.project, r.id) : null;
  if (r.asks || deskToCheck(r) || (live && deskWaits(live))) return "you";
  if (r.state === "new" || r.state === "queued") return "queue";
  if (r.state === "held") return "parked";
  if (r.state === "done") return "done";
  // Paused, or stopped and waiting for a resume (#1775): the Desk's Paused band, not In progress. Cue's database keeps
  // them as working, so the Desk's live state says it, then the row's own.
  const st = live?.state || r.state;
  if (st === "paused" || st === "needs_resume") return "paused";
  return "work";
}
const AI_STATES = [["you", "Waiting on you"], ["work", "In progress"], ["paused", "Paused"], ["queue", "Queue"], ["parked", "Parked"], ["done", "Done"]];
const AI_KINDS = [["feature", "Feature"], ["bug", "Bug"], ["task", "Task"]];
/** A row's values in filter group `g` (it matches when one of them is picked). */
function aiVals(g, r) {
  if (g === "state") return [aiStateOf(r)];
  if (g === "kind") return [r.kind || "task"];
  if (g === "mach") return [r.machine || ""];
  if (g === "desk") return [r.project || ""];
  return r.from_loop ? ["any", `n:${r.from_loop_name || "a loop"}`] : ["hand"];
}
const AI_GROUPS = ["state", "kind", "mach", "desk", "loop"];

/** Monday 0:00 of the week `ms` is in (local time). */
/** `ms` moved on `n` calendar days (the same clock time, across a clock change too). */
function aiDays(ms, n) {
  const d = new Date(ms);
  d.setDate(d.getDate() + n);
  return d.getTime();
}
function aiWeek(ms) {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  d.setDate(d.getDate() - ((d.getDay() + 6) % 7));
  return d.getTime();
}
/** The last twelve weeks' Mondays, oldest first: the bars of Started by week. */
function aiWeekStarts() {
  const out = [], d = new Date(aiWeek(now()));
  for (let k = 0; k < ALL_ITEMS_WEEKS; k++) { out.unshift(d.getTime()); d.setDate(d.getDate() - 7); }
  return out;
}

/** The rows that pass the search and every filter but group `but` ("weeks" for the date range). */
function aiFilter(rows, but = "") {
  const q = (ai.q || "").trim().toLowerCase(), qn = q.replace(/^#/, "");
  const starts = ai.weeks ? aiWeekStarts() : null;
  const from = starts?.[ai.weeks[0]], to = starts ? aiDays(starts[ai.weeks[1]], 7) : 0;
  return rows.filter((r) => {
    if (q && !(String(r.id).startsWith(qn) || `${r.title} ${r.see || ""} ${r.from_loop_name || ""}`.toLowerCase().includes(q))) return false;
    if (ai.today && !(r.done_at && deskToday(r.done_at))) return false;
    if (starts && but !== "weeks") { const c = deskMs(r.created); if (c < from || c >= to) return false; }
    return AI_GROUPS.every((g) => g === but || !ai.pick[g].size || aiVals(g, r).some((v) => ai.pick[g].has(v)));
  });
}

// ---------- drawing ----------

/** Opens the layer on `project`'s items, filtered as Desk list `from` is (ALL_ITEMS_FROM). */
function allItemsOpen(project, from = "all") {
  if (!project) return;
  const f = ALL_ITEMS_FROM[from] || {};
  ai = { project, q: "", pick: { state: new Set(f.state || []), kind: new Set(), mach: new Set(), desk: new Set([project]), loop: new Set() }, weeks: null, today: !!f.today, open: "", shown: ALL_ITEMS_PAGE, back: document.activeElement };
  aiDraw(true);
  aiEl.querySelector(".ai-q")?.focus({ preventScroll: true });
  allItemsFetch();
}
function allItemsClose() {
  if (!ai) return;
  const back = ai.back;
  ai = null;
  aiEl?.remove();
  if (back?.isConnected) back.focus({ preventScroll: true });
}

/** The whole layer the first time (its search field stays as you type), then its counts, rail and rows. */
function aiDraw(fresh = false) {
  if (!ai) return;
  if (!aiEl) {
    aiEl = document.createElement("div");
    aiEl.className = "ai-scrim";
    aiEl.addEventListener("click", aiClick);
    aiEl.addEventListener("input", (e) => { if (e.target.matches(".ai-q")) { ai.q = e.target.value; aiReset(); } });
    aiEl.addEventListener("scroll", aiScrolled, true);
    aiEl.addEventListener("pointerdown", aiHistDown);
  }
  if (fresh || !aiEl.querySelector(".ai")) {
    aiEl.innerHTML = `<div class="ai" role="dialog" aria-modal="true" aria-label="All items">
      <header class="ai-head"><b class="ai-title">All items</b>
        <label class="ai-search"><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" aria-hidden="true"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg><input class="ai-q" type="search" placeholder="Search by title, #number, what you'll see or loop" aria-label="Search items" spellcheck="false" autocomplete="off"><kbd>⌘F</kbd></label>
        <span class="grow"></span><span class="ai-tags"></span><span class="ai-n"></span><button class="ai-chip" data-ai-clear>Clear</button><button class="dov-x" data-ai-close aria-label="Close">×</button></header>
      <div class="ai-main"><nav class="ai-rail" aria-label="Filters"></nav><section class="ai-list" aria-label="Items"></section></div></div>`;
  }
  if (!aiEl.isConnected) document.body.append(aiEl);
  aiDrawRail();
  aiDrawList();
}

/** Desk `p`'s name as the Desk shows it; one Cue no longer has, by what it was. */
const aiDeskName = (p) => ((state.desk?.projects || []).some((x) => x.project === p) ? deskName(deskOf(p)) : projLabel(p || "")) || "No Desk";
/** A filter's line: its name and count, lit when picked. */
const aiFacet = (g, v, label, n, on) => `<button class="ai-fr${on ? " on" : ""}" data-ai-f="${g}" data-v="${esc(v)}" aria-pressed="${on}"><span class="ai-fl">${esc(label)}</span><span class="ai-fm">${allItemsFmt(n)}</span></button>`;

function aiDrawRail() {
  const rows = allItemsRows.get(AI_ALL) || [];
  // Each group counted with every other group's filter on, so its numbers say what picking one would show.
  const counts = (g) => { const m = new Map(); for (const r of aiFilter(rows, g)) for (const v of aiVals(g, r)) m.set(v, (m.get(v) || 0) + 1); return m; };
  const group = (g, head, opts) => {
    const c = counts(g), on = ai.pick[g];
    // A group with only one choice says nothing: left out (a picked one stays, so it can be taken off).
    if (opts.length < 2 && !on.size) return "";
    return `<div class="ai-fh">${head}</div>${opts.map(([v, label]) => aiFacet(g, v, label, c.get(v) || 0, on.has(v))).join("")}`;
  };
  const seen = (g) => [...new Set(rows.flatMap((r) => aiVals(g, r)))];
  const machs = seen("mach").sort((a, b) => (a !== "") - (b !== "") || a.localeCompare(b)).map((m) => [m, m || "This Mac"]);
  const loops = seen("loop").filter((v) => v.startsWith("n:")).sort().map((v) => [v, v.slice(2)]);
  // Each Desk by its name, the one it was opened from first.
  const desks = seen("desk").map((p) => [p, aiDeskName(p)]).sort((a, b) => (b[0] === ai.project) - (a[0] === ai.project) || a[1].localeCompare(b[1]));
  const loopOpts = loops.length ? [["any", "Any loop"], ...loops, ["hand", "By hand"]] : [];
  aiEl.querySelector(".ai-rail").innerHTML = group("state", "State", AI_STATES) + group("kind", "Kind", AI_KINDS) + group("mach", "Machine", machs) + group("desk", "Desk", desks) + aiHist(rows) + group("loop", "From a loop", loopOpts);
}

/** Started · by week: a bar per week, its height the items started that week (with the other filters on); a click or a
 *  drag across bars picks those weeks, a click on the one picked takes it off. */
function aiHist(rows) {
  const starts = aiWeekStarts(), n = starts.map(() => 0), at = new Map(starts.map((s, k) => [s, k]));
  for (const r of aiFilter(rows, "weeks")) { const k = at.get(aiWeek(deskMs(r.created))); if (k != null) n[k]++; }
  const top = Math.max(1, ...n), w = ai.weeks;
  const bars = n.map((c, k) => `<button class="ai-bar${w && k >= w[0] && k <= w[1] ? " on" : ""}" data-ai-week="${k}" aria-label="Week of ${new Date(starts[k]).toLocaleDateString("en-US", { month: "short", day: "numeric" })}: ${c} started"><i style="height:${c ? Math.max(6, Math.round((c / top) * 100)) : 0}%"></i></button>`).join("");
  // A month's name under the first bar of each month.
  const months = starts.map((s, k) => { const m = new Date(aiDays(s, 6)).getMonth(); return k === 0 || m !== new Date(aiDays(starts[k - 1], 6)).getMonth() ? new Date(aiDays(s, 6)).toLocaleDateString("en-US", { month: "short" }) : ""; });
  const range = w ? `<span class="ai-hr">${aiRangeWord(starts, w)}</span>` : "";
  return `<div class="ai-fh">Started · by week${range}</div><div class="ai-hist" role="group" aria-label="Started by week">${bars}</div><div class="ai-hax">${months.map((m) => `<span>${m}</span>`).join("")}</div>`;
}
const aiDay = (ms, withMonth = true) => new Date(ms).toLocaleDateString("en-US", withMonth ? { month: "short", day: "numeric" } : { day: "numeric" });
/** "Nov 16 – 22", "Oct 26 – Nov 1": the days from a week's Monday to the Sunday of week `to`'s. */
function aiRangeWord(starts, [a, b]) {
  const from = starts[a], to = aiDays(starts[b], 6);
  return `${aiDay(from)} – ${aiDay(to, new Date(from).getMonth() !== new Date(to).getMonth())}`;
}

/** A length of time for a week's median: "52m", "1h 05m", "2d 3h". */
function aiLong(ms) {
  const m = Math.round(ms / 60000);
  if (m < 60) return `${Math.max(1, m)}m`;
  if (m < 1440) return `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
  return `${Math.floor(m / 1440)}d ${Math.floor((m % 1440) / 60)}h`;
}
/** A week's head: "This week", "Last week", then its days. */
function aiWeekWord(start) {
  const w = aiWeek(now());
  if (start === w) return "This week";
  if (start === aiWeek(aiDays(w, -1))) return "Last week";
  const end = aiDays(start, 6);
  return `${aiDay(start)} – ${aiDay(end, new Date(start).getMonth() !== new Date(end).getMonth())}${new Date(start).getFullYear() !== new Date(now()).getFullYear() ? `, ${new Date(start).getFullYear()}` : ""}`;
}
/** When it started, at the row's right: the time today, the day this week, else the date. */
function aiWhen(ms) {
  if (!ms) return "";
  if (deskToday(ms)) return new Date(ms).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }).replace(/\s?([AP])M$/, (_, x) => x.toLowerCase() + "m");
  if (ms >= aiWeek(now())) return new Date(ms).toLocaleDateString("en-US", { weekday: "short" });
  const y = new Date(ms).getFullYear() !== new Date(now()).getFullYear();
  return new Date(ms).toLocaleDateString("en-US", y ? { month: "short", day: "numeric", year: "numeric" } : { month: "short", day: "numeric" });
}

/** Its six steps (DESK_PROG_STEPS): a mark each (done, the one it's at, not reached) and how long each took, till the
 *  next one it reached (the last of a done item till it was done); the one an open item is at counts on, with "…".
 *  The steps' names are the list's header (aiLaneHead), once over every row, not under each mark (#1112). */
function aiLane(r) {
  const st = DESK_PROG_STEPS.map((_, k) => +(r.steps || [])[k] || 0), at = st.reduce((a, t, k) => (t ? k : a), -1);
  const open = r.state !== "done", t0 = now();
  return `<span class="ai-lane">${st.map((t, k) => {
    if (!t) return `<span class="no"><i></i><em></em></span>`;
    const next = st.slice(k + 1).find(Boolean) || (k === at && !open ? deskMs(r.done_at) : 0);
    const cur = k === at && open;
    const took = next > t ? deskProgDur(next - t) : cur ? `${deskProgDur(t0 - t)}…` : "";
    return `<span><i class="${cur ? (r.asks ? "a" : "w") : "f"}"></i><em>${took}</em></span>`;
  }).join("")}</span>`;
}
/** The step names once, over the rows' marks: the same columns as a row, its number, title and time left blank. */
const aiLaneHead = () => `<div class="ai-lr ai-lh" aria-hidden="true"><span></span><span></span><span class="ai-lane">${DESK_PROG_STEPS.map((s) => `<em>${s}</em>`).join("")}</span><span></span></div>`;

/** The session that holds it, if Cue still has it: the Desk's own item names it, else a session of that name. */
function aiSid(project, r) {
  const sid = deskHolderSid(deskItem(project, r.id));
  if (sid && sessionOf(sid)) return sid;
  return (r.holder && state.sessions.find((s) => s.name === r.holder)?.session_id) || "";
}

function aiRow(r) {
  const on = ai.open === r.id;
  // Its Desk too, unless only one Desk's items are shown.
  const desk = ai.pick.desk.size === 1 ? "" : aiDeskName(r.project);
  const sub = [desk, r.from_loop ? r.from_loop_name || "a loop" : "", r.machine || "This Mac", r.kind || "task"].filter(Boolean).join(" · ");
  const head = `<button class="ai-lr${on ? " on" : ""}" data-ai-row="${esc(r.id)}" aria-expanded="${on}"><span class="ai-id">#${esc(r.id)}</span><span class="ai-tt"><span class="ai-t">${esc(r.title)}</span><span class="ai-sub">${esc(sub)}</span></span>${aiLane(r)}<span class="ai-id ai-when">${aiWhen(deskMs(r.created))}</span></button>`;
  if (!on) return head;
  const back = r.sent_back ? ` · sent back ${r.sent_back === 1 ? "once" : `${r.sent_back} times`}` : "";
  const kv = [["You'll see", r.see], ["Done when", r.done_when], ["Session", r.holder ? r.holder + back : back.slice(3)]].filter(([, v]) => v).map(([k, v]) => `<span class="ai-k">${k}</span><span>${esc(v)}</span>`).join("");
  const onDesk = deskItem(r.project, r.id), sid = aiSid(r.project, r);
  const btns = (onDesk ? `<button class="btn primary" data-ai-desk="${esc(r.id)}" data-p="${esc(r.project)}">Open on the Desk</button>` : "") + (sid ? `<button class="btn" data-ai-chat="${esc(sid)}">Open its chat</button>` : "");
  return `<div class="ai-open">${head}<div class="ai-exp"><div class="ai-kv">${kv || `<span class="ai-k">Nothing more</span><span></span>`}</div>${btns ? `<div class="ai-btns">${btns}</div>` : ""}</div></div>`;
}

function aiDrawList() {
  const all = allItemsRows.get(AI_ALL);
  const rows = all ? aiFilter(all) : [];
  aiEl.querySelector(".ai-n").innerHTML = all ? `<b>${allItemsFmt(rows.length)}</b> of ${allItemsFmt(all.length)}` : "";
  aiEl.querySelector(".ai-tags").innerHTML = ai.today ? `<button class="ai-chip on" data-ai-today aria-label="Done today, take it off">Done today ×</button>` : "";
  const list = aiEl.querySelector(".ai-list");
  if (!all) {
    const failed = allItemsFailed.has(AI_ALL) && !allItemsLoading.has(AI_ALL);
    list.innerHTML = failed ? `<div class="ai-none">Couldn't load the items. <button class="ai-chip" data-ai-retry>Try again</button></div>` : `<div class="ai-none">Loading…</div>`;
    return;
  }
  if (!rows.length) { list.innerHTML = `<div class="ai-none">No items match.</div>`; return; }
  // Each week's count and median time from queued to done, over all its rows (not just the ones drawn yet).
  const weeks = new Map();
  for (const r of rows) {
    const w = aiWeek(deskMs(r.created)), x = weeks.get(w) || { n: 0, took: [] };
    x.n++;
    if (r.state === "done" && r.done_at && r.created) x.took.push(deskMs(r.done_at) - deskMs(r.created));
    weeks.set(w, x);
  }
  const median = (a) => { const s = [...a].sort((p, q) => p - q); return s[Math.floor((s.length - 1) / 2)]; };
  let html = aiLaneHead(), last = null;
  for (const r of rows.slice(0, ai.shown)) {
    const w = aiWeek(deskMs(r.created));
    if (w !== last) {
      const x = weeks.get(w);
      html += `<div class="ai-dh">${aiWeekWord(w)} <span>· ${allItemsFmt(x.n)}${x.took.length ? ` · median ${aiLong(median(x.took))} from queued to done` : ""}</span></div>`;
      last = w;
    }
    html += aiRow(r);
  }
  if (rows.length > ai.shown) html += `<div class="ai-none">${allItemsFmt(rows.length - ai.shown)} more below</div>`;
  list.innerHTML = html;
}

/** A filter changed: back to the first rows, at the top. */
function aiReset() {
  ai.shown = ALL_ITEMS_PAGE;
  ai.open = "";
  aiDrawRail();
  aiDrawList();
  const list = aiEl.querySelector(".ai-list");
  if (list) list.scrollTop = 0;
}
/** Near the end of the rows: the next page drawn under them. */
function aiScrolled(e) {
  const list = e.target;
  if (!ai || !list.matches?.(".ai-list") || list.scrollTop + list.clientHeight <= list.scrollHeight - 400) return;
  const total = aiFilter(allItemsRows.get(AI_ALL) || []).length;
  if (ai.shown < total && list.scrollTop + list.clientHeight > list.scrollHeight - 400) { ai.shown += ALL_ITEMS_PAGE; aiDrawList(); }
}

// ---------- clicks and keys ----------

function aiClick(e) {
  e.stopPropagation();
  if (e.target === aiEl || e.target.closest("[data-ai-close]")) return allItemsClose();
  const t = e.target.closest("[data-ai-f], [data-ai-clear], [data-ai-today], [data-ai-row], [data-ai-desk], [data-ai-chat], [data-ai-retry]");
  if (!t) return;
  if ("aiRetry" in t.dataset) { allItemsFailed.delete(AI_ALL); allItemsFetch(); aiDrawList(); return; }
  if (t.dataset.aiF) {
    const g = t.dataset.aiF, v = t.dataset.v, set = ai.pick[g];
    // State and Desk are one at a time: picking one takes the other off; the one picked, clicked again, takes it off.
    if (!set.delete(v)) { if (g === "state" || g === "desk") set.clear(); set.add(v); }
    aiReset();
    aiEl.querySelector(`[data-ai-f="${g}"][data-v="${CSS.escape(v)}"]`)?.focus({ preventScroll: true });
  } else if ("aiClear" in t.dataset) {
    for (const g of AI_GROUPS) ai.pick[g].clear();
    Object.assign(ai, { weeks: null, today: false, q: "" });
    const q = aiEl.querySelector(".ai-q");
    if (q) q.value = "";
    aiReset();
  } else if ("aiToday" in t.dataset) {
    ai.today = false;
    aiReset();
  } else if (t.dataset.aiRow) {
    // In place: it opens under itself, the rows around it stay put; one open at a time.
    ai.open = ai.open === t.dataset.aiRow ? "" : t.dataset.aiRow;
    const list = aiEl.querySelector(".ai-list"), top = list.scrollTop;
    aiDrawList();
    list.scrollTop = top;
    aiEl.querySelector(`[data-ai-row="${CSS.escape(t.dataset.aiRow)}"]`)?.focus({ preventScroll: true });
  } else if (t.dataset.aiDesk) {
    // As a click on its row on the Desk does (desk/act.js deskItem).
    const id = t.dataset.aiDesk, project = t.dataset.p || ai.project;
    allItemsClose();
    if (deskSelection() !== project) deskSelect(project);
    deskShow({ kind: "item", id });
  } else if (t.dataset.aiChat) {
    const sid = t.dataset.aiChat;
    allItemsClose();
    deskShow({ kind: "chat", sid });
  }
}

/** A press on a week's bar starts picking weeks; moving across bars takes them in; letting go sets them. A click on
 *  the only week picked takes it off. */
function aiHistDown(e) {
  const bar = e.target.closest?.("[data-ai-week]");
  if (!ai || !bar || e.button !== 0) return;
  e.preventDefault();
  const from = +bar.dataset.aiWeek, was = ai.weeks;
  let to = from;
  const lit = () => { const [a, b] = [Math.min(from, to), Math.max(from, to)]; for (const el of aiEl.querySelectorAll("[data-ai-week]")) el.classList.toggle("on", +el.dataset.aiWeek >= a && +el.dataset.aiWeek <= b); };
  lit();
  const move = (ev) => { const over = document.elementFromPoint(ev.clientX, ev.clientY)?.closest?.("[data-ai-week]"); if (over && +over.dataset.aiWeek !== to) { to = +over.dataset.aiWeek; lit(); } };
  const up = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", up);
    const pick = [Math.min(from, to), Math.max(from, to)];
    ai.weeks = was && was[0] === pick[0] && was[1] === pick[1] && from === to ? null : pick;
    aiReset();
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", up);
}

/** While it's open it takes every key before the page under it does (app/keys.js KEY_FIRST): Esc closes it, ⌘F goes
 *  to its search; typing in its search still types. */
function allItemsKey(e) {
  if (!ai) return false;
  if (e.key === "Escape") { e.preventDefault(); allItemsClose(); }
  else if (e.key === "f" && e.metaKey && !e.altKey && !e.ctrlKey) { e.preventDefault(); const q = aiEl.querySelector(".ai-q"); q?.focus(); q?.select(); }
  else if ((e.key === "Enter" || e.key === " ") && e.target.matches?.("[data-ai-week]")) { e.preventDefault(); const k = +e.target.dataset.aiWeek; ai.weeks = ai.weeks?.[0] === k && ai.weeks[1] === k ? null : [k, k]; aiReset(); }
  return true;
}

deskClicks({
  // The line at the end of a Desk list: All items, filtered to that list.
  deskAllOpen: (el) => allItemsOpen(deskSelection(), el.dataset.deskAllOpen),
});
