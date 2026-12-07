// Run: node tests/html_escape.test.js
// The window draws with HTML templates (`<b>${…}</b>`), and a value put in one unescaped is HTML: a session's name,
// a file name or a reply's words could add a tag or an attribute to Cue's window. So every ${…} in an HTML template
// must be safe as it stands: esc(…) (ui/core/helpers.js), a known HTML builder (a function or value named …Html, or
// one in BUILDERS), a number, or a literal; a ?:, &&, || or ?? whose every branch is one; a list's
// .map(…).join(…) whose callback gives one. Anything else fails here, by file and line, unless it's in
// tests/fixtures/html_escape_known.json (the spots this check found when it came in, each to be looked at; one fixed
// comes off the list, and the test says so).
//
//   node tests/html_escape.test.js --write   rewrites the known list from what the check finds now.
//
// No parser: a small scanner finds template literals (past strings, comments and regular expressions), and each
// ${…} is judged by its text. It errs on the side of failing: a safe value it can't tell is safe goes in BUILDERS
// or gets an esc().
const assert = require("assert");
const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..");
const KNOWN_FILE = path.join(root, "tests/fixtures/html_escape_known.json");

/** What escapes its argument for HTML. */
const ESCAPERS = new Set(["esc", "escAttr", "encodeURIComponent", "CSS.escape"]);
/** Functions and values that give HTML that's safe as it is, though not named …Html. */
const BUILDERS = new Set(["md", "icon", "svg", "ic", "avatar", "dot", "machinePick"]);
/** Calls that give a number, or text made only of numbers and fixed words (ago: "3m"). */
const NUMBERS = /^(Math\.[a-z]+|Number|parseInt|parseFloat|Date\.now|ago)$/;
/** Names that hold a number (a time in ms) or a fixed piece of the window's own HTML (an icon's SVG constant). */
const FIXED_NAME = /(^[A-Z][A-Z0-9_]+$|_ms$)/;

// ---------- the scanner ----------

/** Every template literal in `code`: { start, line, tagged, quasis: [text], exprs: [{ text, line }], parent }. */
function templates(code) {
  const out = [];
  let i = 0, line = 1, prev = "";   // prev: the last significant token's kind, to tell a regex from a division
  const stack = [];                  // open templates: { t, depth } (depth: braces open in the current ${…})
  const isIdent = (c) => /[A-Za-z0-9_$]/.test(c);
  const regexAfter = (p) => p === "" || p === "punct" || p === "kw";
  const KW = new Set(["return", "typeof", "case", "in", "of", "void", "delete", "throw", "new", "else", "do", "instanceof", "yield", "await"]);
  const advance = (to) => { for (; i < to; i++) if (code[i] === "\n") line++; };

  /** Read a template's text from just past its backtick until its end or a ${ (returns which). */
  function quasi(t) {
    let s = "";
    while (i < code.length) {
      const c = code[i];
      if (c === "\\") { s += code.slice(i, i + 2); advance(i + 2); continue; }
      if (c === "`") { advance(i + 1); t.quasis.push(s); return "end"; }
      if (c === "$" && code[i + 1] === "{") { advance(i + 2); t.quasis.push(s); return "expr"; }
      s += c; advance(i + 1);
    }
    t.quasis.push(s);
    return "end";
  }
  function openTemplate(tagged) {
    const t = { start: i, line, tagged, quasis: [], exprs: [], parent: stack.length ? stack[stack.length - 1].t : null };
    out.push(t);
    advance(i + 1);
    if (quasi(t) === "expr") { stack.push({ t, depth: 0, from: i, line }); }
    prev = "ident";
  }

  while (i < code.length) {
    const c = code[i], n = code[i + 1];
    if (c === "\n" || c === " " || c === "\t" || c === "\r") { advance(i + 1); continue; }
    if (c === "/" && n === "/") { const e = code.indexOf("\n", i); advance(e < 0 ? code.length : e); continue; }
    if (c === "/" && n === "*") { const e = code.indexOf("*/", i + 2); advance(e < 0 ? code.length : e + 2); continue; }
    if (c === "'" || c === '"') {
      let j = i + 1;
      while (j < code.length && code[j] !== c) j += code[j] === "\\" ? 2 : 1;
      advance(j + 1); prev = "ident"; continue;
    }
    if (c === "/" && regexAfter(prev)) {
      let j = i + 1, cls = false;
      while (j < code.length && (cls || code[j] !== "/") && code[j] !== "\n") {
        if (code[j] === "\\") j++;
        else if (code[j] === "[") cls = true;
        else if (code[j] === "]") cls = false;
        j++;
      }
      j++;
      while (isIdent(code[j] || "")) j++;
      advance(j); prev = "ident"; continue;
    }
    if (c === "`") { openTemplate(prev === "ident" && /[A-Za-z0-9_$)\]]\s*$/.test(code.slice(Math.max(0, i - 1), i))); continue; }
    const top = stack[stack.length - 1];
    if (top && c === "{") { top.depth++; advance(i + 1); prev = "punct"; continue; }
    if (top && c === "}") {
      if (top.depth > 0) { top.depth--; advance(i + 1); prev = "ident"; continue; }
      top.t.exprs.push({ text: code.slice(top.from, i), line: top.line });
      advance(i + 1);
      if (quasi(top.t) === "end") stack.pop();
      else { top.from = i; top.line = line; }
      prev = "ident";
      continue;
    }
    if (isIdent(c)) {
      let j = i;
      while (j < code.length && isIdent(code[j])) j++;
      prev = KW.has(code.slice(i, j)) ? "kw" : "ident";
      advance(j); continue;
    }
    prev = c === ")" || c === "]" || c === "}" ? "ident" : "punct";
    advance(i + 1);
  }
  return out;
}

// ---------- judging one ${…} ----------

/** `s` with its strings and template literals each replaced by a placeholder: "" for a string, `` for a template. */
function blanked(s) {
  let out = "", i = 0;
  while (i < s.length) {
    const c = s[i];
    if (c === "'" || c === '"') {
      let j = i + 1;
      while (j < s.length && s[j] !== c) j += s[j] === "\\" ? 2 : 1;
      out += '""'; i = j + 1; continue;
    }
    if (c === "`") {
      let j = i + 1, depth = 0;
      while (j < s.length) {
        if (s[j] === "\\") { j += 2; continue; }
        if (depth === 0 && s[j] === "`") break;
        if (s[j] === "$" && s[j + 1] === "{") { depth++; j += 2; continue; }
        if (depth > 0 && s[j] === "}") depth--;
        else if (depth > 0 && s[j] === "`") { // a template in a template's ${…}: skip it whole
          j++;
          while (j < s.length && s[j] !== "`") j += s[j] === "\\" ? 2 : 1;
        }
        j++;
      }
      out += "``"; i = j + 1; continue;
    }
    out += c; i++;
  }
  return out;
}

/** `s` split at each top-level `sep` (a list of operators), outside brackets. */
function splitTop(s, seps) {
  const parts = [];
  let depth = 0, from = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if ("([{".includes(c)) depth++;
    else if (")]}".includes(c)) depth--;
    else if (depth === 0) {
      const sep = seps.find((p) => s.startsWith(p, i) && !(p === "?" && (s[i + 1] === "." || s[i + 1] === "?")) && !(p === "?" && s[i - 1] === "?"));
      if (sep) { parts.push({ text: s.slice(from, i), sep }); from = i + sep.length; i += sep.length - 1; }
    }
  }
  parts.push({ text: s.slice(from), sep: null });
  return parts;
}

/** The index of the bracket that closes the one at `at`. */
function closer(s, at) {
  let depth = 0;
  for (let i = at; i < s.length; i++) {
    if ("([{".includes(s[i])) depth++;
    else if (")]}".includes(s[i]) && --depth === 0) return i;
  }
  return -1;
}

const unwrap = (s) => {
  s = s.trim();
  while (s.startsWith("(") && closer(s, 0) === s.length - 1) s = s.slice(1, -1).trim();
  return s;
};
const builderName = (name) => /(Html|html|HTML)$/.test(name) || BUILDERS.has(name);

/** Whether the ${…} text `e` (strings and templates blanked) is safe in HTML. */
function safe(e) {
  e = unwrap(e);
  if (!e) return false;
  // a ? b : c (each of b and c), a && b (b), a || b and a ?? b (both).
  const q = splitTop(e, ["?"]);
  if (q.length > 1) {
    const rest = q.slice(1).map((p) => p.text).join("?");
    const branches = splitTop(rest, [":"]);
    if (branches.length >= 2) return branches.slice(0, 1).every((b) => safe(b.text)) && safe(branches.slice(1).map((b) => b.text).join(":"));
  }
  const or = splitTop(e, ["||", "??"]);
  if (or.length > 1) return or.every((p) => safe(p.text));
  const and = splitTop(e, ["&&"]);
  if (and.length > 1) return safe(and[and.length - 1].text);
  // Arithmetic gives a number; + only with a number on one side.
  if (splitTop(e, ["*", "/", "%", " - "]).length > 1) return true;
  const plus = splitTop(e, ["+"]);
  if (plus.length > 1) return plus.every((p) => safe(p.text)) || plus.some((p) => /^\s*\d+(\.\d+)?\s*$/.test(p.text));
  if (/^(""|``|-?\d[\d_.]*|true|false|null|undefined)$/.test(e)) return true;
  if (/^[!~+-]/.test(e)) return true;             // !x, -x, +x: a boolean or a number
  if (/^typeof\b/.test(e)) return true;
  if (/(\.length|\.size|\.toFixed\([^)]*\)|\.indexOf\([^)]*\)|\.findIndex\(.*\))$/.test(e)) return true;
  // list.map(cb).join(…): the callback's result must be safe.
  const join = e.match(/^(.*)\.join\((""|``)?\)$/s);
  if (join) {
    const inner = unwrap(join[1]);
    const m = inner.match(/^(.*)\.(map|flatMap)\($/s) ? null : inner.match(/\.(map|flatMap)\(/g);
    if (m) {
      const at = inner.lastIndexOf(".map(") >= 0 ? inner.lastIndexOf(".map(") + 4 : inner.lastIndexOf(".flatMap(") + 8;
      if (closer(inner, at) === inner.length - 1) {
        const cb = inner.slice(at + 1, -1);
        const arrow = splitTop(cb, ["=>"]);
        if (arrow.length === 2 && !arrow[1].text.trim().startsWith("{")) return safe(arrow[1].text);
        if (arrow.length === 1 && /^[A-Za-z_$][\w$.]*$/.test(cb.trim())) return builderName(cb.trim().split(".").pop());
      }
    }
    return false;
  }
  // A whole call: an escaper, a builder, or one giving a number.
  const call = e.match(/^([A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*)*)\s*\(/);
  if (call && closer(e, call[0].length - 1) === e.length - 1) {
    const name = call[1].replace(/\?\./g, ".");
    const last = name.split(".").pop();
    return ESCAPERS.has(name) || ESCAPERS.has(last) || builderName(last) || NUMBERS.test(name);
  }
  // A value holding built HTML, by its name.
  if (/^[A-Za-z_$][\w$]*(?:\??\.[A-Za-z_$][\w$]*)*$/.test(e)) return builderName(e.split(".").pop()) || FIXED_NAME.test(e.split(".").pop());
  return false;
}

/** Whether a template's own text is HTML: a tag, or an attribute's opening quote. */
const isHtml = (t) => t.quasis.some((q) => /<\/?[A-Za-z!]/.test(q) || /=["']$/.test(q) || /^["']/.test(q) && /=["']/.test(t.quasis.join("")));

/** Every ${…} in an HTML template (or a template inside one's ${…}) in ui/ that isn't safe: "file:line ${text}". */
function unsafe() {
  const files = [];
  const walk = (d) => fs.readdirSync(path.join(root, d), { withFileTypes: true }).forEach((e) => {
    const p = `${d}/${e.name}`;
    if (e.isDirectory()) { if (e.name !== "vendor") walk(p); } else if (e.name.endsWith(".js")) files.push(p);
  });
  walk("ui");
  const found = [];
  for (const f of files.sort()) {
    const ts = templates(fs.readFileSync(path.join(root, f), "utf8"));
    const html = new Set(ts.filter((t) => !t.tagged && isHtml(t)));
    const inHtml = (t) => { for (let p = t; p; p = p.parent) if (html.has(p)) return true; return false; };
    for (const t of ts) {
      if (t.tagged || !inHtml(t)) continue;
      for (const x of t.exprs) {
        if (!safe(blanked(x.text))) found.push({ file: f, line: x.line, text: x.text.replace(/\s+/g, " ").trim() });
      }
    }
  }
  return found;
}

// ---------- the checks ----------

// The judge itself, on spots it must tell apart.
for (const ok of ["esc(name)", "esc(s.name || s.id)", "a ? esc(b) : \"\"", "rowHtml(s)", "list.map((s) => `<li>${esc(s)}</li>`).join(\"\")",
  "n + 1", "items.length", "busy && `<i>x</i>`", "esc(x) ?? \"\"", "Math.round(p * 100)", "ok ? \"on\" : \"off\"", "this.headHtml()", "rows.map(rowHtml).join(\"\")", "s.since_ms", "MIC_ICON", "ago(at)"]) {
  assert.ok(safe(blanked(ok)), `safe: ${ok}`);
}
for (const bad of ["name", "s.name", "a ? b : esc(c)", "esc(a) + b", "list.map((s) => s.name).join(\"\")", "x || y", "x ?? esc(y)", "f(x)", "list.join(\", \")", "`${a}`.trim()"]) {
  assert.ok(!safe(blanked(bad)), `unsafe: ${bad}`);
}
// The scanner, past a regex with a backtick, a string with one, and a comment with one.
{
  const ts = templates("const r = /`/g; const s = '`'; // `\nconst h = `<b>${name}</b>${`<i>${esc(x)}</i>`}`;\nconst p = x / 2 / `y`;");
  const html = ts.filter(isHtml);
  assert.deepStrictEqual(html.map((t) => t.exprs.map((x) => x.text)), [["name", "`<i>${esc(x)}</i>`"], ["esc(x)"]]);
  assert.strictEqual(ts[0].line, 2);
}

const found = unsafe();
const key = (x) => `${x.file} ${x.text.slice(0, 120)}`;
if (process.argv.includes("--write")) {
  const byKey = {};
  for (const x of found) byKey[key(x)] = (byKey[key(x)] || 0) + 1;
  fs.mkdirSync(path.dirname(KNOWN_FILE), { recursive: true });
  fs.writeFileSync(KNOWN_FILE, JSON.stringify(Object.fromEntries(Object.entries(byKey).sort()), null, 1) + "\n");
  console.log(`html_escape: wrote ${found.length} known spots to ${path.relative(root, KNOWN_FILE)}`);
  process.exit(0);
}
const known = fs.existsSync(KNOWN_FILE) ? JSON.parse(fs.readFileSync(KNOWN_FILE, "utf8")) : {};
const left = { ...known };
const fresh = [];
for (const x of found) {
  if (left[key(x)] > 0) left[key(x)]--;
  else fresh.push(x);
}
const gone = Object.entries(left).filter(([, n]) => n > 0).map(([k]) => k);
assert.ok(!fresh.length, `A value put in an HTML template unescaped (wrap it in esc(…), or name its builder …Html):\n${fresh.map((x) => `  ${x.file}:${x.line}  \${${x.text}}`).join("\n")}`);
assert.ok(!gone.length, `No longer found, take off tests/fixtures/html_escape_known.json (node tests/html_escape.test.js --write):\n  ${gone.join("\n  ")}`);
console.log(`html_escape: ok (${found.length} known spots left to look at)`);
