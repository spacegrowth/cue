// Desk settings' Limits (#1551, desk/lands_limits.rs): the numbers Cue waits or stops on for this Desk, each its own:
// the free disk a machine needs for a new session, how long a queued item waits for its session, the size from which
// a session whose cache ran out takes no new work, how long a quiet session takes to count as stuck, the run of every
// test's quiet wait and its time on another machine, and when the shared build files are cleared. Each starts at the
// value Cue always had, saved at once with Undo as the other rows are. Rows come from the Desk's `lands.limits`.

/** The Desk's limits rows: [{ key, label, unit, default, min, max, by, help }]. */
const ldLimits = (m) => ldfL(m)?.limits || [];
/** Row `key`'s range, for − and +. */
const ldLimitRange = (m, key) => ldLimits(m).find((x) => x.key === key) || null;
/** A value with its unit, as the row says it: "10 GB", "20 minutes", "200k". */
const ldLimitSaid = (x, n) => (x.unit === "k" ? `${n}k` : x.unit === "minutes" && n === 1 ? "1 minute" : `${n} ${x.unit}`);
/** How many limits differ from their usual value. */
const ldLimitsChanged = (m) => ldLimits(m).filter((x) => (m.set[x.key] ?? x.default) !== x.default).length;

/** The Limits pane (lands.js landsPaneHtml). */
function landsLimits(a) {
  const xs = ldLimits(a);
  if (!xs.length) return `<div class="ld-q"><div class="ld-hint">This Cue has no limits to change.</div></div>`;
  const rowHtml = (x) => {
    const n = a.set[x.key] ?? x.default, usual = n === x.default ? "" : ` (usually ${ldLimitSaid(x, x.default)})`;
    const unit = x.unit === "k" ? "k tokens" : x.unit === "minutes" && n === 1 ? "minute" : x.unit;
    return ldfRow(x.label, ldfNum(a, x.key, "", `${unit}${usual}`, x.by), x.help, "", ` data-ld-key="${esc(x.key)}"${landsLitHtml(x.key)}`);
  };
  return `<div data-ld-sec="limits">${xs.map(rowHtml).join("")}</div><div class="ld-hint ld-tabnote">The Desk's lead is told the values it works by.</div>`;
}
