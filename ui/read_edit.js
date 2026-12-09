// Cue UI — Read's page as a doc you type into (#1553): a markdown file open in Read (read.js) is drawn here, block
// by block, each block (a heading, a paragraph, a list, a quote, a table, a code block) marked with the lines of the
// file it came from. As you type, the page is turned back into markdown a moment later and written to the file
// (ipc/docs.rs write_doc): a block you didn't touch keeps its lines exactly as they were, a paragraph or list item
// you did keeps the lines you didn't change in it (its wrapping, its list marks). Code blocks and tables edit as their
// plain text, in the page. The page is never drawn afresh under you while it's the same file (chat/patch.js keeps it
// in place through the window's redraws); a file changed on disk by something else meanwhile isn't written over:
// a line over the page says so, and you choose.
let rdeGen = 0;           // bumped each time the open doc is read from disk: the page is drawn afresh from it
let rdeTimer = 0;         // the save waiting for you to pause
let rdeEdits = 0;         // edits made; rdeSavedAt: the count the last save had
let rdeSavedAt = 0;
let rdeSaving = null;     // the save on its way
let rdeConflict = null;   // { path }: the file changed on disk while you had edits; nothing is saved till you choose
const RDE_WAIT = 700;     // ms after your last key before it's saved
const RDE_FENCE = /^\s*```/;

/** The open doc read from disk again (opened, read again on Cue coming forward, a reload): drawn afresh, nothing waiting. */
function rdeFresh() {
  rdeGen++;
  clearTimeout(rdeTimer);
  rdeEdits = rdeSavedAt = 0;
  rdeConflict = null;
}
/** Edits not written yet (typed since the last save, or a save on its way). */
const rdePending = () => rdeEdits !== rdeSavedAt || !!rdeSaving;

// ---------- the file as blocks ----------
/** `text`'s lines and its blocks: { kind, from, to } (to: past its last line), as md() (core/md.js) reads them in
 *  Read: a fenced code block; else within each paragraph, runs of one kind (a heading line, text, a list with the
 *  wrapped lines under its items, a quote, a table). Blank lines are between blocks, never in one (but code's). */
function rdeBlocks(text) {
  const lines = String(text ?? "").replace(/\r/g, "").split("\n"), blocks = [];
  for (let i = 0; i < lines.length;) {
    if (!lines[i].trim()) { i++; continue; }
    if (RDE_FENCE.test(lines[i])) {
      let j = i + 1;
      while (j < lines.length && !RDE_FENCE.test(lines[j])) j++;
      blocks.push({ kind: "code", from: i, to: Math.min(j + 1, lines.length) });
      i = j + 1;
      continue;
    }
    for (; i < lines.length && lines[i].trim() && !RDE_FENCE.test(lines[i]); i++) {
      const l = lines[i], last = blocks.at(-1), joins = last && last.to === i && last.kind !== "code";
      const kind = MD_QUOTE.test(l) ? "quote" : MD_TABLE.test(l) ? "table" : MD_LIST.test(l) ? "list" : /^#{1,4}\s/.test(l) || /^\*\*[^*]+\*\*:?$/.test(l.trim()) ? "head" : "text";
      if (joins && (last.kind === kind && kind !== "head" || last.kind === "list" && kind === "text")) last.to = i + 1;
      else blocks.push({ kind, from: i, to: i + 1 });
    }
  }
  return { lines, blocks };
}
/** A block's lines as items with what leads each line (a list mark and its indent, "> ", a wrapped line's indent)
 *  apart from its words: a list's items, a quote's lines, or a paragraph as one item. */
function rdeItems(b, lines) {
  const ls = lines.slice(b.from, b.to), items = [];
  if (b.kind === "text") return [{ leads: ls.map(() => ""), pieces: ls }];
  for (const l of ls) {
    const m = (b.kind === "quote" ? MD_QUOTE : MD_LIST).exec(l);
    if (m || !items.length) items.push({ leads: [m ? m[0] : ""], pieces: [m ? l.slice(m[0].length) : l] });
    else { items.at(-1).leads.push(l.match(/^\s*/)[0]); items.at(-1).pieces.push(l.trim()); }
  }
  return items;
}

// ---------- drawn ----------
/** The words of a line as md() draws them in Read: code, bold, links and paths. */
function rdeInlineHtml(s, base) {
  return linkify(esc(s).replace(/`([^`]+)`/g, "<code>$1</code>").replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>"), base);
}
/** One block as html, marked with its number (data-u). Tables and code blocks aren't typed into as drawn: a table is
 *  its text once clicked; code is its own plain-text field. */
function rdeBlockHtml(b, k, lines, base) {
  const inlineHtml = (s) => rdeInlineHtml(s, base), ls = lines.slice(b.from, b.to), uHtml = `data-u="${Number(k)}"`;
  if (b.kind === "head") return `<h4 ${uHtml} class="dh${ls[0].match(/^#+/)?.[0].length || 0}">${inlineHtml(ls[0].replace(/^#+\s/, "").replace(/\*\*/g, ""))}</h4>`;
  if (b.kind === "text") return `<p ${uHtml}>${ls.map(inlineHtml).join(" ")}</p>`;
  if (b.kind === "list") return listHtml(rdeItems(b, lines).map((it) => it.leads[0] + it.pieces.join(" ")), MD_LIST, inlineHtml).replace(/^<(ul|ol)/, `<$1 ${uHtml}`);
  if (b.kind === "quote") return `<blockquote ${uHtml}>${rdeItems(b, lines).map((it) => `<div>${inlineHtml(it.pieces.join(" ")) || "<br>"}</div>`).join("")}</blockquote>`;
  if (b.kind === "table") return table(ls, inlineHtml).replace(/^<div class="md-table">/, `<div ${uHtml} class="md-table rde-tbl" contenteditable="false">`);
  const closed = ls.length > 1 && RDE_FENCE.test(ls.at(-1));
  return `<div ${uHtml} class="code-wrap rde-code" contenteditable="false"><pre contenteditable="plaintext-only" spellcheck="false">${esc(ls.slice(1, closed ? -1 : undefined).join("\n"))}</pre>${COPY_BTN}</div>`;
}
/** The open markdown doc as a page you type into: kept as it is through the window's redraws while it's the same
 *  file read the same time (data-rde-keep, chat/patch.js KEPT_IN_PLACE). */
function rdeHtml(d) {
  const { lines, blocks } = rdeBlocks(d.text), base = sessBase(d.sid && sessionOf(d.sid) ? d.sid : null);
  queueMicrotask(() => rdeSettle(d.text));
  return `<div class="msg rde" contenteditable="true" spellcheck="true" data-rde-keep="${esc(d.path + "#" + rdeGen)}" data-rde-path="${esc(d.path)}">${blocks.map((b, k) => rdeBlockHtml(b, k, lines, base)).join("")}</div>`;
}
/** After a draw: a page drawn afresh is given the text it was drawn from, and each block's words as drawn, so a save
 *  can tell what you changed. A page kept in place keeps what it had. */
function rdeSettle(text) {
  const el = document.querySelector(".rde");
  if (!el || el._rde) return;
  const { lines, blocks } = rdeBlocks(text);
  el._rde = { lines, blocks, seen: blocks.map((b, k) => rdeSeen(b, el.querySelector(`:scope > [data-u="${Number(k)}"]`))) };
}

// ---------- the page back as markdown ----------
/** An element's words as markdown: bold, code and links as they're written; a line break as a new line. */
function rdeInline(node) {
  let s = "";
  for (const c of node.childNodes) {
    if (c.nodeType === 3) { s += c.nodeValue.replace(/ /g, " "); continue; }
    if (c.nodeType !== 1 || c.matches(".copy-btn, button")) continue;
    const t = c.localName;
    // A line break; the last one in its element only holds an empty line open, as typing leaves them.
    if (t === "br") s += c.nextSibling ? "\n" : "";
    else if (t === "ul" || t === "ol") continue;
    else if (t === "strong" || t === "b") { const w = rdeInline(c); s += w.trim() ? `**${w}**` : w; }
    else if (t === "code") s += c.textContent ? `\`${c.textContent}\`` : "";
    else if (t === "a" && c.dataset.href) { const w = rdeInline(c); s += w === c.dataset.href ? w : `[${w}](${c.dataset.href})`; }
    else if (t === "div" || t === "p") s += `${s && !s.endsWith("\n") ? "\n" : ""}${rdeInline(c)}`;
    else s += rdeInline(c);
  }
  return s;
}
const rdeOneLine = (s) => s.replace(/\n+/g, " ");
/** A list's items in order, inner lists' after the item they're in: { d: how deep, t: its words }. */
function rdeListItems(list, d = 0) {
  return [...list.children].flatMap((li) => [{ d, t: rdeOneLine(rdeInline(li)) }, ...[...li.children].filter((c) => /^(ul|ol)$/.test(c.localName)).flatMap((sub) => rdeListItems(sub, d + 1))]);
}
/** A block's words as the page has them now (as drawn, when the page was drawn): what a save compares. */
function rdeSeen(b, el) {
  if (!el) return null;
  if (b.kind === "list") return el.matches("ul, ol") ? rdeListItems(el) : null;
  if (b.kind === "quote") return el.matches("blockquote") ? rdeInline(el).replace(/^\n/, "").split("\n").map((t) => ({ d: 0, t })) : null;
  if (b.kind === "code") { const pre = el.querySelector("pre"); return pre ? rdePlain(pre) : null; }
  if (b.kind === "table") return null;
  return b.kind === "head" ? rdeOneLine(rdeInline(el)).trim() : rdeInline(el);
}
/** A run of words changed where you typed only: `pieces` (each line's words, `leads` before each) were drawn as
 *  `seen`, the page has `now`. Only the lines the change falls in are rewritten; null when that can't be told. */
function rdeSpan(leads, pieces, seen, now) {
  if (pieces.join(" ") !== seen || now.includes("\n")) return null;
  let p = 0, q = 0;
  while (p < seen.length && p < now.length && seen[p] === now[p]) p++;
  while (q < seen.length - p && q < now.length - p && seen[seen.length - 1 - q] === now[now.length - 1 - q]) q++;
  const starts = [];
  pieces.reduce((at, x, i) => ((starts[i] = at), at + x.length + 1), 0);
  const e = seen.length - q;
  let a = 0;
  while (a + 1 < pieces.length && starts[a + 1] <= p) a++;
  let z = a;
  while (z + 1 < pieces.length && starts[z] + pieces[z].length < e) z++;
  const mid = pieces[a].slice(0, p - starts[a]) + now.slice(p, now.length - q) + pieces[z].slice(Math.max(0, e - starts[z]));
  return pieces.map((x, i) => (i < a || i > z ? leads[i] + x : i === a ? (leads[a] + mid).trimEnd() : null)).filter((x) => x !== null);
}
/** The lead for a new item after one led by `lead`: the same mark, the next number. */
const rdeNextLead = (lead) => lead.replace(/\d+/, (n) => String(+n + 1));
/** A list's or a quote's lines from its items as the page has them (`now`) against as drawn (`seen`): the items before
 *  and after the change keep their lines; a changed one keeps its mark and its untouched lines; a new one takes the
 *  mark of the item above it at its depth. */
function rdeItemLines(items, seen, now, quote) {
  const same = (x, y) => x.d === y.d && x.t === y.t;
  let a = 0, z = 0;
  while (a < seen.length && a < now.length && same(seen[a], now[a])) a++;
  while (z < seen.length - a && z < now.length - a && same(seen[seen.length - 1 - z], now[now.length - 1 - z])) z++;
  const out = [], leadAt = [];
  const put = (it, d) => { leadAt[d] = it.leads[0]; out.push(...it.leads.map((l, i) => l + it.pieces[i])); };
  for (let i = 0; i < a; i++) put(items[i], seen[i].d);
  for (let k = a; k < now.length - z; k++) {
    const c = now[k], o = k < seen.length - z ? items[k] : null;
    if (o && seen[k].d === c.d) { const ls = rdeSpan(o.leads, o.pieces, seen[k].t, c.t) || [o.leads[0] + c.t]; leadAt[c.d] = o.leads[0]; out.push(...ls); continue; }
    const lead = quote ? "> " : leadAt[c.d] ? rdeNextLead(leadAt[c.d]) : `${"  ".repeat(c.d)}- `;
    leadAt[c.d] = lead;
    out.push((lead + c.t).trimEnd());
  }
  for (let i = seen.length - z; i < seen.length; i++) put(items[i], seen[i].d);
  return out;
}
/** A block's lines as the page has it now (`el` the element it was drawn as). */
function rdeBlockLines(b, seen, lines, el) {
  const ls = lines.slice(b.from, b.to), now = rdeSeen(b, el);
  if (b.kind === "table") { const raw = el.querySelector("pre.rde-raw"); return raw ? rdePlain(raw).split("\n") : el._raw != null ? el._raw.split("\n") : ls; }
  if (now === null || seen === null) return rdeAnyLines(el);
  if (JSON.stringify(now) === JSON.stringify(seen)) return ls;
  if (b.kind === "head") { const m = /^(#+\s+)/.exec(ls[0]); return now ? [m ? m[1] + now : `**${now.replace(/:$/, "")}**${now.endsWith(":") ? ":" : ""}`] : []; }
  if (b.kind === "text") { const it = rdeItems(b, lines)[0]; return now.trim() ? rdeSpan(it.leads, it.pieces, seen, now) || now.split("\n") : []; }
  if (b.kind === "code") return [ls[0], ...now.split("\n"), ...(ls.length > 1 && RDE_FENCE.test(ls.at(-1)) ? [ls.at(-1)] : ["```"])];
  return rdeItemLines(rdeItems(b, lines), seen, now.filter((x) => b.kind === "quote" || x.t.trim()), b.kind === "quote");
}
/** Any element of the page as markdown lines, when it isn't one a block was drawn as (a paragraph made with Enter). */
function rdeAnyLines(el) {
  if (el.nodeType === 3) return el.nodeValue.trim() ? el.nodeValue.split("\n") : [];
  const h = /^dh(\d)$/.exec([...el.classList].find((c) => /^dh\d$/.test(c)) || "");
  const words = rdeOneLine(rdeInline(el)).trim();
  if (el.localName === "h4" || /^h[1-6]$/.test(el.localName)) return words ? [h && h[1] !== "0" ? `${"#".repeat(+h[1])} ${words}` : `**${words}**`] : [];
  if (el.matches("ul, ol")) return rdeListItems(el).filter((x) => x.t.trim()).map((x, i) => `${"  ".repeat(x.d)}${el.localName === "ol" ? `${i + 1}.` : "-"} ${x.t}`);
  if (el.matches("blockquote")) return rdeInline(el).replace(/^\n/, "").split("\n").map((t) => `> ${t}`.trimEnd());
  if (el.matches(".rde-rawwrap")) return rdePlain(el.querySelector("pre") || el).split("\n");
  if (el.matches(".code-wrap, pre")) return ["```", ...rdePlain(el.querySelector("pre") || el).split("\n"), "```"];
  if (el.matches(".md-table")) return el._raw != null ? el._raw.split("\n") : [];
  const t = rdeInline(el);
  return t.trim() ? t.split("\n").map((l) => l.trimEnd()) : [];
}
/** The whole page as the file's text: each block's lines (as it was, where untouched) in the page's order, the blank
 *  lines between blocks as the file had them; a block taken out of the page goes with the blank lines above it;
 *  anything new goes after the block it was made in, a blank line between. */
function rdeText(el) {
  const st = el._rde, groups = new Map(), head = [];
  let cur = null;
  for (const c of el.childNodes) {
    const k = c.nodeType === 1 && c.dataset.u != null ? +c.dataset.u : -1;
    if (k >= 0 && st.blocks[k] && !groups.has(k)) groups.set(k, (cur = [c]));
    else if (cur) cur.push(c);
    else head.push(c);
  }
  const out = [];
  let made = false;   // the last lines out are new ones: a blank line before what follows
  const put = (ls) => { if (!ls.length) return; if (out.length) out.push(""); out.push(...ls); made = true; };
  for (const c of head) put(rdeAnyLines(c));
  let was = 0;
  st.blocks.forEach((b, k) => {
    const g = groups.get(k), gap = st.lines.slice(was, b.from);
    was = b.to;
    if (!g) return;
    const ls = rdeBlockLines(b, st.seen[k], st.lines, g[0]);
    // The blank lines over it as they were (none: two blocks of one paragraph, a heading right over its text, stay
    // together); the file's own blank lines at its top only over its first block.
    if (ls.length) { out.push(...(out.length ? (gap.length || !made ? gap : [""]) : k === 0 ? gap : [])); out.push(...ls); made = false; }
    for (const x of g.slice(1)) put(rdeAnyLines(x));
  });
  return [...out, ...st.lines.slice(was)].join("\n");
}

// ---------- saving ----------
/** A key typed in the page: saved once you pause. */
function rdeTyped() {
  rdeEdits++;
  clearTimeout(rdeTimer);
  rdeTimer = setTimeout(rdeSave, RDE_WAIT);
}
/** The page written to its file now, if it changed: not while the file changed on disk (you choose first), one save
 *  at a time. `over` writes over whatever is there (you chose to keep yours). */
async function rdeSave(over = false) {
  clearTimeout(rdeTimer);
  const el = document.querySelector(".rde"), d = readDoc;
  if (!el?._rde || !d || el.dataset.rdePath !== d.path || (rdeConflict && !over)) return;
  if (rdeSaving) { await rdeSaving.catch(() => {}); return rdeSave(over); }
  const edits = rdeEdits, text = rdeText(el);
  if (text === d.text && !over) { rdeSavedAt = edits; return; }
  rdeSaving = invoke("write_doc", { path: d.path, text, expectMs: over ? null : d.modified_ms || null });
  try {
    const r = await rdeSaving;
    Object.assign(d, { text, modified_ms: r?.modified_ms ?? d.modified_ms });
    rdeSavedAt = edits;
    if (over) rdeConflict = null;
  } catch (err) {
    if (String(err).includes("changed on disk")) rdeConflict = { path: d.path };
    else toast(`Couldn't save ${readName(d.path)}: ${err}`);
  }
  rdeSaving = null;
  if (readDoc === d && view === "read") renderMain();
}
/** Cue came forward with the doc open: changed on disk while you have edits not saved, you're told; else it's read
 *  again as before (read.js readRefresh). True when it was taken here. */
function rdeOnRefresh(d, g) {
  if (d.kind !== "md" || g.modified_ms === d.modified_ms || !rdePending()) return false;
  rdeConflict = { path: d.path };
  renderMain();
  return true;
}
/** The line over the page when the file changed on disk while you edited it. */
function rdeConflictHtml(d) {
  if (rdeConflict?.path !== d.path) return "";
  return `<div class="rde-conflict" role="alert"><span class="grow">This file changed on disk while you were editing it, so your changes aren't saved.</span><button class="btn" data-rde-reload="1">Load the new version</button><button class="btn" data-rde-keep-mine="1">Save mine over it</button></div>`;
}
/** Load the new version: your edits go, the file as it is now is drawn. */
function rdeReload() {
  const d = readDoc;
  if (!d) return;
  readFetch(d.path).then((g) => { if (readDoc !== d) return; rdeFresh(); readDoc = { ...d, ...g }; renderMain(); }, (err) => toast(String(err)));
}

// ---------- typing in it ----------
if (typeof document !== "undefined") {
  document.addEventListener("input", (e) => { if (e.target?.closest?.(".rde")) rdeTyped(); }, true);
  // Pasted in as plain words: another page's styling never comes into the file.
  document.addEventListener("paste", (e) => {
    if (!e.target?.closest?.(".rde")) return;
    e.preventDefault();
    document.execCommand("insertText", false, e.clipboardData?.getData("text/plain") || "");
  }, true);
  // Leaving the page (another doc, another view, another window) saves what's waiting.
  document.addEventListener("focusout", (e) => {
    if (!e.target?.closest?.(".rde")) return;
    const raw = e.target.closest(".rde .rde-rawwrap");
    if (raw && !raw.contains(e.relatedTarget)) rdeTableDrawn(raw);
    if (rdeEdits !== rdeSavedAt) rdeSave();
  }, true);
  document.addEventListener("keydown", (e) => {
    const ed = e.target?.closest?.(".rde");
    if (!ed) return;
    // Esc leaves the page: the cursor out of it, what you typed saved.
    if (e.key === "Escape") { e.stopPropagation(); e.target.blur(); }
  }, true);
  // A link in the page is for typing in on a click; ⌘-click opens it. A table clicked is its text to edit.
  document.addEventListener("click", (e) => {
    const ed = e.target?.closest?.(".rde");
    if (!ed) return;
    const tbl = e.target.closest(".rde-tbl");
    if (tbl) { e.preventDefault(); e.stopImmediatePropagation(); return rdeTableRaw(tbl); }
    if (e.target.closest("a") && !e.metaKey) { e.preventDefault(); e.stopImmediatePropagation(); }
  }, true);
}
/** A code block's or a table's text as typed: a line break or a line typing made in it is a new line. */
const rdePlain = (pre) => rdeInline(pre);
/** A table clicked: its markdown, to type in, where it was (its own plain-text field, as a code block is). */
function rdeTableRaw(tbl) {
  const el = tbl.closest(".rde"), st = el?._rde, b = st?.blocks[+tbl.dataset.u];
  if (!b) return;
  const t = document.createElement("template");
  t.innerHTML = `<div data-u="${esc(tbl.dataset.u)}" class="rde-rawwrap" contenteditable="false"><pre class="rde-raw" contenteditable="plaintext-only" spellcheck="false"></pre></div>`;
  const wrap = t.content.firstElementChild, pre = wrap.firstElementChild;
  pre.textContent = tbl._raw ?? st.lines.slice(b.from, b.to).join("\n");
  tbl.replaceWith(wrap);
  pre.focus();
}
/** Its markdown left: drawn as a table again, keeping what you typed. */
function rdeTableDrawn(wrap) {
  const text = rdePlain(wrap.querySelector("pre") || wrap), lines = text.split("\n").filter((l) => l.trim());
  const d = readDoc, base = sessBase(d?.sid && sessionOf(d.sid) ? d.sid : null);
  const t = document.createElement("template");
  t.innerHTML = table(lines.length ? lines : [""], (s) => rdeInlineHtml(s, base)).replace(/^<div class="md-table">/, `<div data-u="${esc(wrap.dataset.u)}" class="md-table rde-tbl" contenteditable="false">`);
  const tbl = t.content.firstElementChild;
  tbl._raw = text;
  wrap.replaceWith(tbl);
}
