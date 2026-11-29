// The window's first frame in your theme (#1079): before the stylesheets paint, the page takes the light or dark and
// the Color you last had (kept here as the window drew them, since Settings only arrive with Cue's first state), so
// it never starts in Moss when you picked another. The start screen (index.html #start) sits on it with the Cue mark
// and a loader until the Desk is drawn, then fades out (startDone).

/** What the window looked like last: { mode, ph, pk } (ph/pk only with a Color other than Moss). */
const START_LOOK = "cue.startLook";
(() => {
  let k = null;
  try { k = JSON.parse(localStorage.getItem(START_LOOK) || "null"); } catch {}
  if (!k) return;
  const root = document.documentElement;
  if (k.mode === "light" || k.mode === "dark") root.dataset.theme = k.mode;
  if (Number.isFinite(k.ph) && Number.isFinite(k.pk)) {
    root.classList.add("proj-theme");
    root.style.setProperty("--ph", k.ph);
    root.style.setProperty("--pk", k.pk);
  }
})();

/** The look now, kept for the next launch: only when it changed (every draw asks). */
let startLookSaid = "";
function startLookKeep() {
  const root = document.documentElement;
  const on = root.classList.contains("proj-theme");
  const look = JSON.stringify({ mode: root.dataset.theme || "system", ...(on ? { ph: Number(root.style.getPropertyValue("--ph")), pk: Number(root.style.getPropertyValue("--pk")) } : {}) });
  if (look === startLookSaid) return;
  startLookSaid = look;
  try { localStorage.setItem(START_LOOK, look); } catch {}
}

/** The Desk is drawn (or the window's error is): the start screen fades out over 0.2 s (at once with Reduced motion). */
function startDone() {
  const el = document.getElementById("start");
  if (!el || el.classList.contains("gone")) return;
  el.classList.add("gone");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  setTimeout(() => el.remove(), still ? 0 : 250);
}
