// Cue UI chat — /mcp (or ⋯ → MCP servers…) in a hosted Claude Code session: its MCP servers as Claude Code has them
// right now (mcp_live), and what Claude Code's own /mcp screen does to them, done from here (mcp_act): sign in,
// reconnect, turn on or off (at once: nothing restarts), sign out. src-tauri/src/ipc/mcp_live.rs asks Claude Code.
// Signing in opens the server's page in your browser; a session on another machine asks for the address the browser
// ended on (mcp_signed_in). A server's state is asked again every few seconds while a sign-in is under way.
// The list is one line a server (state dot, name, claude.ai tag, tools, a switch); tapping a line opens its tools and
// what can be done to it. claude.ai connectors never signed in to fold into one "N more from claude.ai" line.
const mcplCache = new Map();   // sid → { data, err, loading, at }
const mcplBusy = new Set();    // "<sid>|<server>": something asked of it, not yet answered
const mcplSigning = new Map(); // "<sid>|<server>": { url, paste, typed, until } while a sign-in is under way
const mcplOpen = new Set();    // "<sid>|<server>": its line opened (tools and buttons)
const mcplUnfolded = new Set(); // sid: its "N more from claude.ai" line opened
let mcplPasteN = 0;
const MCPL_SIGN_WAIT = 180000, MCPL_POLL = 2500;
const mcplKey = (sid, name) => `${sid}|${name}`;

const MCPL_FRESH = 30000;
/** Ask Claude Code again (`ifOld`: only when what's here is older than MCPL_FRESH). */
function mcplLoad(sid, ifOld = false) {
  const c = mcplCache.get(sid) || mcplCache.set(sid, { data: null, err: "", loading: false, at: 0 }).get(sid);
  if (c.loading || (ifOld && now() - c.at < MCPL_FRESH)) return;
  c.loading = true;
  invoke("mcp_live", { sessionId: sid }).then((v) => { c.data = v; c.err = ""; }, (x) => { c.err = String(x || "couldn't ask it"); })
    .finally(() => { c.loading = false; c.at = now(); mcplSettleSignIns(sid); renderMain(); });
}

/** A sign-in is over once its server is connected (or it's been waited on long enough); while one is under way, ask
 *  again shortly. */
function mcplSettleSignIns(sid) {
  const servers = mcplCache.get(sid)?.data?.servers || [];
  let waiting = false;
  for (const [k, s] of mcplSigning) {
    if (!k.startsWith(`${sid}|`)) continue;
    const m = servers.find((x) => mcplKey(sid, x.name) === k);
    if (m?.status === "connected" || now() > s.until) mcplSigning.delete(k);
    else waiting = true;
  }
  if (waiting) setTimeout(() => { if (moreFor === sid && mcpPicking) mcplLoad(sid); }, MCPL_POLL);
}

/** A server's state in a word or two, and its tone (the dot's colour). */
const MCPL_STATES = { connected: ["connected", "ok"], disabled: ["off", "off"], "needs-auth": ["not signed in", "warn"], failed: ["didn't connect", "bad"], pending: ["connecting…", ""] };
const mcplState = (m) => MCPL_STATES[m.status] || [m.status || "unknown", ""];

/** A claude.ai connector (comes with your claude.ai account, in every folder): its name without "claude.ai ". */
const mcplClaudeAi = (m) => m.scope === "claudeai" || /^claude\.ai /.test(m.name || "");
const mcplName = (m) => m.title || (mcplClaudeAi(m) ? m.name.replace(/^claude\.ai /, "") : m.name);
/** Folded away: a claude.ai connector never signed in to (and not being signed in to now). */
const mcplFolds = (sid, m) => mcplClaudeAi(m) && m.status === "needs-auth" && !mcplSigning.has(mcplKey(sid, m.name));

/** "3 connected · 1 off · 5 not signed in": every server once, so the numbers add up to the total. */
function mcplSummary(servers) {
  const n = new Map();
  for (const m of servers) { const w = mcplState(m)[0]; n.set(w, (n.get(w) || 0) + 1); }
  const order = ["connected", "off", "not signed in", "didn't connect", "connecting…"];
  return [...n].sort(([a], [b]) => (order.indexOf(a) + 1 || 99) - (order.indexOf(b) + 1 || 99)).map(([w, c]) => `${c} ${w.replace("…", "")}`);
}

/** One server's line: state dot, name, claude.ai tag, tools or state, a switch; opened, its tools and buttons. */
function mcplRowHtml(sid, m) {
  const k = mcplKey(sid, m.name), busy = mcplBusy.has(k), signing = mcplSigning.get(k);
  const [word, tone] = mcplState(m);
  const on = m.status !== "disabled", tools = m.tools || [];
  const open = mcplOpen.has(k) || !!signing?.paste;
  const attrHtml =`data-sid="${esc(sid)}" data-name="${esc(m.name)}"`;
  const btn = (act, label) => `<button class="btn small mcpl-btn" data-mcpl="${act}" ${attrHtml} ${busy ? "disabled" : ""}>${label}</button>`;
  const meta = busy ? "…" : signing ? "finish signing in…" : m.status === "connected" ? `${tools.length} tool${tools.length === 1 ? "" : "s"}` : word;
  // Not signed in: Sign in on the line itself, so a connector unfolded from the claude.ai line is one tap from it.
  const signInHtml = on && m.status === "needs-auth" && !busy ? btn("sign-in", signing ? "Sign in again" : "Sign in") : "";
  const metaHtml = signInHtml && !signing ? `<span class="grow"></span>` : `<span class="mcpl-meta ${signing ? "warn" : ""}">${esc(meta)}</span>`;
  const swHtml =`<button class="toggle mcpl-sw${on ? " on" : ""}" role="switch" aria-checked="${on ? "true" : "false"}" aria-label="${esc(mcplName(m))}" data-mcpl="${on ? "off" : "on"}" ${attrHtml} ${busy ? "disabled" : ""}><span></span></button>`;
  const lineHtml =`<div class="mcpl-row${open ? " open" : ""}" role="button" tabindex="0" aria-expanded="${open ? "true" : "false"}" data-mcpl="open" ${attrHtml}><span class="mcpl-dot ${tone}"></span><span class="mcpl-nm${on ? "" : " off"}">${esc(mcplName(m))}</span>${mcplClaudeAi(m) ? `<span class="mcpl-src">claude.ai</span>` : ""}${metaHtml}${signInHtml}${swHtml}</div>`;
  if (!open) return lineHtml;
  const acts = busy || !on ? ""
    : m.status === "failed" ? btn("reconnect", "Reconnect")
    : m.status === "connected" ? `${btn("reconnect", "Reconnect")}${m.can_sign_out ? btn("sign-out", "Sign out") : ""}` : "";
  const why = m.status === "failed" && m.error ? `<div class="mcpl-why">${esc(m.error)}</div>` : "";
  const list = tools.length ? `<div class="mcpl-tools">${tools.map((t) => `<span>${esc(t)}</span>`).join("")}</div>` : "";
  const paste = signing?.paste ? `<div class="mcpl-paste"><input id="mcpl-paste-${signing.n}" data-mcpl-paste="${esc(k)}" placeholder="The address your browser ended on" value="${esc(signing.typed || "")}"/><button class="btn small primary mcpl-btn" data-mcpl="pasted" ${attrHtml} ${busy || !signing.typed ? "disabled" : ""}>Done</button></div>` : "";
  const noneHtml =!why && !list && !acts && !paste ? `<div class="mcpl-none">${on ? `It's ${esc(word)}; no tools yet.` : "Off. The switch turns it on."}</div>` : "";
  return `${lineHtml}<div class="mcpl-detail">${why}${list}${acts ? `<div class="mcpl-acts">${acts}</div>` : ""}${paste}${noneHtml}</div>`;
}

/** The claude.ai connectors never signed in to, as one line; opened, each of them. */
function mcplFoldHtml(sid, folded) {
  if (!folded.length) return "";
  const open = mcplUnfolded.has(sid);
  const names = folded.map(mcplName).join(", ");
  const lineHtml =`<div class="mcpl-fold" role="button" tabindex="0" aria-expanded="${open ? "true" : "false"}" data-mcpl="fold" data-sid="${esc(sid)}"><span class="mcpl-chev">${open ? "▾" : "▸"}</span><b>${folded.length} more from claude.ai</b><span class="mcpl-fw">not signed in: ${esc(names)}</span></div>`;
  return open ? `${lineHtml}${folded.map((m) => mcplRowHtml(sid, m)).join("")}` : lineHtml;
}

/** ⋯ → MCP servers…: how many it has, and how many are in each state (they add up to the total). */
function mcplItem(sid) {
  mcplLoad(sid, true);
  const servers = mcplCache.get(sid)?.data?.servers;
  const label = servers ? ["MCP servers", String(servers.length), ...mcplSummary(servers)].join(" · ") : "MCP servers…";
  return `<button data-mcp-ask="${esc(sid)}">${esc(label)}<span>Sign in, reconnect, turn on or off: nothing restarts</span></button>`;
}

/** The panel: the total and each state's count, every server Claude Code has (claude.ai ones never signed in to
 *  folded into one line), then a way to restart the session (for servers added to its settings since it started,
 *  which only a start reads). */
function mcpLivePanel(sid) {
  const c = mcplCache.get(sid);
  if (!c) mcplLoad(sid);
  const servers = c?.data?.servers || [];
  const folded = servers.filter((m) => mcplFolds(sid, m)), shown = servers.filter((m) => !mcplFolds(sid, m));
  const [first, ...rest] = mcplSummary(servers);
  const sumHtml =servers.length ? `<div class="mcpl-sum"><b>${esc(first)}</b>${rest.map((s) => ` · ${esc(s)}`).join("")}</div>` : "";
  const body = c?.err ? `<div class="mcp-none">${esc(c.err)}</div>`
    : !c?.data ? `<div class="mcp-none">Asking Claude Code…</div>`
    : !servers.length ? `<div class="mcp-none">No MCP servers are set up in Claude Code</div>`
    : `${sumHtml}<div class="mcp-list live" data-mcp-key="live:${esc(sid)}">${shown.map((m) => mcplRowHtml(sid, m)).join("")}${mcplFoldHtml(sid, folded)}</div>`;
  // How many it has, so a list taller than the window (it scrolls) never reads as all of them.
  const count = servers.length ? String(servers.length) : "";
  const workingHtml =sessionOf(sid)?.state === "working" ? "disabled" : "";
  // Picked for it alone (--strict-mcp-config): the folder's others and Claude Code's own aren't in it at all.
  const pinned = c?.data?.pinned ? `<div class="mcp-note">It runs only the servers picked for it, so others (the claude.ai ones too) aren't listed. <button class="mcp-back" data-mcpl="unpin" data-sid="${esc(sid)}" ${workingHtml}>Use all of the folder's servers</button> (it restarts)</div>` : "";
  return `<div class="more-menu mcp-pick"><div class="pm-title">MCP servers${count ? `<span class="mcpl-count">${esc(count)}</span>` : ""}<span class="grow"></span><button class="mcpl-act" data-mcpl="refresh" data-sid="${esc(sid)}" ${c?.loading ? "disabled" : ""}>Refresh</button></div>${body}${pinned}
    <div class="mcp-acts mcpl-foot"><span class="mcpl-applies">Changes apply now.</span><span class="grow"></span><button class="mcpl-act" data-mcpl="restart" data-sid="${esc(sid)}" ${workingHtml}>Restart session</button><button class="btn small" data-mcp="cancel">Close</button></div></div>`;
}

/** `action` on server `name` of `sid`, then its state asked again. */
async function mcplDo(sid, name, action) {
  const k = mcplKey(sid, name);
  mcplBusy.add(k);
  renderMain();
  try {
    const r = await invoke("mcp_act", { sessionId: sid, server: name, action });
    if (action === "sign-in") {
      if (!r?.url) throw new Error("Claude Code gave no sign-in link");
      mcplSigning.set(k, { url: r.url, paste: !!r.paste_back, typed: "", n: ++mcplPasteN, until: now() + MCPL_SIGN_WAIT });
      await invoke("open_link", { url: r.url });
    }
  } catch (x) { toast(`${name}: ${x?.message || x}`); }
  mcplBusy.delete(k);
  mcplLoad(sid);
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
  if (act === "refresh") return mcplLoad(sid);
  if (act === "open" || act === "fold") return mcplToggleOpen(el);
  if (act === "unpin") { mcpClose(sid); renderMain(); mcplCache.delete(sid); return invoke("mcp_apply_clear", { sessionId: sid }).then(toast, (x) => toast(`Couldn't: ${x}`)); }
  if (act === "restart") { mcpClose(sid); renderMain(); return invoke("restart_session", { sessionId: sid }).then(toast, (x) => toast(`Couldn't restart it: ${x}`)); }
  if (act === "pasted") {
    const k = mcplKey(sid, name), s = mcplSigning.get(k);
    if (!s?.typed) return;
    mcplBusy.add(k);
    renderMain();
    try { await invoke("mcp_signed_in", { sessionId: sid, server: name, url: s.typed }); mcplSigning.delete(k); }
    catch (x) { toast(`${name}: ${x}`); }
    mcplBusy.delete(k);
    return mcplLoad(sid);
  }
  mcplDo(sid, name, act);
});
