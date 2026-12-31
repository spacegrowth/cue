// Cue UI desk — what a task is, at the top of its chat (#2088): on an item's page and in its session's own chat, the
// first row says in plain words what the task is about, who filed it and when, when work started, the plan, what
// happened since (sent back, moved, done), and one quiet button, What Cue sent, opening the exact text Cue sent its
// session. Your own words and pictures it was filed from stay under it as they were (#1634). Loaded after c_item.js.

/** A time `t` (seconds or ms) as "Dec 3, 10:42", or "" with none. */
function deskTopWhen(t) {
  const ms = deskMs(t);
  if (!ms) return "";
  const d = new Date(ms), today = new Date(typeof now === "function" ? now() : Date.now());
  return d.toDateString() === today.toDateString() ? deskEarlierHm(ms) : `${d.toLocaleDateString([], { month: "short", day: "numeric" })}, ${deskEarlierHm(ms)}`;
}
/** The item session `sid` was last on, done or moved on from too (#2088): its chat opened from the left still starts
 *  with what that task was. null when it never had one. */
function deskSessLastItem(d, sid) {
  const had = (i) => (i.holder?.kind !== "crew" && i.holder?.sid === sid) || (i.stints || []).some((x) => x?.sid === sid);
  return (d?.items || []).filter(had).sort((a, b) => (b.updated ?? 0) - (a.updated ?? 0))[0] || null;
}
/** A session's or lead's name for `who` (a session id, or a name already); "You" for you. */
const deskTopWho = (who) => (!who || who === "you" ? "You" : typeof sessionOf === "function" && sessionOf(who) ? deskHolderName(who) : String(who));
/** When work on item `i` started (ms): its first step, else its first stint; 0 before it starts. */
function deskTopStarted(i) {
  const s0 = (i.steps || [])[0];
  const step = typeof s0 === "number" ? s0 : deskMs(s0?.at_ms || s0?.at || 0);
  if (step) return deskMs(step);
  const froms = (i.stints || []).map((x) => deskMs(x.from)).filter(Boolean);
  return froms.length ? Math.min(...froms) : 0;
}
/** What item `i` is about, in plain words: the lead's `about`, else its you'll-see line and the words it was filed
 *  with; "" when it has none of them. */
function deskTopAbout(i) {
  if (String(i.about || "").trim()) return i.about.trim();
  const pts = typeof deskDoneWhenPoints === "function" ? deskDoneWhenPoints(i.see) : [];
  const see = pts.length > 1 ? pts.join("; ") : String(i.see || "").trim();
  const words = String(i.filed_from?.text || i.words || "").trim().split("\n").find((l) => l.trim()) || "";
  return see || cueCut(words, 200);
}
/** What happened to item `i` after it was handed out, oldest first: [{ at, what, why }]. Its `moves` when the hub keeps
 *  them; else from its send-backs and the sessions that held it. Done last. */
function deskTopStory(i) {
  const out = [];
  if ((i.moves || []).length) {
    for (const m of i.moves) {
      out.push(m.kind === "sent_back"
        ? { at: deskMs(m.at), what: `Sent back${m.to ? ` to ${deskTopWho(m.to)}` : ""}`, why: m.why || "" }
        : { at: deskMs(m.at), what: `Moved${m.from ? ` from ${deskTopWho(m.from)}` : ""}${m.to ? ` to ${deskTopWho(m.to)}` : ""}`, why: m.why || "" });
    }
  } else {
    for (const b of i.backs || []) out.push({ at: deskMs(b.at_ms || b.at), what: "Sent back", why: b.why || "" });
    const st = (i.stints || []).slice().sort((a, b) => deskMs(a.from) - deskMs(b.from));
    for (let n = 1; n < st.length; n++) {
      if (st[n].sid === st[n - 1].sid) continue;
      out.push({ at: deskMs(st[n].from), what: `Moved from ${deskTopWho(st[n - 1].sid)} to ${deskTopWho(st[n].sid)}`, why: "" });
    }
  }
  out.sort((a, b) => (a.at || 0) - (b.at || 0));
  if (i.state === "done" || i.done_at) out.push({ at: deskMs(i.done_at), what: "Done", why: "" });
  return out;
}
/** The exact texts Cue sent item `i`'s sessions, oldest first: its `briefs`, else the hand-off in session `s`'s thread. */
function deskTopBriefs(i, s) {
  if ((i.briefs || []).length) return i.briefs.map((b) => ({ at: deskMs(b.at), to: b.to || "", text: String(b.text || "") }));
  const re = new RegExp(`(?:^|\\n)(?:For your teammate .+?: )?Desk item #${String(i.id).replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?: \\(\\w+\\))?: `);
  const e = (s?.thread || []).find((x) => x.role === "you" && re.test(String(x.text || "")) && !(typeof cueMsgOf === "function" && cueMsgOf(x.text)));
  return e ? [{ at: e.at_ms || 0, to: s.session_id, text: String(e.text) }] : [];
}
/** "<word> <who> · <when>" in plain text: who (a session or "you") and when, each left out when unknown. */
const deskTopByWhen = (word, who, at) => [who ? `${word} ${deskTopWho(who)}` : "", deskTopWhen(at)].filter(Boolean).join(" · ");
/** A quiet fold: its button (`label`, open while `key` is in openAsks) and what it opens. */
const deskTopFoldHtml = (key, label) => `<button class="mg-lk" data-ask-open="${esc(key)}" aria-expanded="${openAsks.has(key) ? "true" : "false"}">${esc(label)}</button>`;
/** One text Cue sent, whole, as it went: to whom and when over it. */
const deskTopOneSentHtml = (b) => `<div class="dkn-itop-m">${esc(deskTopByWhen("To", b.to, b.at))}</div><div class="mg-full dkn-itop-sent">${esc(b.text)}</div>`;
/** What Cue sent, opened: the latest text whole, and each earlier one under its own quiet button. */
function deskTopSentHtml(id, briefs) {
  const earlierHtml = briefs.slice(0, -1).map((b, n) => {
    const k = `top-brief:${id}:${n}`, label = `Earlier · ${deskTopByWhen("to", b.to, b.at)}`;
    return `<div class="dkn-itop-was">${deskTopFoldHtml(k, label)}${openAsks.has(k) ? deskTopOneSentHtml(b) : ""}</div>`;
  }).join("");
  return `<div class="dkn-itop-open">${deskTopOneSentHtml(briefs.at(-1))}${earlierHtml}</div>`;
}
/** The plan part of item `i`'s top: once written (earlier ones behind a fold); while at work with none, said
 *  plainly; before it starts (`started` 0, no holder at work), "". */
function deskTopPlanHtml(i, started, done) {
  if (String(i.plan || "").trim()) {
    const by = deskTopByWhen("By", i.plan_by, i.plan_at);
    const was = (i.plans_was || []).filter((p) => String(p.text || "").trim()), wk = `top-plans:${i.id}`;
    const wasHtml = was.length ? deskTopFoldHtml(wk, `Earlier plans · ${was.length}`) : "";
    const wasOpenHtml = was.length && openAsks.has(wk) ? `<div class="dkn-itop-plans">${was.slice().reverse().map((p) => `<div class="dkn-itop-m">${esc(deskTopByWhen("By", p.by, p.at))}</div><div class="dkn-itop-plan was">${esc(p.text.trim())}</div>`).join("")}</div>` : "";
    return `<div class="dkn-itop-k">The plan</div><div class="dkn-itop-plan">${esc(i.plan.trim())}</div>${by || wasHtml ? `<div class="dkn-itop-m">${esc(by)}${by && wasHtml ? " · " : ""}${wasHtml}</div>` : ""}${wasOpenHtml}`;
  }
  if (!(started || (i.holder && i.state !== "queued")) || done) return "";
  // No holder yet (sent back or moved to a new session not started): never "You hasn't…".
  const who = i.holder ? i.holder.name || deskTopWho(i.holder.sid) : "";
  return `<div class="dkn-itop-k">The plan</div><div class="dkn-itop-none">${who ? `${esc(who)} hasn't written its plan yet.` : "The next session writes its plan once it starts."}</div>`;
}
/** The top of item `i`'s chat (#2088): what it is, in plain words, and its story; then your words it was filed from.
 *  `s`: the session whose chat it heads (for its hand-off's text when the item keeps none). `words`: your words under
 *  it (default: the message it was filed from, or what you added it with). "" for no item. */
function deskItemTopHtml(i, { s = null, words = null } = {}) {
  if (!i) return "";
  const about = deskTopAbout(i), started = deskTopStarted(i), done = i.state === "done" || !!i.done_at;
  const filed = deskTopByWhen("Filed by", i.from || "you", i.created);
  const facts = [filed, started ? `Started ${deskTopWhen(started)}` : i.holder || done ? "" : "Not started yet"].filter(Boolean);
  const planHtml = deskTopPlanHtml(i, started, done);
  const story = deskTopStory(i);
  const storyHtml = story.length ? `<div class="dkn-itop-k">Since then</div><ul class="dkn-itop-story">${story.map((x) => `<li><b>${esc(x.what)}</b>${x.at ? ` · ${esc(deskTopWhen(x.at))}` : ""}${x.why ? `<span class="dkn-itop-why">${esc(x.why)}</span>` : ""}</li>`).join("")}</ul>` : "";
  const briefs = deskTopBriefs(i, s), bk = `top-brief:${i.id}`, open = openAsks.has(bk);
  const sentHtml = briefs.length ? `<div class="mg-f"><span class="mg-acts">${deskTopFoldHtml(bk, open ? "Hide what Cue sent" : "What Cue sent")}</span></div>${open ? deskTopSentHtml(i.id, briefs) : ""}` : "";
  const kindHtml = deskKindIcon(i);
  const cardHtml = `<div class="mg dkn-itop-card${open ? " open" : ""}" data-mg="top">`
    + `<div class="dkn-itop-h">${kindHtml}<span>${esc(deskNum(i))}</span></div>`
    + `<div class="dkn-itop-t">${esc(i.title || "")}</div>`
    + `${about ? `<div class="dkn-itop-about">${esc(about)}</div>` : ""}`
    + `<div class="dkn-itop-facts">${esc(facts.join(" · "))}</div>`
    + `${planHtml ? `<div class="dkn-itop-sec" data-top="plan">${planHtml}</div>` : ""}`
    + `${storyHtml ? `<div class="dkn-itop-sec" data-top="story">${storyHtml}</div>` : ""}${sentHtml}</div>`;
  const yours = words ?? (i.filed_from || !i.from || i.from === "you");
  const yoursHtml = !yours ? "" : !i.filed_from && words === true ? deskCItemAdded(i) : deskCItemFirstHtml(i);
  return `<div class="dkn-itop" data-key="top:${esc(i.id)}" data-desk-top="${esc(i.id)}">${cardHtml}${yoursHtml}</div>`;
}
