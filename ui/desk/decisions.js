// Cue UI desk — the Decisions list (#1559, option A on #1558): each call with its time and a High / Medium / Low risk
// tag (#1563: by what going back on it costs, with why in a few words), newest first or riskiest first (a Sort
// switch kept as you leave it), an "After it:" line of what came after,
// and a plain Undo that opens what it would change under the row before anything happens.
// Loaded after desk/page.js (index.html, mini.html), which draws the list's box (deskCallsBox) and its pages.

/** How the Decisions lists are ordered: "new" (newest first) or "risk" (riskiest first, newest first inside a level).
 *  Kept in this window's storage, so it stays as you left it. */
let deskDecSort = (() => { try { return localStorage.getItem("cue.desk.decSort") === "risk" ? "risk" : "new"; } catch { return "new"; } })();
/** The call whose Undo is open (its id): what it would change shows under its row. */
let deskUndoPv = null;

/** Item `i`'s work is in the app: it landed (to check, or done, as the Done list says "landed"; or a commit made of
 *  it). Mocks to look at aren't. */
const deskDecLanded = (i) => !!i && !deskMocksWork(i) && (["to_check", "done"].includes(i.state) || !!i.commit || (i.finish?.ran || []).some((r) => r.step === "commit" && r.ok));
/** Items on Desk `project` built on item `id`: queued after it, carrying on its pick, split from it, or its pieces. */
const deskDecLater = (project, id) => deskOf(project).items.filter((j) => j.id !== id && (j.after === id || j.builds === id || j.split_from === id || j.part_of === id))
  .sort((a, b) => deskMs(a.created) - deskMs(b.created));
/** Where item `i` stands, as the "After it:" line says it: its own (`own`) or a later one built on it. */
function deskDecWhere(i, own) {
  if (deskDecLanded(i)) return own ? (i.state === "done" ? "landed and checked" : "landed") : "built on it";
  if (i.state === "dropped") return "dropped";
  if (i.state === "done") return own ? "closed, nothing landed" : "closed";
  if (["working", "finishing"].includes(i.state)) return own ? "still at work, nothing landed" : "building on it now";
  if (i.state === "needs_you") return "waiting on you";
  return own ? "waiting to start" : "waits on it";
}
/** Call `c`'s item and what came after it on Desk `project`: { it, later } (it null when it has no item there). */
function deskDecChain(project, c) {
  const it = c.item_id ? deskItem(project, c.item_id) : null;
  return { it, later: it ? deskDecLater(project, it.id) : [] };
}
/** A call's words that speak of a step that leaves the Mac for good (a push, a release, a publish, deleted files or
 *  data) or of what goes out with one. */
const DESK_OUT_RE = /\b(push(es|ed|ing)?|releas(e|es|ed|ing)|publish(es|ed|ing)?|private words?|go(es)? public)\b|\bdelet(e|es|ed|ing) (\w+ )?(files?|data|folders?|history|branch(es)?|tables?)\b/i;
/** A change to an item's done when, as Cue words it (desk/hub/turn/done_when.rs). */
const DESK_DW_RE = /^Changed #\S+ done when\b/;
/** The note kept of one Desk's lead telling another's, on both Desks (desk/tell.rs `send`). */
const DESK_TOLD_NOTE_RE = /^(Told .{1,80}'s lead: |.{1,80}'s lead told this Desk: )/;
/** A call's words on how work reaches GitHub. */
const DESK_GH_RE = /\b(pull requests?|merge queue|github)\b/i;
/** Call `c`'s risk, by what going back on it costs (#1563), and why in a few words: [level, why]. "hi" (red: it can't
 *  be undone, or a lot would be redone: a one-way step you allowed, words on a step that leaves the Mac, three or
 *  more landed items built on it), "md" (amber: real rework: it changes what its item is, an item or two is built on
 *  it, or it's on how work reaches GitHub), "lo" (grey: one small change puts it back; no why). Whether its item has
 *  landed doesn't count, nor whether it's housekeeping. `ch`: its chain (deskDecChain). */
function deskDecRisk(c, ch) {
  const words = `${c.text} ${c.why || ""}`, landed = ch.later.filter(deskDecLanded).length, built = deskUndoHits(ch).length;
  // What one Desk's lead told another (tell.rs): nothing was done, whatever its words speak of (#2007).
  if (DESK_TOLD_NOTE_RE.test(c.text)) return ["lo", ""];
  if (c.undo === "one_way") return ["hi", ""];
  if (DESK_OUT_RE.test(words)) return ["hi", "About a step that can't be taken back"];
  if (landed >= 3) return ["hi", `${landed} landed items are built on it`];
  if (DESK_DW_RE.test(c.text)) return ["md", "It changes what the item is"];
  if (built) return ["md", built === 1 ? "1 item is built on it" : `${built} items are built on it`];
  if (DESK_GH_RE.test(words)) return ["md", "It changes how work reaches GitHub"];
  return ["lo", ""];
}
const DESK_RISK = { hi: ["High", 0], md: ["Medium", 1], lo: ["Low", 2] };
const deskRiskTagHtml = (r) => `<span class="dk-risk ${esc(r)}"><i aria-hidden="true"></i>${esc(DESK_RISK[r][0])}</span>`;
/** "After it:" under a call: its item and where it stands, then each item built on it, arrows between. "" for none. */
function deskDecAfterHtml(ch) {
  if (!ch.it) return "";
  // Each later one keeps its arrow in front of it, so a line that wraps doesn't end on an arrow.
  const oneHtml = (i, own) => `<span class="${own && !deskDecLanded(i) ? "" : "dk-af-b"}">${own ? "" : '<span class="dk-af-ar" aria-hidden="true">→ </span>'}#${esc(i.id)} ${esc(deskDecWhere(i, own))}</span>`;
  const partsHtml = [oneHtml(ch.it, true), ...ch.later.map((j) => oneHtml(j, false))].join("");
  return `<div class="dk-af"><span>After it:</span>${partsHtml}</div>`;
}

/** The sort switch over a Decisions list. */
const deskDecSortHtml = () => `<div class="dk-dsort"><span class="grow"></span><span class="dk-dsort-l">Sort</span><span class="dk-seg" role="group" aria-label="Sort">`
  + [["new", "Newest first"], ["risk", "Riskiest first"]].map(([k, l]) => `<button class="${deskDecSort === k ? "on" : ""}" aria-pressed="${esc(String(deskDecSort === k))}" data-desk-dec-sort="${esc(k)}">${esc(l)}</button>`).join("")
  + `</span></div>`;
/** Calls `list` on Desk `project`, the same line said again in a row as one call "×N" (its latest), in the order the
 *  Sort switch says. Each { c, n, ch, risk, riskWhy }. */
function deskDecOrdered(project, list) {
  const rows = [];
  for (const c of [...list].sort((a, b) => deskMs(b.at) - deskMs(a.at))) {
    const last = rows[rows.length - 1];
    if (last && last.c.text === c.text && (last.c.why || "") === (c.why || "")) last.n++;
    else rows.push({ c, n: 1 });
  }
  for (const r of rows) { r.ch = deskDecChain(r.c.project || project, r.c); [r.risk, r.riskWhy] = deskDecRisk(r.c, r.ch); }
  if (deskDecSort === "risk") rows.sort((a, b) => DESK_RISK[a.risk][1] - DESK_RISK[b.risk][1] || deskMs(b.c.at) - deskMs(a.c.at));
  return rows;
}
/** Desk `project`'s calls `list` as the Decisions list: the Sort switch, then a row each: its risk tag, what was
 *  decided, why and by whom (muted), why it's High or Medium, "After it:", its time, and Undo (or "Undo asked", or
 *  "Can't be undone"); a tick to go back on several. */
function deskDecRowsHtml(project, list) {
  const rowsHtml = deskDecOrdered(project, list).map(({ c, n, ch, risk, riskWhy }) => {
    const on = deskLogOpen.has(c.id), pv = deskUndoPv === c.id && c.undo === "can";
    const whyHtml = [c.why, c.by].filter(Boolean).map(esc).join(" · "), tickHtml = deskTickBox(c);
    const riskWhyHtml = riskWhy ? `<div class="dk-rw">${esc(DESK_RISK[risk][0])}: ${esc(riskWhy)}</div>` : "";
    return `<div class="dk-lr dk-dec dk-drow${on ? " open" : ""}" data-desk-log-row="${esc(c.id)}">${deskRiskTagHtml(risk)}`
      + `<div class="dk-dbody"><div class="dk-d">${esc(c.text)}${n > 1 ? ` <span class="dk-x">×${esc(String(n))}</span>` : ""}</div>${whyHtml ? `<div class="dk-w">${whyHtml}</div>` : ""}${riskWhyHtml}${deskDecAfterHtml(ch)}</div>`
      + `<span class="dk-age">${ago(deskMs(c.at))} ago</span><span class="dk-lu">${tickHtml}${deskUndoWordHtml(c, pv)}</span></div>`
      // Under the row, not in it: a click in its box isn't a click on the row (which opens it in full).
      + (pv ? deskUndoPreviewHtml(c, ch, risk) : "");
  }).join("");
  return deskDecSortHtml() + `<div class="dk-dlist">${rowsHtml}</div>`;
}
/** Undo at a call's row end, a word always shown: it opens (or shuts) what it would change; "Undo asked" once it was;
 *  "Can't be undone" for a one-way step you allowed. */
const deskUndoWordHtml = (c, open) => (c.undo === "can" ? `<button class="dk-undo-w${open ? " on" : ""}" aria-expanded="${open ? "true" : "false"}" data-desk-undo-pv="${esc(c.id)}">Undo</button>`
  : c.undo === "asked" ? `<span class="dk-u">Undo asked</span>` : c.undo === "one_way" ? `<span class="dk-u">Can't be undone</span>` : "");
/** The later items an Undo of a call with chain `ch` touches: built on it and landed or at work. */
const deskUndoHits = (ch) => ch.later.filter((j) => deskDecLanded(j) || ["working", "finishing", "needs_you"].includes(j.state));
/** What Undo would change, under call `c`'s row (chain `ch`): what goes back, the later items its decider is told to
 *  look at too, what stays; your answer (optional), then Undo it / Not now. Nothing changes until Undo it. A call from
 *  a session's crew log goes back as its chat's Undo this does, which takes no answer. A High call (`risk` "hi") on a
 *  step that leaves the Mac says what can't come back. */
function deskUndoPreviewHtml(c, ch, risk) {
  const whoHtml = c.by && c.by !== "You" ? esc(c.by) : "its session", hits = deskUndoHits(ch), rest = ch.later.filter((j) => !hits.includes(j));
  const liHtml = (g, tHtml) => `<li><span class="dk-uv-g" aria-hidden="true">${esc(g)}</span><span>${tHtml}</span></li>`;
  const it = ch.it, numHtml = it ? `<b>#${esc(it.id)}</b>` : "";
  const mineHtml = !it ? `${whoHtml} is asked to undo it.`
    : deskDecLanded(it) ? `${numHtml} has landed: ${whoHtml} is asked to change what's in the app back.`
    : ["done", "dropped"].includes(it.state) ? `${numHtml} is closed with nothing landed: ${whoHtml} is asked to undo it.`
    : `${numHtml} is still at work: ${whoHtml} is asked to change it; nothing in the app moves.`;
  const outHtml = risk === "hi" && DESK_OUT_RE.test(`${c.text} ${c.why || ""}`) ? [liHtml("!", "What has already gone out stays out: Undo changes what happens from now on.")] : [];
  const linesHtml = [liHtml("↺", `It goes back: “${esc(c.text)}”. ${mineHtml}`), ...outHtml,
    ...hits.map((j) => liHtml("!", `<b>#${esc(j.id)}</b> (${esc(j.title || "")}) is built on it and ${deskDecLanded(j) ? "has landed" : "is at work"}: ${whoHtml} is told to look at it too.`)),
    ...rest.map((j) => liHtml("=", `<span class="dk-uv-m"><b>#${esc(j.id)}</b> ${esc(deskDecWhere(j, false))}: it stays as it is.</span>`)),
    ...(ch.later.length ? [] : [liHtml("=", `<span class="dk-uv-m">Nothing else on the Desk is built on it.</span>`)])].join("");
  const goHtml = c.crew ? `<button class="btn primary small" data-act="crew-back" data-sid="${esc(c.crew.sid)}" data-id="${esc(c.crew.id)}">Undo it</button>`
    : `<button class="btn primary small" data-desk-undo-go="${esc(c.id)}">Undo it</button>`;
  const answerHtml = c.crew ? "" : `<textarea class="dk-uv-in" rows="1" data-text="undo:${esc(c.id)}" placeholder="What should happen instead? (optional)" aria-label="What should happen instead? (optional)">${esc(draft("undo:" + c.id).text)}</textarea>`;
  return `<div class="dk-uv"><div class="dk-uv-h">Undo would change</div><ul>${linesHtml}</ul>${answerHtml}`
    + `<div class="dk-uv-btns">${goHtml}<button class="btn small" data-desk-undo-pv="${esc(c.id)}">Not now</button><span class="dk-uv-m dk-uv-note">Nothing changes until you press Undo it</span></div></div>`;
}
/** Undo it: call `id` goes back to whoever made it, with your answer (when you gave one) and the later items built
 *  on it named, so they're looked at too. */
async function deskUndoGo(id) {
  const d = (state.desk?.projects || []).find((p) => (p.decisions || []).some((c) => c.id === id));
  const c = d?.decisions.find((x) => x.id === id);
  if (!c) return;
  const hits = deskUndoHits(deskDecChain(d.project, c));
  const said = draft(`undo:${id}`).text.trim();
  const also = hits.length ? `Built on it since: ${hits.map((j) => `#${j.id} (${j.title || ""}, ${deskDecLanded(j) ? "landed" : "at work"})`).join(", ")}. Look at these too.` : "";
  const answer = [said, also].filter(Boolean).join("\n\n");
  try { toast((await invoke("desk_undo", answer ? { decisionId: id, answer } : { decisionId: id })) || "Asked to undo it"); deskUndoPv = null; delete drafts[`undo:${id}`]; saveDrafts(); }
  catch (e) { toast(String(e)); }
  renderMain();
}
deskClicks({
  deskDecSort: (el) => { deskDecSort = el.dataset.deskDecSort === "risk" ? "risk" : "new"; try { localStorage.setItem("cue.desk.decSort", deskDecSort); } catch { /* this window only */ } renderMain(); },
  deskUndoPv: (el) => { const id = el.dataset.deskUndoPv; deskUndoPv = deskUndoPv === id ? null : id; renderMain(); },
  deskUndoGo: (el) => deskUndoGo(el.dataset.deskUndoGo),
});
// Enter in the preview's box is Undo it.
BOX_OWNERS.push({ owns: (key) => key.startsWith("undo:"), send: (key) => deskUndoGo(key.slice(5)) });
