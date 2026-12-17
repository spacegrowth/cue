// Cue UI chat — the chat header's ⋯ menu: Move to project, Move out, Restart, Fork, MCP servers, and the model's name.

/** The chat header's ⋯: what's used now and then. Compact (any agent's /compact), and Decide later / Back to Waiting. */
let moreFor = null, movingProj = false;
/** + New project… at the foot of Move to project: the session whose list has the name box open (draft
 *  `newproj:<sid>`), and what the box last said back (a name already taken). */
let newProjFor = null, newProjNote = "";
/** ⋯ → Move to project: the projects it can show under instead, its folder's first, then + New project…. */
function projMoveList(sid) {
  const own = folderProject(sid), now = sessionOf(sid)?.project ?? findItem(active?.id)?.project ?? own;
  const names = [...new Set([own, ...projectsKnown().map(([p]) => p)])].filter((p) => p && p !== now);
  const rows = names.map((p) => `<button data-move-proj="${esc(p)}" data-sid="${esc(sid)}">${esc(projLabel(p))}${p === own ? "<span>Its folder's own</span>" : ""}</button>`).join("");
  const add = newProjFor === sid
    ? `<div class="pm-new"><input class="pm-new-in" data-text="newproj:${esc(sid)}" maxlength="40" placeholder="Name the new project" spellcheck="false" value="${esc(draft(`newproj:${sid}`).text)}"/>${newProjNote ? `<div class="pm-note">${esc(newProjNote)}</div>` : ""}</div>`
    : `<button class="pm-add" data-new-proj="${esc(sid)}">+ New project…</button>`;
  return `<div class="more-menu proj-move"><div class="pm-title">Move to project</div><div class="pm-note">This session only</div>${rows}${add}</div>`;
}
/** Enter in + New project…'s box: this session goes to a project of that name. One that's already there (its
 *  name or the name you gave it) is said instead, so two never quietly become one. */
function submitNewProj(sid) {
  const name = draft(`newproj:${sid}`).text.trim();
  if (!name) return;
  const taken = takenProject(name, [folderProject(sid)]);
  if (taken) { newProjNote = `${projLabel(taken)} is already a project: pick it above`; return renderMain(); }
  draft(`newproj:${sid}`).text = "";
  newProjFor = null; newProjNote = ""; moreFor = null; movingProj = false;
  moveToProject(sid, name);
  // The window goes to the new project, the moved session still open in it.
  setProjFilter(name);
  renderMain();
}
function moreMenu(sid, s, closable = false) {
  const open = moreFor === sid;
  if (open && movingProj) return `<span class="more-wrap"><button class="btn more-btn" data-more="${esc(sid)}" aria-label="More" aria-expanded="true">⋯</button>${projMoveList(sid)}</span>`;
  if (open && mcpPicking) return `<span class="more-wrap"><button class="btn more-btn" data-more="${esc(sid)}" aria-label="More" aria-expanded="true">⋯</button>${mcpPicker(sid)}</span>`;
  const busy = s?.state === "working";
  const later = isParked(sid) ? `<button data-park="${esc(sid)}:0">Back to Waiting</button>` : `<button data-park="${esc(sid)}:1">Decide later<span>Move it to Need to decide while you think it over</span></button>`;
  const items = !open ? "" : `<div class="more-menu">
      <button data-cmd="compact" data-sid="${esc(sid)}" ${busy ? "disabled" : ""}>Compact<span>${busy ? "When this turn ends" : "Summarize the conversation to free up context"}</span></button>
      ${tellItem(sid, s)}
      ${crewMoreItem(sid)}
      ${typeof deskMemberItem === "function" ? deskMemberItem(sid, s) : ""}
      ${handoffMenu(sid, s)}
      ${addOn.chatMenu(sid, s)}
      <button data-move-ask="${esc(sid)}">Move to project…<span>Show its folder's sessions under another project in Cue; the agent stays in its folder</span></button>
      ${mcpItem(sid)}
      ${restartItem(sid, s)}
      ${forkItem(sid, s)}
      ${moveOutItem(sid, s)}
      ${later}${parkMenuItem(sid, s, closable)}
      <button data-delete-ask="${esc(sid)}" ${busy ? "disabled" : ""}>Delete…<span>${busy ? "When this turn ends" : "Gone for good: from Cue, and its conversation, so it can't be resumed"}</span></button></div>`;
  return `<span class="more-wrap"><button class="btn more-btn" data-more="${esc(sid)}" aria-label="More" aria-expanded="${open}">⋯</button>${items}</span>`;
}
/** ⋯ → Move to terminal, for a session Cue hosts: resumed where you run agents
 *  yourself (ipc/move_out.rs). Only for moving away from Cue, so it's here, not a button, and says so. Not while it
 *  works or asks you something. */
function moveOutItem(sid, s) {
  if (!s || !s.hosted || isDeskLead(sid)) return "";   // never a Desk's lead (#842)
  const why = s.state === "working" ? "When this turn ends" : s.state === "deciding" ? "Once you've answered what it asks" : "";
  const where = s.hosted && s.machine ? `in tmux on ${machName(s.machine)}` : `in a ${termName()} tab`;
  return `<button data-act="move-term" data-sid="${esc(sid)}" ${why ? "disabled" : ""}>Move to terminal<span>${why || `Only if you're moving away from Cue: the conversation goes on ${esc(where)}, and Cue stops running it`}</span></button>`;
}
/** ⋯ → Restart session: stopped and resumed with the same conversation, so it loads what it reads only at
 *  start (a skill added since, MCP servers, settings). Covered while it restarts, as an MCP restart is. */
function restartItem(sid, s) {
  if (!s || !["claude", "codex", "pi"].includes(s.harness) || !s.cwd) return "";
  const busy = s.state === "working";
  return `<button data-restart="${esc(sid)}" ${busy ? "disabled" : ""}>Restart session<span>${busy ? "When this turn ends" : "Same conversation, fresh start: picks up new skills, MCP servers and settings"}</span></button>`;
}
/** ⋯ → Fork, for a Claude Code or Pi session, or a Codex one in Cue (Codex's own fork): its conversation goes on as
 *  a new session too (forkBtw). */
function forkItem(sid, s) {
  if (s?.harness !== "claude" && s?.harness !== "pi" && !(s?.harness === "codex" && s.hosted)) return "";
  return `<button data-fork="${esc(sid)}" ${btwForking != null ? "disabled" : ""}>Fork<span>Its conversation goes on as a new session too, with -fork on its name; this one carries on as it is</span></button>`;
}
/** ⋯ → MCP servers…, for a Claude Code session on this Mac: how many it runs with. A hosted one's (here or on a
 *  machine) is Claude Code's own list, and a Pi's its extension's (chat/mcp_live.js). */
function mcpItem(sid) {
  const s = sessionOf(sid);
  if (isLiveMcp(sid)) return mcplItem(sid);
  if (s?.harness !== "claude" || s?.machine) return "";
  mcpLoad(sid);
  const n = mcpOnCount(sid);
  return `<button data-mcp-ask="${esc(sid)}">${n == null ? "MCP servers…" : `MCP servers · ${n} on`}<span>Pick which it runs with; it restarts with them</span></button>`;
}
/** "claude-opus-5-5" → "Opus 5.5", "gpt-5.6-terra" → "GPT-5.6 Terra", "deepseek-v4-pro" → "DeepSeek V4 Pro". */
function prettyModel(id) {
  const m = String(id || "").replace(/\[.*\]$/, "").replace(/^.*\//, "");
  const claude = /^claude-([a-z]+)-(\d+)(?:-(\d+))?/.exec(m);
  if (claude) return `${claude[1][0].toUpperCase()}${claude[1].slice(1)} ${claude[2]}${claude[3] ? `.${claude[3]}` : ""}`;
  return m.split("-").map((w) => /^gpt$/i.test(w) ? "GPT" : /^deepseek$/i.test(w) ? "DeepSeek" : /^v\d/i.test(w) ? w.toUpperCase() : w[0] ? w[0].toUpperCase() + w.slice(1) : w)
    .join(" ").replace(/^GPT (\d)/, "GPT-$1");
}
