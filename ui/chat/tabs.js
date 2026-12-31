"use strict";
// One tab row for every chat (steps 1 and 2 of docs/chat-surfaces-inventory.md). A surface lists the tabs it shows by
// id; the registry below says, per id, the tab's word, its count beside it and the page it opens. The Desk's session
// and item pages draw their row with it (desk/c.js deskCSessChat), and the Board's session pane (extensions.js
// sessTabsOf: Chat, Activity, Decisions, Agents, Scripts, Files, extensions), a crew member's page (desk/c.js deskCCrewPage: Chat,
// Activity, Decisions, Files) and the Desk lead's (desk/view.js deskRightChat: Chat, Decisions, Activity, Agents, Scripts, Away;
// step 3). The Desk's session and item pages show the Board's order (step 4): Chat, Activity, Decisions (step 5: the
// session's own calls, chatTabSessCalls), Agents, Scripts, Files.
// Loaded by the main window and the mini one alike: every top-level name here starts with "chatTab" or "CHAT_TAB".

/** Each chat's open tab by its key (a session's id on the Desk; a crew member's "crew:<lead>:<agent>"; a session on
 *  the Board, chatTabBoardKey): the first of its list unless you picked another. */
const chatTabOf = new Map();
/** The Desk lead's key: its open tab ("lead" its Chat, "decisions", "moves" its Activity, "away"), one for every Desk.
 *  desk/desk.js `deskTab` reads and sets it. */
const CHAT_TAB_LEAD = "desk:lead";

/** The Board's key for session `sid`'s open tab: its own, so a tab picked on the Desk's page of it doesn't move the
 *  Board's (and back). */
const chatTabBoardKey = (sid) => `board:${sid}`;
/** The tab session `sid` shows on the Board: "activity", "agents", "scripts", "files" or "ext:<name>"; "" for its
 *  Chat, which is nothing set. */
const chatTabOnBoard = (sid) => (sid && chatTabOf.get(chatTabBoardKey(sid))) || "";
/** Opens tab `id` for session `sid` on the Board; "" (or "chat") its Chat, by setting nothing. */
function chatTabSetBoard(sid, id) {
  if (!id || id === "chat") chatTabOf.delete(chatTabBoardKey(sid));
  else chatTabOf.set(chatTabBoardKey(sid), id);
}

/** The tabs a chat can show, by id. Each one: `label(c)`, its word; `count(c)`, a number or word drawn after it ("" or
 *  null for none), or `badge(c)`, the HTML drawn after it instead (a live dot and a count); `page(c)`, the HTML of its
 *  page. `c` is what the surface passes (chatTabs' `ctx`): the Desk's `{ sid, s, d, item }`, the Board's `{ sid }`. A
 *  surface can stand in its own `page` (or label, count) for a tab by listing it as an object, `{ id, page }`, as
 *  every surface does for Chat, whose page is its own chat. */
const CHAT_TABS = {
  chat: { label: () => "Chat", page: () => "" },
  // What it changed (step 9): the Board's Files page (diff.js), git's sections, then on a Desk chat each item it worked
  // on with that item's files (chatTabFilesFor). Always in the row: its count as the Board's (what's not committed,
  // once read), none while there are none. Drawing the count asks for the page (diff.js diffWant), so it reads before
  // it's opened. The Board's row and a crew member's page stand in their own count (extensions.js, desk/c.js).
  files: {
    label: () => "Files",
    count: (c) => { const t = c.files || chatTabFilesFor(c); diffWant(t); return diffTabs.get(t.member ? t.key : c.sid)?.badge || ""; },
    // Its slot: diff.js placeDiff puts the one page in it after each draw.
    page: () => `<div class="dv-slot" data-diff-slot></div>`,
  },
  // Activity (#789): the Desk's moves on the item open (or, a session opened on its own, those in its chat and Cue's
  // messages to it), which its chat no longer shows. Its scroll is kept per session and item.
  activity: {
    label: () => "Activity",
    page: (c) => {
      const rows = c.item ? deskItemActivity(c.d, c.item) : deskSessActivity(c.sid, c.d);
      // An item's doing now, how it went and how it lands at its top (#1788: no longer under its header).
      const aboutHtml = c.item ? deskCAboutHtml(c.item) : "";
      return `<div class="dk-pane dk-moves dkn-sact" data-scroll-key="sact:${esc(c.sid)}:${esc(c.item?.id || "")}">${aboutHtml}${rows.length ? rows.map((r) => deskActRowHtml(r, c.d)).join("") : `<div class="dk-quiet">Nothing yet.</div>`}</div>`;
    },
  },
  // Agents: every agent of the session, any kind, grouped by who started it (background.js, agents.js agentsPage). A
  // live dot and how many aren't done (asking you, a review waiting, at work) while any aren't.
  agents: {
    label: () => "Agents",
    badge: (c) => { const n = bgUndone(c.sid); return n ? `<span class="stab-n"><span class="dot-live"></span>${n}</span>` : ""; },
    page: (c) => bgPage(c.sid, "agents"),
  },
  // Scripts: the shell commands it ran in the background. A live dot and how many run; none running and one failed
  // since its turn ended: red "1 failed" (#867).
  scripts: {
    label: () => "Scripts",
    badge: (c) => { const { r, f } = bgScriptCounts(c.sid); return r ? `<span class="stab-n"><span class="dot-live"></span>${r}</span>` : f ? `<span class="stab-n bad">${f} failed</span>` : ""; },
    page: (c) => bgPage(c.sid, "scripts"),
  },
  // Decisions: the judgment calls (DECIDED lines) worth your look; no count after the word (#1090). Where the calls come from is the surface's `c.calls(c)`, the Desk's own (`c.d`) when it has none:
  // a session's chat passes chatTabSessCalls, its own calls and its crew's (step 5), listed by its own key.
  decisions: {
    label: () => "Decisions",
    page: (c) => (c.calls
      ? `<div class="chat-decs" data-chat-decs>${deskDecisions(c.d, chatTabCalls(c), { key: `sess:${c.sid}:${c.item?.id || ""}`, empty: "No decisions in this session yet." })}</div>`
      : deskDecisions(c.d, chatTabCalls(c))),
  },
  // Away: what happened each time Away was on (desk/away.js deskAwayLog).
  away: { label: () => "Away", page: (c) => deskAwayLog(c.d) },
};
/** What a Desk session's Files page is for (diff.js dvDeskWant): its session, its scroll kept by session, and a section
 *  per item it worked on (desk/c.js deskCSessTasks, newest first): "#id · title" with the files that item changed (its
 *  commit's, or so far: desk.js deskDiffRead), till they're read the files it says it's on. */
const chatTabFilesFor = (c) => ({
  key: `files:${c.sid}`, sid: c.sid, desk: true,
  items: () => (c.d ? deskCSessTasks(c.d, c.sid) : []).map((i) => {
    const names = deskCFilesOn(i), files = names.length || i.state === "working" ? deskDiffRead(i) : [];
    return { head: `${deskNum(i)} · ${i.title || ""}`, files, names: files?.length ? [] : names, cwd: deskItemFolder(i) || "" };
  }),
});
/** Tab `id` (Decisions, Agents or Scripts) on a Desk chat: the registry's page in the Desk's own pane (.dk-pane, its
 *  scroll kept by session and tab), as Files and Activity are there; a short page fills it, so the box stays at the
 *  foot (#1149). */
const chatTabDeskPane = (id) => ({ id, page: (c) => `<div class="dk-pane dkn-sbg" data-scroll-key="sbg:${esc(c.sid)}:${id}">${CHAT_TABS[id].page(c)}</div>` });
/** The judgment calls tab Decisions lists for `c`: the surface's own (`c.calls`), else Desk `c.d`'s open ones. */
const chatTabCalls = (c) => (c.calls ? c.calls(c) : deskOpenCalls(c.d)) || [];
/** A session's chat's calls for its Decisions tab (`c`: { sid, d: its Desk or null, item: the item open or null }),
 *  newest first, each as a Desk call (desk/page.js deskLog draws them). Its own DECIDED lines and its crew's are its
 *  crew log's "decided" entries, the rows its chat shows with Undo this (team.js crewDecidedRows): each keeps `crew`
 *  ({ sid, id }), so its Undo is that one (crew_go_back), and from the Desk's twin of it (the same words) whether
 *  it's minor (housekeeping, or its item is over) and its item. Then the Desk's calls this session made that its log
 *  hasn't (desk_undo, as on the Desk's list). An item's chat: that item's calls only. */
function chatTabSessCalls(c) {
  const sid = c.sid, s = sessionOf(sid);
  const words = (t) => String(t || "").trim().replace(/[.\s]+$/, "").toLowerCase();
  const desk = c.d ? deskOpenCalls(c.d).filter((x) => x.sid === sid || (c.item && x.item_id === c.item.id)) : [];
  const name = s ? nameOf(sid, s.project) : sid;
  const log = (s?.crew_log || []).filter((x) => x.kind === "decided").map((x) => {
    const twin = desk.find((y) => words(y.text) === words(x.what));
    const asked = x.back === "asked" || crewBackAsked.has(`${sid}|${x.id}`);
    return { id: `cd:${sid}:${x.id}`, crew: { sid, id: x.id }, by: x.who === "lead" ? name : x.who, text: x.what || "", why: x.why || "",
      at: x.at_ms || 0, call: true, minor: !!twin?.minor, item_id: twin?.item_id || "", undo: asked ? "asked" : "can" };
  });
  const logged = (y) => log.find((x) => words(x.text) === words(y.text));
  const out = c.item ? desk.filter((y) => y.item_id === c.item.id).map((y) => logged(y) || y) : [...log, ...desk.filter((y) => y.sid === sid && !logged(y))];
  return out.sort((a, b) => deskMs(b.at) - deskMs(a.at));
}

/** How a surface's row and buttons look, and what a click on one goes by. The Desk's (the default): .dkn-stab beside
 *  .stab, a click by `data-desk-c-stab` (desk/c.js deskCStab). The Board's: .stab, a click by the tab's own `attr`
 *  (`data-bg-tab`, background.js; `data-stab`, extensions.js), for session `c.sid`. */
const CHAT_TAB_LOOKS = {
  // The Desk lead's row (desk/view.js deskRightChat): .dk-tab buttons in .dk-tabs.dk-ptabs, a click by `data-desk-tab`
  // (desk/act.js), the count bare after the word.
  lead: {
    row: "dk-tabs dk-ptabs",
    trk: "",
    btn: (key, t, on) => `class="dk-tab ${on ? "on" : ""}" data-desk-tab="${esc(t.id)}" aria-pressed="${on}"`,
    count: (n) => (n ? `<span class="n">${esc(String(n))}</span>` : ""),
  },
  desk: {
    row: "dkn-stabs stabs",
    btn: (key, t, on) => `class="dkn-stab stab${on ? " on" : ""}" role="tab" aria-selected="${on}" data-desk-c-stab="${esc(t.id)}" data-sid="${esc(key)}"`,
  },
  // A crew member's view (chat/helpers.js agentTabs, #1149): a session page's .stab row, a click by `data-ag-tab`.
  agent: {
    row: "stabs ag-stabs",
    btn: (key, t, on) => `class="stab${on ? " on" : ""}" role="tab" aria-selected="${on}" data-ag-tab="${esc(t.id)}" data-ag-key="${esc(key)}"`,
  },
  board: {
    row: "stabs",
    btn: (key, t, on, c) => `class="stab ${on ? "on" : ""}" ${t.attr} data-sid="${esc(c.sid)}"`,
  },
};

/** The tab `t` (a registry entry with the surface's own parts over it) as a button in the row, in `look`
 *  (CHAT_TAB_LOOKS). The Desk's classes are the one row's (.stab) beside its old ones (.dkn-stab), which specs and
 *  styles still name. */
function chatTabBtn(key, t, on, ctx, look = CHAT_TAB_LOOKS.desk) {
  const n = t.badge ? null : t.count?.(ctx);
  const count = t.badge ? t.badge(ctx) : look.count ? look.count(n) : n == null || n === "" ? "" : ` <span class="n stab-n">${esc(String(n))}</span>`;
  return `<button ${look.btn(key, t, on, ctx)}>${esc(t.label(ctx))}${count}</button>`;
}

/** Chat `key`'s tab row from `list` (ids, or `{ id, ...parts }` to stand in a surface's own page or word; `as`, the
 *  registry entry it's built on when its id is the surface's own, as the lead's "lead" is Chat), with `ctx` handed to
 *  each tab's parts. `opts`: `look`, the surface's (CHAT_TAB_LOOKS: "desk", the default, "board" or "lead");
 *  `after`, HTML in the row after the tabs. Gives the open tab's id, the row's HTML and `page()`, which builds the open
 *  tab's page only when asked (a closed tab's page is never built). */
function chatTabs(key, list, ctx = {}, opts = {}) {
  const look = CHAT_TAB_LOOKS[opts.look || "desk"];
  const tabs = list.map((x) => (typeof x === "string" ? { id: x } : x)).map((x) => ({ ...CHAT_TABS[x.as || x.id], ...x }));
  const want = chatTabOf.get(key), open = tabs.find((t) => t.id === want) || tabs[0];
  const row = `<div class="${look.row}"><span class="tabtrk"${look.trk ?? ` role="tablist"`}>${tabs.map((t) => chatTabBtn(key, t, t === open, ctx, look)).join("")}</span>${opts.after || ""}</div>`;
  return { id: open.id, row, page: () => open.page(ctx) };
}
