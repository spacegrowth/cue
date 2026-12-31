// Cue UI box — the message box's markup: the words, the mic, the paperclip (a picture or a file), Send. One builder for every box that sends
// (a session's chat box, the Desk's boxes, the mini panel's, btw's, a forward's note); each says how it
// looks through its options (docs/refactor-plan.md, Phase 3).

/** The band that is the Desk lead's own box's top edge (#1789, #1898): the Dispatcher's icon, "To the Desk lead", its
 *  name; at its right end, in the main window, the hands-free headset for the box `key` (#1890, chat/handsfree.js). */
const leadLineHtml = (name, iconHtml = typeof deskKindIcon === "function" ? deskKindIcon("desk") : "", key = "") => `<div class="field-lead">${iconHtml}To the Desk lead${name ? `<span>· ${esc(name)}</span>` : ""}${key && typeof handsFreeBtnHtml === "function" ? handsFreeBtnHtml(key) : ""}</div>`;
/** Who a box goes to, as the grey band that is its top edge (#2066, shaped as the lead's band above): who gets it, cut
 *  with … when long, then the item ("#131", "Lead"), which always shows. `pre`: [who, item, kind] or one string; "" for none.
 *  `kind`: the item's (bug, feature, task): its icon at the band's left end, as the lead's band has the Desk's; none, no
 *  icon. `cls`: its classes ("field-to dk-pre" in Away's small box, desk/view.js deskPreHtml). `key`: the box's, for
 *  hands-free's headset and Read only's speaker at the band's right end, as on the lead's (#2091, chat/handsfree.js). */
const preLineHtml = (pre, cls = "field-to", key = "") => {
  if (!pre) return "";
  const [who, what, kind] = [].concat(pre);
  const iconHtml = kind && typeof deskKindIcon === "function" ? deskKindIcon(kind) : "";
  const hfHtml = key && typeof handsFreeBtnHtml === "function" ? handsFreeBtnHtml(key) : "";
  return `<div class="${esc(cls)}${hfHtml ? " has-hf" : ""}" data-desk-pre="">${iconHtml}<span class="field-to1">${esc(who)}</span>${what ? `<span class="field-to2">${esc(what)}</span>` : ""}${hfHtml ? `<span class="hf-pair">${hfHtml}</span>` : ""}</div>`;
};
/** Draft keys of banded boxes whose text has grown past one line (chat/patch.js grow): their buttons sit in a row of
 *  their own under the text, so the text runs the box's full width. Kept by key so a redraw keeps the layout. */
const boxWide = new Set();
/** A message box's HTML. `o`:
 *  - key: its draft key (data-text, data-mic, data-attach, data-drop). text: its words (the draft's when left out).
 *  - look: "desk" (.dk-box, the default) or "composer" (a session's chat box: .composer > .field).
 *  - placeholder, label (aria-label when no suggestion), rows (1 for "desk", 2 for "composer").
 *  - sug: Claude's suggested reply laid over the empty box ("" for none); sugSid: the session it's from (the Desk's
 *    data-sug-sid, and a "composer" box's whose key isn't its session's "s:…"; left out for none). wrap: the textarea in a .ta-wrap with the suggestion's line (always for "composer").
 *  - lead: "composer" only, the Desk lead's own box (#1789): its name, for a "To the Desk lead · name" line just
 *    above the box's top edge and an accent border ("" for the line without a name; null or left out for none).
 *  - top: what goes above the pictures (quick phrases, the "To …" line). chips: the box's pictures (true by default).
 *  - drop: pictures can be dropped on it (data-drop). mic, attach: its buttons (both by default; "composer" without
 *    `drop` has no attach button).
 *  - send: { attrs, label, disabled } for its Send. extra: buttons before Send (a "desk" box's, and "composer"'s
 *    always-shown `extra` with its `alt` already added when something's typed).
 *  - head: { label, cancel } puts a "desk" box under a title and a Cancel (.dk-sb, Send back, Go back); cancel is the
 *    Cancel button's attributes. sbClass: more classes for that .dk-sb.
 *  - "composer" only: bang (a "!" line typed), cmd (the "/" menu's slot), clock (the "Send at" button), below (under
 *    the row: the "Send at" bar and the "/" hint).
 *  Other looks, each the box of one place:
 *  - "btw": the by-the-way panel's question (.btw-ask; rows 1), "forward": the note on a forwarded message (.fwd-note;
 *    rows 2): just the words, Enter sends (app/keys.js).
 *  No hover text: say what a button does in its aria-label. */
function boxHtml(o) {
  const key = o.key, k = esc(key);
  const text = o.text ?? draft(key).text;
  const on = dictating?.key === key && !dictating.hf;   // hands-free's listening shows on its headset, not the mic
  const chips = o.chips === false ? "" : draftChips(key);
  const sug = o.sug || "";
  const send = o.send || {};
  if (o.look === "composer") {
    const ta = `<textarea rows="${o.rows || 2}" spellcheck="false" autocorrect="off" autocapitalize="off" autocomplete="off" data-text="${k}"${sug ? ` class="sug"${o.sugSid ? ` data-sug-sid="${esc(o.sugSid)}"` : ""} aria-label="${esc(`Suggested: ${sug}. Tab types it in.`)}"` : ""} placeholder="${esc(sug ? " " : o.placeholder || "")}">${esc(text)}</textarea>`;
    const mic = o.mic === false ? "" : `<button class="icon-btn mic ${on ? "on" : ""}" data-mic="${k}" aria-label="Dictate">${MIC_ICON}</button>`;
    const attach = o.drop && o.attach !== false ? `<button class="icon-btn" data-attach="${k}" aria-label="${ATTACH_LABEL}">${ATTACH_ICON}</button>` : "";
    const leadHtml = o.lead == null ? "" : leadLineHtml(o.lead, undefined, key);
    // A box with no band of its own (the Board's chat, a loop's) gets the grey one while hands-free can sit on it, so
    // the headset and the speaker are in the same place in every chat (#2091, chat/handsfree_chats.js hfOwnPre).
    const pre = o.pre || (!leadHtml && typeof hfOwnPre === "function" ? hfOwnPre(key) : "");
    const preHtml = leadHtml ? "" : preLineHtml(pre, "field-to", key);
    return `<div class="composer${o.held ? " held" : ""}${leadHtml ? " to-lead" : preHtml ? " to-pre" : ""}"${o.held ? " inert" : ""}>${leadHtml}${preHtml}<div class="field ${o.drop ? "drop" : ""} ${o.bang ? "bang" : ""}${leadHtml ? " to-lead" : preHtml ? " to-pre" : ""}" data-drop="${o.drop ? k : ""}"${leadHtml ? ' role="group" aria-label="Message the Desk lead"' : ""}>${o.cmd || ""}${o.top || ""}${o.drop ? chips : ""}<div class="field-row${preHtml && text && boxWide.has(key) ? " wide" : ""}">
    <div class="ta-wrap">${ta}${sugLineHtml(sug)}${typeof hfvLiveHtml === "function" ? hfvLiveHtml(key) : ""}</div>
    ${mic}
    ${attach}
    ${o.clock || ""}
    ${o.extra || ""}<button class="btn primary send" ${send.attrs || ""} ${send.disabled ? "disabled" : ""}>${send.label ?? "Send"}</button></div>${typeof hfvUnheardHtml === "function" ? hfvUnheardHtml(key) : ""}${o.below || ""}</div></div>`;
  }
  const placeholder = esc(sug ? " " : o.placeholder || "");
  if (o.look === "btw") return `<div class="btw-ask"><textarea data-text="${k}" rows="${o.rows || 1}" placeholder="${placeholder}" spellcheck="false">${esc(text)}</textarea></div>`;
  if (o.look === "forward") return `<textarea rows="${o.rows || 2}" class="fwd-note" spellcheck="false" data-text="${k}" placeholder="${placeholder}">${esc(text)}</textarea>`;
  const label = sug ? ` aria-label="${esc(`Suggested: ${sug}. Tab types it in.`)}"` : o.label ? ` aria-label="${esc(o.label)}"` : "";
  const fixed = 'spellcheck="false" autocorrect="off" autocapitalize="off" autocomplete="off"';
  const mic = o.mic === false ? "" : `<button class="icon-btn mic ${on ? "on" : ""}" data-mic="${k}" aria-label="${on ? "Stop dictating" : "Dictate"}">${MIC_ICON}</button>`;
  const attach = o.attach === false ? "" : `<button class="icon-btn" data-attach="${k}" aria-label="${ATTACH_LABEL}">${ATTACH_ICON}</button>`;
  const go = `<button class="btn primary small" ${send.attrs || ""}${send.disabled ? " disabled" : ""}>${send.label ?? "Send"}</button>`;
   const ta = `<textarea rows="${o.rows || 1}" data-text="${k}"${sug ? ` class="sug"${o.sugSid != null ? ` data-sug-sid="${esc(o.sugSid)}"` : ""}` : ""}${label} placeholder="${placeholder}" ${fixed}>${esc(text)}</textarea>`;
  const field = o.wrap ? `<div class="ta-wrap">${ta}${sugLineHtml(sug)}</div>` : ta;
  const inner = `<div class="dk-box${o.head ? " dk-sb-box" : ""}"${o.drop === false ? "" : ` data-drop="${k}"`}>${o.top || ""}${chips}<div class="dk-box-row">${field}${mic}${attach}${o.extra || ""}${go}</div></div>`;
  if (!o.head) return inner;
  return `<div class="dk-sb${o.sbClass ? ` ${o.sbClass}` : ""}"><div class="dk-sb-h"><span class="dk-sb-l">${esc(o.head.label)}</span><button class="dk-sb-x" ${o.head.cancel || ""}>Cancel</button></div>${inner}</div>`;
}
