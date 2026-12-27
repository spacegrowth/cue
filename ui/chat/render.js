// Cue UI chat — the chat's HTML: turns, status, the meta line and the ⋯ menu.
/** One turn's steps, between your message and its reply, each its own row as in 0.1.86 (#897): what it did, the file
 *  and how it went, a failed one in red. The newest turn is open (and, while the next one works, the one before it);
 *  older ones fold to one chip ("▸ 6 steps · 2 commands, 1 read, 3 edits, 1 failed"), what it said between them left
 *  in view. While it works, its steps come in as they run, under "Working · N steps". "Show all" opens every step's
 *  output or diff; a step opens on its own when you click it. `live`: the turn it's working on now. `latest`: a turn
 *  open by default. `part`: when you wrote mid-turn, the turn is drawn in parts around your messages ({ from, to } ms);
 *  only the first part has the chip (its count is the whole turn's). `replied`: the chat has its reply (false when you
 *  cut it off: its last words then stay here, or they'd be nowhere). */
function stepsBlock(sid, turn, live, latest, part = { from: -Infinity, to: Infinity }, said = new Set(), replied = true, say = null) {
  // What a Stop hook made it do goes in its own fold at the end (hookFold); the rest is the turn.
  const hooked = turn.items.filter((x) => hookedPart(turn, x) && (x.t !== "say" || !said.has(String(x.text || "").trim())));
  let kept = turn.items.filter((x) => !hookedPart(turn, x));
  // A finished turn's last words are its reply, already in the chat; so are words the chat shows as a
  // reply mid-turn: not twice.
  if (!live && replied) { let end = kept.length; while (end && kept[end - 1].t === "say") end--; kept = kept.slice(0, end); }
  kept = kept.filter((x) => x.t !== "say" || !said.has(String(x.text || "").trim()));
  const steps = kept.filter((x) => x.t === "step");
  const first = part.from === -Infinity;
  const fold = part.to === Infinity ? hookFold(sid, turn, hooked) : "";
  if (!steps.length) return fold ? `<div class="stx" data-key="${esc(`t:${turn.at_ms}:${part.from}`)}">${fold}</div>` : "";
  const items = kept.map((x, i) => [x, i]).filter(([x]) => x.at_ms >= part.from && x.at_ms < part.to);
  const key = `${sid}|${turn.at_ms}`;
  const open = turnOpen(key, live || latest);
  const all = turnAllOpen(key);
  const count = `${steps.length}${turn.more ? "+" : ""} step${steps.length === 1 ? "" : "s"}`;
  const bk = `t:${turn.at_ms}:${part.from}`;
  const head = `<div class="stx-head" data-key="head"><button class="stx-fold" data-turn-fold="${esc(key)}" data-open="${open ? 1 : 0}" aria-expanded="${open}">${live ? `<span class="dot-live"></span>` : `<span class="stx-tri">${open ? "▾" : "▸"}</span>`}<b>${live ? `Working · ${count}` : count}</b>${open ? "" : `<span class="stx-sum"> · ${esc(turnSummary(steps))}</span>`}</button>${open ? `<button class="stx-all" data-turn-all="${esc(key)}">${all ? "Show less" : "Show all"}</button>` : ""}</div>`;
  if (!items.length) return first || fold ? `<div class="stx" data-key="${esc(bk)}">${first ? head : ""}${fold}</div>` : "";
  if (stepsBullets()) return bulletsBlock(sid, turn, { live, open, all, key, bk, items, steps, first, fold, say, now: live && part.to === Infinity });
  let body = "", run = [], runKey = "";
  // A run of steps is keyed by its first step: a paragraph between steps starts the next run.
  const flush = () => { if (run.length) body += `<div class="stx-steps" data-key="run:${esc(runKey)}">${run.join("")}</div>`; run = []; };
  // Over: under the step that started it. A teammate stays in the list above the box instead.
  const finished = new Map(helpersOf(sid).filter((h) => !helperRunning(h) && !h.teammate).map((h) => [h.step, h]));
  items.forEach(([x, i]) => {
    // Folded: only its steps go; what it said to you stays (a fold never hides its words).
    if (x.t !== "say") { if (!open) return; if (!run.length) runKey = x.id; run.push(stepLine(sid, x, all)); const h = finished.get(x.id); if (h) run.push(bgRow(sid, h)); return; }
    flush();
    // New words unroll top to bottom, quicker for short ones.
    const ms = Math.min(REVEAL_MS, 250 + x.text.length * 2);
    body += `<div class="stx-say msg" data-key="${esc(itemKey(turn, x, i))}" style="--rv:${ms}ms">${stepSayHtml(sid, x.text, say)}</div>`;
  });
  flush();
  if (!first) return body || fold ? `<div class="stx" data-key="${esc(bk)}">${body}${fold}</div>` : "";
  return `<div class="stx" data-key="${esc(bk)}">${head}${open && turn.more ? `<div class="stx-more dim" data-key="more">${turn.more} earlier steps not shown</div>` : ""}${body}${fold}</div>`;
}
/** Settings → Chat → "Bullets with a clock" (#931; off unless you turn it on): a turn as bullets, one for each thing
 *  it said with the steps that followed it. On the left, when that bullet started (the live one counts up); a bullet
 *  with a failed step gets a red ring; the live bullet pulses with its running step under it. "N steps ›" opens a
 *  bullet's steps as rows (a row opens its output, as ever). The turn's count sits in a bar at the top that stays
 *  in view while it works ("Read 4 files, edited 3 · ● 4:12"); once it's done the same line, the clock turned into
 *  a ⌄ ("Read 4 files, edited 3, ran the tests 3 times ⌄", #1299, #1306), opens and closes the bullets. A turn of one
 *  step is just that step, running and done. */
const stepsBullets = () => !!state.settings?.steps?.bullets;
/** Up to this many steps with no words between them, a reply shows just its step rows, no sentence over them (#1306). */
const SHORT_STEPS = 3;
const bulletOpen = new Map();   // "sid|turn|bullet" -> open? (your choice over Settings → Steps "Everything")
/** A turn's items as bullets: each thing it said starts one, its steps follow; steps before it said anything are a
 *  bullet of their own ("First steps"). */
function bulletGroups(items) {
  const groups = [];
  for (const [x, i] of items) {
    if (x.t === "say" || !groups.length) groups.push({ say: x.t === "say" ? [x, i] : null, steps: [] });
    if (x.t !== "say") groups.at(-1).steps.push(x);
  }
  return groups;
}
/** `whole`: the turn is an agent's whole work (helpers.js agentBullets), always open, so no fold of the turn ever closes
 *  it: past SHORT_STEPS, steps with no words between them still go under a bullet's "N steps ›", as a talking agent's do. */
function bulletsBlock(sid, turn, { live, open, all, key, bk, items, steps, first, fold, say, now: atWork = live, plain = false, whole = false }) {
  const bad = steps.filter((x) => x.bad).length;
  const groups = bulletGroups(items);
  const many = (n, w) => `${n} ${w}${n === 1 ? "" : "s"}`;
  // While it works and once it's done the turn is drawn with the same parts, so it settles into its finished line in
  // place (#1306): nothing goes away and comes back, the block's height glides (chat/patch.js settleHeight).
  const liveMark = live ? ` data-live="1"` : "";
  // One grey sentence of what it did (#1299, option J). While it works, the clock after it ("· ● 1:12"); once done,
  // that turns into ⌄ and a click opens or closes its steps. Each bullet's "N steps" opens its own.
  const tail = live ? `<span class="stx-live"> · <span class="dot-live"></span><span data-clock="${turn.at_ms}">${clockText(now() - turn.at_ms)}</span></span>` : ` ${open ? "⌄" : "›"}`;
  const head = !first ? "" : `<div class="stx-head${live ? " bul-pin" : ""}" data-key="head"><button class="stx-fold stx-did"${live ? "" : ` data-turn-fold="${esc(key)}"`} data-open="${open || live ? 1 : 0}" aria-expanded="${open || live}"><span class="stx-sum">${esc(didSentence(steps))}${bad ? ` · <span class="bul-bad">${bad} failed</span>` : ""}${tail}</span></button></div>`;
  // Steps with no words between them (#1306): the steps themselves as rows, running and done alike, the running one's
  // dot its only live mark; no "First steps" bullet. Its words at the end (the reply being written) don't count.
  // Over SHORT_STEPS, the sentence over them; one step, just that step (#1299), whatever it said around it.
  // The whole turn's, not this part's: a turn you wrote into is drawn in parts, all the same way.
  const lastStep = turn.items.findLastIndex((x) => x.t !== "say");
  const talked = turn.items.some((x, n) => x.t === "say" && n < lastStep);
  if (!turn.more && (steps.length === 1 || (!talked && !(whole && steps.length > SHORT_STEPS)))) {
    const top = steps.length > SHORT_STEPS ? head : "";
    if (top && !live && !open) return `<div class="stx bul" data-key="${esc(bk)}">${top}${fold}</div>`;
    // A run of steps is one list, keyed by its first step, so a step landing only adds its own row.
    let body = "", run = [], runKey = "";
    const flush = () => { if (run.length) body += `<div class="stx-steps" data-key="run:${esc(runKey)}">${run.join("")}</div>`; run = []; };
    for (const [x, i] of items) {
      if (x.t !== "say") { if (!run.length) runKey = x.id; run.push(stepLine(sid, x, all, plain)); continue; }
      flush();
      body += `<div class="stx-say msg" data-key="${esc(itemKey(turn, x, i))}">${stepSayHtml(sid, x.text, say)}</div>`;
    }
    flush();
    return top || body || fold ? `<div class="stx bul"${liveMark} data-key="${esc(bk)}">${top}${body}${fold}</div>` : "";
  }
  if (!live && !open) return head || fold ? `<div class="stx bul" data-key="${esc(bk)}">${head}${fold}</div>` : "";
  const rows = groups.map((g, n) => {
    const gk = `${key}|${g.say ? g.say[0].at_ms : g.steps[0]?.id ?? n}`;
    // The one at work: the last bullet of the turn's last part. A turn you wrote into while it ran is split at your
    // message, and the part above it pulses and runs nothing.
    const isNow = atWork && n === groups.length - 1;
    const opened = bulletOpen.has(gk) ? bulletOpen.get(gk) : all;
    const start = g.say ? g.say[0].at_ms : g.steps[0]?.at_ms ?? turn.at_ms;
    const gbad = g.steps.filter((x) => x.bad).length;
    const running = isNow ? g.steps.findLast((x) => !x.done) : null;
    const time = isNow ? `<span class="bul-t" data-clock="${turn.at_ms}">${clockText(now() - turn.at_ms)}</span>` : `<span class="bul-t">${clockText(start - turn.at_ms)}</span>`;
    const text = g.say ? stepSayHtml(sid, g.say[0].text, say) : `<span class="dim">${first ? "First steps" : "After your message"}</span>`;
    const count = g.steps.length ? `<button class="bul-n" data-bul="${esc(gk)}" data-open="${opened ? 1 : 0}" aria-expanded="${opened}">${gbad ? `<span class="bul-bad">${gbad} failed · </span>` : ""}${many(g.steps.length, "step")} ${opened ? "⌄" : "›"}</button>` : "";
    const run = running && !opened ? `<div class="bul-run"><span class="dot-live"></span><span class="bul-cmd">${esc(running.verb)}${running.subject ? ` <span class="${running.mono ? "mono" : ""}">${esc(running.subject)}</span>` : ""}</span><span class="dim">· <span data-ago="${running.at_ms}">${ago(running.at_ms)}</span></span></div>` : "";
    const rowsHtml = opened && g.steps.length ? `<div class="stx-steps">${g.steps.map((x) => stepLine(sid, x, false, plain)).join("")}</div>` : "";
    return `<div class="bul-row ${isNow ? "now" : "done"}${gbad ? " fail" : ""}${opened ? " open" : ""}" data-key="g:${esc(gk)}"><div class="bul-c">${time}</div><i class="bul-dot"></i><div class="bul-b"><div class="bul-l"${g.steps.length ? ` data-bul-line="${esc(gk)}"` : ""}><div class="bul-x msg">${text}</div>${count}</div>${run}${rowsHtml}</div></div>`;
  }).join("");
  return `<div class="stx bul"${liveMark} data-key="${esc(bk)}">${head}${rows}${fold}</div>`;
}
/** Whether a turn's steps are open: your choice, else open for the newest turn (`fresh`), or every turn with
 *  Settings → Steps "Everything"; "Hidden" draws none. */
const turnOpen = (key, fresh = false) => (turnFold.has(key) ? turnFold.get(key) : stepsMode() === "all" || (stepsMode() === "line" && fresh));
/** Whether a turn's steps each show their output or diff ("Show all", or Settings → Steps "Everything"). */
const turnAllOpen = (key) => stepsMode() === "all" || turnAll.has(key);
/** A turn's "After a stop hook": folded, what the hook made it do and write (a checklist, the commands it
 *  ran for it), so it never reads as the answer, live or after. "" when no hook sent it back. */
function hookFold(sid, turn, hooked) {
  if (!hooked.length) return "";
  const key = `${sid}|${turn.at_ms}`, open = hookOpen.has(key);
  const busy = hooked.some((x) => x.t === "step" && !x.done);
  const body = open ? hooked.map((x, i) => x.t === "step" ? `<div class="stx-steps">${stepLine(sid, x, false)}</div>` : `<div class="stx-say msg" data-key="${esc(itemKey(turn, x, i))}">${md(x.text)}</div>`).join("") : "";
  return `<div class="follow stx-hook" data-key="hook"><button class="thread-toggle" data-hook-fold="${esc(key)}">${busy ? `<span class="dot-live"></span>` : ""}After a stop hook ${open ? "▴" : "▾"}</button>${open ? `<div class="follow-body">${body}</div>` : ""}</div>`;
}
/** A turn since your last message (`since`) has its "After a stop hook" in the chat, so the reply's own copy
 *  of it, from its card, isn't drawn as well. Since, not the last turn only: a background task reporting
 *  after the hook starts a turn of its own, and the hook's part stays in the one before. */
const hookInChat = (sid, since) => stepsMode() !== "hidden" && !!stepFeeds.get(sid)?.turns?.some((t) => t.hooked_ms && t.hooked_ms >= since);
/** The first words of a message or a turn's prompt, to tell which message a turn answers. */
const promptHead = (t) => String(t || "").replace(/\s+/g, " ").trim().slice(0, 60);
/** The message of yours in `ex` that turn `t` answers: one whose words its prompt starts with (or the other way),
 *  the nearest in time. Its steps go after it, however the two were stamped (#1179): Cue stamps your message, the
 *  session's transcript its steps, and a clock between them a little off put the steps above it. null: none. */
function turnAsked(ex, t) {
  const p = promptHead(t.prompt);
  if (!p) return null;
  let best = null;
  for (const e of ex) {
    if (e.role !== "you") continue;
    const m = promptHead(e.text);
    if (!m || !(m.startsWith(p) || p.startsWith(m) || (p.length >= 12 && String(e.text).includes(p)))) continue;
    if (!best || Math.abs(e.at_ms - t.at_ms) < Math.abs(best.at_ms - t.at_ms)) best = e;
  }
  return best && Math.abs(best.at_ms - t.at_ms) < 10 * 60000 ? best : null;
}
/** The chat with each turn's steps put in by time: after your message, before the reply. `extra`:
 *  more lines to place by time (what you chose on a decision, when you chose it). `hides(at, turn)`: a turn's steps that
 *  aren't drawn (a page's folded turns, chatHtml `page.folds`). `say(text)`: the words being written as a page shows
 *  them (chatHtml `page.say`). */
function withSteps(sid, s, ex, rows, extra = [], hides = null, say = null) {
  const f = sid && stepFeeds.get(sid);
  const first = ex[0]?.at_ms ?? 0;
  const o = s?.session_id && typeof older !== "undefined" ? older.get(s.session_id) : null, atStart = !!(o?.done || o?.tdone);
  const turns = convTurnsUntil(sid, f?.turns || []), lastTurn = turns.at(-1);
  // Replies older than the turns its feed keeps (from before a restart, say): their steps come from its whole log.
  if (f?.partial && ex.length && first < (f.live?.[0]?.at_ms ?? 0)) queueMicrotask(() => loadPastSteps(sid, first));
  // Its replies, already in the chat: a Stop hook that made it carry on leaves the answer mid-turn.
  const said = new Set(ex.filter((e) => e.role === "agent").map((e) => e.text.trim()));
  // A turn you wrote into while it ran is split at your messages, so the chat stays in time order. The turn a
  // working session is on is always drawn, however old (a loop's chat follows its lead live, #984).
  const blocks = turns
    .filter((t) => (t.items.at(-1)?.at_ms ?? t.at_ms) >= first || (t === lastTurn && (!ex.length || s?.state === "working")))
    .flatMap((t) => {
      // After the message it answers, even one stamped later than its first steps (#1179).
      const asked = turnAsked(ex, t);
      const start = Math.max(t.items[0]?.at_ms ?? t.at_ms, asked ? asked.at_ms + 0.25 : -Infinity), end = Math.max(t.items.at(-1)?.at_ms ?? start, start);
      const next = turns[turns.indexOf(t) + 1]?.at_ms ?? Infinity;
      const replied = ex.some((e) => e.role === "agent" && !askLnOf(e) && e.at_ms >= start && e.at_ms < next);
      // The newest turn, and while that one works, the one before it too (cut off, its last step stays in view).
      const latest = t === lastTurn || (s?.state === "working" && t === turns.at(-2));
      const cuts = ex.map((e) => e.at_ms).concat(extra.filter((x) => x.cut).map((x) => x.at)).filter((a) => a > start && a <= end).sort((a, b) => a - b);
      const bounds = [-Infinity, ...cuts, Infinity];
      return cuts.concat([null]).map((_, k) => ({
        at: k === 0 ? start : cuts[k - 1] + 0.5,
        html: stepsBlock(sid, t, t === lastTurn && s?.state === "working", latest, { from: bounds[k], to: bounds[k + 1] }, said, replied, say),
        turn: t,
      }));
    })
    .filter((b) => !hides?.(b.at, b.turn))
    // A crew-log row (a judgment call, `decided`) older than the first message drawn waits till Earlier messages
    // reaches its time: drawn now, every older one would stack at the top, then move up as each page loads. Once the
    // start of the conversation is loaded there's nothing more to wait for, and it's drawn there.
    .concat(ex.length && !atStart ? extra.filter((x) => !("decided" in x) || x.at >= first) : extra)
    .filter((b) => b.html)
    .sort((a, b) => a.at - b.at);
  if (!blocks.length) return rows;
  const out = [];
  let b = 0;
  ex.forEach((e, n) => { while (b < blocks.length && blocks[b].at < e.at_ms) out.push(blocks[b++].html); out.push(rows[n]); });
  while (b < blocks.length) out.push(blocks[b++].html);
  return out;
}
/** Agent: full-width prose, every reply whole, however long or old (#1467: no fold, no Show all). You: a compact
 *  tinted bubble on the right. Another session: a striped bubble saying which one (sent by its agent, or forwarded by you). */
/** `paged`: the Active pane's chat, which loads earlier messages as you scroll up. */
/** "Not sent" for one of the agent's own screens, which Cue says to run in a terminal: a button that does, in Cue's
 *  own terminal in the session's folder (on this Mac only: one on a machine is run there). */
function runHereBtn(via, s) {
  const line = /run (.+?) in a terminal in /.exec(via)?.[1];
  if (!line || !s?.cwd || s.machine) return "";
  return ` <button class="mg-btn run-here" data-act="run-here" data-line="${esc(line)}" data-cwd="${esc(s.cwd)}">Run it in a terminal</button>`;
}

/** A crew member's review (the lead's reply to Cue's request) folds into that request's bubble: not a message of its
 *  own (its findings and buttons are on the member's row in the crew's tray, team.js). `reviews`: the replies folded
 *  (index → name); `reviewAt`: the request's index → its review. */
function reviewFolds(ex, team) {
  const reviews = reviewReplies(ex, (name) => [...team].reverse().find((m) => m.name === name)?.review || "");
  const reviewAt = new Map();
  for (const [k, name] of reviews) {
    for (let n = k - 1; n >= 0; n--) if (ex[n].role === "you" && cueSaid(ex[n].text)?.review) { reviewAt.set(n, { name, text: ex[k].text, team }); break; }
  }
  return { reviews, reviewAt };
}

/** `page`: a page that draws this chat as its own: `extra`, more rows of its own placed
 *  by time ({ at, html }, each keyed). It folds replies as the chat does. The Desk's lead chat (desk.js deskChat):
 *  `lines`, md's hook that draws the lead's own ITEM/ROUTE/DONE/CONTEXT lines; `noActs`, no Send to… on its messages (only a hand-off's inert tail, desk/earlier.js).
 *  `reply(e, key)`: { text, after } a reply drawn as the page splits it; `say(text)`: the words being written, likewise.
 *  `folds(ex)`: turns the page folds to a line of its own (an item's page, the holder's turns about other items):
 *  { skip: the messages not drawn, by index; rows: its fold lines, placed by time; hides(at): their steps }.
 *  `acts({ st, sid, held })`: a held or queued message's controls as the page has them (heldRow, queuedRow).
 *  `dkOut`: a Desk chat that doesn't draw the lead's lines (a session's, an item's): Cue's messages to it (hand-offs,
 *  sent back, landed…) leave it all the same, for Activity (#789).
 *  `band(e)`: the lead chat's hand-off band for message `e`, drawn in its place ("" for any other; desk/earlier.js
 *  deskHandoffBand, #962).
 *  `pending`: what you sent from the page's own box that the thread doesn't show yet (the Desk's, #688), each drawn
 *  as the chat's own outbox is (outboxRow): { text, images, at, key, m: its msgLine state, head, picsHtml }. */
function chatHtml(it, s, harness, paged = false, page = null) {
  const original = conversation(it, s);
  const ex = original.map(deskSaidE);
  // An ask the hub noted ("Bash: …") is drawn as an ask with your answer beside it, not as its words (chatAsks).
  const { asks, answers, decided, hidden } = chatAsks(ex, asksUp(s?.session_id || it?.session_id));
  const lastAgent = ex.findLastIndex((e, n) => e.role === "agent" && !asks.has(n));
  const project = s?.project || it?.project || "";
  const sid = s?.session_id || it?.session_id;
  // What you chose on a decision sits in the chat when you chose it (later steps come below it).
  const K = keyer();
  // …unless its ask line in the thread already shows that answer beside it. (An answer with no ask before it, a
  // terminal dialog's "chose 1. …", is no ask's: the result line says it, and that answer isn't drawn again.)
  const near = (at) => !!it?.resolved_ms && Math.abs(at - it.resolved_ms) < 5000;
  const shown = [...asks.values()].some((a) => a.answer && near(a.answer.at_ms));
  const chose = it && !isPending(it) && it.resolved_ms && !shown ? [{ at: it.resolved_ms, html: keyed(resultLine(it), "chose") }] : [];
  const ran = sid ? (ranLog.get(sid) || []).map((e, n) => ({ at: e.at, html: keyed(ranCard(sid, e, n), K(`ran:${e.at}`)) })) : [];
  const restarts = sid ? (state.restarted?.[sid] || []).map((r, n, all) => ({ at: r.at_ms, html: keyed(restartLine(sid, r, n === all.length - 1), K(`rs:${r.at_ms}`)) })) : [];
  if (sid && typeof handsFreeEndRows === "function") restarts.push(...handsFreeEndRows(sid, K));   // "Hands-free ended · …" (#1890)
  const { reviews, reviewAt } = reviewFolds(ex, s?.team || []);
  const fold = page?.folds?.(ex);
  // Every chat draws its turns' steps (#897, the Desk lead's too), unless Settings → Steps hides them.
  const stepsOf = stepsMode() === "hidden" ? null : sid;
  // Which chat this is (chat/who.js chatPlace): the Desk's lead, session or item chat, else the Board's.
  const chat = page?.chat || (page?.lines ? "lead" : page?.dkOut ? "session" : "board");
  const c = { it, s, harness, paged, page, original, ex, asks, answers, decided, hidden, lastAgent, project, sid, near,
    chose, reviews, reviewAt, fold, chat };
  const msgRows = ex.map((e, n) => keyed(chatRowHtml(c, e, n), K(`${e.role[0]}:${e.at_ms}`)));
  // A Desk chat (#688, #789, desk/runs.js): the Desk's own rows leave it; Activity has them, and a turn's steps go with
  // its messages (#914).
  const dkChat = (page?.lines || page?.dkOut) && typeof dkFoldRows === "function";
  const hides = !dkChat ? fold?.hides : (at, t) => !!fold?.hides?.(at) || (!!t && dkTurnLeft(sid, ex, msgRows, t, !!page?.lines));
  chatSayPage = page;   // its steps' words drawn as its replies are (chat/helpers.js stepSayHtml, #1762)
  let drawn; try { drawn = withSteps(stepsOf, s, ex, msgRows, chose.concat(ran, restarts, page?.extra || [], fold?.rows || [], chatWaitRows(s, page, K)), hides, page?.say); } finally { chatSayPage = null; }
  const folded = dkChat ? dkFoldRows(drawn) : drawn;
  // The Desk lead's chat (#1338): its replies with nothing of yours between them under one head, which says "Desk lead"
  // (#1461), whichever session runs it now (after a compaction, a hand-off, an earlier lead's messages).
  const lead = chatLeadWho(page);
  const rows = turnHeads(pickLast(folded), harness, it?.machine || s?.machine, lead);
  // …so a page of Cue's log can be all the Desk's (a run of its updates and the lead's answers to them, as after an
  // install, #869) and draw nothing: the chat loads the next page by itself until enough of the conversation shows,
  // and says Loading earlier messages… meanwhile, never "No messages yet" over messages still in the log.
  const filling = dkChat && paged && sid && fillOlder(sid, msgRows.filter((r) => r && !dkRow(r)).length);
  for (const o of outbox) if (o.sid === (s?.session_id || it?.session_id) && !landed(o)) rows.push(outboxRow(o, s, K(`out:${o.at}`), page));
  for (const o of page?.pending || []) rows.push(outboxRow(o, s, K(o.key || `p:${o.at}`), page));
  if (s?.send_at) rows.push(sendAtRow(s, page));
  return rows.length || filling ? (paged && sid && !page?.noOlder ? keyed(olderRow(sid, harness), "older") : "") + rows.join("") : ran.length ? ran.map((r) => r.html).join("") : `<div class="dim cv-empty" data-key="empty">No messages yet in this session.</div>`;
}
/** Each of the agent's turns opens with one quiet line, "Claude Code · 6m ago" (#1156, option D of #1155),
 *  so a busy stretch reads as separate turns; the replies under it give up their own head (the name is said once a
 *  turn). A turn: the first block of its steps (data-key "t:<ms>:-Infinity"), or steps or a reply after anything else,
 *  and the steps and replies right after it; a reply straight after a reply starts one too (no steps drawn). The line
 *  says its first reply's head (with how long the turn took, from whichever reply has it), else when its steps began.
 *  `rows`: chatHtml's, in order; anything else (your bubble, an ask, Cue's line) ends a turn.
 *  `lead`: "Desk lead", in its chat (#1338, #1461): the head says it, not "Claude Code", and its replies and steps
 *  run on under one head until something else in the chat (your message) comes between them: its turns on Cue's
 *  notices are in Activity, so the replies left are one conversation with you. */
function turnHeads(rows, harness, machine, lead = "") {
  const tag = (h) => /^\s*<div\b[^>]*>/.exec(h || "")?.[0] || "";
  const kind = (h) => { const t = tag(h); return /\bclass="stx\b/.test(t) ? "steps" : /\bclass="[^"]*\bmg-agent\b/.test(t) ? "reply" : ""; };
  const HEAD = /<div class="mg-h">([\s\S]*?)<\/div>/;
  const out = [];
  // Just its name and age, no mark (#1156: "just show claude code").
  let run = null;
  const flush = () => {
    if (!run) return;
    const inners = [];
    const body = run.rows.map((h) => (kind(h) === "reply" ? h.replace(HEAD, (_, inner) => (inners.push(inner), "")) : h));
    const told = inners.map((x) => x.indexOf(' · <span class="told-meta">')).findIndex((i) => i >= 0);
    let inner = inners.length ? inners[0] : mgAgentHead(harness, machine, run.at);
    if (told > 0) inner += inners[told].slice(inners[told].indexOf(' · <span class="told-meta">'));
    if (lead) inner = inner.replace(/<span class="mg-who">[^<]*<\/span>/, `<span class="mg-who">${esc(lead)}</span>`);
    const k = /\bdata-key="([^"]*)"/.exec(tag(run.rows[0]))?.[1] || String(run.at);
    out.push(`<div class="mg-th" data-key="th:${esc(k)}">${inner}</div>`, ...body);
    run = null;
  };
  for (const h of rows) {
    if (!h) continue;
    const k = kind(h);
    if (!k) { flush(); out.push(h); continue; }
    const first = k === "steps" && /\bdata-key="t:\d+:-Infinity"/.test(tag(h));
    if (run && (lead || (!first && !(k === "reply" && run.last === "reply")))) { run.rows.push(h); run.last = k; continue; }
    flush();
    run = { rows: [h], last: k, at: Number(/\bdata-(?:key="t:|at=")(\d+)/.exec(tag(h))?.[1]) || now() };
  }
  flush();
  return out;
}
/** A chat's rows with your pick's line (#917, desk/cue_said.js cuePickedChat: "You picked F — #943 builds it") moved
 *  below the holder's answer to it (#944): after every row that follows it, up to your next message. Cue tells the
 *  holder at pick time, so its reply would otherwise sit under the line. */
function pickLast(rows) {
  const told = (h) => /^\s*<[a-z0-9]+\b[^>]*\bclass="[^"]*\bdk-pick-told\b/i.test(h || "");
  const yours = (h) => /^\s*<[a-z0-9]+\b[^>]*\bclass="[^"]*\bmg-you\b/i.test(h || "");
  if (!rows.some(told)) return rows;
  const out = rows.slice();
  for (let i = out.length - 1; i >= 0; i--) {
    if (!told(out[i])) continue;
    let j = i + 1;
    while (j < out.length && !yours(out[j]) && !told(out[j])) j++;
    if (j > i + 1) out.splice(j - 1, 0, ...out.splice(i, 1));
  }
  return out;
}
/** Message `e`, the `n`th of chatHtml's thread, as drawn there: an ask, a decision, a card of a page's or Cue's own, a
 *  bubble of yours or the agent's reply; "" for one not drawn. `c`: what chatHtml worked out for the whole thread. */
function chatRowHtml(c, e, n) {
  const { it, s, harness, page, asks, answers, decided, hidden, chose, near, reviews, reviewAt, fold, sid } = c;
  if (fold?.skip.has(n) || hidden.has(n)) return "";
  // Cue's messages a chat that keeps Cue's in it leaves out (#1191, a loop's: Cue's answers to its lines, Noted…,
  // Queued…, Refused…); its Activity still has them.
  if (page?.cueOut?.(e)) return "";
  // The Desk lead's chat: where a new lead took over, the hand-off band in place of Cue's message that started it (#962).
  const band = e.role === "you" && page?.band?.(e);
  if (band) return band;
  // Cue's hand-off of this session (#1132): the same band, in its own chat (not in a lead's chat, which has its own).
  const hoff = !page?.lines && typeof handoffBandHtml === "function" && handoffBandHtml(s, e);
  if (hoff) return hoff;
  // Another Desk's band in the lead's chat goes to Activity (chat/who.js chatPlace, #837): marked the Desk's, it leaves.
  const out = (h) => (chatPlace(e, c.chat) === "activity" && typeof dkMark === "function" ? dkMark(h, "peer") : h);
  // From another Desk's session, in a lead's chat: a band across the chat (desk/lead.js, #472); any other message
  // between sessions, got or sent: the same band, From or To that session (thread.js peerMsgBand).
  // One from another Desk stays in the lead's chat (#1143), whatever runs that lead; so does one any session sent it
  // straight (#1171, thread.js peerSender), its answer under it; a teammate's is Activity's.
  // The Desk lead's chat shows only messages between Desks (#1199): what passed between the lead and a session, either
  // way, is Activity's (and the item's), however it started.
  if (e.role === "peer") {
    const cross = typeof deskPeerBand === "function" && !e.to && deskPeerBand(sid, e);
    if (cross) return cross;
    if (typeof deskLeadNote === "function" && c.page?.you === deskLeadNote && typeof dkMark === "function") return dkMark(peerMsgBand(sid, e), "peer");
    return peerSender(sid, e) ? peerMsgBand(sid, e) : out(peerMsgBand(sid, e));
  }
  if (answers.has(n)) return "";
  if (decided.has(n)) return chose.length && near(e.at_ms) ? "" : chatDecisionLine(decided.get(n), e.at_ms);
  if (asks.has(n)) return chatAskHtml(`${s?.session_id || it?.id}:${e.at_ms}`, e, asks.get(n), harness, it?.machine || s?.machine, chatLeadWho(page));
  // Another Desk's lead, through Cue (TELL DESK, TELL DESKS, a HOLD, #540): the same band (desk/lead.js), in the chat
  // however Cue marked it (#1143: not Activity's).
  const told = e.role === "you" && typeof deskToldBand === "function" && deskToldBand(sid, e);
  if (told) return told;
  const relay = typeof deskRelayRowHtml === "function" && deskRelayRowHtml(c, sid, e, n); // #1172, desk/lead.js
  if (relay) return relay;
  // Who said it, from its tags (chat/who.js, #837): Cue's is its card, its quiet line, or Activity's in a Desk chat
  // (chatCueRow marks it so), never your bubble; its words only pick how it looks. A message from before the tags
  // goes on as it always did, below.
  const place = chatPlace(e, c.chat);
  // The lead's "Reviewing <name> in the background.": one quiet line that follows that review (team.js).
  const rv = e.role === "agent" && !reviews.has(n) && reviewingLineHtml(sid, s?.team, c.ex, n, reviews);
  if (rv) return out(rv);
  if (place === "reply") return reviews.has(n) ? "" : chatAgentHtml(c, e, n);
  if (place !== "bubble") return chatCueRow(page, s, sid, e, n, reviewAt) || "";
  // Your send-back of an item ("Not done", #688): your bubble with the item's head, as your other words about it.
  if (e.role === "you" && youBack(e)) return chatYouHtml(c, e, n);
  // In a Desk chat, your words that went in one message with a session's words for the lead (#812: you wrote while it
  // was busy): your bubble with only yours, the lead's answer under it; the session's words are Activity's (runs.js).
  const mixed = e.role === "you" && (page?.lines || page?.dkOut) && typeof deskRelaySplit === "function" && deskRelaySplit(e.text);
  if (mixed?.yours) return chatYouHtml(c, { ...e, text: mixed.yours }, n);
  const cueRow = e.role === "you" && chatCueRow(page, s, sid, e, n, reviewAt);
  if (cueRow) return cueRow;
  if (reviews.has(n)) return "";
  const fwd = e.role === "you" && FORWARDED.exec(e.text);
  if (fwd) return peerBubble(fwd[2], "forwarded by you", e.at_ms, fwd[1], fwd[3]);
  if (e.role === "you") return chatYouHtml(c, e, n);
  return chatAgentHtml(c, e, n);
}
/** Your-side message `e` (the `n`th) when it's Cue's or a page's own, not your words: what Cue sent the lead for its
 *  crew, a page's own card, the Desk's hand-off, Cue's message to the session; "" for any other. Also how Activity
 *  draws them (desk/runs.js dkActivityRows), so the same message reads the same there. */
function chatCueRow(page, s, sid, e, n, reviewAt) {
  // What Cue sent the lead for its crew: Cue's bubble on the right, never yours (team.js). A page's own drawing first.
  // Each of these is the Desk's own (data-dk, desk/runs.js): it leaves the chat for Activity, unless it's meant for you.
  // Your pick (#667, "… picked option B2 on #d5 …") and your words Cue passed on (on its question, #651) are yours,
  // not the Desk's: they stay.
  // Marked Cue's (#837, chat/who.js): its tag says whether it stays (your words on Cue's question) or leaves; an older
  // message without the mark, its words. Asked of this chat (#909): in the lead's, Cue's message not drawn as another
  // Desk's band above (a SHOW: desk answer once sent as one) is Activity's too, never left in the chat as yours.
  const mine = () => (chatFrom(e) === "cue" ? (chatPlace(e, page?.lines ? "lead" : "session") === "activity" ? "cue" : "yours")
    : /\bpicked option \S+ on #/.test(e.text || "") ? "picked" : typeof cueMsgOf === "function" && cueMsgOf(e.text)?.tag === "Your words" ? "yours" : "cue");
  const dk = (h, kind = mine()) => ((page?.lines || page?.dkOut) && typeof dkMark === "function" ? dkMark(h, kind) : h);
  const own = e.role === "you" && page?.you?.(e, n);
  if (own) return dk(own);
  // The Desk's hand-off of an item: a card, Cue's standing words to the session left out (desk/lead.js).
  const hand = e.role === "you" && typeof deskHandHtml === "function" && deskHandHtml(e);
  // Built from your pick (#917): its chat opens with where it came from, and the card itself goes to Activity
  // (desk/runs.js dkLinesOf takes it out of the row's template).
  const from = hand && (page?.lines || page?.dkOut) && typeof deskFromPickChat === "function" && deskFromPickChat(e, sid);
  if (from) return `${dkMark(from, "picked")}<template class="dk-taken">${dk(hand, "route")}</template>`;
  if (hand) return dk(hand, "route");
  // Your pick, as Cue told the item's holder (#917): one line that stays in its chat, the item that builds it a link.
  const pick = e.role === "you" && typeof cuePickedChat === "function" && cuePickedChat(e, sid);
  if (pick) return dk(pick, "picked");
  const cue = e.role === "you" && cueSaid(e.text);
  if (cue) return dk(cueSaidLine(cue, `${sid}:${e.at_ms}`, e.text, { st: "delivered", to: msgTo(s), at: msgTaken(e) }, reviewAt.get(n)));
  // Cue's own message to the session (a send-back, a reopen, a refusal…, #478): one short plain line, its full text
  // folded under it (desk/cue_said.js).
  const cm = e.role === "you" && typeof cueMsgHtml === "function" && cueMsgHtml(e, s, `${sid}:${e.at_ms}:cue`, e.unsent ? { st: "failed", why: e.no_wake ? esc(noWakeWhy(e) || "it didn't wake for this") : esc(unsentWhy(e)), to: msgTo(s) } : e.pending ? { ...(typedQueued(s) || slowSending(sid, e) || { st: "sending" }), to: msgTo(s) } : { st: "delivered", to: msgTo(s), at: msgTaken(e) });
  if (cm) return dk(cm);
  // Any other message Cue sent it, marked Cue's by the hub as it went (#836): one quiet line of Cue's, never your bubble.
  return chatFrom(e) === "cue" && typeof cueQuietHtml === "function" ? dk(cueQuietHtml(e, s, `${sid}:${e.at_ms}:cueq`)) : "";
}
/** A page's own head on your words `e` (the Desk: what item they're about) and the words without it. Anywhere else (a
 *  session's own chat) your words from an item's page show the same way, Cue's words around them left out (#605). */
const youHeadOf = (page, e) => (page?.youHead ? page.youHead(e) : typeof deskAboutHead === "function" ? deskAboutHead(e) : null);
/** Message `e` is your send-back of a Desk item (desk/cue_said.js cueBackOf): drawn as yours, never as Cue's card. */
const youBack = (e) => typeof cueBackOf === "function" && !!cueBackOf(e?.text);
/** Send again on a message of yours that didn't go (`attrs`: what sends it, the board's resend or a page's own). */
const sendAgainBtn = (attrs) => `<button class="q-now" ${attrs}>Send again</button>`;
/** Cancel beside Send again (#1657), only on a message Cue still holds (never handed to a session or the lead: a Desk
 *  send that couldn't go): it leaves the chat and is never sent (`attrsHtml`: what drops it). A message already handed
 *  over (a session's "didn't go") has no Cancel: Cue can't take it back. */
const cancelUnsentBtn = (attrsHtml) => ` · <button class="q-now" ${attrsHtml}>Cancel</button>`;
/** Your message (`text`) that session `sid` didn't wake for (#857): Try again wakes it once more; Send to a fresh session
 *  starts one in its place, from its last reply, with this message (the old one closes, Closed keeps it). */
const noWakeActs = (sid, text) => sid ? `${sendAgainBtn(`data-act="resend" data-sid="${esc(sid)}" data-resend="${esc(text)}"`).replace(">Send again<", ">Try again<")} <button class="q-now" data-act="fresh-send" data-sid="${esc(sid)}" data-text="${esc(text)}">Send to a fresh session</button>` : "";
/** Your message `e` on its way to session `sid`: where it is, from what Cue and the session's host said (#1345),
 *  not a guess: waiting its turn to start, starting, received, delivered (all of it in the session's input), or queued
 *  (handed to it mid-turn: it reads it at its next step). Read is it being taken. Cue keeps waiting and closes nothing;
 *  you can Cancel it (withCancel, #1790). Send again is only for a session that has really ended (the message then
 *  says it didn't go, or that the session didn't wake). Its line, as msgLine takes it; null when nothing has said where
 *  it is. Not reading: its host says it isn't taking its input in, and Cue starts it again itself once it's idle a few
 *  seconds (#1361). A session compacting says so first (thread.js typedQueued). */
function slowSending(sid, e) {
  // No faint mark before these words (#1345): it read as a gap, and the words say it all.
  if (e?.step === "queued") return { st: "queued", say: queuedSay(sessionOf(sid)), bare: true };
  const words = {
    waiting: "<b>Waiting to start</b> · Cue starts a few sessions at a time",
    starting: "<b>Starting it</b> · your message goes in once it's up",
    connection: "<b>Waiting for the connection</b> · it goes once, when the connection to its machine is back",
    received: "<b>Received</b> · on its way into the session",
    not_reading: "<b>Not reading</b> · Cue starts it again if it stays idle",
    delivered: "<b>Delivered</b> · waiting for it to read it",
  }[e?.step];
  return words ? { st: "sending", note: words, bare: true } : null;
}
/** Why a session didn't wake for your message `e`, in plain words, from what Cue saw (its delivery record, #922): it
 *  stopped before reading it, never picked it up in time, or couldn't be started (what starting it said). */
function noWakeWhy(e) {
  const d = [...(e.delivery || [])].reverse().find((x) => /it didn't wake: /.test(x.what || ""));
  const why = d ? d.what.replace(/^.*it didn't wake: /, "").trim() : "";
  const slow = why.match(/took nothing in (\d+)s/);
  if (slow) return `it started but didn't pick up your message within ${slow[1]} seconds`;
  const quit = why.match(/exited \((.*)\) before taking it/);
  if (quit) return `it stopped (${quit[1]}) before reading your message`;
  return why ? `it couldn't start: ${why}` : "";
}
/** Why your message `e` didn't go, as its delivery record says (#1125: a refusal of the agent's own, its turn ending as
 *  it went), else what's most likely for one typed into a terminal. */
function unsentWhy(e) {
  const why = (e.delivery || []).map((d) => d.what || "").filter((w) => w.startsWith("not taken: ")).pop();
  return why ? why.slice(11) : "it may have run as a command, or still be in its box";
}
/** Your message `e` (the `n`th) in chatHtml's thread: your bubble, with how it went. */
function chatYouHtml(c, e, n) {
  const { it, s, page, original, sid, ex, chat } = c;
  const how = lastSent && lastSent.sid === (s?.session_id || it?.session_id) && e.text.startsWith(lastSent.text) ? lastSent.via : "";
  // Queued in its agent ("queued via iTerm session"): it reads it at its next step. Sent another way: which.
  const queued = /^queued/.test(how), via = how && !queued ? ` · via ${esc(how)}` : "";
  // Typed into its terminal, but it never became a message: say so where you'll see it. Typed, and Cue hasn't yet
  // seen it take it: Queued while it's mid-turn (#531), else Sending until it does (past half a minute, that Cue
  // hasn't seen it yet).
  const resend = sid ? sendAgainBtn(`data-act="resend" data-sid="${esc(sid)}" data-resend="${esc(original[n].text)}"`) : "";
  // Cue started it again for this, and it ended or never took it (#857): said plainly, the message kept. (`m`: queuedActs, #2023.)
  const m0 = e.unsent && e.no_wake ? { st: "failed", head: `${esc(msgTo(s) || "It")} didn't wake`, why: [noWakeWhy(e), "your message is kept here"].filter(Boolean).map(esc).join(" · "), acts: noWakeActs(sid, original[n].text) }
    : e.unsent ? { st: "failed", why: esc(unsentWhy(e)), acts: resend }
    : e.pending ? withCancel(busyElsewhereLine(s, e, ex, chat, chatLeadWho(page) || msgTo(s)) || typedQueued(s) || slowSending(sid, e) || { st: "sending", note: Date.now() - e.at_ms > 30_000 ? "Sending… · Cue hasn't seen it take this yet" : "" }, sid, original[n].text, e.at_ms)
    // Queued by how it went out, until Cue has seen it taken (mid-turn too, #990): then sent, while the turn goes on.
    : { st: queued && !(e.delivery || []).some((d) => /^taken: /.test(d.what || "")) && typedQueued(s) ? "queued" : "delivered", at: msgTaken(e) };
  const m = m0.st === "queued" && !m0.acts && e.msg_id ? { ...m0, acts: queuedActs(sid, e) } : m0;
  // Sent now right after the one above, before it answered: the agent got both as one (sessions.rs note_with).
  const joined = e.joined ? " · went to the agent with your message above, as one" : "";
  // A page's own head on your words (the Desk: what item they're about), and the words without it.
  const hd = youHeadOf(page, e);
  return msgRow({ ...m, to: msgTo(s), extra: via + joined }, yourBubble(hd ? { ...e, text: hd.text } : e, `${sid}:${e.at_ms}`, "", false, hd?.html || "") + thumbs(e.images), `${e.unsent ? "unsent" : ""} ${e.pending ? "pending" : ""}`.trim());
}
/** The agent's reply `e` (the `n`th) in chatHtml's thread: its words; Listen and Read under a long one (replyLong),
 *  always whole (#1467: no fold, no Show all); Send to… on a right-click (fwdMark, #988). */
function chatAgentHtml(c, e, n) {
  const { it, s, harness, paged, page, ex, lastAgent, project, sid } = c;
  const key = `${s?.session_id || it?.id}:${e.at_ms}`;
  const follow = it?.followup && e.text === it.message && !hookInChat(sid, ex.findLast((y) => y.role === "you" && y.at_ms < e.at_ms)?.at_ms ?? 0) ? followHtml(it) : "";
  // Listen and Read go together: a reply worth hearing is worth reading set larger (Read shows wherever Listen does).
  // A page's own split of a reply (the Desk's item chat: its own lines out, a stop hook's checklist folded under it).
  const split = page?.reply?.(e, key);
  // The lead's answer to a turn of only Cue's notices (#816, #1370): in Activity under the notice, unless it says
  // something to you; then here, by itself. Cue's notices are Activity's alone, never words in the chat (#1199). One the
  // hub stamped as answering only Cue (#1439, `only`) is Activity's whole, none of it here (#1624).
  // Any other Desk-drawn chat (a session's, an item's, the Board's): its reply to Cue's upkeep alone, the same (#1644).
  const notice = (page?.lines || page?.dkOut) && typeof dkNoticeReply === "function" ? dkNoticeReply(s, ex, n, page) : null;
  // A "TO YOU:" mark an old reply of the lead's has is no text of the chat's (#1624): its words only.
  const raw = split ? split.text : e.text;
  const said = withoutLogged(addOn.reply(sid, page?.lines && typeof dkNoToYou === "function" ? dkNoToYou(raw) : raw, e.at_ms), page), listen = sid && replyLong(said.text, page?.lines);
  // A Desk chat (#688): its Desk lines taken out for the count line around it; a reply of nothing but those leaves whole.
  // The lead's NOTEs and ROUTEs to its sessions are Activity's lines (#1199), never bands in its chat.
  // How they write's Short + full (Settings → Chat): its short lines here, the full reply folded under them.
  // A marker with nothing after it yet (still coming in): no fold. No short lines to show (#1762: the fold line first, or
  // only Desk lines above it): the whole reply, never just a Full reply button.
  const parts = replyFold(said.text), folded = !!parts.full && replyShortSays(parts.short, page);
  const fold = folded || !parts.full ? parts : { short: replyWhole(said.text), full: null };
  const drawOf = (text) => (run) => md(text, { runIn: s?.session_id, at: e.at_ms, lines: page?.lines, refs: page?.refs, run });
  const takes = !!page?.lines && typeof dkReplyTake === "function";
  const draw = drawOf(folded ? fold.short : said.text);
  const talk = takes ? dkReplyTake(draw) : null;
  const fullTalk = folded && takes ? dkReplyTake(drawOf(fold.full)) : null;
  // A full part that was only Desk lines: nothing to open, its lines go with the reply as ever.
  const foldHtml = !folded ? "" : fullTalk?.all ? fullTalk.html : replyFoldHtml(replyFoldKey(sid || key, fold), fold.full, fullTalk ? fullTalk.html : drawOf(fold.full)(null));
  const body = talk ? talk.html : draw(null);
  const picsHtml = thumbs(e.images) + localImages(e.text);
  const bare = talk?.all && (!folded || fullTalk?.all) && !split?.after && !said.after && !e.images?.length;
  // A reply to your request that was only Desk lines (#1534, the hub's stamp "you"): one quiet line here in its place,
  // "Checking #1514…", never nothing; its lines are Activity's as before.
  // The lead's reply to you (#1624): the sessions its NOTEs asked for you ("Checking with cue-1604…"), a session's answer
  // that brought your question back ("About your question"), and words that go on with its answer above (one answer).
  const lead = page?.lines && e.answers === "you" && typeof dkCheckingWith === "function";
  const checkingHtml = lead ? dkCheckingWith(ex, n, bare) : "";
  if (bare && e.answers === "you") return checkingHtml ? `<div data-at="${e.at_ms}">${checkingHtml}</div>` : `<div class="cv-rv" data-at="${e.at_ms}"><span class="cv-rv-w">${esc(dkCheckingWords(said.text))}</span></div>`;
  const about = lead ? dkAboutYours(ex, n) : "", goesOn = lead && !about && dkGoesOn(ex, n);
  const out = bare || (notice && !notice.stays && (talk || notice.only));
  const acts = `${listen ? listenBtn(key) : ""}${listen && paged ? readBtn(key) : ""}`;
  const aboutHtml = about ? `<div class="dk-about"><span class="dk-about-k">About your question</span> “${esc(about)}”</div>` : "";
  return `<div class="cv-agent mg-agent ${n === lastAgent ? "last" : ""}${goesOn ? " dk-goes-on" : ""}"${out ? " data-dkr" : ""}${page?.noActs ? "" : fwdMark(key, e.text, project, sid)} data-at="${e.at_ms}" data-rkey="${esc(key)}"><div class="mg-h">${mgAgentHead(harness, it?.machine || s?.machine, e.at_ms, chatLeadWho(page))}${n === lastAgent ? toldMeta(s) : ""}</div>
      ${aboutHtml}<div class="msg mg-text cv-text">${body}</div>${foldHtml}${checkingHtml}${split?.after || ""}${said.after}${picsHtml}
      ${acts ? `<div class="mg-f cv-acts">${acts}</div>` : ""}${follow}</div>`;
}
/** A reply's DECIDED lines that are in the chat already as their own row (the lead's crew log, team.js
 *  crewDecidedRows, each with Undo this): left out of the reply's "Decided on its own" box, so a call shows once. */
function withoutLogged(said, page) {
  const norm = (t) => t.replace(/[*_`]/g, "").replace(/\s+/g, " ").replace(/[.;:,\s]+$/, "").trim().toLowerCase();
  const calls = (page?.extra || []).filter((x) => x.decided).map((x) => norm(x.decided)).filter(Boolean);
  if (!calls.length || !/DECIDED:/.test(said.text)) return said;
  const logged = (l) => DECIDED_LINE.test(l) && calls.some((c) => norm(l.replace(DECIDED_LINE, "")).startsWith(c));
  return { ...said, text: said.text.split("\n").filter((l) => !logged(l)).join("\n") };
}
/** Send to… on an agent's words (#854; on a right-click since #988, sheets.js msgMenuOpen): the one way every chat that
 *  talks to a session sends a reply on: this chat's, the Board's, the Desk's item and session chats, a crew member's
 *  (helpers.js agentChatHtml) and a parked session's (parked.js). It keeps what it sends (fwdMsgs; `key` starts with
 *  the session's id and ":", so window.js keeps it while the session lasts) and gives the attribute that marks the
 *  message for its menu, which opens the one Send to (sheets.js forwardPop) over the same list of sessions. */
function fwdMark(key, text, from, fromSid) {
  fwdMsgs.set(key, { text: replyWhole(addOn.plain(text)), from, fromSid });
  return ` data-fwd-msg="${esc(key)}"`;
}
/** The head row over an agent's words (#501, messages.css .mg-h): "Claude Code · 6m ago". The machine it runs on is
 *  once in the chat's title, on its meta line (#1268), not on every message. */
const mgAgentHead = (harness, machine, at, who = "") => `<span class="mg-who">${esc(who || agentName(harness))}</span> · ${ago(at)} ago`;
/** Who heads the agent's messages in a chat drawn with `page` (#1461): "Desk lead" in the lead's chat (the only one that
 *  draws Desk lines, desk/page.js deskChatPage, desk/earlier.js), whichever session runs it; "" elsewhere (its tool's name). */
const DESK_LEAD_WHO = "Desk lead";
const chatLeadWho = (page) => (page?.lines ? DESK_LEAD_WHO : "");
/** Sent while it worked: kept in Cue till the turn ends (yours to take back into the box, Edit, Cancel or Esc; or to send
 *  now), or queued in its agent. Each stays at the foot of the chat, under its steps, till it goes; once sent it's the
 *  thread's copy, where it went (thread.js), not where you wrote it. `at: WAITS_AT`: after everything, and the turn's steps
 *  aren't split at it. (What Cue itself will send its crew's lead once it's free waits on the
 *  member's row in the crew tray, team.js: the chat shows only what was sent.) */
const WAITS_AT = Number.MAX_SAFE_INTEGER - 1;
function chatWaitRows(s, page, K) {
  const rows = [];
  // A session's words for a Desk lead kept with yours (#831): never in your bubble, and alone, not in the chat (they
  // go as a message of their own, Activity's once sent).
  const relay = s?.held && typeof deskRelaySplit === "function" && deskRelaySplit(s.held.text);
  let held = relay ? (relay.yours ? { ...s, held: chatKeptCue(s.held, relay.yours) } : null) : s?.held?.cue_parts?.length ? { ...s, held: chatKeptCue(s.held, deskSaid(s.held.text)) } : s;
  // A Desk chat, the lead's too (#872, #905, #1909: Cue's answer to its INSTALL kept till its turn ends): Cue's messages
  // leave it for Activity whether sent, kept or queued (chatPlace); the lead's note is never a "Not sent yet" box in its
  // holder's chat. Your words about an item that Cue passes on (youHeadOf: its page's, a send-back) stay, as yours.
  const out = !!page?.dkOut, yours = (text) => !!youHeadOf(page, { role: "you", text });
  const gone = out ? (held?.held?.cue_parts || []).filter((p) => !yours(p)) : [];
  if (out && held?.held && chatFrom(held.held) === "cue" && !yours(held.held.text)) held = null;
  else if (gone.length) {
    const rest = cueWithout(held.held.text, gone);
    held = rest ? { ...held, held: { ...held.held, text: rest, cue_parts: held.held.cue_parts.filter((p) => !gone.includes(p)) } } : null;
  }
  // Cue's own words kept with yours (#836, the hub's cue_parts): your bubble holds only yours; Cue's are its quiet line,
  // going after yours, a message of their own. All Cue's with a card of its own (cue_said.js, team.js): that card.
  const parts = held?.held?.cue_parts || [];
  const cueText = parts.join("\n\n"), at = held?.held?.at_ms;
  const card = parts.length && typeof cueQuietHtml === "function" && !cueWithout(held.held.text, parts) && (cueSaid(cueText) || (typeof cueMsgOf === "function" && cueMsgOf(cueText)));
  if (parts.length && typeof cueQuietHtml === "function" && !card) {
    const mine = cueWithout(held.held.text, parts);
    if (mine) rows.push({ at: WAITS_AT, html: heldRow({ ...held, held: { ...held.held, text: mine, cue_parts: [] } }, page, K(`y:${at}`)) });
    rows.push({ at: WAITS_AT, html: keyed(cueQuietHtml({ ...held.held, text: cueText }, s, `${s.session_id}:held:cueq`, { st: "held" }), K(`yc:${at}`)) });
  } else if (held?.held) rows.push({ at: WAITS_AT, html: heldRow(held, page, K(`y:${at}`)) });
  // Queued in its agent (sent now, or typed while it worked): at the foot too, under the kept one.
  if (s?.queued && !(out && chatFrom(s.queued) === "cue" && !yours(s.queued.text))) rows.push({ at: WAITS_AT + 1, html: queuedRow(s, page, K(`y:${s.queued.at_ms}`)) });
  return rows;
}
/** A message you sent that its thread doesn't show yet: sending, sent and how, kept in Cue till its turn ends, or not
 *  sent and why. `key`: its row's key in the chat. A page's own (`page.pending`, the Desk's box) brings its state as `o.m`,
 *  and may bring its head (`o.head`) and its pictures' line (`o.picsHtml`); else its head is the page's (youHeadOf). */
function outboxRow(o, s, key, page = null) {
  const pics = o.images?.length ? `<div class="thumbs">${o.images.map((im) => `<span class="thumb"><img src="${esc(im.data)}" alt=""/></span>`).join("")}</div>` : o.picsHtml || "";
  const hd = o.head ? { html: o.head, text: o.text } : youHeadOf(page, o);
  const words = hd ? hd.text : o.text;
  const textHtml = words || hd ? `<div class="cv-you-text mg-text">${hd?.html || ""}${esc(words || "").replace(/\n/g, "<br>")}</div>` : "";   // sent hands-free: its headset from the start (thread.js yourBubble)
  const inner = `${o.hf && textHtml ? `<div class="cv-you-row"><span class="cv-mic cv-hf" role="img" aria-label="Sent hands-free">${HEADSET_ICON}</span>${textHtml}</div>` : textHtml}${pics}`, attrs = ` data-key="${esc(key)}"`;
  // A "/model" line: Cue set the model, nothing went to the agent.
  if (!o.m && /^not sent: Model set to /.test(o.via || "")) return `<div class="cv-you mg-you"${attrs}>${inner}<div class="mg-f"><span class="mg-st">${esc(o.via.slice(10))}</span></div></div>`;
  const m = o.m ? o.m : !o.via ? withCancel({ st: "sending", note: esc(sendingMeta(o.sid)) }, o.sid, o.text, o.at) : /^kept in Cue/.test(o.via) ? { st: "held" }
    : /^not sent: /.test(o.via) ? { st: "failed", why: esc(o.via.slice(10)), extra: runHereBtn(o.via, s) }
    : /^queued/.test(o.via) ? { st: "queued" } : { st: "delivered", at: o.at, extra: ` · via ${esc(o.via)}` };
  return msgRow({ to: msgTo(s), sid: o.sid, ...m }, inner, "", attrs);
}
/** Who a message to session `s` is for, by its name. */
const msgTo = (s) => (s ? nameOf(s.session_id, s.project) : "");
/** When a message in a session's thread was taken (its delivery says), else when it was written. */
const msgTaken = (e) => (e.delivery || []).find((x) => String(x.what || "").startsWith("taken"))?.at_ms || e.sent_ms || e.at_ms;
/** Not gone yet, but drawn as its page's own card once sent (the Desk lead's new-item note, an item's hand-off): the
 *  same card now, only the line under it saying it hasn't gone (#370). "" for any other message. */
function laterOwn(e, page, key, meta) {
  e = deskSaidE(e);
  const hand = typeof deskHandHtml === "function" && deskHandHtml(e, meta);
  if (hand) return hand.replace(/^<div class="mg-you mg-hand"/, `<div class="mg-you mg-hand" data-key="${key}"`);
  const own = page?.you?.(e);
  return own ? `<div class="cv-later" data-key="${key}">${own}${meta}</div>` : "";
}
/** A message queued in its agent, read at its next step, with Send now (and Edit and Cancel, queuedActs). */
function queuedRow(s, page, key = "queued") {
  const sid = esc(s.session_id), now = `<button class="q-now" data-act="send-now" data-sid="${sid}">Send now</button>`;
  const m = { st: "queued", to: msgTo(s), say: queuedSay(s, msgTo(s)), acts: page?.acts?.({ st: "queued", sid: s.session_id, id: s.queued.msg_id }) ?? (queuedActs(s.session_id, s.queued) || now) };
  // Your send-back of an item (#688): yours, drawn below as any of your words; one marked Cue's (#837) never is.
  if (chatFrom(s.queued) === "cue" || !youBack(s.queued)) {
    const own = laterOwn(s.queued, page, key, msgLine(m));
    if (own) return own;
    const cue = cueSaid(s.queued.text);
    if (cue) return keyed(cueSaidLine({ ...cue, html: cueWill(cue.html) }, `${s.session_id}:queued`, s.queued.text, m), key);
    const cm = typeof cueMsgHtml === "function" && cueMsgHtml(s.queued, s, `${s.session_id}:queued:cue`, m);
    if (cm) return keyed(cm, key);
    // Any other of Cue's (#836): its quiet line, never your bubble.
    if (chatFrom(s.queued) === "cue" && typeof cueQuietHtml === "function") return keyed(cueQuietHtml(s.queued, s, `${s.session_id}:queued:cueq`, m), key);
  }
  const hd = youHeadOf(page, s.queued);
  return msgRow(m, yourBubble(hd ? { ...s.queued, text: hd.text } : s.queued, `${s.session_id}:queued`, "", true, hd?.html || "") + thumbs(s.queued.images), "queued", ` data-key="${esc(key)}"`);
}
/** A message kept for a session at work, to go when its turn ends: Cue's own crew message as Cue's bubble in the
 *  future tense (never one that looks like yours), yours as not sent yet; one that couldn't be sent says why. */
function heldRow(s, page, key = "held") {
  const heldWhy = s.held.unsent ? (s.held.delivery || []).map((d) => d.what).filter((w) => w.startsWith("couldn't send: ")).pop() : "";
  const sid = esc(s.session_id), now = `<button class="q-now" data-act="held-now" data-sid="${sid}">Send now</button>`;
  const acts = `<button class="q-now" data-act="held-edit" data-sid="${sid}">Edit</button> · ${now} · <button class="q-now" data-act="held-x" data-sid="${sid}">Cancel</button>`;
  const m = heldWhy ? { st: "failed", why: esc(heldWhy.slice(15)), acts, to: msgTo(s) } : { st: "held", say: heldSay(s), acts, to: msgTo(s) };
  const mine = page?.acts?.({ st: m.st, held: true, sid: s.session_id });
  if (mine != null) m.acts = mine;
  // Your send-back of an item (#688): yours, drawn below as any of your words; one marked Cue's (#837) never is.
  if (chatFrom(s.held) === "cue" || !youBack(s.held)) {
    const own = !heldWhy && laterOwn(s.held, page, key, msgLine(m));
    if (own) return own;
    const cue = cueSaid(s.held.text);
    if (cue && !heldWhy) return keyed(cueSaidLine({ ...cue, html: cueWill(cue.html) }, `${s.session_id}:held`, s.held.text, m), key);
    const cm = typeof cueMsgHtml === "function" && cueMsgHtml(s.held, s, `${s.session_id}:held:cue`, m);
    if (cm) return keyed(cm, key);
    // Any other of Cue's (#836, #837): its quiet line, never your bubble.
    if (chatFrom(s.held) === "cue" && typeof cueQuietHtml === "function") return keyed(cueQuietHtml(s.held, s, `${s.session_id}:held:cueq`, m), key);
  }
  const hd = youHeadOf(page, s.held);
  return msgRow(m, yourBubble(hd ? { ...s.held, text: hd.text } : s.held, `${s.session_id}:held`, "", true, hd?.html || "") + thumbs(s.held.images), "queued held", ` data-key="${esc(key)}"`);
}
/** A message Cue sends by itself later: at your time, or (Cue's carry-on) when the usage limit it stopped on resets.
 *  Its words under the page's head when they're about an item (youHeadOf), as your other words. */
function sendAtRow(s, page = null) {
  const l = s.send_at, sid = esc(s.session_id);
  const at = new Date(l.at_ms), hm = at.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const day = at.toDateString() === new Date().toDateString() ? "today" : "tomorrow";
  const resets = s.limit?.resets_ms ? ` (${new Date(s.limit.resets_ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })})` : "";
  const when = l.failed ? `Couldn't send it: ${esc(l.failed)}` : l.at_ms ? `Not sent yet · Cue sends it ${day} at ${hm}` : `Not sent yet · Cue sends it when your usage limit resets${resets}`;
  const acts = `${l.at_ms ? `<button class="q-now" data-act="send-at-edit" data-sid="${sid}">Edit</button> · ` : ""}<button class="q-now" data-act="send-at-x" data-sid="${sid}">Cancel</button> · <button class="q-now" data-act="send-at-now" data-sid="${sid}">Send now</button>`;
  const e = { role: "you", text: l.text, at_ms: l.at_ms || Date.now() }, hd = youHeadOf(page, e);
  return `<div class="cv-you mg-you queued held" data-key="send-at">${yourBubble(hd ? { ...e, text: hd.text } : e, `${s.session_id}:send-at`, "", true, hd?.html || "")}<div class="mg-f"><span class="mg-st${l.failed ? " failed" : ""}">${when}</span><span class="mg-acts">${acts}</span></div></div>`;
}
/** In the chat where a restart (after an MCP change) ended: back, with which servers and how long it took,
 *  or why it didn't finish. The latest one also says how each server did, once Claude Code has said
 *  (logs/mcp.rs with_live: after its next message); until then, just their names. */
function restartLine(sid, r, latest) {
  const when = `<span class="grow"></span><span class="dim nowrap">${ago(r.at_ms)} ago</span>`;
  if (r.error) return `<div class="cv-result no"><span class="sent-check">✕</span><span>${r.why ? "Couldn't start it again" : "The restart didn't finish"}: ${esc(r.error)}</span>${when}</div>`;
  const n = r.servers?.length;
  // Started again by Cue itself (hub/cue_restart.rs, #1465): "Started again", how long it took, and why (no servers).
  const title = r.why ? "Started again" : r.servers ? `Restarted with ${n} MCP server${n === 1 ? "" : "s"}` : "Restarted with the folder's MCP servers";
  if (latest && !r.why) mcpLoad(sid);
  const d = latest && !r.why ? mcpCache.get(sid)?.data : null;
  const known = d?.live_known ? (d.servers || []).filter((m) => (r.servers ? r.servers.includes(m.name) : m.selected ?? m.enabled)) : null;
  const list = r.why ? esc(r.why.split(", so Cue")[0].replace(/\.?$/, "."))
    : known?.length ? known.map((m) => `<span class="rs-sv-it"><b>${esc(m.name)}</b>${mcpLiveWord(m, sid)}</span>`).join("")
    : r.servers?.length ? r.servers.map((s) => `<span class="rs-sv-it"><b>${esc(s)}</b></span>`).join("") : "";
  const later = latest && !r.why && !known?.length ? `<div class="rs-sv">Whether each one connected shows after its next message</div>` : "";
  return `<div class="cv-result rs-line"><span class="sent-check">✓</span><span>${title}<span class="dim"> · ${r.secs}s</span></span>${when}${list ? `<div class="rs-sv">${list}</div>` : ""}${later}</div>`;
}
/** Under the chat: where the session is now. Its background agents are on the box, out of the chat's scroll (agents.js
 *  boardAgents: chat/pane.js paneFoot on the Board, desk/c.js deskCSessChat on the Desk). */
function statusLine(it, s) {
  // A name the agent didn't take (board.js renameNotice), a hand-off on its way, a note written ahead, a cache gone
  // (insights.js): lines here, never a bar on the box. The one line every chat has under it (#1319): the Board's, the
  // mini window's, the Desk lead's, a session's and an item's.
  return renameNotice(s) + (s?.session_id ? handoffStatus(s.session_id, s) : "") + whereNow(it, s);
}
/** "Tell me" on the turn that just ended: on its reply's meta line (no line of its own under the chat), the
 *  tada and how long it took, until the next turn starts. While it runs, the tada in place of the title's dot
 *  says Cue is watching; nothing else. */
function toldMeta(s) {
  if (!s?.told_ms || atWork(s)) return "";
  return ` · <span class="told-meta">${tadaIcon(11, true)}${s.told_ms >= 1000 ? `took ${tookText(s.told_ms)}` : "done"}</span>`;
}
/** How long a turn ran: "45s", "38m", "1h 52m" (as its notification says it). */
const tookText = (ms) => { const sec = Math.floor(ms / 1000); return sec < 60 ? `${sec}s` : sec < 3600 ? `${Math.floor(sec / 60)}m` : `${Math.floor(sec / 3600)}h ${Math.floor(sec % 3600 / 60)}m`; };
/** What a session waiting on you waits for (#410), from its open card: your answer to its question, your OK for a
 *  step, else your reply. */
function waitingFor(it, s) {
  // Drawn without its card (the Desk's chats): the session's newest open one.
  if (!it || it.status !== "pending") it = state.items.filter((i) => i.status === "pending" && i.session_id === s?.session_id).sort((a, b) => b.created_ms - a.created_ms)[0] || it;
  const cut = (t) => { t = plain(t); return t.length > 100 ? t.slice(0, 100).replace(/\s+\S*$/, "") + "…" : t; };
  if (it?.kind === "question") { const q = cut(summary(it)); return q && q !== "Question" ? `your answer: ${q}` : "your answer to its question"; }
  if (it?.kind === "permission") { const d = it.tool_input?.description; const w = cut(typeof d === "string" && d.trim() ? d : summary(it)); return w ? `your OK to run: ${w}` : "your OK on a step"; }
  // An MCP server's form (#1135): what it asks, as a question's is ("Waiting on you for your answer: Allow …?").
  if (it?.kind === "input") { const m = cut(it.tool_input?.message || ""); return m ? `your answer: ${m}` : "your answer to its form"; }
  return "your reply";
}
/** One line under the chat: where the session is now. */
/** What session `s` is doing now, in its line under the chat: Cue's words for its latest step ("Editing desk.js"),
 *  but a command it runs by what it said the command does (the step's description: "Run the node tests"), never the
 *  raw shell text, when its step feed has it (#985). Cue's own word stays "Running: <command>" (the Desk reads it). */
function doingWords(s) {
  const d = String(s?.doing || "");
  if (!d.startsWith("Running: ")) return d;
  // The command still running in its latest turn (the feed sends a step's description, not its command).
  const x = (stepFeeds.get(s.session_id)?.turns?.at(-1)?.items || []).findLast((y) => y.t === "step" && y.kind === "run" && !y.done);
  return x?.desc ? x.desc.replace(/^./, (c) => c.toUpperCase()) : d;
}
function whereNow(it, s, steps = true) {
  // Working, but Claude Code can't reach the API (or the proxy in front of it) and keeps trying: minutes of a
  // spinner in its terminal otherwise. What failed, which try; Stop ends the turn instead of waiting it out.
  if (s?.state === "working" && s.retry) {
    const r = s.retry, head = r.network ? "Can't reach the API." : "The API returned an error.";
    return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span><b>${head}</b> ${esc(r.error)}. Claude Code is trying again${r.max ? ` (${r.attempt} of ${r.max})` : ""}; messages you send wait until it gets through or gives up.</span><button class="btn small deny" data-act="interrupt" data-sid="${esc(s.session_id)}">Stop</button></div>`;
  }
  // Working, but nothing new from it in a while: a command waiting for input in its terminal, or hung.
  // One Cue runs in the background has no terminal to look in: Stop ends the turn (messages kept for it go then).
  if (s?.state === "working" && s.stuck_ms && s.hosted) return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span><b>No new output for <span data-ago="${s.stuck_ms}">${ago(s.stuck_ms)}</span>.</b> ${esc((doingWords(s) || "Thinking").replace(/…$/, ""))}. If it stays quiet, Stop ends its turn.</span><button class="btn small deny" data-act="interrupt" data-sid="${esc(s.session_id)}">Stop</button></div>`;
  if (s?.state === "working" && s.stuck_ms) return `<div class="mg-status cv-status stuck"><span class="lim-dot"></span><span><b>No new output for <span data-ago="${s.stuck_ms}">${ago(s.stuck_ms)}</span>.</b> ${esc((doingWords(s) || "Thinking").replace(/…$/, ""))}. If it's waiting for input, it's in its terminal.</span></div>`;
  // Compact (⋯) typed /compact: it's summarizing, until Claude Code says it's done.
  if (s?.compacting_ms) return `<div class="mg-status cv-status"><span class="dot-live"></span>Compacting: summarizing the conversation to free up context<span class="dim"> · <span data-ago="${s.compacting_ms}">${ago(s.compacting_ms)}</span></span></div>`;
  // It finished compacting (until the next turn starts).
  if (s?.compacted_ms && s.state !== "working") return `<div class="mg-status cv-status"><span class="ok-dot"></span>Compacted: the conversation was summarized and its context freed<span class="dim"> · <span data-ago="${s.compacted_ms}">${ago(s.compacted_ms)}</span> ago</span></div>`;
  const onCue = s?.state === "working" && typeof deskLeadOnCueLine === "function" ? deskLeadOnCueLine(s) : ""; if (onCue) return onCue;   // #1848
  // A terminal session on this Mac: the word Claude Code's own spinner shows ("Pondering…", or your spinnerVerbs) in
  // place of its step, timed from the turn's start as its terminal times it; the word shimmers (.cv-think, #1676).
  if (s?.state === "working" && s.spinner) return `<div class="mg-status cv-status"><span class="cv-what cv-think">${esc(s.spinner)}</span><span class="dim"> · <span data-ago="${s.since_ms}">${ago(s.since_ms)}</span></span>${tipFor(it, s, "working")}</div>`;
  // What it's doing right now (its latest step), else the prompt it's on.
  if (s?.state === "working" && s.doing) return `<div class="mg-status cv-status"><span class="dot-live"></span><span class="cv-what">${esc(doingWords(s))}</span><span class="dim"> · <span data-ago="${s.doing_ms}">${ago(s.doing_ms)}</span></span>${tipFor(it, s, "working")}</div>`;
  // Nothing in its transcript yet (Claude Code writes a message once it's whole): a short "Thinking" with a light
  // sweeping across it (#1676) and a live count since the turn started, so a long think doesn't look stuck.
  const own = s ? chatPromptOf(s) : "";
  const prompt = own && ((typeof cueMsgPlain === "function" && cueMsgPlain(own, msgTo(s))) || deskSaid(own));
  if (s?.state === "working") return `<div class="mg-status cv-status"><span class="cv-what cv-think">Thinking</span><span class="dim"> · <span data-ago="${s.since_ms}">${ago(s.since_ms)}</span></span>${tipFor(it, s, "working")}</div>`;
  // Its turn over while its scripts (or, for a Desk lead, Cue's update) run on, or one failed since (#867).
  const bgWait = bgWaitLine(it, s);
  if (bgWait) return bgWait;
  // Your answer to its ask just reached it and its turn on it hasn't started yet (#1475): it's replying, not waiting on you.
  if (s?.state === "waiting" && waitingFor(it, s) === "your reply" && askJustAnswered(s)) return `<div class="mg-status cv-status"><span class="dot-live"></span><span class="cv-what">Replying to your answer</span></div>`;
  // An item's holder at its prompt with its turn over on the item (#1147): the item's state (desk/item_state.js), as the
  // item's head, its row and the holder's row say it, not "Waiting on you for your reply".
  const itemNow = s?.state === "waiting" && typeof deskSessNowShown === "function" && waitingFor(it, s) === "your reply" ? deskSessNowShown(s.session_id) : null;
  if (itemNow) return `<div class="mg-status cv-status dk-item-now${itemNow.look ? ` ${itemNow.look}` : ""}"><i class="sw z${itemNow.you ? " live" : ""}"></i><span class="cv-what">${itemNow.line}</span><span class="dim"> · ${ago(s.since_ms)}</span>${tipFor(it, s, "waiting")}</div>`;
  if (s?.state === "waiting" || s?.state === "deciding") return `<div class="mg-status cv-status"><i class="sw z live"></i><span class="cv-what">Waiting on you for ${esc(waitingFor(it, s))}</span><span class="dim"> · ${ago(s.since_ms)}</span>${tipFor(it, s, "waiting")}</div>`;
  // A lead whose teammates wait on you, or that waits on teammates at work: named, not "1 background agent".
  const crew = s?.state === "agent" && s.session_id ? crewWaitLine(s.session_id) : "";
  if (crew) return `<div class="mg-status cv-status">${/^<span class="cv-what">Waiting on you/.test(crew) ? `<i class="sw z live"></i>` : ""}${crew}${tipFor(it, s, "working")}</div>`;
  // Waiting on its background agents: named and timed like any other line ("Waiting on inbox-removal and 1 more · 12m").
  if (s?.state === "agent" && s.helpers) {
    const run = helpersOf(s.session_id).filter(helperRunning), first = run[0];
    const who = first ? `${bgName(first)}${run.length > 1 ? ` and ${run.length - 1} more` : ""}` : s.driven_by;
    return `<div class="mg-status cv-status"><span class="dot-live"></span><span class="cv-what">Waiting on ${esc(who)}</span>${s.since_ms ? `<span class="dim"> · <span data-ago="${s.since_ms}">${ago(s.since_ms)}</span></span>` : ""}${tipFor(it, s, "working")}</div>`;
  }
  if (s?.state === "agent") return `<div class="mg-status cv-status"><span class="cv-what">Idle, waiting on ${esc(s.driven_by || "another agent")}</span>${tipFor(it, s, "working")}</div>`;
  if (s?.state === "limited" && s.limit) {
    const l = s.limit, what = prompt ? `“${esc(prompt.length > 80 ? prompt.slice(0, 80) + "…" : prompt)}”` : "Your last message";
    if (lifted(l)) return `<div class="mg-status cv-status limit"><span class="lim-dot back"></span><span><b>${esc(scopeName(l))} is back.</b> ${what} didn't run.</span><button class="btn small" data-usage="resend-one" data-sid="${esc(s.session_id)}">Resend</button></div>`;
    const when = l.resets_ms ? ` · resets ${clockAt(l.resets_ms)}${l.resets_ms - now() < 20 * 3600000 ? `, in ${untilText(l.resets_ms - now())}` : ""}` : "";
    const head = l.scope === "all" ? "Out of usage" : `${esc(l.scope)} used up`;
    const tail = l.scope === "all" ? "Cue will tell you when it resets." : "Switch models with /model to keep going.";
    return `<div class="mg-status cv-status limit"><span class="lim-dot"></span><span><b>${head}</b>${when}. ${what} didn't run. ${tail}</span></div>`;
  }
  // Cue quit while a session it hosts was mid-turn: that turn ended, not by you. A Desk lead's is Activity's (#1909).
  if (s?.state === "stopped" && s.cut_by_restart) return typeof isDeskLead === "function" && isDeskLead(s.session_id) ? "" : `<div class="mg-status cv-status">Cue restarted mid-turn, so that turn ended · your next message starts it again</div>`;
  if (s?.state === "stopped") return `<div class="mg-status cv-status">Stopped by you · it's at its prompt</div>`;
  if (!s && it && !isPending(it)) return `<div class="mg-status cv-status">This session has ended.</div>`;
  return "";
}
/** The ask lines in a chat's thread (askLnOf), each with the answer right after it: `asks` (index → { ask, answer },
 *  the answer with its at_ms), `answers` (the indexes of those answers, not drawn on their own), `decided` (index →
 *  answer: one with no ask before it, a terminal dialog's choice or one whose ask scrolled out, drawn as a decision
 *  line, not as a message of yours). `hidden` (#801): asks not drawn, each shown once elsewhere: one asked again before
 *  any answer (the hook lost Cue mid-wait and asked anew: the later copy stands for it), and the newest one while its
 *  session's ask is up (`live`: asksUp), whose card under the chat is that ask. */
function chatAsks(ex, live = new Set()) {
  const asks = new Map(), answers = new Set(), decided = new Map(), hidden = new Set(), seen = new Set();
  // An answer that names its question (Cue's word of it to a lead, #1475) goes under the newest ask of those words
  // before it, wherever it is: two asks in one reply each get their own answer.
  const named = askLnNamed(ex), own = new Map();
  for (const [k, q] of named) { const n = ex.findLastIndex((e, i) => i < k && !own.has(i) && askLnOf(e)?.what === q); if (n >= 0) own.set(n, k); }
  ex.forEach((e, n) => {
    const ask = askLnOf(e);
    if (!ask) {
      const a = !answers.has(n) && askLnAnswer(e);
      if (a) decided.set(n, a);
      return;
    }
    // Its answer: the next message, past any of Cue's own that came in between (a Desk update, #1124).
    let k = own.get(n) ?? n + 1;
    while (!own.has(n) && k < ex.length && ex[k].role === "you" && !askLnAnswer(ex[k]) && chatFrom(ex[k]) === "cue") k++;
    // The answer next to it, unless it names another ask.
    const answer = (own.has(n) || !named.has(k)) && askLnAnswer(ex[k]);
    asks.set(n, { ask, answer: answer ? { ...answer, at_ms: ex[k].at_ms } : null });
    if (answer) answers.add(k);
  });
  for (const [n, { answer }] of asks) {
    if (answer) continue;
    let k = n + 1;
    while (k < ex.length && ex[k].role !== "you" && !(asks.has(k) && ex[k].text.trim() === ex[n].text.trim())) k++;
    if (k < ex.length && ex[k].role !== "you") hidden.add(n);
  }
  // An ask still up is drawn under the chat (askFoot; a Desk lead's in Needs you): its newest unanswered line here goes,
  // even with a message of yours after it (#1625: a Desk ASK takes your words while it's open).
  for (const [n, { answer }] of [...asks].reverse()) if (!answer && live.has(ex[n].text.trim()) && !seen.has(ex[n].text.trim())) { seen.add(ex[n].text.trim()); hidden.add(n); }
  return { asks, answers, decided, hidden };
}
/** The asks session `sid` has up now, as the hub words them in its thread (hub/asks.rs asked_line, history.rs summary):
 *  each one's card under the chat (askFoot) is that ask, so the chat doesn't draw it again (#801). */
function asksUp(sid) {
  const up = new Set();
  for (const i of sid ? state.items : []) {
    if (i.session_id !== sid || (i.kind !== "permission" && i.kind !== "question" && i.kind !== "input")) continue;
    const t = i.tool_input || {}, tool = String(i.tool_name || "");
    const what = i.kind === "input" ? `asked: ${String(t.message || "").trim() || `A form from ${t.server ?? ""}`}`
      : i.kind === "question" ? `asked: ${t.questions?.[0]?.question ?? t.question ?? ""}`
      : `${tool}: ${{ bash: t.command ?? "", webfetch: `Fetch ${t.url ?? ""}` }[tool.toLowerCase()] ?? (["edit", "write", "multiedit", "notebookedit"].includes(tool.toLowerCase()) ? `${tool} ${t.file_path ?? ""}` : tool)}`;
    up.add(what.trim());
  }
  return up;
}
/** A decision as a line in the chat, in a settled ask's look (no fill, chatAskHtml): "✓ Chose 1. Yes", "✕ Denied". */
const chatDecisionLine = ({ text, no }, at, cls = no ? "no" : "") => `<div class="cv-result ask-done ${cls}"><span class="sent-check">${no ? "✕" : "✓"}</span><span class="ask-said">${esc(text)}</span><span class="grow"></span><span class="dim nowrap">${ago(at)} ago</span></div>`;
/** An ask the agent made, as the chat draws it. A tool's ask (#801) is one quiet line once it's settled: how you answered
 *  ("✓ Allowed", "✕ Denied", or "Not answered here" when it went unanswered in Cue), what it asked and the command's first
 *  line, "·" between them (#1829: small grey words, its ✓ plain in an answered question's ✓ column); while it waits, the card under the chat is that ask and the chat draws none (chatAsks). A question (#501,
 *  messages.css .mg.ask) stays a card, its words whole: "Claude Code · ASKS YOU · 6m ago" ("Desk lead" in its chat, `who`), what it asked, and your
 *  answer as its foot's status, the card back to plain. */
function chatAskHtml(key, e, { ask, answer }, harness, machine, who = "") {
  if (ask.tool) {
    const mark = answer ? `<span class="sent-check">${answer.no ? "✕" : "✓"}</span>` : `<span class="sent-check none" aria-hidden="true">–</span>`;
    const line = String(ask.code || "").split("\n").find((l) => l.trim()) || "";
    const said = answer ? answer.text : "Not answered here";
    return `<div class="cv-ask cv-result ask-done${answer?.no ? " no" : ""}${answer ? "" : " none"}">${mark}<span class="ask-said">${esc(said)}</span><span class="ask-dot" aria-hidden="true">·</span><span class="ask-head">${esc(ask.head)}</span>${line ? `<code class="ask-line">${esc(line)}</code>` : ""}<span class="ask-dot" aria-hidden="true">·</span><span class="nowrap">${ago((answer || e).at_ms)} ago</span></div>`;
  }
  const headHtml = mgAgentHead(harness, machine, e.at_ms, who);
  if (answer) return askPairHtml(headHtml, askQHtml(ask.what), answer.text, answer.no, answer.at_ms);
  const askingHtml = headHtml.replace(/ · (.*)$/, `<span class="mg-tag">Asks you</span><span class="mg-age">$1</span>`);
  return `<div class="cv-ask mg ask"><div class="mg-h">${askingHtml}</div>
    <div class="mg-t whole"><b class="ask-head">${esc(ask.head)}:</b> ${askQHtml(ask.what)}</div></div>`;
}
/** After a decision: what you chose. Replies need no line, they're already in the chat. */
function resultLine(it) {
  if (!it || isPending(it) || !it.resolved_ms || it.kind === "waiting") return "";
  return chatDecisionLine({ text: outcomeText(it), no: outcomeClass(it) === "no" }, it.resolved_ms, outcomeClass(it));
}
function nextBar() {
  const n = nextUp();
  if (!n) return "";
  // × only on a finished turn; a decision would just hide something the agent is still blocked on.
  const clear = n.kind === "waiting" ? `<button class="next-clear" data-act="dismiss" data-id="${esc(n.id)}" title="Take it off Waiting" aria-label="Take it off Waiting">×</button>` : "";
  return `<div class="next-bar" data-act="next" role="button" tabindex="0"><span class="next-label">Next</span>${badge(n.harness)}<span class="next-proj">${esc(n.project)}</span><span class="next-what">${esc(plain(summary(n)))}</span>${clear}<kbd>N</kbd></div>`;
}

/** How full the session's context is, in % (null until Cue knows its window: Claude Code's status line says it). */
const ctxPct = (m) => (m?.window ? Math.min(100, Math.round((m.context / m.window) * 100)) : null);
/** Just compacted and not at work again: its log's last count is from before, until a new reply brings a fresh one. */
const justCompacted = (s) => !!s?.compacted_ms && s.state !== "working";
/** The open session's model, how full its context is, how far it has grown, its cache and its cost so far (where
 *  the agent logs it), on the line under the chat's title; context as a small gauge. From its log. */
function metaInline(sid, machine = sessionOf(sid)?.machine) {
  const parts = [machMeta(machine), ...metaParts(sid, true)].filter(Boolean);
  return parts.length ? `<span class="ap-meta">${parts.join(" · ")}</span>` : "";
}
/** metaInline's pieces in order (model, context, growth, cache, then the cost when `cost`); [] until its log says. */
function metaParts(sid, cost) {
  const m = sid && stepFeeds.get(sid)?.meta;
  if (!m || (!m.model && !m.context)) return [];
  const pct = ctxPct(m);
  const lvl = pct === null ? "" : pct >= 95 ? "full" : pct >= 80 ? "high" : "";
  const k = (n) => (n >= 1e6 ? `${(n / 1e6).toFixed(n % 1e6 ? 2 : 0)}M` : `${Math.round(n / 1000)}k`);
  const money = (c) => `$${c >= 100 ? Math.round(c) : c.toFixed(2)}`;
  const s = sessionOf(sid);
  const freed = justCompacted(s);
  // No share until Cue knows the window: the tokens alone, not a guess.
  const ctx = freed ? `<span class="mi-ctx">context freed</span>` : pct !== null ? `<span class="mi-ctx ${lvl}"><span class="ctx-bar"><i style="width:${pct}%"></i></span>${pct}% context</span>` : m.context ? `<span class="mi-ctx">${k(m.context)} context</span>` : "";
  // A fresh session due (insights.js handoffDue): how far it has grown, in amber.
  const grew = !freed && !state.skill_handoffs?.[sid] ? handoffGrew(sid) : 0;
  // Its cache's countdown (insights.js cacheMeta): the ring and the minutes, amber in its last 5; "cache gone" after.
  const cache = freed ? "" : cacheMeta(sid);
  // Its cost; an agent that logs none (Codex) its tokens so far in its place.
  const spent = !cost ? "" : m.cost != null ? money(m.cost) : m.tokens ? `<span class="mi-tokens">${esc(k(m.tokens))} tokens</span>` : "";
  // On a tight line they give way from the right, the cost first.
  const parts = [m.model ? `<b>${esc(prettyModel(m.model))}</b>${m.fast ? ` <span class="mi-fast">Fast</span>` : ""}` : "", ctx, grew ? `<span class="mi-grow">${Math.round(grew)}× its start</span>` : "", cache, spent].filter(Boolean);
  return parts;
}
/** A Desk or loop chat's quiet line (#1007, picked A on #1004): the Board's model · context · cache first, without the
 *  cost (that's on the Board only), then `rest` (what it's on), as html. The line cuts from the right (desk-c.css
 *  .dkh-m), so on a narrow window `rest` gives way first. Just `rest` until the session's log says its model. */
function chatMetaLine(sid, rest = "", parts = metaParts(sid, false), machine = sessionOf(sid)?.machine) {
  parts = [machMeta(machine), ...parts].filter(Boolean);
  return parts.length ? `<span class="ap-meta">${parts.join(" · ")}</span>${rest ? ` · ${rest}` : ""}` : rest;
}
/** A crew member's own pieces for chatMetaLine (#1027): it isn't a session of its own, so its model (its lead's when it
 *  names none: teammates run on their lead's) and the tokens it has used, as its agents row says them. No cache: Cue
 *  doesn't know a crew member's. `h`: its helper in its lead's feed, or null. */
function crewMetaParts(lead, h) {
  const model = h?.model || (lead && stepFeeds.get(lead)?.meta?.model) || "", tok = helperTokens(h?.tokens);
  return [model ? `<b>${esc(prettyModel(model))}</b>` : "", tok ? `<span class="mi-ctx">${tok}</span>` : ""].filter(Boolean);
}
/** The one thing to do now, on the chat's title row beside its state: Compact once its context is 80% full (not
 *  mid-turn; the same as ⋯ → Compact), then insights.js handoffChips (one chip, Fresh session ▾, whatever the state). */
function titleChips(sid) {
  const s = sessionOf(sid), pct = ctxPct(stepFeeds.get(sid)?.meta);
  const compact = pct !== null && pct >= 80 && s && s.state !== "working" && !s.compacting_ms && !justCompacted(s) ? `<button class="mi-compact" data-cmd="compact" data-sid="${esc(sid)}">${BULB}Compact</button>` : "";
  return compact + handoffChips(sid, s);
}
/** A quiet session open in Active: running, but started before Cue was connected, so it never
 *  reports to Cue. Read-only: what it's been doing, from its transcript, and how to make it a full one. */
let quietOpen = null;
function quietPane() {
  const q = (state.live || []).find((x) => x.session_id === quietOpen);
  if (!q) { quietOpen = null; return activePane(); }   // it ended (or reported in): back to the usual
  const f = stepFeeds.get(q.session_id);
  const busy = q.status === "busy";
  const turns = (f?.turns || []).slice(-8);
  const chat = turns.map((t, i) => quietTurn(q.session_id, t, busy && i === turns.length - 1, i === turns.length - 1, q.harness)).join("");
  return `<div class="active-pane ${busy ? "busy" : ""}">
    <div class="ap-head">${badge(q.harness)}<span class="proj">${esc(q.name || baseName(q.cwd) || "session")}</span><span class="pill soft">${busy ? "working" : "quiet"}</span><span class="grow"></span>
      ${moveBtn(q.session_id, q.harness, busy ? "working" : "idle", "btn primary")}<button class="btn" data-sv="tab" data-sid="${esc(q.session_id)}">${openInLabel(null)}</button></div>
    ${subHead(q.cwd, "", q.session_id)}
    <div class="quiet-note">It started before Cue was connected, so Cue can show what it's doing but can't answer it yet. In its terminal, type <code>/hooks</code> once to pick up Cue's hooks (or restart it with <code>claude --resume</code>; the conversation carries on), and you can reply, allow and answer from Cue.</div>
    ${chatBox(`q|${q.session_id}`, chat || `<div class="dim cv-empty" data-key="empty">${f ? "Nothing in its transcript yet." : "Reading its transcript…"}</div>`)}</div>`;
}
/** One turn of a quiet session: your message, its steps, its reply (all from the transcript). */
function quietTurn(sid, t, live, latest, harness = "claude") {
  const you = t.prompt ? `<div class="cv-you mg-you" data-key="y:${t.at_ms}"><div class="cv-you-text mg-text">${linkify(esc(t.prompt)).replace(/\n/g, "<br>")}</div><div class="mg-f"><span class="mg-st">You · ${ago(t.at_ms)} ago</span></div></div>` : "";
  // Its reply: the words after its last step (the steps leave a finished turn's last words to the chat).
  const tail = [];
  if (!live) for (let k = t.items.length - 1; k >= 0 && t.items[k].t === "say"; k--) tail.unshift(t.items[k]);
  const said = tail.length ? addOn.reply(sid, tail.map((x) => x.text).join("\n\n"), tail.at(-1).at_ms) : null;
  const reply = said ? `<div class="cv-agent mg-agent" data-key="a:${t.at_ms}"><div class="mg-h">${mgAgentHead(harness, null, tail.at(-1).at_ms)}</div><div class="msg mg-text cv-text">${md(said.text)}</div>${said.after}</div>` : "";
  return you + turnHeads([stepsBlock(sid, t, live, latest), reply], harness, null).join("");
}

/** A reply long enough for Listen and Read under it (#988), the one rule every chat uses: a heading, a list or a table
 *  in its own words, or more than LONG_WORDS of them (30 since #1353, was 120). A short answer has no buttons under it. */
const LONG_WORDS = 30;
function replyLong(text, lines) {
  const kept = String(text || "").split("\n").filter((l) => l.trim() && !cueLineOf(l) && !(lines && lines(l, (x) => x)));
  let code = false;   // a list or a heading inside a code block is only code
  const shaped = kept.some((l) => (/^\s*(```|~~~)/.test(l) ? ((code = !code), false) : !code && /^\s{0,3}(#{1,6}\s|[-*+]\s|\d+[.)]\s|\|.*\|\s*$)/.test(l)));
  return shaped || proseWords(text, lines) > LONG_WORDS;
}
/** How many words a reply has of its own, the lines a page draws as cards of its own (`lines`, as md's) left out. */
function proseWords(text, lines) {
  const kept = String(text || "").split("\n").filter((l) => l.trim() && !cueLineOf(l) && !(lines && lines(l, (x) => x)));
  return kept.join("\n").split(/\s+/).filter((w) => /\w/.test(w)).length;
}
