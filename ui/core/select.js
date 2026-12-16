// Cue UI select: Cue's own dropdown, in the window's theme, in place of the system's menu (#987). A button that shows
// the picked choice and opens a list drawn by Cue. It keeps the attributes a <select> had on a hidden input, and a pick
// sets that input's value and sends it `input` and `change`, so what listened to the <select> (its data-* keys, its id,
// e.target.value) works unchanged.

/** The open list's key (its attributes, as written), or null: one list is open at a time. */
let cselOpen = null;
/** Whether the open list opens upward: set as it opens, when there's no room for it below (#1494). */
let cselUp = false;
/** Draws for lists outside the window's own drawing (New Desk's sheet, #1705): each is called after the window is
 *  drawn again as a list opens, shuts or is picked from, so its list opens and shuts there too. */
const cselAlso = new Set();
function cselRender() { renderMain(); for (const f of cselAlso) f(); }

/** Turns the open list upward when it would run past the bottom of what clips it (a scrolling form, the window) and
 *  there's more room above; kept in cselUp so a redraw while it's open draws it the same way. */
function cselPlace() {
  const box = document.querySelector(".csel.open"), pop = box?.querySelector(".csel-pop");
  if (!box || !pop) { cselUp = false; return; }
  let top = 0, bottom = window.innerHeight;
  for (let el = box.parentElement; el && el !== document.documentElement; el = el.parentElement) {
    const cs = getComputedStyle(el);
    if (cs.overflowY === "visible" && cs.overflowX === "visible") continue;
    const r = el.getBoundingClientRect();
    top = Math.max(top, r.top); bottom = Math.min(bottom, r.bottom);
  }
  const b = box.getBoundingClientRect(), need = pop.offsetHeight + 4;
  const below = bottom - b.bottom, above = b.top - top;
  cselUp = below < need && above > below;
  box.classList.toggle("up", cselUp);
}

/**
 * Cue's dropdown. `attrs`: what the <select> had (class, id, data-*, aria-label), as markup; `opts`: [[value, label]];
 * `val`: the value picked. `o.cls`: classes for the whole; `o.face`: the button's own markup in place of the picked
 * label; `o.empty`: what it reads with nothing to pick.
 */
function cueSelect(attrs, opts, val, o = {}) {
  const at = opts.findIndex(([v]) => String(v) === String(val ?? "")), cur = at >= 0 ? at : 0;
  const open = cselOpen === attrs;
  const label = opts.length ? opts[cur][1] : o.empty || "";
  const value = opts.length ? opts[cur][0] : "";
  const aria = /aria-label="([^"]*)"/.exec(attrs)?.[1] || "";
  const chev = `<svg class="csel-ch" width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2.5 4l2.5 2.5L7.5 4"/></svg>`;
  const face = o.face ?? `<span class="csel-v">${esc(String(label))}</span>${chev}`;
  const list = open && opts.length ? `<div class="csel-pop" role="listbox"${aria ? ` aria-label="${aria}"` : ""}>${opts.map(([v, l], i) => `<button type="button" role="option" class="csel-o${i === cur ? " on" : ""}" aria-selected="${i === cur}" data-csel-pick="${i}" data-csel-val="${esc(String(v))}">${esc(String(l))}</button>`).join("")}</div>` : "";
  return `<span class="csel${o.cls ? ` ${o.cls}` : ""}${open ? ` open${cselUp ? " up" : ""}` : ""}"><input type="hidden" ${attrs} value="${esc(String(value))}"/>`
    + `<button type="button" class="csel-b" data-csel="${esc(attrs)}" aria-haspopup="listbox" aria-expanded="${open}"${aria ? ` aria-label="${aria}"` : ""}${opts.length ? "" : ' aria-disabled="true"'}>${face}</button>${list}</span>`;
}

if (typeof window !== "undefined") {
  // Its clicks come first (capture): the button opens or shuts its list; a choice sets the hidden input and tells its
  // listeners; anywhere else shuts an open list.
  document.addEventListener("click", (e) => {
    const b = e.target.closest?.("[data-csel]");
    if (b) {
      e.stopPropagation(); e.preventDefault();
      if (b.getAttribute("aria-disabled") === "true") return;
      cselOpen = cselOpen === b.dataset.csel ? null : b.dataset.csel;
      cselUp = false;
      cselRender();
      cselPlace();
      document.querySelector(".csel.open .csel-o.on")?.focus();
      return;
    }
    const pick = e.target.closest?.("[data-csel-pick]");
    if (pick) {
      e.stopPropagation(); e.preventDefault();
      const input = pick.closest(".csel")?.querySelector("input[type=hidden]");
      cselOpen = null;
      if (input && input.value !== pick.dataset.cselVal) {
        input.value = pick.dataset.cselVal;
        input.dispatchEvent(new Event("input", { bubbles: true }));
        input.dispatchEvent(new Event("change", { bubbles: true }));
      }
      cselRender();
      return;
    }
    if (cselOpen !== null && !e.target.closest?.(".csel")) { cselOpen = null; queueMicrotask(cselRender); }
  }, true);
  // Esc shuts the list and nothing else (a popup around it stays open); ↑ ↓ move between its choices;
  // Enter or Space picks (a button's own click).
  document.addEventListener("keydown", (e) => {
    if (cselOpen === null) return;
    if (e.key === "Escape") { e.preventDefault(); e.stopImmediatePropagation(); cselOpen = null; cselRender(); return; }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    const os = [...document.querySelectorAll(".csel.open .csel-o")];
    if (!os.length) return;
    e.preventDefault(); e.stopPropagation();
    const at = os.indexOf(document.activeElement);
    os[Math.max(0, Math.min(os.length - 1, at < 0 ? 0 : at + (e.key === "ArrowDown" ? 1 : -1)))].focus();
  }, true);
}
