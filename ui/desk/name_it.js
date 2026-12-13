// Cue UI desk — Name it (#1668, option C of #1666: machine names stay short). A machine's name is 12 letters at most
// now (MACH_LABEL_MAX) and shows whole everywhere. One added before, whose name is longer, shows whole too, and the
// first row on the Desk showing it (Working's machine line, then Done today's) has Name it after it: a box in that
// line's place, filled with the name's first word, 12 letters at most, with a count; Save renames the machine
// (machine_rename) and every row shows the new name; Esc puts the line back. Loaded after desk/c.js (index.html,
// mini.html).

/** The machines whose Name it this draw has placed (deskCList clears it): one per machine, on its first row. */
const deskNameItSeen = new Set();
/** The box open: { machine (its name), value (what's typed) }, or null. */
let deskNameIt = null;

/** The start of a draw of Desk `project`'s Items (deskCList): no Name it placed yet, and a box left open on another
 *  Desk (you switched Desks with it open) is shut, so it doesn't come back later with old words. */
function deskNameItDraw(project) {
  deskNameItSeen.clear();
  if (deskNameIt && deskNameIt.project !== project) deskNameIt = null;
}
/** Item `i`'s machine line (Working's .dkn-where, Done today's .dkn-a3): its plain label, whole, then Name it on the
 *  first row of a machine whose name is longer than MACH_LABEL_MAX, or the box while it's open there. "" on this Mac. */
function deskCMachLineHtml(i) {
  const tagHtml = deskCMach(i), at = tagHtml ? deskMachOf(i) : null;
  if (!at?.name || deskNameItSeen.has(at.name)) return tagHtml;
  const open = deskNameIt?.machine === at.name;
  if (!open && machLen(at.shown) <= MACH_LABEL_MAX) return tagHtml;
  deskNameItSeen.add(at.name);
  return open ? deskNameBoxHtml() : `${tagHtml}<button class="dk-link dkn-nameit" data-desk-name-it="${esc(at.name)}">Name it</button>`;
}
/** The box: the name typed so far (12 letters at most), how many of the 12 it uses, and Save. Its id lets a redraw
 *  give it back the cursor where it was (app/render.js restoreFocus), so you type on through the Desk's redraws. */
function deskNameBoxHtml() {
  const v = deskNameIt.value;
  return `<span class="mach mi-mach dkn-namebox" data-desk-name-box="1"><input id="dkn-name-in" class="dkn-namein" data-desk-name-in="1" spellcheck="false" autocomplete="off" aria-label="Its name" value="${esc(v)}"><span class="dkn-namecount">${esc(machCountWords(v))}</span><button class="dk-link" data-desk-name-save="1">Save</button></span>`;
}
/** Save: the machine renamed, the box shut, and every row drawn with its new name. */
async function deskNameSave() {
  const n = deskNameIt, label = n?.value.trim();
  if (!n) return;
  if (!label) return toast("Give it a name first");
  try {
    const m = await invoke("machine_rename", { name: n.machine, label });
    machinesList = (machinesList || []).map((x) => (x.name === m.name ? m : x));
    if (deskNameIt === n) deskNameIt = null;
  } catch (e) { toast(`Couldn't rename it: ${e}`); }
  renderMain();
}
/** The box shut without saving. */
function deskNameCancel() {
  deskNameIt = null;
  renderMain();
}

deskClicks({
  deskNameIt: (el) => {
    const machine = el.dataset.deskNameIt;
    // From the name it shows (an old long label too, not only its address), cut to its first word.
    deskNameIt = { machine, project: deskSelection(), value: machFirstWord(machName(machine)) };
    renderMain();
    queueMicrotask(() => { const box = document.querySelector("[data-desk-name-in]"); box?.focus(); box?.setSelectionRange(box.value.length, box.value.length); });
  },
  // A click in the box stays there: it doesn't open the row.
  deskNameBox: () => {},
  deskNameSave: () => deskNameSave(),
});

if (typeof window !== "undefined") {
  // What's typed is kept through a redraw, its count kept up as you type.
  document.addEventListener("input", (e) => {
    const box = deskNameIt && e.target.closest?.("[data-desk-name-in]");
    if (!box) return;
    machCapField(box);
    deskNameIt.value = box.value;
    const count = box.parentElement.querySelector(".dkn-namecount");
    if (count) count.textContent = machCountWords(box.value);
  });
  // Enter saves, Esc shuts it: before the window's own keys (Esc there would close what's open).
  window.addEventListener("keydown", (e) => {
    if (!deskNameIt || !e.target.closest?.("[data-desk-name-in]") || (e.key !== "Enter" && e.key !== "Escape")) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    if (e.key === "Enter") deskNameSave();
    else deskNameCancel();
  }, true);
}
