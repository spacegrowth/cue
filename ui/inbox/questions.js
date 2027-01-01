// Cue UI inbox — the questions that wait on you (#1561, step 6 of the question-card plan #1554): a session's or the
// Desk lead's question card, drawn and answered as the Board's (board/question.js questionHtml, decisionButtons); an
// item's IF PICKED options as the same card, its Send a Pick as on the item's page; a holder's question in its own chat,
// answered as the item page's box answers it; and a message the Desk lead sent you that asks something, answered in
// its Desk chat. Each leaves the Inbox once it's answered anywhere: the card is no longer pending, the item is picked,
// its holder's ask is settled, or you wrote to the lead after it asked. Loaded after inbox/view.js (its icons).

const INB_Q_IC = `${INB_SVG}<circle cx="12" cy="12" r="10"/><path d="M9.1 9a3 3 0 0 1 5.8 1c0 2-3 3-3 3"/><path d="M12 17h.01"/></svg>`;

/** Every Desk item the window has, with its Desk. */
const inbDeskItems = () => (state.desk?.projects || []).flatMap((d) => (d.items || []).map((i) => ({ i, d })));
/** Who asks card `it`: the Desk lead, or the session by its name. */
const inbAskWho = (it) => (it.desk ? "Desk lead" : nameOf(it.session_id, it.project));
/** Where card `it`'s session lives, for its row's second line. */
const inbAskWhere = (it) => (it.desk ? "From the Desk lead" : inbOnDesk(it.session_id) ? "a Desk session" : "a session on no Desk");

/** Item `i`'s options as a question card (questionHtml draws it), one per item: what you pick stays while it's open. */
function inbPickCard(i) {
  const words = deskOptionWords(i), named = (o) => (i.next || []).find((n) => String(n.option) === o)?.title || "";
  // Never a bare key (#2149): with nothing said of it, where it's described.
  const where = (o) => (deskCanvas(i) ? `Option ${o}, in the designs` : `Option ${o}, described on the item`);
  const options = deskPickOptions(i).map((o) => ({ label: o, description: words.get(o) || named(o) || where(o) }));
  return { id: `pick:${i.id}`, kind: "question", status: "pending", session_id: i.holder?.sid || "", project: i.project, tool_input: { questions: [{ question: deskPickLine(i) || "Pick one", header: "", multiSelect: false, options }] } };
}
/** The item a pick card (its id "pick:<item>") is for. */
const inbPickItem = (id) => inbDeskItems().find((x) => `pick:${x.i.id}` === id)?.i || null;

/** Item `i` in one plain sentence (#2149): the first of its lead's description (`about`), else of what you'll see
 *  (`see`); "" for neither. */
function inbAboutLine(i) {
  const t = String(String(i?.about || "").trim() ? i.about : i?.see || "").replace(/[`*]/g, "").replace(/\s+/g, " ").trim();
  return t.split(/(?<=[.!?])(?<!\b(?:e\.g|i\.e|vs|etc)\.)\s+(?=[A-Z0-9"'(#])/)[0] || "";
}
/** What a question is about when it's tied to Desk item `i` (of Desk `d`, found when not given) (#2149): "#id title",
 *  one plain sentence, the way to its designs when it has a canvas, and the way to it on its Desk. "" for no item. */
function inbAboutHtml(i, d = null) {
  if (!i) return "";
  d ||= inbDeskItems().find((x) => x.i === i)?.d || null;
  const line = inbAboutLine(i), url = deskCanvas(i);
  const designsHtml = url ? `<a class="inb-ab-l" href="#" data-href="${esc(url)}">Open the designs ↗</a>` : "";
  const deskHtml = d ? `<button class="inb-ab-l" data-inb-item="${esc(i.id)}" data-p="${esc(d.project)}">Open #${esc(i.id)} on its Desk</button>` : "";
  const lineHtml = line ? `<p class="inb-ab-s">${esc(line)}</p>` : "", head = ["#" + i.id, i.title || ""].join(" ").trim();
  return `<div class="inb-about" data-inb-about="${esc(i.id)}"><p class="inb-ab-t">${esc(head)}</p>${lineHtml}${designsHtml || deskHtml ? `<div class="inb-ab-ls">${designsHtml}${deskHtml}</div>` : ""}</div>`;
}
/** The item session `sid` holds (desk/item_state.js deskSessOn: none for a Desk's lead), or null. */
const inbSessItem = (sid) => (sid && typeof deskSessOn === "function" ? deskSessOn(sid) : null);
/** The item question card `it` is about: the one the Desk lead's ASK is for, else the one its session holds. */
const inbCardItem = (it) => inbDeskItems().find((x) => x.i.ask?.item_id === it.id)?.i || inbSessItem(it.session_id);
/** The first item text `t` names ("#d6") that the window has, on any Desk, with its Desk; null for none. */
function inbNamedItem(t) {
  const all = inbDeskItems();
  for (const m of String(t || "").matchAll(/(?:^|[^\w&/#-])#([a-z0-9]+)\b/gi)) {
    const id = m[1].toLowerCase(), x = all.find((y) => String(y.i.id).toLowerCase() === id || String(y.i.alias || "").toLowerCase() === id);
    if (x) return x;
  }
  return null;
}
/** The about block for a message the Desk lead sent: the first item it names. */
const inbLeadAboutHtml = (rec) => { const x = inbFromLead(rec) ? inbNamedItem(`${rec.title || ""}\n${rec.body || ""}`) : null; return x ? inbAboutHtml(x.i, x.d) : ""; };

/** The questions you dismissed (#1944): row key -> what it asked then. Hidden at once, before Cue has the Archive's
 *  record of it; the same row asking something new shows again. */
const inbPassed = new Map();
/** Item `i`'s pick in words: its line, then each option and what it is. */
const inbPickText = (i) => { const qs = questions(inbPickCard(i))[0]; return [qs.question, ...qs.options.map((o) => (o.description ? `${o.label}: ${o.description}` : o.label))].join("\n"); };
/** What question row `row` asks, in words: the Archive keeps them when it's dismissed. */
const inbQText = (row) => String(row.it ? questions(row.it).map((q) => q.question).join("\n") : row.pick ? inbPickText(row.pick) : row.said ? row.said.asks[0] : row.rec?.body || row.rec?.title || "").trim();
/** Whether question row `row` was dismissed while it asks what it asks now: here, or (kept by Cue) in the Archive. */
function inbDismissed(row) {
  const text = inbQText(row), rec = (inbList || []).find((x) => x.id === `ask:pass:${row.key}`);
  return inbPassed.get(row.key) === text || (!!rec && rec.body === text);
}
/** What the session that asked is told when you dismiss its question: not to wait on you. */
const INB_PASS_WORDS = "The owner dismissed your question in the Inbox without answering it, so don't wait for an answer: carry on without it, or say what's left.";
const INB_PASS_PICK = "The owner dismissed your options in the Inbox without picking one, so don't wait for a pick: carry on without it, or say what's left.";

/** Dismiss on question row `key` (#1944): it leaves the Inbox for the Archive, and whoever asked is told you passed: a
 *  card is declined with those words, an item's holder gets them as a note on it (which settles what it asked), and
 *  the Desk lead's asking message is archived and the lead told in its Desk chat. The next row opens if it was open. */
function inbDismiss(key) {
  const fresh = inbRows().fresh, row = fresh.find((x) => x.key === key && x.kind === "q");
  if (!row) return;
  const at = inbOrder.indexOf(key), rest = inbOrder.filter((k) => k !== key);
  if (row.rec) {
    inbDone(row.rec.id);
    const d = deskForSession(row.rec.session_id);
    if (d) invoke("desk_send", { project: d.project, text: `I'm passing on your question ("${firstLine(row.rec.title || row.rec.body)}"): don't wait for my answer.` }).catch((e) => toast(`Couldn't tell the lead: ${e}`));
    return;
  }
  inbPassed.set(key, inbQText(row));
  const item = row.pick || row.said;
  invoke("inbox_dismiss", { key, sid: row.it?.session_id || item?.holder?.sid || "", title: row.title, body: inbQText(row) }).catch((e) => toast(`Couldn't keep it in the Archive: ${e}`));
  if (row.it) deny(row.it, INB_PASS_WORDS);
  else invoke("desk_item_act", { id: item.id, act: "notice", text: row.pick ? INB_PASS_PICK : INB_PASS_WORDS }).catch((e) => toast(`Couldn't tell its session: ${e}`));
  inbOrder = rest;
  if (inbSel === key) inbPick(rest[Math.min(Math.max(at, 0), rest.length - 1)] || null);
  renderMain();
}

/** The questions that wait on you now, as rows: every pending question card (a session's, the Desk lead's ASK); then
 *  each Desk item whose holder's card isn't one of those: its IF PICKED options, else what its holder asked you in
 *  its own chat. One you dismissed isn't among them. */
const inbQRows = () => inbQAll().filter((row) => !inbDismissed(row));
function inbQAll() {
  const cards = (state.items || []).filter((it) => it.kind === "question" && it.status === "pending" && !answering.has(it.id));
  const shown = new Set(cards.map((it) => it.id));
  const rows = cards.map((it) => {
    const key = `ask:${it.id}`, qs = questions(it);
    return { key, kind: "q", at: it.created_ms, title: `${inbAskWho(it)}: ${firstLine(qs[0]?.question || "a question")}`, sub: [qs.length > 1 ? `${qs.length} questions` : "", inbAskWhere(it)].filter(Boolean).join(" · "), unread: !inbSeen.has(key), it };
  });
  for (const { i, d } of inbDeskItems()) {
    // `pick_held`: Cue asked its holder to say what its bare options are (#2149); its row waits for that.
    if ((i.ask?.item_id && shown.has(i.ask.item_id)) || i.state === "done" || i.state === "dropped" || i.pick_held) continue;
    const who = deskHolderOf(i), sub = `#${i.id} ${i.title || ""}`.trim();
    if (deskPickOptions(i).length) {
      const key = `pick:${i.id}`;
      rows.push({ key, kind: "q", at: deskMs(i.updated) || 0, title: `${who || `#${i.id}`}: ${deskPickLine(i) || "Pick one of its options"}`, sub, unread: !inbSeen.has(key), pick: i, d });
    } else if (Array.isArray(i.asks) && i.asks[0]) {
      const key = `said:${i.id}`;
      rows.push({ key, kind: "q", at: i.asks[1] || 0, title: `${who || `#${i.id}`}: ${firstLine(i.asks[0])}`, sub, unread: !inbSeen.has(key), said: i, d });
    }
  }
  return rows;
}

/** A message from the Desk lead that asks you something: a line or sentence of it ends in "?". */
const inbLeadAsks = (rec) => inbFromLead(rec) && /\?(?=\s|$)/.test(`${rec.title || ""}\n${rec.body || ""}`);
/** Whether you wrote to the lead that sent `rec` after it came: your words, not Cue's notes to it, in its chat. Told by
 *  the message's tags (chatFrom, chat/who.js), never by its words: most of Cue's notes match no words of cueSaid's, and
 *  each one that came in put the lead's open questions away unanswered (#2007). */
function inbLeadAnswered(rec) {
  const thread = sessionOf(rec.session_id)?.thread || [];
  return thread.some((e) => chatFrom(e) === "you" && e.role === "you" && !e.decision && (e.at_ms || 0) > (rec.at_ms || 0) && !cueSaid(e.text));
}
/** The lead's asking messages you've answered anywhere (here, its Desk chat, the phone): archived. */
function inbSettleLeadAsks() {
  for (const rec of inbList || []) {
    if (rec.done_ms || rec.kind !== "msg" || !inbLeadAsks(rec) || !inbLeadAnswered(rec)) continue;
    rec.done_ms = now();
    rec.read_ms ||= rec.done_ms;
    invoke("inbox_mark", { id: rec.id, read: true, done: true }).catch(() => {});
  }
}

/** Dismiss on question row `row` (#1944), in its reader's head and its ⋯ menu. */
const inbDismissHtml = (row, cls = "btn") => `<button class="${esc(cls)}" data-inb-dismiss="${esc(row.key)}">Dismiss</button>`;
/** The reader's head for a question row: who asks, where, when, the way to its chat, and Dismiss. */
function inbQHead(row, sid, itemId, meta) {
  const d = sid && inbOnDesk(sid) ? deskForSession(sid) : row.d || null;
  const openHtml = itemId && d ? `<button class="btn" data-inb-item="${esc(itemId)}" data-p="${esc(d.project)}">Open on the Desk</button>`
    : sid ? `<button class="btn" data-inb-chat="${esc(sid)}">${d ? "Open on the Desk" : "Open its chat"}</button>` : "";
  return inbHeadHtml(row, `${openHtml}${inbDismissHtml(row)}`, meta);
}
/** A box for your own words, as a Desk box sends them (desk/act.js deskSendBox): to `to` (an item's holder, or the lead). */
function inbQBoxHtml(to, placeholder) {
  const lineHtml = chatSendBox({ key: deskBoxKey(to), send: "desk", placeholder, rows: 1 });
  return `<div class="foot inb-line inb-qbox">${lineHtml}</div>`;
}

/** A question card, as the Board has it: its choices, Decline, Type answer…, Send. */
function inbQCardHtml(row, fresh) {
  const { it } = row, qs = questions(it), said = it.desk ? "" : inbLastWords(it.session_id, it.created_ms);
  const d = inbOnDesk(it.session_id) ? deskForSession(it.session_id) : null;
  const headHtml = inbQHead(row, it.session_id, "", [it.desk ? "Desk lead" : d ? "Desk session" : "Session on no Desk", d ? deskName(d) : "", `asked ${ago(it.created_ms)} ago`, qs.length > 1 ? `${qs.length} questions` : ""]);
  const btnsHtml = decisionButtons(it, "Decline"), aboutHtml = inbAboutHtml(inbCardItem(it));
  return `${headHtml}<div class="inb-body">${aboutHtml}${said ? `<div class="inb-msg"><p class="inb-h">WHAT IT SAID BEFORE ASKING</p>${inbTextHtml(said)}</div>` : ""}
    <div class="inb-ask inb-qa" data-inb-q="${esc(it.id)}">${questionHtml(it)}${btnsHtml}</div></div>
    <div class="inb-rf">${inbFootHtml(row, fresh, "Answering opens the next one")}</div>`;
}
/** An item's IF PICKED options as a question card: Pick sends the one you chose, as Pick on its page does; your own
 *  words go to its holder, as its page's box sends them. */
function inbQPickHtml(row, fresh) {
  const { pick: i, d } = row, card = inbPickCard(i), choice = qPicked(card, questions(card)[0])[0] || "";
  const headHtml = inbQHead(row, "", i.id, [`#${i.id}`, deskName(d), deskHolderOf(i), "Pick one"]);
  const btnsHtml = `<div class="row-btns"><span class="grow"></span><button class="btn primary" data-inb-pick="${esc(i.id)}" data-on="${esc(choice)}"${choice ? "" : " disabled"}>${choice ? `Pick ${esc(choice)}` : "Pick an option"}</button></div>`;
  return `${headHtml}<div class="inb-body">${inbAboutHtml(i, d)}
    <div class="inb-ask inb-qa" data-inb-q="${esc(card.id)}">${questionHtml(card)}${btnsHtml}${inbQBoxHtml({ project: d.project, item: i.id }, "Or answer in your own words…")}</div></div>
    <div class="inb-rf">${inbFootHtml(row, fresh, "Picking opens the next one")}</div>`;
}
/** A question its holder asked you in its own chat: its words as a card's question, a box to answer it. */
function inbQSaidHtml(row, fresh) {
  const { said: i, d } = row;
  const headHtml = inbQHead(row, "", i.id, [`#${i.id}`, deskName(d), deskHolderOf(i), i.asks[1] ? `asked ${ago(i.asks[1])} ago` : ""]);
  const askedHtml = deskMd(i.asks[0]);
  return `${headHtml}<div class="inb-body">${inbAboutHtml(i, d)}<div class="inb-ask inb-qa" data-inb-q="said:${esc(i.id)}"><div class="qc"><div class="qc-sec" role="group"><div class="qtext dk-md">${askedHtml}</div></div></div>
    ${inbQBoxHtml({ project: d.project, item: i.id }, "Your answer…")}</div></div>
    <div class="inb-rf">${inbFootHtml(row, fresh, "Answering opens the next one")}</div>`;
}
/** A message from the Desk lead that asks you something: its words as a card's question, a box that answers the lead
 *  in its Desk chat. Dismiss puts it away unanswered and tells the lead; it never archives itself while it waits. */
function inbQLeadHtml(row, fresh) {
  const { rec } = row, d = deskForSession(rec.session_id);
  const openHtml = d ? `<button class="btn" data-inb-chat="${esc(rec.session_id)}">Open Desk chat</button>` : "";
  const headHtml = inbHeadHtml(row, `${openHtml}${rec.done_ms ? inbDoneHtml(rec) : inbDismissHtml(row, "btn primary")}`, ["Desk lead", inbWhen(rec.at_ms), d ? deskName(d) : ""]);
  const answerHtml = d ? inbQBoxHtml({ project: d.project }, "Your answer…") : "";
  return `${headHtml}<div class="inb-body"><div class="inb-meta inb-asked">The Desk lead asks you</div>${inbLeadAboutHtml(rec)}
    <div class="inb-ask inb-qa" data-inb-q="rec:${esc(rec.id)}"><div class="qc"><div class="qc-sec" role="group"><div class="qtext">${inbTextHtml(rec.body || rec.title)}</div></div></div>${answerHtml}</div>${inbFilesHtml(rec)}</div>
    <div class="inb-rf">${inbFootHtml(row, fresh, "Answering archives it and opens the next one")}</div>`;
}
/** A question row, opened. */
const inbQHtml = (row, fresh) => (row.it ? inbQCardHtml(row, fresh) : row.pick ? inbQPickHtml(row, fresh) : row.said ? inbQSaidHtml(row, fresh) : inbQLeadHtml(row, fresh));
