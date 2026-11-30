// Cue UI app — Back and Forward across the window, the Mac way (#998): ⌘[ and ⌘], Go ▸ Back / Forward in the menu
// bar (startup/window.rs: "go-back" / "go-forward"), a two-finger swipe on the trackpad (the web view's own back and
// forward gesture, turned on there) and a mouse's back and forward buttons, all through one history of places.
//
// A place is the view and what's open in it: the Board's session (or a lead's crew page), the Desk picked with its
// item, session or lead's chat, the file open in Read, an add-on view's own (core/addon.js addOn.place / goPlace).
// Each is an entry in the web view's history (history.pushState), so the swipe and the keys walk the same list.
// Places are noted after each draw: one you went to (within a moment of a click or a key) is a new entry, at most one
// per click or key; one that changed by itself (a session went away, the Desk closed an item that was dropped) only
// updates the entry you're on, so Back never stops on a place nobody went to.
// Not while you type: ⌘[ / ⌘] in a box with words in it are the box's (an empty box with the cursor isn't typing).

const GO_INPUT_MS = 3000;  // a place reached this long after a click or a key counts as gone to
let goInputAt = 0;         // the last click or key
let goPushedAt = -1;       // the click or key the last new entry came from (one entry per click or key)
let goN = 0;               // the entry you're on (its history.state.n)
let goTop = 0;             // the last entry there is (Forward goes up to it)
let goKey = "";            // the place you're on, as a key
let goRestoring = 0;       // a place being put back: draws meanwhile don't note anything
const goPlaces = new Map(); // entry n → its place, as last seen (the web view's history can't be read back)
// Opened again (the window's files reloaded): on the entry it was on; what's past it isn't known, so Forward waits.
if (history.state?.cue) goN = goTop = history.state.n;
/** Entry `n` is `p`, in the web view's history (`push`: a new one, Forward's entries dropped) and here. */
function goPut(p, push = false) {
  const s = { cue: 1, n: goN, place: p };
  try { push ? history.pushState(s, "") : history.replaceState(s, ""); } catch {}
  goPlaces.set(goN, p);
  if (push) for (const n of [...goPlaces.keys()]) if (n > goN) goPlaces.delete(n);
}
for (const t of ["pointerdown", "keydown"]) addEventListener(t, () => { goInputAt = Date.now(); }, true);

/** Where the window is now. Only what names the place: no scroll, no drafts, nothing that changes by itself. */
function goPlace() {
  const p = { view };
  if (typeof crewPageSid !== "undefined" && crewPageSid && view === crewPageFrom) p.crew = { sid: crewPageSid, back: crewPageBack };
  if (view === "board" && !p.crew) p.sid = active?.sid || null;
  if (view === "desk") {
    const o = deskOpen && deskOpen.project === deskSelection() ? deskOpen : null;
    p.desk = { sel: deskSelection(), tab: o ? "" : deskTab, open: o && { kind: o.kind, id: o.id, sid: o.sid, lead: o.lead, agent: o.agent, key: o.key } };
    if (o?.from) p.desk.from = o.from;
  }
  if (view === "read") p.read = readDoc ? { path: readDoc.path, sid: readDoc.sid || null, from: readDoc.from || "" } : null;
  try { const a = addOn.place?.(view); if (a != null) p.addon = a; } catch (e) { console.error(e); }
  return p;
}
/** A place's key: what tells two places apart (a chat's way back, `from`, doesn't). */
const goKeyOf = (p) => JSON.stringify(p, (k, v) => (k === "from" || k === "back" ? undefined : v));

/** After a draw: the place noted, as a new entry when you went there, else on the entry you're on. */
function goNote() {
  if (goRestoring) return;
  const p = goPlace(), key = goKeyOf(p);
  if (key === goKey) return;
  goKey = key;
  // Read with no file open is no place of its own: the file then opened there takes its entry.
  const was = goPlaces.get(goN), bare = was?.view === "read" && !was.read && p.view === "read";
  const went = !bare && Date.now() - goInputAt < GO_INPUT_MS && goPushedAt !== goInputAt && history.state?.cue;
  if (went) { goPushedAt = goInputAt; goTop = ++goN; }
  goPut(p, went);
  // Read's ‹ was drawn before this entry was made: it names the entry before this one now.
  const rb = went && document.querySelector("[data-read-back]");
  if (rb && typeof readBackName === "function") rb.innerHTML = `<span class="bg-back-ch">‹</span>${esc(readBackName())}`;
}

/** Back (-1) or Forward (+1): the web view's history steps, and its popstate puts the place back. Nothing past
 *  either end: the first entry is the window's own start, never a page before it. */
function goStep(d) {
  if (d < 0 ? goN <= 0 : goN >= goTop) return false;
  history.go(d);
  return true;
}
const goCan = (d) => (d < 0 ? goN > 0 : goN < goTop);

/** Place `p` back, as you left it. What's gone since (a session ended, an item dropped) falls back to what's
 *  nearest: the Board without it, the Desk's lead's chat. */
function goApply(p) {
  goRestoring++;
  try { goSet(p); } catch (e) { console.error(e); }
  if (p.read && p.read.path !== readDoc?.path) {
    // Read's file comes from disk: the draws till it's there note nothing.
    return readOpen(p.read.path, p.read.sid, null, p.read.from).finally(() => { goRestoring--; goSettle(); });
  }
  try { renderMain(); } finally { goRestoring--; }
  goSettle();
}
/** The window's state set to place `p` (goApply draws it). */
function goSet(p) {
  sheet = lightbox = menuFor = redirectFor = null;
  if (typeof btwFor !== "undefined") btwFor = null;
  if (typeof crewPageSid !== "undefined" && crewPageSid && !p.crew) { crewPageSet(null); crewPageFrom = "board"; }
  view = p.view;
  if (p.crew && sessionOf(p.crew.sid)) {
    if (active?.sid !== p.crew.sid) active = { id: null, sid: p.crew.sid };
    crewPageOpen(p.crew.sid, p.view, p.crew.back || "the board");
  } else if (p.view === "board" && p.sid !== undefined) {
    // The Board's session, without the cursor going to its box (setActive's): the next ⌘[ / ⌘] is still yours.
    if (p.sid && recordOf(p.sid)) {
      const card = state.items.find((i) => i.session_id === p.sid);
      active = { id: card?.id || null, sid: p.sid };
      followProject(p.sid);
      seenSession(p.sid);
      loadSteps(p.sid);
    }
  }
  if (p.desk) {
    if (p.desk.sel !== deskSelection()) deskSelect(p.desk.sel);
    const o = p.desk.open;
    if (o && (o.kind !== "item" || deskItem(p.desk.sel, o.id))) {
      if (o.kind === "item") deskSeeItem(o.id);
      deskOpen = Object.fromEntries(Object.entries({ ...o, from: p.desk.from, project: deskSelection() }).filter(([, v]) => v != null));
    } else { deskOpen = null; deskChatEnd = true; }
    deskTab = p.desk.tab || deskTab;
    deskDropArm = deskGiveFor = null;
  }
  try { addOn.goPlace?.(p.view, p.addon); } catch (e) { console.error(e); }
}
/** After a place is back: the entry you're on takes the place as it came out. */
function goSettle() {
  const p = goPlace();
  goKey = goKeyOf(p);
  goPut(p);
}

addEventListener("popstate", (e) => {
  const s = e.state;
  if (!s?.cue) return;
  goN = s.n;
  if (goN > goTop) goTop = goN;
  goPlaces.set(goN, s.place);
  goApply(s.place);
});

/** In a box with words in it (or an input method composing): ⌘[ / ⌘] are the box's. An empty box isn't typing. */
function goTyping(e) {
  const t = e?.target instanceof Element ? e.target : document.activeElement;
  if (!t || t.closest?.(".term-host, .pip")) return false;
  if (e?.isComposing) return true;
  if (t.isContentEditable) return true;
  return t.matches?.("input, textarea") && !!t.value;
}
/** ⌘[ Back, ⌘] Forward (from anywhere, an empty box too); kept from the menu's own copy of them while you type. */
function keyGo(e) {
  if (!(e.metaKey && !e.shiftKey && !e.altKey && !e.ctrlKey) || (e.key !== "[" && e.key !== "]" && e.code !== "BracketLeft" && e.code !== "BracketRight")) return false;
  e.preventDefault();
  if (!goTyping(e)) goStep(e.key === "[" || e.code === "BracketLeft" ? -1 : 1);
  return true;
}
KEY_STEPS.unshift(keyGo);
// A mouse's back and forward buttons (4 and 5).
addEventListener("mouseup", (e) => { if (e.button === 3 || e.button === 4) { e.preventDefault(); goStep(e.button === 3 ? -1 : 1); } }, true);
addEventListener("mousedown", (e) => { if (e.button === 3 || e.button === 4) e.preventDefault(); }, true);

/** What Back would go to, as a few words ("Board", "host chat", "#998"), or "" when there's nothing to go back to.
 *  Read's ‹ names it. */
function goBackName() {
  if (!goCan(-1)) return "";
  const p = goPlaces.get(goN - 1);
  if (!p) return "Back";
  if (p.crew) return `${nameOf(p.crew.sid, sessionOf(p.crew.sid)?.project)} crew`;
  if (p.view === "board") return p.sid && recordOf(p.sid) ? `${nameOf(p.sid, recordOf(p.sid).project)} chat` : "Board";
  if (p.view === "desk") {
    const o = p.desk?.open;
    if (o?.kind === "item") return `#${o.id}`;
    if (o?.sid && recordOf(o.sid)) return nameOf(o.sid, recordOf(o.sid).project);
    return "Desk";
  }
  if (p.view === "read") return p.read ? readName(p.read.path) : "Read";
  const v = addOn.views.find((x) => x.id === p.view);
  if (v) return String(v.label()).replace(/<[^>]*>/g, "").trim() || "Back";
  return p.view[0].toUpperCase() + p.view.slice(1);
}
// The menu bar's Go ▸ Back / Forward: chosen there, it goes (a click on the menu is yours, a box or not).
window.__TAURI__?.event?.listen("go-back", () => goStep(-1));
window.__TAURI__?.event?.listen("go-forward", () => goStep(1));
