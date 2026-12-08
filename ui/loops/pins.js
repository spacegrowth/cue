/** Loops pinned (#1516), as Desks are on the Desk (app/head_view.js): in the top bar, a Loops ▾ menu (find box, every
 *  loop with its pin, New loop…) and the pinned loops as chips after it, in the order pinned; in the Loops list, a
 *  Pinned group above the rest, kept in place as the list scrolls. Cue keeps the pins (loop_pin, a loop's
 *  `pinned_ms`), so they stay across restarts. Loaded after loops/list.js. */

/** How many loops may be pinned: as many as the header shows Desks (head_view.js HV_DESK_CHIPS). */
const LP_PIN_MAX = 3;
/** Whether loop `l` shows as pinned: pinned and not closed (#1508: a closed one is under Closed; opened again, it's
 *  back in Pinned). */
const lpShowsPinned = (l) => !!l?.pinned_ms && !lpIsClosed(l);
/** The saved loops pinned, in the order pinned. */
const lpPinnedLoops = () => (loopsList || []).filter(lpShowsPinned).sort((a, b) => a.pinned_ms - b.pinned_ms);
/** Pin loop `id` (at the end; three at most, a fourth says to unpin one) or unpin it: shown at once, Cue's copy read back. */
function lpPinSet(id, on) {
  const l = (loopsList || []).find((x) => x.id === id);
  if (!l) return;
  if (on && !l.pinned_ms && lpPinnedLoops().length >= LP_PIN_MAX) return toast(`${LP_PIN_MAX} pinned at most: unpin one first`);
  l.pinned_ms = on ? l.pinned_ms || Date.now() : 0;
  invoke("loop_pin", { id, pinned: on }).catch((x) => toast(`Couldn't ${on ? "pin" : "unpin"} it: ${x}`)).finally(loopsRead);
}
/** A loop's pin, the Desks menu's (shown on hover, or pinned). */
const lpPinBtnHtml = (l) => `<button class="pj-pin hv-pin lpv-pin${l.pinned_ms ? " on" : ""}" data-lp-pin="${esc(l.id)}" aria-label="${l.pinned_ms ? "Unpin" : "Pin"} ${esc(lpName(l))}" aria-pressed="${!!l.pinned_ms}">${PIN_ICON}</button>`;

// ---------- the top bar: Loops ▾ and the pinned chips ----------

/** A loop's own colour dot, as each Desk has its own (core/colors.js nameDot). */
const lpDotHtml = (key) => nameDot("loop", key);

/** The loops the menu lists: every saved one, as the list ranks them; typed in its find box, those whose name holds it. */
function lpHeadFound() {
  const q = (draft("hv-loop-find").text || "").trim().toLowerCase();
  return lpRanked().filter((e) => e.loop && (!q || e.name.toLowerCase().includes(q)));
}
/** Where a loop stands, in a word or two, at the menu row's right: the list's group ("needs you", "running"…). */
const lpHeadWords = (e) => (LP_GROUPS.find(([g]) => g === lpGroupOf(e))?.[1] || "").toLowerCase();
/** The area for the Loops view: Loops ▾ (it reads the loop open when that one isn't pinned), then the pinned loops. */
function headLoops() {
  const pins = lpPinnedLoops(), by = new Map(lpEntries().map((e) => [e.key, e]));
  const open = hvMenu === "loops", found = lpHeadFound(), at = Math.min(hvAt, found.length - 1);
  const chipHtml = (l) => {
    const on = l.id === lpPicked, e = by.get(l.id), ask = !!(e?.r && lpNeeds(e.r));
    return `<button class="hchip hv-chip${on ? " hot" : ""}" data-lp-head="${esc(l.id)}" aria-current="${on ? "true" : "false"}"${ask ? ` aria-label="${esc(lpName(l))}, needs you"` : ""}>${lpDotHtml(l.id)}<span class="hv-cn">${esc(lpName(l))}</span></button>`;
  };
  const rowHtml = (e, k) => { const on = e.key === lpPicked; return `<div class="hv-row${on ? " on" : ""}${k === at ? " at" : ""}" role="menuitem"${on ? ` aria-current="true"` : ""} tabindex="-1" data-lp-head="${esc(e.key)}">${lpDotHtml(e.key)}<span class="hv-rn">${esc(e.name)}</span><span class="hv-rs">${esc(lpHeadWords(e))}</span>${lpIsClosed(e.loop) ? "" : lpPinBtnHtml(e.loop)}</div>`; };
  const findHtml = `<input class="hv-find" data-text="hv-loop-find" placeholder="Find a loop…" aria-label="Find a loop" spellcheck="false" autocomplete="off" value="${esc(draft("hv-loop-find").text || "")}"/>`;
  const menuHtml = open ? `<div class="hv-menu" role="menu">${findHtml}${found.map(rowHtml).join("") || `<div class="hv-none">${(loopsList || []).length ? "No loop matches." : "No loops yet."}</div>`}<div class="hv-sep"></div><button class="hv-row" role="menuitem" data-lp-head-new>New loop…</button></div>` : "";
  const carHtml = `<svg class="hv-car" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M6 9l6 6 6-6"/></svg>`;
  const loose = lpPicked && !pins.some((l) => l.id === lpPicked) ? by.get(lpPicked) : null;
  const main = `<span class="hv-wrap"><button class="hchip hv-chip hv-open${loose ? " hot" : ""}" data-hv-menu="loops" aria-label="Loops${loose ? `, ${esc(loose.name)}` : ""}" aria-expanded="${open ? "true" : "false"}">${loose ? `${lpDotHtml(loose.key)}<span class="hv-cn">${esc(loose.name)}</span>` : "Loops"}${carHtml}</button>${menuHtml}</span>`;
  return `${main}${pins.map(chipHtml).join("")}`;
}
/** Loop `key` open in the Loops view, as a click on its row in the list does. */
function lpHeadOpen(key) {
  hvMenu = "";
  delete drafts["hv-loop-find"];
  lpvSessSid = null;
  if (lpPicked !== key) lpPick(key);
  renderMain();
}
/** A click in the Loops area of the top bar (headViewClick): a chip or menu row opens its loop; New loop… the ask. A
 *  pin is loops/clicks.js's. True when it took it. */
function lpHeadClick(t) {
  if (t.closest("[data-lp-pin]") || !t.closest(".top")) return false;
  const el = t.closest("[data-lp-head], [data-lp-head-new]");
  if (!el) return false;
  if ("lpHeadNew" in el.dataset) { hvMenu = ""; delete drafts["hv-loop-find"]; lpAskOpen(); return true; }
  lpHeadOpen(el.dataset.lpHead);
  return true;
}
/** The Loops menu's keys: ↑ ↓ move the lit row, Enter opens its loop. True when it took the key. */
function lpHeadKey(e) {
  const found = lpHeadFound(), n = found.length;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") { if (n) hvAt = (Math.min(hvAt, n - 1) + (e.key === "ArrowDown" ? 1 : n - 1)) % n; renderMain(); return true; }
  if (e.key === "Enter") { const f = found[Math.min(hvAt, n - 1)]; if (f) lpHeadOpen(f.key); return true; }
  return false;
}

// ---------- the list: Pinned above the rest ----------

/** The list's Pinned group (above its rule, as the Desk's lead is above its sessions): its heading and the pinned
 *  loops' rows, drawn by `rowHtml`; "" with none pinned. */
function lpvPinnedHtml(list, rowHtml) {
  const pinned = list.filter((e) => lpShowsPinned(e.loop)).sort((a, b) => a.loop.pinned_ms - b.loop.pinned_ms);
  return pinned.length ? `<div class="lpv-pins"><div class="dkn-mg dk-gh"><b>Pinned</b> <span class="n">${pinned.length}</span></div>${pinned.map((e) => rowHtml(e, lpGroupOf(e))).join("")}</div>` : "";
}
