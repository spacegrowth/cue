// Cue UI chat — the Active pane.
/** "Tell me": told when this turn is done, even with Cue in front. ⌘D (watchTurn) or ⋯ → Tell me when this is
 *  done (tellItem), from the turn's first second; the tada in place of the title's dot and the line under the
 *  chat (tips.js tellTip) say it's on. */
const atWork = (s) => s?.state === "working" || s?.state === "agent";
function setWatch(sid, on) {
  const s = sessionOf(sid);
  if (s) s.watch_ms = on ? Date.now() : 0;   // shown now; Cue's next update says the same
  renderMain();
  return invoke("set_watch", { sessionId: sid, on }).catch((e) => toast(`Couldn't: ${e}`));
}
/** ⌘D on the open session: tell me when this turn is done. Only ever on (Undo on the line under the chat
 *  takes it back); pressed again, it says so again. */
function watchTurn() {
  const s = sessionOf(quietOpen || active?.sid);
  if (!atWork(s)) return toast("Nothing running to tell you about");
  if (!s.watch_ms) setWatch(s.session_id, true);
  toast("Telling you when this is done");
}
/** ⋯ → Tell me when this is done, while a turn runs; Don't tell me once it's on. */
function tellItem(sid, s) {
  if (!atWork(s)) return "";
  const on = !!s.watch_ms;
  return `<button data-act="watch" data-sid="${esc(sid)}" data-on="${on ? 0 : 1}">${on ? "Don't tell me" : "Tell me when this is done"}<span>${on ? "No notification when this turn ends" : "A notification and the tada sound when this turn ends, even with Cue in front · ⌘D"}</span></button>`;
}
/** Where the project's dot is, while you're waiting to be told: the tada, in the project's color. */
const watchMark = (project) => `<span class="watch-mark" role="img" aria-label="Telling you when this turn is done">${tadaIcon(14, true)}</span>`;

/** The Active pane when nothing is open: Connect Claude Code until it is, then "Nothing waiting". */
function emptyPane() {
  if (state.connections && !state.connections.claude?.ok) return `<div class="active-pane empty"><div class="quiet-big">Connect Cue to Claude Code</div><div class="dim">Cue adds its hooks to Claude Code's settings (backed up first), then sessions that need you show up here.</div><button class="btn primary" data-connect="claude">Connect Claude Code</button></div>`;
  return `<div class="active-pane empty"><div class="quiet-big">Nothing waiting.</div><div class="dim">Pick anything on the right to read it or message the session.</div></div>`;
}
/** The head's pill: what a pending card wants (a finished turn that changed files says what changed, "4 files ·
 *  +98 −9"; hover for which), or the session's state (none while it works: its steps at the chat's foot say so). */
function activePill(it, s, pending, ch) {
  const turnWord = ch ? `${ch.files.length} file${ch.files.length === 1 ? "" : "s"} · +${ch.add} −${ch.del}` : it?.interrupted ? "interrupted" : "your turn";
  return pending
    ? `<span class="pill ${it.interrupted ? "intr" : ""}">${it.kind === "waiting" ? turnWord : it.kind === "question" || it.kind === "input" ? "asks you" : inTerminal(it) ? "asks in its terminal" : "needs a decision"} · ${ago(it.created_ms)}${it.kind === "waiting" ? `<button class="pill-x" data-act="dismiss" data-id="${esc(it.id)}" title="Take it off Waiting" aria-label="Take it off Waiting">×</button>` : ""}</span>`
    // Working says nothing the steps at the chat's foot don't: no pill for it.
    : s?.state === "working" ? ""
    : `<span class="pill soft">${s ? { working: "working", waiting: "your turn", deciding: "deciding", agent: s.helpers ? "on its agents" : "on its lead", stopped: "stopped", limited: s.limit && lifted(s.limit) ? "usage is back" : "out of usage" }[s.state] || s.state : "answered"}</span>`;
}
/** A pending ask's card under the chat: what it asks and its buttons. In its terminal: what Claude Code said ("A
 *  sandboxed command needs network access"), then the call it's about. You were typing to this session when it
 *  asked: your box stays (cursor and text intact), and sending waits until you've answered, so nothing gets typed
 *  into its prompt. `key`: the box that holds what you were typing (the Desk's own box, desk.js). */
function askFoot(it, sid, harness, key = `s:${sid}`, denyLabel = "Deny") {
  // A question names who asks and how long ago (option C, #450: the Desk lead's too), not which agent it runs on.
  const head = it.kind === "question" && !inTerminal(it) ? `<span class="act-who">${esc(nameOf(sid, it.project))}</span> asks you · ${esc(ago(it.created_ms))}${machTag(it.machine)}`
    : (inTerminal(it) ? esc(it.message || `${agentName(harness)} ${verb(it)}`) : `${esc(agentName(harness))} ${esc(verb(it))}`) + machTag(it.machine);
  let foot = `<div class="act-card">${askHead(it, "act-head", head, denyLabel)}${inTerminal(it) && !it.tool_name ? "" : requestBody(it)}${it.kind !== "question" ? whyLine(it) : ""}${decisionButtons(it, denyLabel)}</div>`;
  if (document.activeElement?.dataset?.text === key || draft(key).text.trim() || draft(key).images.length) {
    foot += `<div class="foot held">${box_(key, "Answer above first; your message waits here…", "Answer first", `data-held="1" disabled`)}</div>`;
  }
  return foot;
}
/** The ask whose card is under the chat for open item `it`: a crew member's ask is on its row in the tray, so the
 *  card is the lead's own pending ask if it has one; else `it`. The card's keys (A, D…) act on this one. */
function shownAsk(it) {
  if (!it || it.kind === "waiting" || !mateOfAsk(it)) return it;
  return state.items.find((i) => i.session_id === it.session_id && i.kind !== "waiting" && !mateOfAsk(i)) || it;
}
/** Under the chat: an ask's card, a reply box for a finished turn, or the session's box. Working: what you send
 *  waits for its current step (Queue, ↵), or stops it and goes now (⌘↵; the queued message says so, with Send
 *  now). Pi takes it straight into its queue (read at its next step); for the others Cue keeps it until the turn
 *  ends. */
function activeFoot(it, s, pending, harness, project, sid, quick = true) {
  // A crew member's ask is answered on its row in the crew's tray (team.js), which opens for it: the box stays, unless
  // the lead itself asks something too, whose card stands there as it would.
  const crewAsk = pending && it.kind !== "waiting" && !!s && !!mateOfAsk(it);
  if (crewAsk) {
    crewOpenForAsk(it);
    const own = shownAsk(it);
    if (own !== it) return askFoot(own, sid, harness);
  } else if (pending && it.kind !== "waiting") return askFoot(it, sid, harness);
  // A hosted session has no terminal: the reply goes straight to it.
  if (pending && !crewAsk) return `<div class="foot">${field(it, boxPlaceholder(sid, s?.hosted ? "" : "(typed into its terminal)"), "Send", "", quick)}</div>`;
  if (!s) return "";
  const busy = s.state === "working";
  return `<div class="foot">${box_(`s:${sid}`, boxPlaceholder(sid), busy ? "Queue" : "Send", `data-act="send-to" data-sid="${esc(sid)}"`, "", "", quick)}</div>`;
}
/** What fills the chat area instead of the chat: a background agent opened in full (helperPane), or a reply open
 *  in the reader (readerPane, read-only, the box and insight bar out of the way). */
function fullView(sid, it, s, harness) {
  const hv = sid ? helperViewed(sid) : null, hvp = hv && helperPane(sid, hv);
  const rv = sid && !hvp ? readerViewed(sid, it, s) : null, rvp = rv && readerPane(sid, it, s, harness, rv);
  const full = hvp ? { ...hvp, forKey: `h|${sid}|${hv.id}` } : rvp ? { ...rvp, forKey: `r|${sid}|${rv.all[rv.at].key}` } : null;
  return { full, reading: !!rvp };
}
/** The pane's head: the project, the agent, the name, its chips, the pill, and its buttons. The badge
 *  already says which agent: no "Claude Code" beside it. */
function activeHead(a) {
  const { it, s, sid, harness, project, pending, ch } = a;
  const closable = sid && svClosable({ sid, st: pending && it.kind !== "waiting" ? "asks" : s?.state || "idle" });
  // Its state's dot first (#865, the headers' option B): the working green while it works, else ink.
  return `<div class="ap-head">${s ? `<i class="ap-dot${s.state === "working" ? " w" : ""}" aria-hidden="true"></i>` : ""}${s?.watch_ms ? watchMark(project) : ""}${badge(harness)}${nameHead(sid, project)}${a.onMachine}${a.pill}${sid ? agentChips(sid) + crewHead(sid) + titleChips(sid) : ""}${ch ? `<button class="btn small commit-btn" data-act="commit" data-id="${esc(it.id)}">Commit</button>` : ""}<span class="grow"></span>
      ${sid ? moreMenu(sid, s, closable) : ""}
      ${s && harness === "claude" ? `<button class="btn btw-btn ${btwFor === sid ? "on" : ""}" data-act="btw" data-sid="${esc(sid)}">btw</button>` : ""}
      ${s?.state === "working" ? `<button class="btn deny" data-act="interrupt" data-sid="${esc(sid)}" title="Stop it mid-turn (Esc twice)">Stop</button>` : ""}
      ${closable ? closeBtn(sid) : ""}${focus && s?.state !== "working" ? `<span class="esc-hint">esc</span>` : ""}</div>`;
}
/** The chat's body: its messages (chatHtml, `page` as it takes it), the rename notice and its status line.
 *  The crew's page draws the same body on its left (team_page.js). */
function chatBody(it, s, harness, sid, page = null) {
  return chatHtml(it, s, harness, true, page) + keyed(renameNotice(s), "rename") + keyed(statusLine(it, s, true), "status");
}
/** The chat area: the full view in its place, or the chat's body (with `crew.extra`, the crew's page's rows placed in
 *  it by time: chatHtml's `page`). Drawn as the Desk draws it (desk/page.js deskChatPage, #872): what you and the AI
 *  wrote; Cue's messages are in the Activity tab beside Chat (background.js). */
function activeChat(a, full, crew = null) {
  const { it, s, sid, harness } = a;
  // The add-on's page on the crew page's left (team_page.js crewLeftOf): in the chat's place, scrolling inside itself.
  if (crew?.page) return `<div class="ap-chat cp-addon-left" data-scroll-key="cpx:${esc(crew.page.key)}">${crew.page.html}</div>`;
  return full ? full.bar + chatBox(full.forKey, full.body) : chatBox(`m|${sid || it?.id}`, chatBody(it, s, harness, sid, { ...(sid ? deskChatPage(sid) : { refs: deskRefs }), ...(crew ? { extra: crew.extra } : sid && crewDecidedRows(sid).length ? { extra: crewDecidedRows(sid) } : {}) }));
}
/** The pane for an open card or session. At work (a turn, or compacting): a light sweeps along the top edge, as
 *  in its terminal tab. Not while it waits. The Next bar (nextBar) is hidden for now (it read as part of the terminal tabs
 *  and the box; N still works). */
function openPane(a, full, crew = null) {
  const { s, sid } = a;
  // The crew's page showing something else on its left (a teammate, Needs you): that in the pane's place, over its
  // Needs you and box.
  if (crew?.view) return `<div class="active-pane cp-alt">${crew.view}${paneFoot(a, null, crew)}</div>`;
  return `<div class="active-pane ${s?.state === "working" || s?.compacting_ms ? "busy" : ""}">${sweep(sid, s)}
    ${activeHead(a)}
    ${btwPanel(sid)}
    ${subHead(s?.cwd || a.it?.cwd, sid)}
    ${sid ? addOn.chatTop(sid, { crew: !!crew }) : ""}
    ${sid ? `<div class="ap-bar">${barLabels(sid)}${bar(sid)}${barKey(sid)}</div>` : ""}
    ${sessTabs(sid)}
    ${activeChat(a, full, crew)}${extSlot(sid)}${diffSlot(sid)}${bgSlot(sid)}
    ${paneFoot(a, full, crew)}${sid ? continueCover(sid) : ""}</div>`;
}
/** Under the chat: the full view's own foot, or the reply being read out, the crew's tray and the box (or the ask's
 *  card). On the crew's page (`crew`), its Needs you (`crew.needs`) in the tray's place: the list beside it has the
 *  crew. The mini window shows this under its chat too (mini.js). */
function paneFoot(a, full, crew = null) {
  const { sid, foot } = a;
  // Every helper, crew too (agents.js boardAgents), on the box: it stays put however far up you scroll the chat. Not
  // while the Agents or Scripts tab is open: they list them, so the same rows aren't there twice.
  return full ? full.foot : listenLine(sid) + (crew ? crew.needs : sid && !["agents", "scripts"].includes(bgTabOn.get(sid)) ? boardAgents(sid) : "") + foot;
}
/** What the pane draws for open card or session `cur` (current()): its item and session, its agent, project, whether
 *  it waits on you, the head's pill and the foot. The mini window draws the same chat from it (mini.js). */
function paneArgs(cur) {
  const { it, s } = cur;
  const pending = isPending(it);
  const harness = it?.harness || s?.harness;
  const project = it?.project || s?.project;
  const sid = s?.session_id || it?.session_id;
  const ch = pending && it.kind === "waiting" && !it.interrupted ? s?.changes : null;
  const pill = activePill(it, s, pending, ch);
  const foot = activeFoot(it, s, pending, harness, project, sid, cur.quick !== false);
  return { it, s, sid, harness, project, pending, ch, pill, foot, onMachine: machTag(s?.machine || it?.machine) };
}
/** The Active pane for what's open. `crew` (the crew's page, team_page.js, the same pane on its left): { sid: its lead,
 *  it: the item it stands on, extra: rows placed in its chat by time, needs: its Needs you, in the crew tray's place }:
 *  the lead's pane whatever the Board has open (a Quiet or parked session, or nothing). */
function activePane(crew = null) {
  if (!crew && quietOpen) return quietPane();
  const pk = !crew && parkedActive();
  if (pk) return parkedPane(pk);
  // The crew's page: its lead, standing on the item it gives (never a teammate's ask: those are in its Needs you).
  // A teammate or Needs you on its left: the box under it without the chat's quick phrases (they belong to the chat).
  const cur = crew ? { it: crew.it, s: sessionOf(crew.sid), quick: !crew.view } : current();
  if (!cur || (crew && !cur.s)) return emptyPane();
  const a = paneArgs(cur);
  // The crew's page's own foot, when it has one (its box held while the lead asks, or with ↪'s chip).
  if (crew?.foot) a.foot = crew.foot;
  const { it, s, sid, harness, project, foot, onMachine } = a;
  const { full, reading } = fullView(sid, it, s, harness);
  // Restarting (after an MCP change): covered until it's back, with nothing to press meanwhile.
  const rs = sid && state.restarting?.[sid];
  if (rs) return `<div class="active-pane restarting">
    <div class="ap-head">${badge(harness)}${nameHead(sid, project)}${onMachine}<span class="pill soft">restarting</span><span class="grow"></span></div>
    ${subHead(s?.cwd || it?.cwd, sid)}
    ${chatBox(`m|${sid}`, chatHtml(it, s, harness, true))}${foot}${restartCover(rs, nameOf(sid, project))}</div>`;
  // A reply in the reader: the pane is the reader's (its bar names the session), the box out of the way.
  if (reading) return `<div class="active-pane reading ${s?.state === "working" || s?.compacting_ms ? "busy" : ""}">${sweep(sid, s)}
    ${full.bar + chatBox(full.forKey, full.body)}${extSlot(sid)}${diffSlot(sid)}${full.foot}${continueCover(sid)}</div>`;
  return openPane(a, full, crew);
}
