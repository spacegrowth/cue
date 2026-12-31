// Cue UI chat — /mcp (or ⋯ → MCP servers…) in a hosted Claude Code session: its MCP servers as Claude Code has them
// right now (mcp_live), and what Claude Code's own /mcp screen does to them, done from here (mcp_act): sign in,
// reconnect, turn on or off (at once: nothing restarts), sign out. src-tauri/src/ipc/mcp_live.rs asks Claude Code.
// Signing in opens the server's page in your browser; a session on another machine asks for the address the browser
// ended on (mcp_signed_in) when Cue can't catch it here itself (ipc/mcp_catch.rs). A server's state is asked again every few seconds while a sign-in is under way.
// The list is one line a server (state dot, name, claude.ai tag, tools, a switch); tapping a line opens its tools and
// what can be done to it. claude.ai connectors never signed in to fold into one "N more from claude.ai" line.
// On another machine, the servers this Mac has for the project that aren't there come last, each with what's missing
// and, where Cue can, Set it up there (mcp_set_up: the session restarts with it).
// A Pi session's list is the same (#1712): Cue's Pi extension runs the servers Claude Code would and says their state
// (src-tauri/src/ipc/mcp_pi.rs). It turns them on or off, reconnects them, and signs in to and out of them itself
// (#1714: its own OAuth, its tokens Pi's own): Sign in opens its link, as Claude Code's does.
// A hosted Codex's is its app server's (src-tauri/src/ipc/mcp_codex.rs): sign in, reconnect, on or off.
/** Who answers for a session's servers, in the panel's words. */
const mcplWho = (sid) => (isPiMcp(sid) ? "Pi" : isCodexMcp(sid) ? "Codex" : "Claude Code");
const mcplCache = new Map();   // sid → { data, err, loading, at }
const mcplBusy = new Map();    // "<sid>|<server>": { act, since }: something asked of it, not yet answered
// #1530: a change on another machine can take a while, or not happen. While it's under way its line says what and
// for how long; one that wasn't done says why and what to do, under its line; a server turned on is asked about
// again while it's connecting, so it never sits at "connecting…" until the panel is opened again.
const mcplFail = new Map();    // "<sid>|<server>": why its last change wasn't done
const mcplWatch = new Map();   // "<sid>|<server>": { act, since, until } while it connects after being turned on
const MCPL_GIVE_UP = 65000, MCPL_CONNECT_WAIT = 60000;
const MCPL_DOING = { off: "turning off", on: "turning on", reconnect: "reconnecting", "sign-in": "asking for its sign-in link", "sign-out": "signing out", pasted: "finishing sign-in", setup: "setting it up" };
const mcplSecs = (since) => Math.floor((now() - since) / 1000);
/** "turning off…", then with the seconds it's taken, then "still turning off · 25s". */
function mcplBusyWord(b) {
  const s = mcplSecs(b.since), w = MCPL_DOING[b.act] || "working";
  return s >= 20 ? `still ${w} · ${s}s` : s >= 2 ? `${w}… ${s}s` : `${w}…`;
}
/** While something is under way, the panel is drawn again each second so its time moves. */
let mcplTick = 0;
function mcplTicking() {
  if (mcplTick || (!mcplBusy.size && !mcplWatch.size)) return;
  mcplTick = setInterval(() => {
    if (!mcplBusy.size && !mcplWatch.size) { clearInterval(mcplTick); mcplTick = 0; return; }
    if (mcpPicking) renderMain();
  }, 1000);
}
const mcplSigning = new Map(); // "<sid>|<server>": { url, paste, typed, until } while a sign-in is under way
const mcplOpen = new Set();    // "<sid>|<server>": its line opened (tools and buttons)
const mcplUnfolded = new Set(); // sid: its "N more from claude.ai" line opened
let mcplPasteN = 0;
const MCPL_SIGN_WAIT = 180000, MCPL_POLL = 2500;
const mcplKey = (sid, name) => `${sid}|${name}`;

const MCPL_FRESH = 30000;
/** Ask Claude Code again (`ifOld`: only when what's here is older than MCPL_FRESH). Asked while an ask is under way
 *  (one that started before a change, and so may answer with what was there before it), it's asked again after. */
function mcplLoad(sid, ifOld = false) {
  const c = mcplCache.get(sid) || mcplCache.set(sid, { data: null, err: "", loading: false, at: 0 }).get(sid);
  if (c.loading) { if (!ifOld) c.again = true; return; }
  if (ifOld && now() - c.at < MCPL_FRESH) return;
  c.loading = true; c.again = false;
  // The open list starts a session at rest to ask it (#2070); the ⋯ menu's count (`ifOld`) doesn't.
  if (!ifOld && /^it's paused/.test(c.err)) { c.err = ""; c.data = null; c.starting = true; }
  invoke("mcp_live", { sessionId: sid, start: !ifOld }).then((v) => { c.data = v; c.err = ""; }, (x) => { c.err = String(x || "couldn't ask it"); })
    .finally(() => { c.loading = false; c.at = now(); if (c.again) return mcplLoad(sid); c.starting = false; mcplSettleSignIns(sid); renderMain(); });
}

/** Whether it's asked again by itself: its session just started and may not have listed all it has (`filling`: a
 *  machine's claude.ai connectors come seconds later), or a server is still connecting (for a while, then left). */
function mcplStillConnecting(sid, servers) {
  const c = mcplCache.get(sid);
  if (c?.data?.filling) return true;
  if (!servers.some((m) => m.status === "pending")) { if (c) c.connecting = 0; return false; }
  c.connecting ||= now();
  return now() - c.connecting < MCPL_CONNECT_WAIT;
}

/** A reason in a few words: its first line, cut. */
const mcplShort = (why) => { const t = String(why || "").split("\n")[0].trim(); return t.length > 120 ? `${t.slice(0, 119)}…` : t; };
/** Why a server you turned on (or reconnected) isn't working, or "" when it is. */
function mcplNotWorking(status, error) {
  if (status === "needs-auth") return "It's on, but needs sign-in: Sign in";
  if (status === "failed") return `It's on, but didn't connect${mcplShort(error) ? `: ${mcplShort(error)}` : ""}`;
  return "";
}

/** A sign-in is over once its server is connected (or it's been waited on long enough), and a server turned on once
 *  it isn't connecting any more (or it's been waited on long enough: then it says so); while either is under way, ask
 *  again shortly. */
function mcplSettleSignIns(sid) {
  const servers = mcplCache.get(sid)?.data?.servers || [];
  const find = (k) => servers.find((x) => mcplKey(sid, x.name) === k);
  let waiting = mcplStillConnecting(sid, servers);
  // Working after all (signed in elsewhere, or it came up late): why it wasn't goes.
  for (const m of servers) if (m.status === "connected" && /^It's on, but/.test(mcplFail.get(mcplKey(sid, m.name)) || "")) mcplFail.delete(mcplKey(sid, m.name));
  for (const [k, s] of mcplSigning) {
    if (!k.startsWith(`${sid}|`)) continue;
    const m = find(k);
    if (m?.status === "connected" || now() > s.until) mcplSigning.delete(k);
    else waiting = true;
  }
  for (const [k, w] of mcplWatch) {
    if (!k.startsWith(`${sid}|`)) continue;
    const m = find(k);
    if (m?.status === "pending" && now() <= w.until) { waiting = true; continue; }
    const why = mcplNotWorking(m?.status, m?.error);
    if (why) mcplFail.set(k, why);
    if (m?.status === "pending") mcplFail.set(k, `Still connecting after ${mcplSecs(w.since)} s. Refresh to look again; if it stays, open it and Reconnect`);
    mcplWatch.delete(k);
  }
  if (waiting) setTimeout(() => { if (moreFor === sid && mcpPicking) mcplLoad(sid); }, MCPL_POLL);
}

/** A server's state in a word or two, and its tone (the dot's colour). */
const MCPL_STATES = { connected: ["connected", "ok"], disabled: ["off", "off"], "needs-auth": ["needs sign-in", "warn"], failed: ["didn't connect", "bad"], pending: ["connecting…", ""] };
const mcplState = (m) => MCPL_STATES[m.status] || [m.status || "unknown", ""];

/** Why a server that's on has no tools to list. */
function mcplNoTools(m) {
  if (m.status === "needs-auth") return "It needs sign-in";
  return m.status === "failed" ? "It didn't connect" : `It's ${mcplState(m)[0]}`;
}

/** A claude.ai connector (comes with your claude.ai account, in every folder): its name without "claude.ai ". */
const mcplClaudeAi = (m) => m.scope === "claudeai" || /^claude\.ai /.test(m.name || "");
const mcplName = (m) => m.title || (mcplClaudeAi(m) ? m.name.replace(/^claude\.ai /, "") : m.name);
/** Folded away: a claude.ai connector never signed in to (and not being signed in to now). */
const mcplFolds = (sid, m) => mcplClaudeAi(m) && m.status === "needs-auth" && !mcplSigning.has(mcplKey(sid, m.name)) && !mcplBusy.has(mcplKey(sid, m.name)) && !mcplFail.has(mcplKey(sid, m.name));

/** "3 connected · 1 off · 5 need sign-in": every server once, so the numbers add up to the total. */
function mcplSummary(servers) {
  const n = new Map();
  for (const m of servers) { const w = mcplState(m)[0]; n.set(w, (n.get(w) || 0) + 1); }
  const order = ["connected", "off", "needs sign-in", "didn't connect", "connecting…"];
  return [...n].sort(([a], [b]) => (order.indexOf(a) + 1 || 99) - (order.indexOf(b) + 1 || 99)).map(([w, c]) => `${c} ${(c > 1 ? w.replace(/^needs/, "need") : w).replace("…", "")}`);
}

/** One server's line: state dot, name, claude.ai tag, tools or state, a switch; opened, its tools and buttons. */
function mcplRowHtml(sid, m) {
  const k = mcplKey(sid, m.name), busy = mcplBusy.get(k), signing = mcplSigning.get(k), watch = mcplWatch.get(k), fail = mcplFail.get(k);
  const [word, tone] = mcplState(m);
  const on = m.status !== "disabled", tools = m.tools || [];
  const open = mcplOpen.has(k) || !!signing?.paste;
  const attrHtml =`data-sid="${esc(sid)}" data-name="${esc(m.name)}"`;
  const btn = (act, label) => `<button class="btn small mcpl-btn" data-mcpl="${act}" ${attrHtml} ${busy ? "disabled" : ""}>${label}</button>`;
  const meta = busy ? mcplBusyWord(busy) : signing ? "finish signing in…" : watch && m.status === "pending" ? `${watch.act === "on" ? "turning on…" : "connecting…"} ${mcplSecs(watch.since)}s` : m.status === "connected" ? `${tools.length} tool${tools.length === 1 ? "" : "s"}` : word;
  // Not signed in: Sign in on the line itself, so a connector unfolded from the claude.ai line is one tap from it.
  const signInHtml = on && m.status === "needs-auth" && !busy ? btn("sign-in", signing ? "Sign in again" : "Sign in") : "";
  const metaHtml = signInHtml && !signing ? `<span class="grow"></span>` : `<span class="mcpl-meta ${signing ? "warn" : ""}">${esc(meta)}</span>`;
  const swHtml =`<button class="toggle mcpl-sw${on ? " on" : ""}" role="switch" aria-checked="${on ? "true" : "false"}" aria-label="${esc(mcplName(m))}" data-mcpl="${on ? "off" : "on"}" ${attrHtml} ${busy ? "disabled" : ""}><span></span></button>`;
  const lineHtml =`<div class="mcpl-row${open ? " open" : ""}" role="button" tabindex="0" aria-expanded="${open ? "true" : "false"}" data-mcpl="open" ${attrHtml}><span class="mcpl-dot ${tone}"></span><span class="mcpl-nm${on ? "" : " off"}">${esc(mcplName(m))}</span>${mcplClaudeAi(m) ? `<span class="mcpl-src">claude.ai</span>` : ""}${metaHtml}${signInHtml}${swHtml}</div>`;
  const failHtml = fail && !busy ? `<div class="mcpl-fail"><span>${esc(fail)}</span></div>` : "";
  if (!open) return `${lineHtml}${failHtml}`;
  const acts = busy || !on ? ""
    : m.status === "failed" ? btn("reconnect", "Reconnect")
    : m.status === "connected" ? `${btn("reconnect", "Reconnect")}${m.can_sign_out ? btn("sign-out", "Sign out") : ""}` : "";
  const why = (m.status === "failed" || m.status === "needs-auth") && m.error ?`<div class="mcpl-why">${esc(m.error)}</div>` : "";
  const list = tools.length ? `<div class="mcpl-tools">${tools.map((t) => `<span>${esc(t)}</span>`).join("")}</div>` : "";
  const paste = signing?.paste ? `<div class="mcpl-paste"><input id="mcpl-paste-${signing.n}" data-mcpl-paste="${esc(k)}" placeholder="The address your browser ended on" value="${esc(signing.typed || "")}"/><button class="btn small primary mcpl-btn" data-mcpl="pasted" ${attrHtml} ${busy || !signing.typed ? "disabled" : ""}>Done</button></div>` : "";
  const noneHtml =!why && !list && !acts && !paste ? `<div class="mcpl-none">${on ? `${esc(mcplNoTools(m))}; no tools yet.` : "Off. The switch turns it on."}</div>` : "";
  return `${lineHtml}${failHtml}<div class="mcpl-detail">${why}${list}${acts ? `<div class="mcpl-acts">${acts}</div>` : ""}${paste}${noneHtml}</div>`;
}

/** The claude.ai connectors never signed in to, as one line; opened, each of them. */
function mcplFoldHtml(sid, folded) {
  if (!folded.length) return "";
  const open = mcplUnfolded.has(sid);
  const names = folded.map(mcplName).join(", ");
  const lineHtml =`<div class="mcpl-fold" role="button" tabindex="0" aria-expanded="${open ? "true" : "false"}" data-mcpl="fold" data-sid="${esc(sid)}"><span class="mcpl-chev">${open ? "▾" : "▸"}</span><b>${folded.length} more from claude.ai</b><span class="mcpl-fw">not signed in: ${esc(names)}</span></div>`;
  return open ? `${lineHtml}${folded.map((m) => mcplRowHtml(sid, m)).join("")}` : lineHtml;
}

/** The servers this Mac has that the session's machine doesn't: what's missing, and Set it up there where Cue can. */
function mcplMissingHtml(sid, missing) {
  return missing.map((m) => {
    const k = mcplKey(sid, m.name), busy = mcplBusy.get(k), fail = mcplFail.get(k);
    const setUpHtml = busy ? `<span class="mcpl-meta">${esc(mcplBusyWord(busy))}</span>`
      : m.can ? `<span class="grow"></span><button class="btn small mcpl-btn" data-mcpl="setup" data-sid="${esc(sid)}" data-name="${esc(m.name)}">Set it up there</button>` : "";
    const why = fail || (m.can ? `${m.why}. Setting it up restarts this session` : m.why);
    return `<div class="mcpl-row mcpl-miss"><span class="mcpl-dot off"></span><span class="mcpl-nm off">${esc(m.name)}</span>${setUpHtml}</div><div class="mcpl-fail${fail ? "" : " quiet"}"><span>${esc(why)}</span></div>`;
  }).join("");
}
/** Set `name` up on `sid`'s machine: its session starts again with it, or has it from its next start mid-turn. */
async function mcplSetUp(sid, name) {
  const k = mcplKey(sid, name);
  mcplFail.delete(k);
  mcplBusy.set(k, { act: "setup", since: now() });
  mcplTicking();
  renderMain();
  try { if (!(await invoke("mcp_set_up", { sessionId: sid, server: name }))) mcplFail.set(k, "It's set up there. Restart session when this turn ends to use it"); }
  catch (x) { mcplFail.set(k, String(x?.message || x)); }
  mcplBusy.delete(k);
  mcplLoad(sid);
}

/** ⋯ → MCP servers…: how many it has, and how many are in each state (they add up to the total). */
function mcplItem(sid) {
  mcplLoad(sid, true);
  const servers = mcplCache.get(sid)?.data?.servers;
  const label = servers ? ["MCP servers", String(servers.length), ...mcplSummary(servers)].join(" · ") : "MCP servers…";
  return `<button data-mcp-ask="${esc(sid)}">${esc(label)}<span>Sign in, reconnect, turn on or off${isCodexMcp(sid) ? " for this session: a switch restarts it on the same conversation" : ": nothing restarts"}</span></button>`;
}

/** The panel: the total and each state's count, every server Claude Code has (claude.ai ones never signed in to
 *  folded into one line), then a way to restart the session (for servers added to its settings since it started,
 *  which only a start reads). */
function mcpLivePanel(sid) {
  const c = mcplCache.get(sid);
  if (!c) mcplLoad(sid);
  const servers = c?.data?.servers || [], missing = c?.data?.missing || [];
  const folded = servers.filter((m) => mcplFolds(sid, m)), shown = servers.filter((m) => !mcplFolds(sid, m));
  const [first, ...rest] = mcplSummary(servers);
  const sumHtml =servers.length ? `<div class="mcpl-sum"><b>${esc(first)}</b>${rest.map((s) => ` · ${esc(s)}`).join("")}</div>` : "";
  const body = c?.err ? `<div class="mcp-none">${esc(c.err)}</div>`
    : !c?.data ? `<div class="mcp-none">${c?.starting ? "It's paused: starting it to ask" : `Asking ${esc(mcplWho(sid))}`}…</div>`
    : !servers.length && !missing.length ? `<div class="mcp-none">${c.data.filling ? "Reading its servers…" : isPiMcp(sid) ? "No MCP servers are set up for this folder in Claude Code, so Pi has none either" : `No MCP servers are set up in ${esc(mcplWho(sid))}`}</div>`
    : `${sumHtml}<div class="mcp-list live" data-mcp-key="live:${esc(sid)}">${shown.map((m) => mcplRowHtml(sid, m)).join("")}${mcplFoldHtml(sid, folded)}${mcplMissingHtml(sid, missing)}</div>`;
  // How many it has, so a list taller than the window (it scrolls) never reads as all of them.
  const count = servers.length ? String(servers.length) : "";
  const workingHtml =sessionOf(sid)?.state === "working" ? "disabled" : "";
  // Picked for it alone (--strict-mcp-config): the folder's others and Claude Code's own aren't in it at all.
  const pinned = c?.data?.pinned ? `<div class="mcp-note">It runs only the servers picked for it, so others (the claude.ai ones too) aren't listed. <button class="mcp-back" data-mcpl="unpin" data-sid="${esc(sid)}" ${workingHtml}>Use all of the folder's servers</button> (it restarts)</div>` : "";
  return `<div class="more-menu mcp-pick"><div class="pm-title">MCP servers${count ? `<span class="mcpl-count">${esc(count)}</span>` : ""}<span class="grow"></span><button class="mcpl-act" data-mcpl="refresh" data-sid="${esc(sid)}" ${c?.loading ? "disabled" : ""}>Refresh</button></div>${body}${pinned}
    <div class="mcp-acts mcpl-foot"><span class="mcpl-applies">For this session only.</span><span class="grow"></span><button class="mcpl-act" data-mcpl="restart" data-sid="${esc(sid)}" ${workingHtml}>Restart session</button><button class="btn small" data-mcp="cancel">Close</button></div></div>`;
}

/** `action` on server `name` of `sid`, then its state asked again. Under way, its line says what and for how long;
 *  not done (refused, no answer, the machine out of reach, or no word at all in MCPL_GIVE_UP), it says why. */
async function mcplDo(sid, name, action) {
  const k = mcplKey(sid, name), b = { act: action, since: now() };
  mcplFail.delete(k); mcplWatch.delete(k);
  mcplBusy.set(k, b);
  mcplTicking();
  renderMain();
  let timer = 0;
  const giveUp = new Promise((_, no) => { timer = setTimeout(() => no(new Error(`No word from it after ${MCPL_GIVE_UP / 1000} s. Refresh to see where it is; if it hasn't changed, Restart session`)), MCPL_GIVE_UP); });
  try {
    const r = await Promise.race([invoke("mcp_act", { sessionId: sid, server: name, action }), giveUp]);
    if (action === "sign-in") {
      if (!r?.url) throw new Error(`${mcplWho(sid)} gave no sign-in link`);
      mcplSigning.set(k, { url: r.url, paste: !!r.paste_back, typed: "", n: ++mcplPasteN, until: now() + MCPL_SIGN_WAIT });
      await invoke("open_link", { url: r.url });
    }
    mcplSettleAct(k, action, r?.status, r?.error);
  } catch (x) { mcplFail.set(k, String(x?.message || x)); }
  clearTimeout(timer);
  if (mcplBusy.get(k) === b) mcplBusy.delete(k);
  mcplTicking();
  mcplLoad(sid);
}

/** Done, as Claude Code has it now (`status`, from mcp_act): one still connecting is watched; one that didn't end up
 *  as asked says so. */
function mcplSettleAct(k, action, status, error) {
  if (!status) return;
  const starts = action === "on" || action === "reconnect";
  if (starts && status === "pending") mcplWatch.set(k, { act: action, since: now(), until: now() + MCPL_CONNECT_WAIT });
  if (starts && mcplNotWorking(status, error)) mcplFail.set(k, mcplNotWorking(status, error));
  const wrong = (action === "off" && status !== "disabled") || (action === "on" && status === "disabled");
  if (wrong) mcplFail.set(k, `${mcplWho(k.split("|")[0])} answered, but it's ${mcplState({ status })[0]} now. Refresh, or try again`);
}

/** Opening a server's line, or the claude.ai line. */
function mcplToggleOpen(el) {
  const { mcpl: act, sid, name } = el.dataset;
  const [set, k] = act === "fold" ? [mcplUnfolded, sid] : [mcplOpen, mcplKey(sid, name)];
  set.has(k) ? set.delete(k) : set.add(k);
  renderMain();
}

document.addEventListener("input", (e) => {
  const p = e.target.closest?.("[data-mcpl-paste]");
  if (!p) return;
  const s = mcplSigning.get(p.dataset.mcplPaste);
  if (s) { s.typed = p.value; renderMain(); }
});
document.addEventListener("keydown", (e) => {
  if (e.key !== "Enter" && e.key !== " ") return;
  const el = e.target.closest?.(".mcpl-row, .mcpl-fold");
  if (!el || e.target !== el) return;
  e.preventDefault();
  mcplToggleOpen(el);
});
document.addEventListener("click", async (e) => {
  const el = e.target.closest("[data-mcpl]");
  if (!el || el.disabled) return;
  const { mcpl: act, sid, name } = el.dataset;
  if (act === "refresh") { for (const k of mcplFail.keys()) if (k.startsWith(`${sid}|`)) mcplFail.delete(k); return mcplLoad(sid); }
  if (act === "open" || act === "fold") return mcplToggleOpen(el);
  if (act === "setup") return mcplSetUp(sid, name);
  if (act === "unpin") { mcpClose(sid); renderMain(); mcplCache.delete(sid); return invoke("mcp_apply_clear", { sessionId: sid }).then(toast, (x) => toast(`Couldn't: ${x}`)); }
  if (act === "restart") { mcpClose(sid); renderMain(); return invoke("restart_session", { sessionId: sid }).then(toast, (x) => toast(`Couldn't restart it: ${x}`)); }
  if (act === "pasted") {
    const k = mcplKey(sid, name), s = mcplSigning.get(k);
    if (!s?.typed) return;
    mcplBusy.set(k, { act: "pasted", since: now() });
    renderMain();
    try { await invoke("mcp_signed_in", { sessionId: sid, server: name, url: s.typed }); mcplSigning.delete(k); }
    catch (x) { mcplFail.set(k, String(x?.message || x)); }
    mcplBusy.delete(k);
    return mcplLoad(sid);
  }
  mcplDo(sid, name, act);
});
