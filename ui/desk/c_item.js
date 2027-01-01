// Cue UI desk — an opened item and the chats in the Desk's middle column (#738 layout): its head words and bar, How
// to try it, the item's chat and its pending sends, a crew member's page, and a session's chat with its tabs.
// Split from desk/c.js; loaded right after it (index.html, mini.html).
/** Waiting for a free slot (#798), in words: "Waiting for a free slot" and, `full`, the session it goes to and why. */
function deskSlotWhy(i, full) {
  if (!full) return "waiting for a free slot";
  const h = i.holder || i.next_for, to = h ? esc(deskHolderOf({ holder: h })) : "";
  return `Waiting for a free slot${to ? `, then goes to ${to}` : ""}: it starts by itself as one finishes`;
}
/** A session's state in a word or two for its header ("Working", "Asks you", "Idle"). */
const deskHeadWord = (s) => { const n = s && deskSessNow(s.session_id); if (n) return n.short; const w = s ? deskSessWithHelpers(s)[1] : "idle"; return w ? w[0].toUpperCase() + w.slice(1) : ""; };
/** An opened item's state in a few words, for its head between its number and its title ("Ready to check", "Pick
 *  one", "Asks you"…): the Now column's words, plain. */
function deskCHeadState(i) {
  if (deskPickOptions(i).length) return "Pick one";
  // Its holder's turn ended on it: the one state its row, its holder's row and chat say too (desk/item_state.js).
  const n = deskItemNow(i);
  if (n) return n.short;
  if (deskToCheck(i)) return deskTrying(i) ? "Ready to try" : deskInstallWait(i) ? "Waiting for install" : deskUncommitted(i) ? "Not on main yet" : "Ready to check";
  if (i.state === "needs_you") return "Asks you";
  if (i.state === "done") return "Done";
  if (i.giving_out) return "Cue is giving it out";
  if (i.lead_asks) return "Waits for your answer";
  if (i.state === "queued" || i.state === "new") return "Up next";
  const w = deskCShort(i)?.[0] || "";
  return /</.test(w) ? "" : w;
}
/** The head of an opened item (#865, the headers' option B with #851's D3): its kind's icon and word, its number, where it
 *  and its title on one line at the Dispatcher's size, what you can do with it at that line's right (its own buttons:
 *  Give to…, what it waits on and what clears it, Start, its ⋯, and its session's Stop), then one quiet line: who has
 *  it and where it stands (#1788). Under that, only what asks for a click: Send back's box while you write it, Start
 *  now while it waits for its session. The rest is at the top of its Activity (deskCAboutHtml). What to try (and the
 *  options to pick) sit at the chat's foot instead (deskCHowTo). With no session (`bare`) also Drop this item in its ⋯, or for a
 *  dropped item's kept copy Pick up again and Remove. The class stays dkn-ib: what's under it is the item's bar. */
function deskCItemBar(i, bare = false) {
  const id = esc(i.id), check = deskToCheck(i) && !deskInstallWait(i), backing = deskBackFor === i.id, armed = deskDropArm === i.id;
  // Done (just now, from Looks right, or before): how it went on a line under the head, and only Reopen at its right,
  // so the head keeps its height as it turns done and the chat under it stays put (#791).
  const done = i.state === "done" && !i.picked && !backing;
  const mocksBtn = deskCanvas(i) && !backing && !done ? `<a class="btn small primary dk-dlink" href="#" data-href="${esc(deskCanvas(i))}">Open the mocks ↗</a>` : "";
  // Reopen and Pick up again are at the foot, in the box's place (#955: desk/view.js deskClosedFoot).
  const acts = backing || done ? "" : i.kept && bare ? `<button class="btn small dk-drop${armed ? " armed" : ""}" data-desk-act="remove_kept" data-id="${id}">${armed ? "Remove it and its work" : "Remove"}</button>`
    : !check ? mocksBtn + deskPreviewHtml(i) + deskItemActs(i, bare) : deskLooksSoon.has(i.id) ? deskLooksSoonHtml(i.id)
    : mocksBtn && deskPickOptions(i).length ? `${mocksBtn}<button class="btn small" data-desk-act="send_back" data-id="${id}">Send back</button>`
    // Ready to check: Looks right and Send back are in the Try bar at the chat's foot (#883), so the title has the width.
    : "";
  const back = backing ? `<div class="dkn-ibback">${deskBackHtml(i.id)}</div>` : "";
  // Queued for its session, which is still on something else: what it waits for and Start now, over that chat.
  const ns = bare ? "" : deskNotStarted(i);
  const kind = ["bug", "feature", "task"].includes(i.kind) ? `${i.kind[0].toUpperCase()}${i.kind.slice(1)} ` : "";
  // Who has it, on the header's quiet line; its session's Stop with the item's own buttons, faded while it isn't working
  // (#1200: always in its place, as every chat header's Stop is).
  const sid = deskHolderSid(i), hs = sid && sessionOf(sid), d = deskOf(i.project);
  // Its session gone on to its next item (#1903): what it's doing now, and its Stop, are that item's.
  const went = hs && deskItemWentOn(i, d);
  // Where it stands, on that quiet line, not beside the title (#1788): the title row is its kind, number, title and
  // Stop. Not when it's ready to check (the Try bar at the chat's foot says so) or has options to pick (they're there).
  const stWord = (check && !backing && !deskLooksSoon.has(i.id)) || deskPickOptions(i).length ? "" : deskCHeadState(i);
  const stHtml = stWord ? `<span class="dkh-st">${esc(stWord)}${i.giving_out || deskLandMoves(i) ? DESK_TURN : ""}</span>` : "";
  const by = bare ? deskB2Status(i)[0] : "";
  const word = stHtml || (went ? "" : esc(deskHeadWord(hs).toLowerCase()));
  const meta = hs ? `with ${deskChatLink(sid, deskHolderName(sid), d)}${word ? ` · ${word}` : ""}`
    : i.holder?.name ? [`with <b>${esc(i.holder.name)}</b>`, stHtml].filter(Boolean).join(" · ") : by || stHtml;   // its status says where it stands
  const stop = hs && !bare && !done && !went ? chatHeadStop(sid, hs, "small") : "";
  // Its way to land after that, on a Desk with more than one (#954).
  const head = deskHead({ kind: i.kind || "task", mark: `${kind}#${id}`, name: deskRowBellHtml(i) + esc(i.title), meta: chatMetaLine(hs ? sid : "", [deskRepeatedHtml(i), deskFromLoop(i), meta, deskCRepoTag(i)].filter(Boolean).join(" · "), undefined, i.machine ?? sessionOf(sid)?.machine), side: done ? "" : deskCWorksIn(i), acts: acts + stop, item: true });
  // Under the header only what asks for a click (#1788: the header is its title and one line): Send back's box while
  // you write it, and Start now while it waits for its session. What it's doing, how it went and lands, its checks,
  // where its work is kept and a failed build's output are at the top of its Activity (deskCAboutHtml).
  const more = `${back}${ns}`;
  return head + (more ? `<div class="dkn-ib${check ? " check" : ""}">${more}</div>` : "");
}
/** What item `i` is doing and how it went, at the top of its Activity tab (#1788), not under its header: what its
 *  session is doing on it now in its own words (#1350), how a finished one went, how it lands (deskCLandsHtml), its loop
 *  checks, where a dropped one's work is kept, a failed build's output. "" when there's none. */
function deskCAboutHtml(i) {
  if (!i) return "";
  const nw = deskBackFor === i.id ? "" : deskCNowWords(i), log = deskFinLog(i);
  const now = nw ? `<div class="dkn-ibnow"><b>Doing now</b>${esc(nw)}</div>` : "";
  const see = i.state === "done" && !i.picked ? `<div class="dkn-ibsee">${deskCommitLine(i)}</div>` : "";
  const kept = i.kept ? `<div class="dkn-ibkept">Its work is kept in ${esc(i.kept.path)} on ${esc(i.kept.branch)}. Reopen puts it back on the Desk with this copy, for ${esc(deskLeadName(deskOf(i.project)) || "the lead")} to give out.</div>` : "";
  const aboutHtml = `${now}${see}${deskCLandsHtml(i)}${deskCChecks(i)}${kept}${log ? `<div class="dkn-iblog">${log}</div>` : ""}`;
  return aboutHtml ? `<div class="dkn-ib dkn-about">${aboutHtml}</div>` : "";
}
/** Item `i` changes nothing in its repository (#1788): its done when says so ("nothing in the repo changes", "no code
 *  change", "changes nothing"). How it lands isn't said for it: it never builds or installs anything. */
const deskNoRepoChange = (i) => /\b(nothing|no files?)\b[^.]*\b(repo|repository|code)\b[^.]*\bchang|\bno (code|repo|repository) chang|\bchanges nothing\b/i.test(i?.done_when || "");
/** How item `i` lands, at the top of its Activity tab (#1788), nothing of it in its header: the way it lands by (a menu
 *  to change it until it has gone in, deskWayTag), where it was committed (deskLandsTag), and the words worked out when
 *  it said done (#1333), kept whatever the Desk's settings say since, while it lands and is to check. "" when there's
 *  none of these, and for an item that changes nothing in the repository. */
function deskCLandsHtml(i) {
  if (!i || deskNoRepoChange(i)) return "";
  const tagsHtml = [deskWayTag(i), deskLandsTag(i)].filter(Boolean).join(" ");
  const words = i.landing?.words && ["finishing", "to_check"].includes(i.state) ? i.landing.words : "";
  if (!tagsHtml && !words) return "";
  return `<div class="dkn-iblands dkn-alands"><b>How it lands</b>${tagsHtml ? `<span class="dkn-altags">${tagsHtml}</span>` : ""}${esc(words)}</div>`;
}
/** The loop checks an item's one cause covers (#1404), and a line per later run in which one failed again, with its
 *  date: "" when it holds none. */
function deskCChecks(i) {
  const checks = i.loop_checks || [];
  if (!checks.length) return "";
  const day = (ms) => new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  const againHtml = (i.failed_again || []).map((f) => `<div class="dkn-ibagain">${esc(f.check)} failed again on ${esc(day(f.at))}</div>`).join("")
    // After its fix landed (#1405): a repeat, reviewed before anything is fixed again.
    + (i.repeated || []).map((f) => `<div class="dkn-ibagain">${esc(f.check)} failed again after its fix, on ${esc(day(f.at))}</div>`).join("")
    // Pass twice (#1406): one good run since its fix is said as such; two in a row, it passes again.
    + deskCGoodRuns(i, day);
  return `<div class="dkn-iblands dkn-ibchecks"><b>${checks.length > 1 ? "Checks" : "Check"}</b>${esc(checks.join(", "))}${againHtml}</div>`;
}
/** The loop runs since its fix in which all its checks passed (#1406): "" for none. */
function deskCGoodRuns(i, day) {
  const good = i.good_runs || [];
  if (!good.length) return "";
  const last = day(good[good.length - 1].at);
  return good.length >= 2
    ? `<div class="dkn-ibagain">Passes again: passed on ${good.length} runs in a row since its fix, last on ${esc(last)}</div>`
    : `<div class="dkn-ibagain">Passed once since its fix, on ${esc(last)}: one more good run and it passes again</div>`;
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
function deskCHowTo(i, s = null) {
  if (!i || deskBackFor === i.id) return "";
  // A stopped landing (#1142): its bar here, one line and one button that opens to its steps; every step passed, a quiet
  // "Landed ✓" line over whatever else the foot shows.
  const wo = deskWaitsOn(i);
  if (wo.includes("dk-landbar")) return wo;
  return (deskLeftOutLine(i) || deskLandedLine(i, s)) + deskCHowBar(i);
}
/** deskCHowTo's bar: what to try, or the options to pick. */
function deskCHowBar(i) {
  // Looks right's moment (#791): the bar keeps its place, with Done · Undo where its buttons were, so the chat over it
  // doesn't move; it goes once the item is done.
  const soon = deskLooksSoon.has(i.id);
  const id = esc(i.id), opts = deskPickOptions(i), folded = deskCHowFolded(i.id);
  const fold = (open) => `<button class="dkn-hcf" data-desk-c-how="${id}" aria-expanded="${open}">${open ? "Fold ▾" : "Open ▴"}</button>`;
  // The whole bar's line (folded) or heading row (open) folds or opens it (#888); a button in it is its own click.
  const line = (cap, rest, btn = true) => `<div class="dkn-hc fold" data-desk-how="${id}"${btn ? ` data-desk-c-how="${id}"` : ""}><span class="dkn-hcw"><b>${cap}</b><span>${rest}</span></span>${btn ? fold(false) : ""}</div>`;
  if (opts.length) {
    if (soon) return "";
    if (folded) return line("Pick one", esc(opts.join(", ")));
    const words = deskOptionWords(i), named = (o) => (i.next || []).find((n) => String(n.option) === o)?.title || "";
    const row = (o) => `<li><b class="dk-optk">${esc(o)}</b><span class="dk-optw">${esc(words.get(o) || named(o) || `Option ${o}`)}</span><button class="btn small" data-desk-act="pick" data-id="${id}" data-on="${esc(o)}" aria-label="Pick ${esc(o)}">Pick</button></li>`;
    return `<div class="dkn-hc" data-desk-how="${id}"><div class="dkn-hct" data-desk-c-how="${id}"><span class="dkn-hcc">Pick one · ${opts.length} options</span>${fold(true)}</div><ul class="dk-opts dkn-hco">${opts.map(row).join("")}</ul></div>`;
  }
  if (["done", "dropped"].includes(i.state)) deskCHowKeep.delete(i.id);
  const kept = deskCHowKeep.has(i.id) && ["working", "finishing", "needs_you"].includes(i.state);
  // Dismissed (#2072): hidden till a new finish; it's still to check on its row in Items.
  if ((!deskToCheck(i) && !kept) || deskInstallWait(i) || i.dismissed?.check) return "";
  // A quiet Dismiss beside Fold (#2072): hides this box, nothing more (desk_item_act "dismiss_check").
  const disHtml = soon ? "" : `<button class="dkn-hcf dkn-hdis" data-desk-act="dismiss_check" data-id="${esc(i.id)}">Dismiss</button>`;
  // Ready to check (#883): the bar says so and carries Looks right and Send back, out of the header.
  const btns = soon ? `<span class="dkn-hcb">${deskLooksSoonHtml(i.id)}</span>` : `<span class="dkn-hcb">${deskPreviewHtml(i)}<button class="btn small dkn-hok" data-desk-act="looks_right" data-id="${id}">${deskUncommitted(i) ? "Commit to main" : "Looks right"}</button><button class="btn small dkn-hsb" data-desk-act="send_back" data-id="${id}">Send back</button></span>`;
  // Folded: one slim line, "How to check ▸" opening it, what to try, then Looks right and Send back.
  const chk = (cap, rest, btn = true) => `<div class="dkn-hc fold" data-desk-how="${id}"${btn ? ` data-desk-c-how="${id}"` : ""}>${btn ? `<button class="dkn-hcw dkn-hco2" data-desk-c-how="${id}" aria-expanded="false"><b>${cap} ▸</b><span>${rest}</span></button>` : `<span class="dkn-hcw"><b>${cap}</b><span>${rest}</span></span>`}${btns}${disHtml}</div>`;
  // One to try before it lands (#1483) says so, as its row does (#1506): it isn't on main, so not "check".
  const ready = deskTrying(i) ? "Ready to try · not on main yet" : "Ready to check", how = deskTrying(i) ? "How to try" : "How to check";
  const cl = deskToCheckLine(i);
  // Sent back since its last answer, and the new one isn't in (#2098): said so, never the older round's shown as this one's.
  if (i.answer_due) return chk(`${ready} · Its answer isn't in yet`, "Its chat above has what it said; Send back to ask it again", false);
  if (cl.kind === "nothing" || cl.kind === "unsaid") return chk(`${ready} · ${esc(DESK_CHECK_LABEL[cl.kind].replace(/:$/, ""))}`, esc(cl.text), false);
  // Its Do as the steps it wrote ("1. … 2. …"), else as one.
  const dos = cl.steps ? cl.steps[1].split(/(?:^|\s)\d+[.)]\s+/).map((t) => t.trim()).filter(Boolean) : [];
  if (folded) return chk(how, cl.steps ? `Where, ${dos.length > 1 ? `${dos.length} steps` : "Do"}, Expect` : esc(cl.text));
  const row = (k, v) => `<div class="dkn-hcl"><span class="dkn-hck">${k}</span>${v}</div>`;
  const body = cl.steps ? row("Where", `<span>${esc(cl.steps[0])}</span>`) + row("Do", dos.length > 1 ? `<ol>${dos.map((t) => `<li>${esc(t)}</li>`).join("")}</ol>` : `<span>${esc(cl.steps[1])}</span>`) + row("Expect", `<span>${esc(cl.steps[2])}</span>`)
    : row("Try", `<span>${esc(cl.text)}</span>`);
  return `<div class="dkn-hc" data-desk-how="${id}"><div class="dkn-hct" data-desk-c-how="${id}"><span class="dkn-hcc">${esc(ready)} · ${esc(how)}</span>${btns}${disHtml}${fold(true)}</div>${body}</div>`;
}
/** An item opened: its session's chat (the same as clicking the session on the left), not a page of its own (#560's
 *  plan A, finished in #744: one item per session until it's done, so that chat is its story), its bar over the chat.
 *  null when no session has it (deskCItemNoSess instead). */
function deskCItemChat(i, d, foot) {
  const sid = deskHolderSid(i);
  // A dropped item's kept copy is off the Desk: its own view, with Pick up again and Remove.
  if (!sid || !sessionOf(sid)) return null;
  // A dropped item's kept copy (#608): the chat of the session that held it, which you can still write to; its bar
  // says where the work is kept, with Pick up again and Remove.
  return deskCSessChat(sid, null, d, foot, deskCItemBar(i, !!i.kept), i);
}
/** What item `i` was added with (its words, pictures, what you'll see), as the first message in its chat: yours, when
 *  it was added. For an item no session ever had (deskCItemNoSess). */
function deskCItemAdded(i) {
  const pics = thumbs(i.images), pts = deskDoneWhenPoints(i.see);
  const see = pts.length ? `<div class="dkn-isee-h">You'll see</div><ul class="dkn-isee">${pts.map((p) => `<li>${linkify(esc(p))}</li>`).join("")}</ul>` : "";
  const at = i.created ? ` · ${esc(typeof deskTopWhen === "function" ? deskTopWhen(i.created) : deskEarlierHm(i.created * 1000))}` : "";
  return `<div class="cv-you mg-you dkn-iadded" data-key="added:${esc(i.id)}"><div class="cv-you-text mg-text"><div class="dk-md">${deskMd(i.words || i.title)}</div>${see}</div>${pics ? `<div class="dk-tpics">${pics}</div>` : ""}<div class="mg-f"><span class="mg-st">Added it${at}</span></div></div>`;
}
/** What you asked, at the very top of item `i`'s chat (#1634): your message the lead filed it from (its `filed_from`:
 *  your words as you wrote them, your pictures, opening full size), else what you added it with (deskCItemAdded); ""
 *  for one a session filed with no message of yours. Above everything, however far back the chat goes. */
function deskCItemFirstHtml(i) {
  if (!i) return "";
  const m = i.filed_from;
  if (!m) return !i.from || i.from === "you" ? deskCItemAdded(i) : "";
  const picsHtml = thumbs(m.images), textHtml = deskMd(m.text || ""), at = m.at ? (typeof deskTopWhen === "function" ? deskTopWhen(m.at) : deskEarlierHm(m.at)) : "";
  return `<div class="cv-you mg-you dkn-iadded dkn-iasked" data-key="asked:${esc(i.id)}"><div class="cv-you-text mg-text"><div class="dk-md">${textHtml}</div></div>${picsHtml ? `<div class="dk-tpics">${picsHtml}</div>` : ""}<div class="mg-f"><span class="mg-st">You asked${at ? ` · ${esc(at)}` : ""} · filed as ${esc(deskNum(i))}</span></div></div>`;
}
/** What you wrote in item `i`'s chat while nobody held it (#1260), kept on it for the session that takes it: your
 *  words with a waiting mark, which goes once that session has them (its chat shows them then). */
function deskCItemWaitingHtml(i, d) {
  const steps = (d?.decisions || []).filter((c) => c.item_id === i.id && c.by === "You" && c.delivery?.went === "waiting");
  const headHtml = deskAboutBtn(i.id, i, i.title);
  return steps.map((c) => {
    const wordsHtml = esc(c.text || "").replace(/\n/g, "<br>");
    return msgRow({ st: "held", say: "<b>Waiting</b> · goes to the session that takes this item" },
      `<div class="cv-you-text mg-text">${headHtml}${wordsHtml}</div>`, "", ` data-key="wait:${esc(c.id)}" data-desk-waiting="${esc(c.id)}"`);
  }).join("");
}
/** An item no session has now (Up next, parked, paused with its session closed, a dropped one's kept copy, or one
 *  whose session has ended): the same page as an item with one (deskCSessChat): back, the item's header (deskCItemBar)
 *  with what's under it (what it waits for, couldn't start, couldn't give it out), the one tab row, the box at the
 *  foot. Its Chat is every session's work on it, oldest first with a hand-off band between (desk/earlier.js
 *  deskItemEarlierTop), read-only; one no session ever had starts with what it was added with. Then notes on it from
 *  another Desk and what you sent about it from the box. */
function deskCItemNoSess(i, d, foot) {
  const { before } = deskItemHeldBefore(i, null), lastSid = before.at(-1)?.sid || "";
  // What you sent about it from this box, on its way to the lead (or that couldn't go): as a chat's outbox rows.
  const ls = deskLead(d) && !deskLeadEnded(d) ? deskLeadSession(d) : null;
  // Kept on it for whoever takes it (#1260): with no lead too, as it doesn't go to the lead.
  const sent = ls || deskKeepsYours(i) ? deskCItemPending(i, ls || {}).map((o) => outboxRow(o, ls, o.key)).join("") : "";
  const waitingHtml = deskCItemWaitingHtml(i, d);
  // Under the header, as a live item's bar has them: what it waits for, and why it didn't start or go out.
  const fail = (h, t) => `<div class="dkn-ibfail"><b>${h}</b> ${t}</div>`;
  const under = `${i.state === "needs_you" ? deskChain(i) : ""}${deskNotStarted(i)}${!i.holder && i.start_failed ? fail("Couldn't start.", `Cue couldn't start a new session for it: ${esc(i.start_failed)}`) : ""}${i.route_failed && !i.holder && !String(deskB2Status(i)[0] || "").includes(esc(i.route_failed)) ? fail("Couldn't give it out.", esc(i.route_failed)) : ""}`;
  const chat = () => {
    const held = deskItemEarlierTop(i, null);
    // Sessions had it but Cue's logs of them hold nothing (read, and empty): what it was added with is still its start.
    // Your message it was filed from is first always (#1634).
    const said = before.some((x) => { const l = deskItemHeldLog(x.sid); return !l || l.length; });
    // What it is and its story, first always (#2088), your words it was filed from under it.
    const firstHtml = deskItemTopHtml(i, { words: !!i.filed_from || !said });
    // Notes on it from another Desk (#1123) and the lead's questions about it you answered (#1124), oldest first.
    const notes = deskItemNotes(d, i).concat(deskItemAsked(d, i)).sort((a, b) => (a.at || 0) - (b.at || 0)).map((n) => n.html).join("");
    const now = before.length ? `<div class="dk-quiet dkn-inow" data-key="inow">${esc(deskCHeadState(i) || "Paused")} · no session on it now</div>` : "";
    return `<div class="dk-chat dkn-inosess" data-desk-chat="item:${esc(i.id)}">${firstHtml}${held}${notes}${now}${waitingHtml}${sent}</div>`;
  };
  // Its files, by name (no session to read what it changed from).
  const names = deskCFilesOn(i);
  const files = { id: "files", count: () => names.length || "", page: () => `<div class="dk-pane dkn-sfiles" data-scroll-key="ifiles:${esc(i.id)}">${names.length ? `<ul class="dkn-ifiles">${names.map((f) => `<li><code>${esc(f)}</code></li>`).join("")}</ul>` : `<div class="dk-quiet">No files yet.</div>`}</div>` };
  // The one tab row, as an item with a session has it (deskCSessChat), kept by the item; Agents and Scripts its last session's.
  const { row: tabs, page } = chatTabs(`item:${i.id}`, [{ id: "chat", page: chat }, "activity", "decisions", chatTabDeskPane("agents"), chatTabDeskPane("scripts"), files], { sid: lastSid || `item:${i.id}`, s: null, d, item: i, calls: chatTabSessCalls });
  return `<div class="dkn-sp" data-desk-page="item"><div class="dkn-sback">${deskBack("")}</div>${deskCItemBar(i, true)}${under ? `<div class="dkn-ib">${under}</div>` : ""}${tabs}<div class="dkn-spm">${page()}${foot}</div></div>`;
}
/** Each session's open tab on the new layout ("chat" | "activity" | "agents" | "scripts" | "files"), by session: Chat unless you picked another.
 *  The one row's store (chat/tabs.js chatTabOf). */
const deskCSessTabs = chatTabOf;
/** A session's chat on the new layout (a session clicked on the left, or the item it's on): back, then the Board's own
 *  top bar for it (its name, state, chips, Commit, ⋯, btw, Stop: chat/head.js deskHead), the item it's on, the item's
 *  bar when there is one, then its tabs (Files: every chat's Files page, diff.js, with a section per item), and the box.
 *  No panel: Stop and the rest are in the bar, the files in their tab. */
/** A crew member's page in the new layout (desk/thread.js deskCrewPane), built from every chat's parts (#1027): back,
 *  the one header (its name with its state, Stop it and ⋯; on the quiet line its model and tokens, chatMetaLine, then
 *  whose crew and what it's on); the one tab row, Chat (its steps), Decisions (its own DECIDED lines), Scripts (the
 *  commands it ran) and Files (what it changed), as its view from the Agents tab (#1149); and the box to its lead. */
function deskCCrewPage({ lead, key, t, it, leadName, back, word, dot, acts, h, main, files, d, foot }) {
  const k = `crew:${lead}:${key}`;
  // The one tab row (chat/tabs.js), its pages the member's own: its steps, its lead's Desk lines, its calls, what it changed.
  // The same tabs as its view from the Agents tab (chat/helpers.js agentTabs, #1149): no Activity (its Desk lines are
  // its lead's). Each page a .dk-pane, so a short one fills the page and the box stays at the foot.
  const pane = (id) => (html) => `<div class="dk-pane dk-crewtab" data-scroll-key="c${id}:${esc(k)}">${html}</div>`;
  const { row: tabs, page } = chatTabs(k, [{ id: "chat", page: () => main },
    { id: "decisions", page: (c) => pane("decs")(CHAT_TABS.decisions.page(c)) },
    agentScriptsTab(lead, h, pane("scripts")), "files"], { files, sid: k, d, calls: () => chatTabSessCalls({ sid: lead, d, item: null }).filter((x) => x.by === t.name) });
  const body = page();
  // The Desk's one header (deskHead, #865), its quiet line as every chat's (chatMetaLine, #1007): model and tokens first.
  const head = deskHead({ kind: "crew", mark: "Crew", name: esc(t.name), state: word, acts,
    meta: chatMetaLine(null, `in <b>${esc(leadName)}</b>'s crew${it ? ` · on ${deskItemLink(it)} · ${esc(it.title)}` : t.what ? ` · on ${esc(t.what)}` : ""}`, crewMetaParts(lead, h), sessionOf(lead)?.machine) });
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
    acts: sendAgainBtn(`data-desk-act="msg_retry" data-id="${esc(i.id)}" data-step="${esc(c.id)}"`) + cancelUnsentBtn(`data-desk-act="msg_cancel" data-id="${esc(i.id)}" data-step="${esc(c.id)}"`) } }));
  return failedRows.concat((deskPending.get(i.id) || []).filter((p) => !sent(p) && !(p.failed == null && lostOf(p))).map((p) => {
    const failed = p.failed != null;
    const acts = failed ? sendAgainBtn(`data-desk-act="msg_retry" data-id="${esc(i.id)}" data-at="${esc(String(p.at))}"`) + cancelUnsentBtn(`data-desk-act="msg_cancel" data-id="${esc(i.id)}" data-at="${esc(String(p.at))}"`) : "";
    const picsHtml = !p.images?.length && p.pics ? `<div class="dk-tpn">${p.pics === 1 ? "1 picture" : `${p.pics} pictures`}</div>` : "";
    const m = { ...(failed ? { st: "failed", why: esc(p.failed), retry: p.at } : i.state === "queued" && i.tree_wait ? { st: "sending", note: "Waiting: sent back, it starts when a working folder is free" } : { st: "sending" }), to: p.why === "lead" ? deskLeadName(d) : i.holder?.name, item: i.id, acts, extra: p.why === "back" ? ' · <span class="ml-back">sent back</span>' : "" };
    return { text: p.text, images: p.images, picsHtml, at: p.at, key: `p:${p.at}`, head, m };
  }));
}
function deskCSessChat(sid, from, d, foot, itemHead = "", item = null) {
  const s = sessionOf(sid);
  if (!s) return null;
  // Its header is the one header (chat/head.js deskHead, #865): its kind and name, the item it's on as a link, the
  // session's own buttons as the Board has them; machine, model and context on the quiet line. Nothing said twice
  // (#1729, picked A on #1726): no "Idle", no item title (its name says it), no folder. On an item's page the item's
  // header stands in for it.
  const on = !item && deskSessItems(d, sid)[0], k = deskSessKind(sid, d), word = deskHeadWord(s).split(" · ")[0];   // "Working", not "Working · 2 scripts running": its tabs count those
  const went = item && deskItemWentOn(item, d);
  const head = item ? "" : deskHead({ kind: k, mark: DESK_MARKS[k], name: esc(deskHolderName(sid)), state: word === "Idle" ? "" : word, sid, s,
    noHtml: on ? `<button class="item-no dkh-no" data-desk-chk-item="${esc(on.id)}">#${esc(on.id)}</button>` : null, meta: chatMetaLine(sid), cls: "dkh-sess" });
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
    // A session's own chat (#1339): each item it held that moved on to another session, where it went, at the time.
    const notes = item ? deskItemNotes(d, item).concat(deskItemAsked(d, item)) : lead ? [] : deskMovedOff(d, sid);
    // Its earlier holders' work on it (#1147), each over a hand-off band, then its holder's own: the item's whole story.
    // Its holder's own chat from its current stint on (A, B, then back to A: A's first stretch is above B, once), and no
    // "Start of the conversation" row over it once all of that is in (whatever runs it: the band says where it began).
    // Its holder had another item before this one (#1903): its chat from where this one went to it.
    const held = item ? deskItemEarlierTop(item, sid) : "", since = item ? deskItemOwnFrom(item, sid, d) : 0, ho = older.get(sid);
    const start = (!!held || !!since) && (!!ho?.done || !!ho?.tdone || olderPastSince(sid, since));
    // Its session gone on to its next item (#1903): its chat up to then, as it stood (nothing live), then where it went.
    const cs = went ? { ...s, state: "idle", doing: "", queued: null, held: null } : s;
    const drawn = deskChatRows(cs, { ...(lead ? { you: deskLeadNote } : { chat: item ? "item" : "session" }), ...(pending.length ? { pending } : {}), ...(notes.length ? { extra: notes } : {}), ...(start ? { noOlder: true } : {}), ...(since ? { since } : {}), ...(went ? { until: went.until } : {}) });
    // What it is, its story and what you asked, above all of it (#1634, #2088): the item's, or, opened from the left,
    // the item it's on. However far back its chat goes, this is its first row.
    const first = deskItemTopHtml(item || on || (lead ? null : deskSessLastItem(d, sid)), { s });
    const rows = first + held + ((s.thread || []).length ? drawn : notes.map((n) => n.html).join("") + drawn) + (went ? deskItemWentOnLine(item, went) : ""), where = went ? "" : !notYet || asks ? statusLine(null, s) : "";
    const empty = !rows && !where ? `<div class="dk-empty" data-key="empty">Nothing said yet.</div>` : "";
    // By the way's panel over the chat, as on the Board (its button is in the head above, #832); the status line under
    // it as on the Board too: a hand-off on its way, not just where it is. Its agents are on the box (below).
    return `${btwPanel(sid)}<div class="dk-chat" data-desk-chat="${esc(sid)}">${empty}${rows}${where ? keyed(where, "where") : ""}</div>`;
  };
  const { id: tab, row: tabs, page } = chatTabs(sid, [{ id: "chat", page: chat }, "activity", chatTabDeskPane("decisions"), chatTabDeskPane("agents"), chatTabDeskPane("scripts"), "files"], { sid, s, d, item, calls: chatTabSessCalls });
  const main = page();
  // Its agents on the box, as on the Board (chat/pane.js paneFoot, agents.js boardAgents, step 5 of
  // docs/chat-surfaces-inventory.md): out of the chat's scroll, so they stay put however far up you read. Not while its
  // Agents or Scripts tab is open: that lists them.
  const strip = went || ["agents", "scripts"].includes(tab) ? "" : boardAgents(sid);
  // An item's page (its holder's chat under its bar) goes back to the list as an item without a holder does; a session
  // opened from the left has no back (deskChatBack).
  // Restarting (⋯ → Restart session, or Cue starting it again): its chat and box under the restart card, as on the
  // Board, its head above it (#1529).
  const coverHtml = restartCoverOf(sid, deskHolderName(sid));
  // An item's page: the item's head first, then its session's (#865); what to try at the chat's foot, over the box.
  return item
    ? `<div class="dkn-sp" data-desk-page="session"><div class="dkn-sback">${deskBack("")}</div>${itemHead}${tabs}<div class="dkn-spm">${main}${tab === "chat" ? deskCHowTo(item, s) : ""}${strip}${foot}${coverHtml}</div></div>`
    // Opened from an item (#865): no ‹ back to it, the item list beside it is the way back.
    : `<div class="dkn-sp" data-desk-page="session"><div class="dkn-sback">${from?.kind === "item" ? "" : deskChatBack(from, d)}</div>${head}${tabs}<div class="dkn-spm">${main}${strip}${foot}${coverHtml}</div></div>`;
}
