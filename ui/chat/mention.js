// Cue UI chat — "@" and "#" in every chat's box (#1870): "@" lists the sessions you can name (a lead's crew, each with
// its state in a word, then its Desk's other sessions), "#" that Desk's items by number and title. Only at the start of
// a word (never inside an email or a word), narrowing as you type; ↑ / ↓ move, Enter, Tab or a click put "@name " or
// "#id " in the box (nothing is sent); Esc, a space or Backspace past the "@" or "#" close it and leave the text as typed.
// The rows are drawn in the box's "/" menu slot (chat/compose.js cmdMenu), and its keys are the "/" menu's (app/keys.js keyInBox).

/** The chat boxes drawn (chat/compose.js chatSendBox): only these list names, so a search field never does. */
const mentionBoxes = new Set();
/** The box's text field: the one you're typing in when it's this box's, else the first drawn. */
const atField = (key) => document.activeElement?.dataset?.text === key ? document.activeElement : document.querySelector(`textarea[data-text="${CSS.escape(key)}"]`);
/** "@na" or "#18" just before the caret (at the start or after a space): its mark, where it starts, where the word
 *  ends, and what's typed of it; else null. */
function atTyped(key) {
  const text = draft(key).text, el = atField(key);
  const at = el && el.value === text ? el.selectionEnd : text.length;
  const m = /(?:^|\s)([@#])([\w.-]*)$/.exec(text.slice(0, at));
  return m ? { mark: m[1], from: at - m[2].length - 1, to: at, q: m[2].toLowerCase() } : null;
}
/** The Desk box `key` belongs to: a Desk box's own ("desk:[project, item]"), the Desk of the session it writes to (the
 *  one it leads, else the one it works on), else the Desk on screen. null when none. */
function mentionDesk(key) {
  if (typeof deskOf !== "function") return null;
  const all = state.desk?.projects || [];
  const mine = /^desk:(\[.*\])$/.exec(key);
  let p = "";
  try { p = mine ? JSON.parse(mine[1])[0] || "" : ""; } catch {}
  const sid = sidOfKey(key), s = sid && sessionOf(sid);
  const own = s && (all.find((d) => deskLead(d)?.sid === sid) || all.find((d) => deskOwns(d, s)));
  p ||= own?.project || (view === "desk" ? deskSelection() : "");
  return p && all.some((d) => d.project === p) ? deskOf(p) : null;
}
/** Names that start with what's typed first, then names that hold it. */
const mentionNarrow = (rows, q, keys) => {
  const hit = (r, f) => keys(r).some((k) => f(String(k || "").toLowerCase()));
  const starts = rows.filter((r) => hit(r, (k) => k.startsWith(q)));
  return [...starts, ...rows.filter((r) => !starts.includes(r) && hit(r, (k) => k.includes(q)))];
};
/** "@": the lead's crew (each one's word and look as team.js crewMark gives them everywhere else; the ones still in the
 *  crew before the committed and set-aside ones), then its Desk's other sessions. Never the session the box writes to. */
function atSessions(key) {
  const sid = sidOfKey(key), team = (sid && sessionOf(sid)?.team) || [];
  const gone = (t) => t.state === "committed" || t.state === "aside";
  const rows = [...team.filter((t) => !gone(t)), ...team.filter(gone)].map((t) => ({ name: t.name, ...crewMark(sid, t) }));
  const d = mentionDesk(key);
  if (d && typeof deskSessionsOf === "function") rows.push(...deskSessionsOf(d.project, d).filter((r) => r.sid !== sid).map((r) => ({ name: deskHolderName(r.sid), word: r.lead ? "lead" : "session", look: "" })));
  const seen = new Set();
  return rows.filter((r) => r.name && !seen.has(r.name) && seen.add(r.name));
}
/** "#": the Desk's items, the open ones first, newest first in each. */
function hashItems(key) {
  const d = mentionDesk(key);
  if (!d) return [];
  const num = (i) => parseInt(String(i.id).replace(/\D/g, ""), 10) || 0;
  const open = (i) => i.state !== "done";
  const its = [...d.items].sort((a, b) => (open(b) - open(a)) || num(b) - num(a));
  return its.map((i) => ({ name: String(i.id), title: i.title || "", word: open(i) ? i.kind || "item" : "done", look: "" }));
}
/** The rows for the "@" or "#" being typed in box `key`, as the menu draws them ({ name: "@hub" or "#1870", title,
 *  word, look, mate: true }); none once a name is typed out in full, and none outside a chat's box. */
function atMatches(key) {
  const a = mentionBoxes.has(key) ? atTyped(key) : null;
  if (!a) return [];
  const rows = a.mark === "@" ? atSessions(key) : hashItems(key);
  const hits = mentionNarrow(rows, a.q, (r) => (a.mark === "@" ? [r.name] : [r.name, ...r.title.split(/\s+/)])).slice(0, 50);
  if (hits.length === 1 && hits[0].name.toLowerCase() === a.q) return [];
  return hits.map((r) => ({ ...r, name: `${a.mark}${r.name}`, mate: true }));
}
/** The menu's rows for them: the name, an item's title, and the word at the right. */
const atMenu = (key, m) => `<div class="cmd-menu at-menu" role="listbox">${m.map((c, n) => `<button class="cmd-row ${n === cmdSel ? "on" : ""}" data-cmd-pick="${esc(key)}" data-cmd-name="${esc(c.name)}" role="option"><b>${esc(c.name)}</b><span>${esc(c.title || "")}</span><i class="${esc(c.look || "")}">${esc(c.word || "")}</i></button>`).join("")}</div>`;
/** One picked (Enter, Tab or a click): "@name " or "#id " in place of the word being typed, the caret after it. */
function atPick(key, name) {
  const a = atTyped(key), d = draft(key);
  if (!a) return;
  const rest = d.text.slice(a.to).replace(/^\S*/, "").replace(/^ /, "");
  d.text = `${d.text.slice(0, a.from)}${name} ${rest}`;
  cmdSel = 0;
  saveDrafts();
  const el = atField(key);
  if (el) { el.value = d.text; el.focus(); el.selectionStart = el.selectionEnd = a.from + name.length + 1; grow(el); }
  refreshCmd(key);
}
