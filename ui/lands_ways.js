// Settings → How does it land? → Ways to land (#954, #1483): the Desk's own way and the ones you added, each with
// its name, when to use it, its steps and when you check. Split from lands.js, which draws the rest of the sheet.
/** Ways to land (#954): a Desk can hold several named ways, and each item lands by one. The Desk's own way is first:
 *  its steps are the ones Tests and checks and When it's done edit, so here it has only its name. Each way you add
 *  has a name, a sentence saying when to use it, its steps before an item goes in and its steps after. One is the
 *  default. On the screen: { base (the own way's name), def (-1 the own way, else which of `list`), list: [{ name,
 *  when, check, after }] }, the steps one per line while you edit them. */
const LDW_MOST = 5;
function ldwInit(l) {
  const all = l.ways || [], base = all.find((w) => w.base) || null;
  const list = all.filter((w) => w !== base).map((w) => ({ name: w.name || "", when: w.when || "", check: (w.check_steps || []).join("\n"), after: (w.after_steps || []).join("\n"), cf: !!w.check_first }));
  return { base: base?.name || l.way_name || l.set?.way_name || "Standard", baseCf: !!base?.check_first, def: list.findIndex((w) => w.name === (l.way_default || "")), list };
}
const ldwCopy = (w) => (w ? { base: w.base, baseCf: w.baseCf, def: w.def, list: w.list.map((x) => ({ ...x })) } : null);
const ldwLines = (text) => (text || "").split("\n").map((x) => x.trim()).filter(Boolean);
/** The ways as they're saved: the Desk's own first (`base`, only its name and when you check), the ones you added, the
 *  own way's name, and the default's name ("" the own way). Each says whether you check before it lands (#1483). */
const ldwOut = (w) => (w ? { ways: [{ name: w.base.trim(), base: true, check_first: !!w.baseCf }, ...w.list.map((x) => ({ name: x.name.trim(), when: x.when.trim(), check_steps: ldwLines(x.check), after_steps: ldwLines(x.after), check_first: !!x.cf }))], way_name: w.base.trim(), way_default: w.def < 0 ? "" : (w.list[w.def]?.name || "").trim() } : {});
/** A new way's name: Quick, else Way 2, Way 3… past the names in use. */
function ldwNewName(w) {
  const used = new Set([w.base, ...w.list.map((x) => x.name)].map((x) => x.trim().toLowerCase()));
  if (!used.has("quick")) return "Quick";
  for (let n = 2; ; n++) if (!used.has(`way ${n}`)) return `Way ${n}`;
}
/** A way's When do you check? (#1483): once it's finished (it lands, then its steps after run) or before it lands (it
 *  waits on its own copy for your Looks right). Its words are the Desk's table's (`check_first` among its parts); a Desk
 *  whose Cue has none doesn't ask. `on`: whether this way checks before it lands. */
function ldwCheckFirstHtml(m, on) {
  const p = ldfPart(m, "check_first");
  if (!p.ask || !p.choices.length) return "";
  const now = on ? "before" : "finished", key = (c) => c.key ?? c.value, at = ldwAt(m);
  // Before it lands waits on the item's own copy (#2109): with items on a branch or in the shared folder it can't be
  // picked, its few words on it and why in full under the row.
  const off = (c) => c.off_where?.[at] || "";
  const segHtml = p.choices.map((c) => off(c)
    ? `<button type="button" role="radio" aria-checked="false" disabled>${esc(c.label)} <span class="ld-not">${esc(c.off_why || "")}</span></button>`
    : `<button type="button" role="radio" aria-checked="${esc(String(key(c) === now))}" class="${key(c) === now ? "on" : ""}" data-ld-way-act="check_first" data-ld-cf="${esc(key(c))}">${esc(c.label)}</button>`).join("");
  const offed = p.choices.find(off);
  const help = offed ? `${offed.label} ${offed.off_why}: ${off(offed)}.` : p.choices.find((c) => key(c) === now)?.help || "";
  return ldfRow(p.ask, `<div class="seg ld-seg" role="radiogroup" aria-label="${esc(p.ask)}">${segHtml}</div>`, help, "", ` data-ld-key="check_first"`);
}
/** Where model `m`'s items work, as its screen has it now: "I commit it" works only in the shared folder. */
const ldwAt = (m) => (m.set?.how === "owner" ? "shared" : m.set?.where || "copy");
/** Where an item works changed on model `m` (#2109): no way waits before it lands where it can't. */
function ldwWhereSet(m) {
  const w = m.ways, before = ldfPart(m, "check_first").choices.find((c) => c.off_where);
  if (!w || !before?.off_where?.[ldwAt(m)]) return;
  w.baseCf = false;
  for (const x of w.list) x.cf = false;
}
/** Which ways wait for you before they land, in a few words for How does it land?'s answer: "you check before it
 *  lands", naming the ways when only some do; "" when none does. */
function ldwCheckFirstSaid(w) {
  if (!w) return "";
  const all = [[w.base, w.baseCf], ...w.list.map((x) => [x.name, x.cf])], on = all.filter(([, cf]) => cf);
  if (!on.length) return "";
  return on.length === all.length ? "you check before it lands" : `${on.map(([n]) => n.trim()).join(", ")}: you check before it lands`;
}
/** Ways to land: the Desk's own way, then each way you added, Add a way, and how to ask the lead for one. */
function ldwPane(m) {
  const w = m.ways;
  const def = (n) => (w.def === n ? `<span class="dkw-tag ld-way-def">Default</span>` : `<button type="button" class="ld-lk" data-ld-way-act="default">Make default</button>`);
  const name = (n, v) => `<input class="nf-in ld-way-name" type="text" maxlength="24" spellcheck="false" autocomplete="off" aria-label="Name of this way to land" placeholder="Name" data-ld-way-f="name" data-ld-way-n="${n}" value="${esc(v)}">`;
  // Its steps as the Desk's own are (#1274): a short line each, a tap opening the step editor.
  const steps = (n, x, k, label) => `<div class="ld-way-f"><span class="ld-label">${label}</span>${ldfStepsHtml(m, "way:" + n + ":" + k)}</div>`;
  const own = `<div class="ld-q ld-way" data-ld-way="-1"><div class="ld-way-h">${name(-1, w.base)}<span class="grow"></span>${def(-1)}</div><div class="ld-hint">This Desk's own way. Its steps are the ones under How is it checked? and What happens after?</div>${ldwCheckFirstHtml(m, w.baseCf)}</div>`;
  const more = w.list.map((x, n) => `<div class="ld-q ld-way" data-ld-way="${n}"><div class="ld-way-h">${name(n, x.name)}<span class="grow"></span>${def(n)}<button type="button" class="ld-lk ld-way-rm" data-ld-way-act="remove">Remove</button></div>`
    + `<label class="ld-way-f"><span class="ld-label">When to use it</span><input class="nf-in" type="text" maxlength="200" autocomplete="off" placeholder="One sentence, e.g. Notes and small text fixes." data-ld-way-f="when" data-ld-way-n="${n}" value="${esc(x.when)}"></label>`
    + `${steps(n, x, "check", "Before it goes in")}${steps(n, x, "after", "After it's in")}<div class="ld-hint">With no steps, nothing runs.</div>${ldwCheckFirstHtml(m, x.cf)}</div>`).join("");
  const add = w.list.length < LDW_MOST ? `<button type="button" class="btn" data-ld-way-act="add">Add a way</button>` : "";
  return `${own}${more}<div class="ld-q ld-way-foot">${add}<div class="ld-hint">Or tell this Desk's lead what a way should do in plain words: it works out the steps and asks you before saving.</div></div>`;
}
// Make default, Remove and Add a way. A new way starts as a copy of the own way's steps, as the screen has them now.
document.addEventListener("click", (e) => {
  const b = lands?.ways && e.target.closest?.(".ld-dialog [data-ld-way-act]");
  if (!b) return;
  e.stopPropagation();
  const w = lands.ways, act = b.dataset.ldWayAct, n = Number(b.closest("[data-ld-way]")?.dataset.ldWay ?? -1);
  if (act === "check_first") { if (n < 0) w.baseCf = b.dataset.ldCf === "before"; else if (w.list[n]) w.list[n].cf = b.dataset.ldCf === "before"; }
  else if (act === "default") w.def = n;
  else if (act === "remove" && n >= 0) { w.list.splice(n, 1); w.def = w.def === n ? -1 : w.def > n ? w.def - 1 : w.def; }
  else if (act === "add" && w.list.length < LDW_MOST) w.list.push({ name: ldwNewName(w), when: "", check: lands.set.check === "command" ? ldwLines(lands.steps.check).join("\n") : "", after: lands.set.after === "command" ? ldwLines(lands.steps.after).join("\n") : "" });
  landsAuto();
  // A way just added: its name is ready to type over.
  const f = act === "add" && document.querySelector(`.ld-dialog [data-ld-way-f="name"][data-ld-way-n="${w.list.length - 1}"]`);
  if (f) { f.focus(); f.select(); }
}, true);
// A way's name and when to use it as you type: kept, nothing drawn again, so the box keeps your caret.
document.addEventListener("input", (e) => {
  const t = lands?.ways && e.target.closest?.(".ld-dialog [data-ld-way-f]");
  if (!t) return;
  const n = Number(t.dataset.ldWayN), k = t.dataset.ldWayF;
  if (n < 0) lands.ways.base = t.value;
  else if (lands.ways.list[n]) lands.ways.list[n][k] = t.value;
}, true);
