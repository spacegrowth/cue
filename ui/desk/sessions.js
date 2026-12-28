// Cue UI desk — the sessions on the left: the lead and the Desk's sessions with their crew, the head strip, the Desk switcher, Add to / Remove from Desk.
// Split from desk.js, which keeps the Desk's state and item basics; loaded after it (index.html, mini.html).
// ---------- the sessions: the project's sessions, on the Desk and not ----------

/** A session's state, for its row: [dot, words]. "needs you" when it asks you something (a permission too: the request
 *  itself is on its item and in its chat, never as a card in this list, #431). */
function deskSessState(s) {
  const asks = state.items.some((i) => i.session_id === s.session_id && actionableRequest(i));
  if (asks) return ["ask", "needs you"];
  // In its turn but getting nowhere (#2051): listed with the working ones, said stuck, and not counted.
  if (sessStuck(s)) return ["", "stuck"];
  if (s.state === "working") return ["", "working"];
  // Its tests or build running on (#556): "working · running tests…".
  return deskSessBusy(s) ? ["", `working · ${s.running.charAt(0).toLowerCase()}${s.running.slice(1)}`] : ["idle", "idle"];
}
/** Session `s` at work: in a turn, or its turn over while its tests, build, install or landing run on (#556). */
const deskSessBusy = (s) => s?.state === "working" || (!!s?.running && ["waiting", "stopped"].includes(s.state));
/** deskSessState, but a session idle itself while its own helpers ("agent") or crew work says so (#457), as the
 *  Working group and the head's count take it: ["", "working · 2 helpers"]. Asking you still comes first. Without
 *  `crew`, its crew isn't counted. */
function deskSessWithHelpers(s, crew = true) {
  const st = deskSessState(s);
  if (st[0] === "ask" || s.state === "working") return st;
  // Its turn over with its own background work left (#867): its scripts, its agents, a script that failed, a lead's
  // Cue update; its pills (chat/helpers.js bgPills) say what runs. Without one, a session still at work (its tests or
  // landing running on, `running`) stays as it is.
  const pill = !!bgPills(s, false);
  if (st[0] !== "idle" && !pill) return st;
  const n = crew ? (sessionOf(s.session_id)?.team || []).filter(deskMateBusy).length : 0;
  if (n) return ["", `working · ${n} helper${n === 1 ? "" : "s"}`];
  // Its own scripts or agents still running (#1638): busy, as its crew is, so a machine's "N of M busy", the Working
  // rows and its item's Working agree. Only a failed script left: your turn (idle dot), not counted.
  if (deskSessRunsOn(s)) return ["", `working · ${deskCBgWords(s)}`];
  return pill ? ["idle", "your turn"] : st;
}
/** Session `s`'s turn is over while its own scripts or agents run on (#1638): a long test run Claude Code moved to the
 *  background, a build it waits on. It's busy and its item at work (Working, not quiet). False when it asks you, or
 *  nothing of its own runs. */
function deskSessRunsOn(s) {
  if (!s || s.state === "working" || deskSessState(s)[0] === "ask") return false;
  const c = bgCounts(s);
  return c.scripts + c.agents > 0;
}
/** The item a session holds (an ask before what's at work), or null. */
const deskSessItem = (d, sid) => deskSessItems(d, sid)[0] || null;
/** Every open item session `sid` holds, the one it's on now first (working, then waiting on you, then the newest). */
const deskSessItems = (d, sid) => d.items.filter((i) => i.state !== "done" && i.holder && i.holder.kind !== "crew" && i.holder.sid === sid)
  .sort((a, b) => (b.state === "working") - (a.state === "working") || (b.state === "needs_you") - (a.state === "needs_you") || (b.updated ?? 0) - (a.updated ?? 0));
/** A session's size and cache numbers: its open log's (stepFeeds) or its card's (insights.js insCache), whichever is
 *  newer; null when neither is in yet. */
function deskSessNums(sid) {
  const m = stepFeeds.get(sid)?.meta, c = typeof insCache !== "undefined" ? insCache.get(sid) : null;
  const fromLog = m?.context ? { tokens: m.context, until_ms: m.cache_ttl_s && m.last_call_ms ? m.last_call_ms + m.cache_ttl_s * 1000 : 0, last_ms: m.last_call_ms || 0, model: m.model || "" } : null;
  if (fromLog && (!c?.tokens || fromLog.last_ms > (c.last_ms || 0))) return fromLog;
  if (c?.tokens || c?.until_ms) return c;
  const st = state.insight?.[sid];   // this Mac's waiting cards' numbers, as Cue reads them (cache_tick)
  return st?.tokens || st?.until_ms ? st : null;
}
/** The model a session runs on, short ("Fable 5.2"), for its row (#620): its log's, else the one Cue started it on for
 *  an item (`model` on the item it holds, before its first reply). "" when neither says, or Claude Code picked. */
function deskSessModel(sid, c) {
  const pretty = (m) => (m && m !== "default" && typeof prettyModel === "function" ? prettyModel(m) : "");
  if (c?.model) return pretty(c.model);
  for (const d of state.desk?.projects || []) for (const i of d.items || []) if (i.model && i.state !== "done" && i.holder?.sid === sid) return pretty(i.model);
  return "";
}
/** A session row's size and cache, as its card says them: "142k · cache 3m" (minutes its cache has left),
 *  "142k · cold", or "142k · cache unknown" (an agent whose log doesn't say how long it caches: Codex, Pi); amber
 *  with under 5 minutes left. With `when` (an idle row), when its latest reply came first: "2h ago · 142k · cold".
 *  From deskSessNums, asked for here when no card brings them (deskInsAsk). With `hold` (a Desk row) it's never
 *  blank (#592): "no reply yet · no cache" once its log was read and has none; only while the first answer is on its
 *  way, an empty line of the same height (#485). A Board card shows nothing till they're in (#524). No bar: the size
 *  is the number (#592). */
function deskSessCache(sid, when = false, hold = false) {
  deskInsAsk(sid);
  const c = deskSessNums(sid);
  const model = hold ? deskSessModel(sid, c) : "", mp = model ? `${esc(model)} · ` : "";
  if (!c) {
    if (!hold) return "";
    if (model) return `<div class="dk-s3 dk-size">${mp}${DESK_NO_NUMS}</div>`;
    return deskInsNone.has(sid) ? `<div class="dk-s3 dk-size">${DESK_NO_NUMS}</div>` : `<div class="dk-s3 dk-size" data-ins-wait="${esc(sid)}" aria-hidden="true">&nbsp;</div>`;
  }
  const left = (c.until_ms || 0) - now();
  const cache = left > 0 ? `cache ${Math.ceil(left / 60000)}m` : c.until_ms ? "cold" : "cache unknown";
  const size = c.tokens ? insTok(c.tokens) : "size unknown";
  const at = when && c.last_ms ? `<span data-ago="${c.last_ms}">${ago(c.last_ms)}</span> ago · ` : "";
  return `<div class="dk-s3 dk-size${left > 0 && left < HOT_CACHE_MS ? " hot" : ""}">${at}${mp}${esc(size)} · ${esc(cache)}</div>`;
}
/** The first line of a session's latest reply, from the same numbers ("" until they're in). */
const deskSessSaid = (sid) => (typeof insCache !== "undefined" && insCache.get(sid)?.said) || "";
const DESK_NO_NUMS = "no reply yet · no cache";
/** Sessions on a Desk whose numbers the window's state doesn't bring (Hub::cache_tick reads only this Mac's waiting
 *  cards): asked for together, each again a minute after it was last answered (a failed ask again in 5 s), so its
 *  last reply, size and cache show and stay current. `deskInsNone`: asked, and its log has no numbers (no reply): its
 *  empty line says so in place, no redraw (rows drawn while it was asked carry data-ins-wait). */
const deskInsAt = new Map();
const deskInsNone = new Set();
let deskInsWant = null;
function deskInsAsk(sid) {
  if (!sid || typeof insCache === "undefined" || state.insight?.[sid]) return;
  if (now() - (deskInsAt.get(sid) || 0) < 60000) return;
  deskInsAt.set(sid, now());
  if (deskInsWant) return deskInsWant.add(sid);
  deskInsWant = new Set([sid]);
  setTimeout(async () => {
    const sids = [...deskInsWant];
    deskInsWant = null;
    try {
      const r = await insAskMany(sids);
      let changed = false;
      for (const id of sids) {
        const c = r[id], had = insCache.get(id);
        if (!c && !deskInsNone.has(id)) {
          deskInsNone.add(id);
          for (const el of document.querySelectorAll(`[data-ins-wait="${CSS.escape(id)}"]`)) { el.textContent = DESK_NO_NUMS; el.removeAttribute("aria-hidden"); el.removeAttribute("data-ins-wait"); }
        }
        if (c) deskInsNone.delete(id);
        if (c && (!had || (c.last_ms || 0) >= (had.last_ms || 0)) && JSON.stringify(c) !== JSON.stringify(had)) { insCache.set(id, c); changed = true; }
      }
      if (changed) renderMain();
    } catch {
      for (const id of sids) deskInsAt.set(id, now() - 55000);
    }
  }, 0);
}
/** A working session's (or teammate's) current step and how long it's been at it, kept live (window.js ticks
 *  data-ago): "Editing ui/desk.js · 4m". "" when it isn't working or says no step. */
const deskStepLine = (working, step, at) => (working && step ? `<div class="dk-s3 dk-now">${esc(step)}${at ? ` · <span data-ago="${at}">${ago(at)}</span>` : ""}</div>` : "");
/** A session's name with ✎ beside it, shown on hover, that renames the session (as the Active pane's header does:
 *  data-desk-ren → renameSession, Enter keeps it, Esc or leaving the box doesn't); the box itself while you do. */
const DESK_PEN = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M14 6l4 4"/></svg>`;
function deskSessName(sid, name, cls) {
  if (renaming === sid) return `<input class="rename-in dk-ren-in" data-text="rename:${esc(sid)}" maxlength="60" placeholder="Name this session" aria-label="Rename this session" spellcheck="false" value="${esc(draft(`rename:${sid}`).text)}"/>`;
  return `<${cls === "b" ? "b" : `span class="${cls}"`}>${esc(name)}</${cls === "b" ? "b" : "span"}>${sessionOf(sid) ? `<button class="dk-ren dk-sren" data-desk-ren="${esc(sid)}" aria-label="Rename this session">${DESK_PEN}</button>` : ""}`;
}
/** One row: what it is as its icon before the name (`mark`: desk, lead, session or crew, the icons the chat headers use,
 *  #202), its name, its state; then the item it's on (no line when it's on none, #179); then its size and cache. `cls`
 *  is dk-srow; the lead's card in the head strip is dk-lcard, with `tag` "Lead" as a pill after its name (pick M1, #446).
 *  Rows run edge to edge, so their hover and their lime reach both sides of the column. */
function deskSessRow({ name, sid = "", mark = "", dot, word, item, line, on, attrs, crew, step = "", size = "", loose = false, past = false, cls = "dk-srow", pre = "", harness = "", tag = "", mach = "", pinHtml = "" }) {
  const what = item ? `<span class="dk-w">${deskKindIcon(item)}<span class="dk-id">${esc(deskNum(item))}</span> ${esc(item.title)}</span>` : line ? `<span class="dk-w">${esc(line)}</span>` : "";
  const arrow = on ? '<span class="dk-larrow" aria-hidden="true">›</span>' : "";   // only on the open row or card (#219)
  const loosePill = loose ? `<span class="dk-pill loose">not committed</span>` : "";
  const ic = DESK_MARKS[mark] ? `<span class="dk-ric" role="img" data-desk-type="${mark}" aria-label="${DESK_MARKS[mark]}">${deskKindIcon(mark)}</span>` : "";
  // Idle rows (#1776): their name and line in the muted colour (desk-list.css), busy ones stay in ink.
  return `<div class="${cls} ${crew ? "crew" : ""} ${past ? "past" : ""} ${on ? "on" : ""} ${dot === "idle" ? "idle" : ""}" role="button" tabindex="0" ${attrs}>
    <div class="dk-s1">${pre ? `<span class="dk-lk">${pre}</span>` : ""}${ic}${sid ? deskSessName(sid, name, "dk-nm") : `<span class="dk-nm">${esc(name)}</span>`}${pinHtml}${harness ? agentBadge(harness) : ""}${machTag(mach)}${tag ? `<span class="dk-ltag">${esc(tag)}</span>` : ""}<span class="dk-st"><i class="${dot}"></i><b>${word}</b></span>${arrow}</div>
    ${what || loosePill ? `<div class="dk-s2">${what}${loosePill}</div>` : ""}${step}${size}</div>`;
}
/** Session `s`'s pin (#1640): shown on its row's hover, and always on a pinned one; it pins the session to the Pinned
 *  group at the top of the list, or unpins it back to where its state puts it. */
const deskPinBtnHtml = (s) => `<button class="dk-spin${s.pinned_ms ? " on" : ""}" data-desk-pin="${esc(s.session_id)}" aria-label="${s.pinned_ms ? "Unpin" : "Pin"} ${esc(deskHolderName(s.session_id))}" aria-pressed="${!!s.pinned_ms}">${PIN_ICON}</button>`;
/** Pin session `sid` (`on`) or unpin it: shown at once, then kept by Cue (hub set_pinned). */
function deskSetPin(sid, on) {
  const s = sessionOf(sid);
  if (!s) return;
  const was = s.pinned_ms || 0;
  s.pinned_ms = on ? was || Date.now() : 0;
  renderMain();
  invoke("set_pinned", { sessionId: sid, on }).catch((e) => { s.pinned_ms = was; renderMain(); toast(`Couldn't ${on ? "pin" : "unpin"} it: ${e}`); });
}
deskClicks({ deskPin: (el) => deskSetPin(el.dataset.deskPin, !sessionOf(el.dataset.deskPin)?.pinned_ms) });
/** The lead and the sessions already on this Desk, with their crew. */
function deskSessions(project) {
  const d = deskOf(project), o = deskOpen, leadSid = deskLead(d)?.sid;
  const sessions = (state.sessions || []).filter((s) => deskOwns(d, s));
  // B2: the lead's chat is always open on the left, so with only this list beside it, its card is the open one; back
  // from a session's chat (`o.was`), that session's row is.
  const leadShown = !o || (o.kind === "sessions" && !o.was && !o.crew);
  const lit = (sid) => (sid === leadSid && leadShown && deskPick !== project) || ((o?.kind === "chat" || o?.kind === "holder") && o.sid === sid) || (o?.kind === "sessions" && o.was === sid);
  const row = (s, card = false) => deskSessionsRow({ project, d, o, leadSid, lit }, s, card);
  const leadS = sessions.find((s) => s.session_id === leadSid);
  const mine = sessions.filter((s) => s !== leadS && deskHasSession(d, s.session_id));
  // At work: the session itself, its background agents (state "agent" with helpers running), or any of its crew. A
  // session idle while its crew works is listed with the working ones, so their rows never sit under idle sessions.
  const busy = (s) => deskSessWithHelpers(s)[0] === "";
  // Each group most recent first: the one whose state changed last on top (#184). A row moves only when its state
  // does, never on a click.
  const recent = (list) => list.sort((a, b) => (b.since_ms || 0) - (a.since_ms || 0));
  // Pinned (#1640): above Working, in the order you pinned them, each keeping its state and machine; out of the groups
  // below, which its state puts it back into once unpinned.
  const pinned = mine.filter((s) => s.pinned_ms).sort((a, b) => a.pinned_ms - b.pinned_ms);
  const runsPinned = pinned.filter((s) => busy(s) && !sessStuck(s)).length;
  const unpinned = mine.filter((s) => !s.pinned_ms);
  const atWork = recent(unpinned.filter(busy));
  // The rest (#485, #1604): idle ones still warm, or holding an open item, under Idle; cold ones holding none fold
  // under Cold, shut by default, its count on its header and each row's size (the Desk wakes one by its size): still
  // open, the Desk's to wake, and one that wakes is back up on the next update. Whether its memory was freed (rested)
  // makes no difference. A session idle over a day there is offered to be closed (its chat kept).
  const cold = recent(unpinned.filter((s) => !busy(s) && sessCold(s)));
  const idle = recent(unpinned.filter((s) => !busy(s) && !cold.includes(s)));
  const group = (title, list) => (list.length ? `<div class="dk-gh dk-g-${title.toLowerCase()}">${title} <span class="n">${list.length}</span></div>${list.map((s) => row(s)).join("")}` : "");
  // The strip's meta line counts this Desk's sessions, and the working ones as the Working group lists them: working
  // itself, or its helpers ("agent") or crew at work; working means working (#402).
  // A stuck one isn't counted (#2051).
  const runs = atWork.filter((s) => !sessStuck(s)).length + runsPinned;
  const key = `side:${project}`, shut = !deskOlderOpen.has(key), stale = cold.filter(deskSessStale).map((s) => s.session_id);
  const close = stale.length ? `<button class="dk-older-close" data-desk-close-idle="${esc(stale.join(" "))}">Close ${stale.length} idle over a day</button>` : "";
  const coldRowsHtml = shut ? "" : cold.map((s) => row(s)).join("");
  const coldGroup = cold.length ? `<div class="dk-gh dk-gf dk-older-h dk-g-cold" role="button" tabindex="0" data-desk-older="${esc(key)}" aria-expanded="${!shut}">${DESK_GCHEV}Cold <span class="n">${cold.length}</span>${close}</div>${coldRowsHtml}` : "";
  // Closed: sessions of this Desk that really ended (closed by you, or by Cue after days cold), newest first, folded;
  // a row opens its chat, where Resume brings it back.
  const live = new Set(sessions.map((s) => s.session_id));
  if (!closedLoading && (!closedList || now() - closedAt > 60000)) queueMicrotask(loadClosed);
  const ended = closedAll().filter((c) => !live.has(c.session_id) && deskHasSession(d, c.session_id));
  const nClosed = closedCount(([id]) => deskHasSession(d, id), ended.length);
  const ckey = `closed:${project}`, cshut = !deskOlderOpen.has(ckey);
  const closedGroup = ended.length ? `<div class="dk-gh dk-gf dk-older-h dk-g-closed" role="button" tabindex="0" data-desk-older="${esc(ckey)}" aria-expanded="${!cshut}">${DESK_GCHEV}Closed <span class="n">${esc(nClosed)}</span></div>${cshut ? "" : ended.map((c) => deskClosedRowHtml(c)).join("")}` : "";
  const body = group("Pinned", pinned) + group("Working", atWork) + group("Idle", idle) + coldGroup + closedGroup || '<div class="dk-empty">No other sessions on this Desk.</div>';
  const picking = deskAddingSession === project;
  const picker = picking ? deskSessionsPicker(project, d, leadSid) : "";
  return `<div class="dk-card dk-sessions">${deskSessHead(project, mine.length, runs, leadS ? row(leadS, true) : "", deskLeadBar(leadS))}${leadS ? "" : deskLeadBar(leadS)}
    <div class="dk-scroll" data-scroll-key="desk-sessions:${esc(project)}">${body}</div>
    <div class="dk-sfoot"><div class="dk-add-anchor"><button class="btn small dk-add-button" data-desk-add-session="${esc(project)}" aria-label="Add session" aria-expanded="${picking}"${picking ? ' aria-controls="desk-add-picker"' : ""}><span aria-hidden="true">+</span></button>${picker}</div></div></div>`;
}
/** Session `s`'s row in a Desk's sessions (deskSessions), with its crew under it; `card`: the lead's card. `x`: the
 *  Desk's { project, d, o (deskOpen), leadSid, lit(sid) → whether its row is lit }. */
function deskSessionsRow(x, s, card) {
  const { d, leadSid, lit } = x;
  const sid = s.session_id, shut = false;
  // The lead too counts as working while its crew does (#1864: it hands quick checks to crew members).
  const [dot, w0] = deskSessWithHelpers(s);
  // Idle on an item its turn ended on: the item's state, as its head and row say it (#1147, desk/item_state.js).
  const itNow = dot === "idle" && !shut ? deskSessNow(sid) : null;
  const word = dot === "idle" && !shut ? (itNow ? itNow.sess : w0) + bgPills(s, false) : w0;   // "your turn" and what runs on (#867)
  const lead = sid === leadSid || deskIsLead(sid, d.items.filter((i) => deskGroupKey(i.holder) === sid));
  const attrs = sid === leadSid ? `data-desk-lead-chat="${esc(sid)}"` : `data-desk-chat-of="${esc(sid)}"`;
  const mate = (t, past) => deskSessionsMate(x, sid, t, past);
  // Rows only for crew still in play: at work, asking you, or with files git says aren't committed. The rest
  // (committed, set aside, or finished with nothing left to commit) fold into one "N done" line, opened in place and
  // kept the way you left it (deskFoldOpen).
  const team = sessionOf(sid)?.team || [];
  const rank = (t) => (deskMateBusy(t) ? 0 : mateNeeds(sid, t) ? 1 : 2);
  const live = team.filter((t) => deskMateLive(sid, t)).sort((a, b) => rank(a) - rank(b)), done = team.filter((t) => !deskMateLive(sid, t)), open = deskFoldOpen.has(sid);
  const fold = done.length ? `<button class="dk-sfold" data-desk-done-fold="${esc(sid)}" aria-expanded="${open}">${done.length} done · ${open ? "hide" : "show"}</button>${open ? done.map((t) => mate(t, true)).join("") : ""}` : "";
  // The lead's crew too, under its card (#1864: the members its CREW: lines start), as every session's shows.
  const crew = live.map((t) => mate(t, false)).join("") + fold;
  // The card always carries a second line, as every row under it does (#269): the item it's on, else the first line
  // of its latest reply, else how many items it has open; a one-line card read as the strip's header.
  if (card) {
    const cItem = deskSessItem(d, sid), open = d.items.filter((i) => i.state !== "done").length;
    return deskSessRow({ name: deskHolderName(sid), sid, cls: "dk-lcard", mark: "desk", harness: s.harness, mach: s.machine, tag: "Lead", dot, word, item: cItem, line: cItem ? "" : deskSessSaid(sid) || (open ? `${open} open item${open === 1 ? "" : "s"} on this Desk` : "No open items on this Desk"), on: lit(sid), attrs, step: deskStepLine(dot === "", s.compacting_ms ? "Compacting…" : s.doing, s.compacting_ms || s.doing_ms), size: deskSessCache(sid, !cItem && dot !== "", true) }) + crew;
  }
  // On no item: the first line of its latest reply, and when it came beside its size (#185).
  const item = deskSessItem(d, sid), idle = dot !== "" && !item;
  // Its reply's line stays while it's idle, empty till the reply is in, so the row doesn't grow a line (#485).
  return deskSessRow({ name: deskHolderName(sid), sid, mark: sid === leadSid ? "desk" : lead ? "lead" : "session", mach: s.machine, pinHtml: sid === leadSid ? "" : deskPinBtnHtml(s), dot, word, item, line: idle ? deskSessSaid(sid) || "\u00a0" : "", on: lit(sid), attrs, past: shut, step: deskStepLine(dot === "", s.compacting_ms ? "Compacting…" : s.doing, s.compacting_ms || s.doing_ms), size: deskSessCache(sid, idle, true) }) + crew;
}
/** Crew member `t` of session `sid` as a row under it (deskSessionsRow); `past`: one folded under "N done". */
function deskSessionsMate({ project, o }, sid, t, past) {
  const key = t.agent_id || t.call, it = past ? null : deskCrewItem(project, sid, key);
  const [cd, cw] = past ? ["idle", t.state === "aside" ? "set aside" : t.state] : mateNeeds(sid, t) ? ["ask", "needs you"] : deskMateBusy(t) ? ["", t.state] : ["idle", t.state];
  return deskSessRow({ name: t.name, mark: "crew", dot: cd, word: cw, item: it, line: it ? "" : t.what, crew: true, past, loose: !past && !deskMateBusy(t) && !!t.uncommitted,
    step: past ? "" : deskStepLine(cd === "", t.step, t.step_ms || t.started_ms),
    on: (o?.kind === "crew" && o.lead === sid && o.agent === key) || (o?.kind === "sessions" && o.crew?.[0] === sid && o.crew[1] === key), attrs: `data-desk-crew="${esc(key)}" data-lead="${esc(sid)}"` });
}
/** Add session's list of sessions to tick (deskSessions): this Desk's own, then free, recent ones. */
function deskSessionsPicker(project, d, leadSid) {
  // Add session offers this Desk's own sessions (ticked), then a light line and only free, recent ones: none another
  // Desk has, none stopped or idle for over a day (#189).
  const candidates = deskSessionsOf(project, d).filter((r) => deskHasSession(d, r.sid) || (!deskElsewhere(r.sid, d) && !deskSessOld(sessionOf(r.sid))));
  if (leadSid && !candidates.some((r) => r.sid === leadSid)) {
    candidates.unshift({ sid: leadSid, name: deskLeadName(d) });
  }
  candidates.sort((a, b) => Number(deskHasSession(d, b.sid)) - Number(deskHasSession(d, a.sid)));
  const history = new Set(d.work_history || []);
  return `<div class="dk-add-picker" id="desk-add-picker" role="group" aria-label="Desk membership">${candidates.length
    ? candidates.map((r, n) => {
      const member = deskHasSession(d, r.sid), locked = member && history.has(r.sid);
      const line = n > 0 && !member && deskHasSession(d, candidates[n - 1].sid) ? '<div class="dk-add-div" role="separator"></div>' : "";
      return `${line}<label class="dk-add-option"><input type="checkbox" data-desk-member="${esc(r.sid)}" data-project="${esc(project)}"${member ? " checked" : ""}${locked ? " disabled" : ""}><span aria-hidden="true">${deskKindIcon(r.sid === leadSid ? "desk" : r.lead ? "lead" : "session")}</span><span>${esc(r.name)}${r.sid === leadSid ? " · Dispatcher" : ""}${locked ? '<small class="dim">Has work history</small>' : ""}</span></label>`;
    }).join("")
    : '<div class="dim">No project sessions available.</div>'}</div>`;
}
/** Whether session `sid` belongs to a Desk other than `d`: it runs it, is on its list, or holds (or its crew holds) an
 *  item there not done (#189). */
const deskElsewhere = (sid, d) => (state.desk?.projects || []).some((o) => o.project !== d.project && (deskHasSession(o, sid)
  || (o.items || []).some((i) => i.state !== "done" && i.state !== "dropped" && (i.holder?.sid === sid || i.holder?.lead_sid === sid))));
/** An old, finished session: gone, stopped, or idle (not asking you) for over a day (#189). */
const DESK_OLD_MS = 24 * 3600 * 1000;
/** Whether session `s` is cold (#1604), as the Desk column and the Sessions tab fold it under Cold: idle (not at work,
 *  asking you, or with anything running on), holding no open item on any Desk, and its cache gone (with no numbers in
 *  yet: idle for over an hour). Still open: the Desk wakes it for work in its area; Cue closes it after days of this
 *  (hub/close_cold.rs). */
const DESK_COLD_GUESS_MS = 3600 * 1000;
function sessCold(s) {
  if (!s?.session_id || deskSessBusy(s) || s.compacting_ms || s.queued || deskSessWithHelpers(s)[0] !== "idle" || bgPills(s, false)) return false;
  if (sessHoldsItem(s.session_id)) return false;
  const c = deskSessNums(s.session_id);
  return c?.until_ms ? c.until_ms <= now() : now() - (s.since_ms || 0) > DESK_COLD_GUESS_MS;
}
/** Whether session `sid` holds an item not done on any Desk (crew items are their lead's). */
const sessHoldsItem = (sid) => (state.desk?.projects || []).some((d) => (d.items || []).some((i) => i.state !== "done" && i.state !== "dropped" && i.holder && i.holder.kind !== "crew" && i.holder.sid === sid));
/** A closed session of this Desk (closedAll), under Closed: its name, "closed", when; a click opens its chat (Resume). */
function deskClosedRowHtml(c) {
  const name = c.name || baseName(c.cwd) || c.project || "session";
  return deskSessRow({ name, mark: "session", mach: c.machine, dot: "idle", word: "closed", line: `closed ${ago(c.ended_ms)} ago`, past: true, attrs: `data-session="${esc(c.session_id)}"` });
}
/** A live session in Cold idle for over a day: Cue offers to close it (#485). A stopped one is closed already. */
const deskSessStale = (s) => s.state !== "stopped" && !!s.since_ms && now() - s.since_ms > DESK_OLD_MS;
const deskSessOld = (s) => !s || s.state === "stopped" || (deskSessState(s)[0] === "idle" && !!s.since_ms && Date.now() - s.since_ms > DESK_OLD_MS);
/** The line over the lead's card (#263, #359): the same working light a chat shows along its top (.sweep, chat.css), moving
 *  while the lead works (calmer after a quiet spell, still and amber when stuck, as sweep() in chat/thread.js), a plain
 *  lime line while it's idle. No data-sweep: that one is the open chat's, carried over by patch.js. The desk redraws
 *  often, so each new light starts where the clock says its pass is, never over from the left. */
function deskLeadBar(s) {
  if (!(s?.state === "working" || s?.compacting_ms)) return '<div class="dk-lbar"></div>';
  if (s.stuck_ms && !s.compacting_ms) return '<div class="dk-lbar on"><i class="sweep stalled"></i></div>';
  const calm = now() - Math.max(s.doing_ms || 0, s.compacting_ms || 0, s.since_ms || 0) > QUIET_MS, ms = calm ? CALM_MS : SWEEP_MS;
  return `<div class="dk-lbar on"><i class="sweep${calm ? " calm" : ""}" style="animation-duration:${ms}ms;animation-delay:-${Date.now() % ms}ms"></i></div>`;
}
/** The head strip (pick B2), set in from the card's sides so it never meets the window's own colour: the Desk's name
 *  (✎ on hover renames it, as the projects list does; the header's Desks menu switches Desk), ⋯ to hand the Desk to
 *  another session, how many sessions and how many work; then the lead's line (`bar`, #263, #359) and its card (`lead`), which says
 *  "Lead" in a pill by its name and has a divider under it (pick M1, #446: no "Run by" head). */
let deskDeleteAsk = null, deskDeleting = false, deskCloseSelected = new Set();
function deskSessHead(project, n, working, lead = "", bar = "") {
  if (deskRecent[0] !== project) deskRecentPut(project);
  const d = deskOf(project);
  const title = deskName(d);
  const name = pjRenaming === project
    ? `<input class="pj-name-in" data-text="pjname:${esc(project)}" maxlength="40" placeholder="${esc(project)}" aria-label="Rename this Desk" spellcheck="false" value="${esc(draft(`pjname:${project}`).text)}"/>`
    : `<b>${esc(title)}</b><button class="dk-ren" data-pjren="${esc(project)}" aria-label="Rename this Desk"><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 20h4L19 9l-4-4L4 16z"/><path d="M14 6l4 4"/></svg></button>`;
  const more = lead ? `<button class="dk-more-btn" data-desk-change aria-label="Change who runs this Desk"><svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><circle cx="5" cy="12" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="19" cy="12" r="1.8"/></svg></button>` : "";
  // The Desk's one header (#865, chat/head.js deskHead; #932): its icon, "All sessions · " and the Desk's name at the
  // Dispatcher's size, ⋯ at the right, the counts on its quiet line; over it ‹ Items back to the lead's chat, a quiet
  // line as a crew member's page has its back. Switching Desks is the window header's, so no switcher, arrows or dots.
  const nm = pjRenaming === project ? name : `<b>${esc(title)}</b>${name.slice(name.indexOf("<button"))}`;
  const head = `<div class="dkh-r dk-shr"><h1 class="dkh-t">${deskKindIcon("tray")}<span class="dkh-k">All sessions</span><span class="dkh-sep">·</span><span class="dkh-n">${nm}</span></h1><div class="dkh-acts">${more}</div></div>`;
  return `<div class="dk-strip"><div class="dkn-sback">${deskBack("")}</div><div class="dk-sh dkh">${head}<div class="dkh-m dk-subr"><span class="dk-sub">${n} session${n === 1 ? "" : "s"}${working ? ` · ${working} working` : ""}</span></div>${lead && typeof deskSettingsLine === "function" ? deskSettingsLine(deskOf(project)) : ""}${deskHoldsLine(d)}</div><div class="dk-sth" aria-hidden="true"><span>Session and now</span><span>State</span></div>${lead ? `${bar}${lead}` : ""}</div>`;
}
/** A held part of the code as the header says it (#540): the path under src-tauri/src, a glob's extension left off
 *  ("src-tauri/src/hub/desk_*.rs" → "hub/desk_*"). */
const deskHoldArea = (g) => ((g = g.replace(/^src-tauri\/src\//, "")), g.includes("*") ? g.replace(/\.[a-z0-9]+$/i, "") : g);
/** The holds on this Desk's code (#540): every Desk's on its repository, each a quiet line under the header, "cue #509
 *  holds hub/desk_*, ui/desk_* till it lands". */
function deskHoldsLine(d) {
  const hs = d?.holds || [];
  if (!hs.length) return "";
  return `<div class="dk-holds">${hs.map((h) => `<span class="dk-hold">${esc(h.desk_name || h.desk)} #${esc(h.item)} holds ${esc((h.area || []).map(deskHoldArea).join(", "))} till ${esc(h.till || "it lands")}</span>`).join("")}</div>`;
}
/** Session `sid` on `project`'s Desk (`on`) or off it: the sessions its lead routes to without asking you. */
async function deskMember(project, sid, on) {
  try {
    await invoke("desk_member", { project, sid, on });
  } catch (e) {
    renderMain();
    toast(String(e));
  }
}
/** The Desks session `sid` can be put on (#1869): its project's open Desks, and any it's on already. None for a Desk's
 *  lead (of any Desk): a lead runs its own Desk and is never another's session. */
function deskJoinDesks(sid, s) {
  if (!sid || !s?.project || isDeskLead(sid)) return [];
  return (state.desk?.projects || []).filter((d) => (d.members || []).includes(sid) || (!d.closed && deskWorkspace(d) === s.project));
}
const deskJoinOn = (sid, desks) => desks.filter((d) => (d.members || []).includes(sid));
/** ⋯ → one row: "Add to a Desk…", or "On <Desk>" once it's on one, opening the Desks' pop-up (deskJoinHtml). "" when
 *  its project has no Desk, and for a Desk's lead. */
function deskMemberItem(sid, s) {
  const desks = deskJoinDesks(sid, s);
  if (!desks.length) return "";
  const on = deskJoinOn(sid, desks), words = on.length ? `On ${on.map(deskName).join(", ")}` : "Add to a Desk…";
  return `<button data-desk-join="${esc(sid)}">${esc(words)}</button>`;
}
/** The session whose Desks' pop-up is open (from ⋯), or null. */
let deskJoinFor = null;
/** The Desks' pop-up: what being on a Desk means, said once; that it stays on the one it's on too; each of its project's
 *  Desks with Add, or On and Take off. Esc, a click on Esc or outside closes it. */
function deskJoinHtml() {
  const sid = deskJoinFor, s = sid && sessionOf(sid), desks = s ? deskJoinDesks(sid, s) : [];
  if (!desks.length) { deskJoinFor = null; return ""; }
  const on = deskJoinOn(sid, desks);
  const staysHtml = on.length && on.length < desks.length ? `<div class="end-text">Added to another, it stays on ${esc(on.map(deskName).join(", "))} too; either lead can give it work, one item at a time.</div>` : "";
  const rowHtml = (d) => {
    const is = on.includes(d);
    return `<div class="dj-row"><span class="dj-name">${esc(deskName(d))}</span>${is ? `<span class="dj-on">On</span>` : ""}<button class="btn small" data-desk-member-set="${esc(sid)}" data-project="${esc(d.project)}" data-on="${is ? "0" : "1"}">${is ? "Take off" : "Add"}</button></div>`;
  };
  return `<div class="move-scrim dj-scrim" data-desk-join-scrim><div class="move-dialog dj-dialog" role="dialog" aria-labelledby="dj-title">
    <div class="move-title" id="dj-title">Add to a Desk<span class="grow"></span><kbd data-desk-join-close role="button" aria-label="Close">Esc</kbd></div>
    <div class="end-text">Its lead can give it work without asking you.</div>${staysHtml}
    <div class="dj-rows">${desks.map(rowHtml).join("")}</div></div></div>`;
}
if (typeof document !== "undefined") {
  document.addEventListener("click", (e) => {
    if (!deskJoinFor) return;
    const set = e.target.closest?.(".dj-dialog [data-desk-member-set]");
    const close = e.target.closest?.("[data-desk-join-close]") || e.target.matches?.("[data-desk-join-scrim]");
    if (!set && !close) return;
    e.stopPropagation();
    if (close) { deskJoinFor = null; return renderMain(); }
    deskMember(set.dataset.project, set.dataset.deskMemberSet, set.dataset.on === "1");
  }, true);
  document.addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !deskJoinFor) return;
    e.stopPropagation(); e.preventDefault();
    deskJoinFor = null;
    renderMain();
  }, true);
}
