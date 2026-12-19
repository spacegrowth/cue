// Run: node tests/desk_time_left.test.js  (time left on the Desk's Items rows and card, #1748, #1756: ui/desk/time_left.js;
// the estimates themselves are Cue's, desk/hub/core/time_left.rs, tested there)
const assert = require("assert");
const fs = require("fs");
const vm = require("vm");

const MIN = 60000, NOW = Date.UTC(2026, 10, 6, 17, 0, 0);
const desk = { items: [], left: {} };
const ctx = {
  esc: (s) => String(s ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"),
  now: () => NOW,
  deskFinishing: (i) => i.state === "finishing",
  deskLane: (i) => (i.state !== "finishing" ? "" : ["queued", "building"].includes(i.finish?.step) ? "install" : "landing"),
  deskOf: () => desk,
  clockAt: (ms) => { const d = new Date(ms); return `${d.getUTCHours() % 12 || 12}:${String(d.getUTCMinutes()).padStart(2, "0")}pm`; },
};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(__dirname + "/../ui/desk/time_left.js", "utf8").replace(/^(const|let) /gm, "var "), ctx);
/** Item `id` in `state` with Cue's estimate `l`; what its corner says. */
const says = (l, state = "working", finish) => {
  desk.left = { 1: l };
  const t = ctx.deskTimeLeft({ id: "1", project: "cue", state, finish });
  return t && `${t.big} ${t.small}`;
};

// At work within its usual time: the range Cue sent, from now, rounded outward (1 under 10 minutes, 5 under an hour, 15 after).
assert.equal(says({ look: "range", lo_at: NOW + 15.5 * MIN, hi_at: NOW + 34.5 * MIN }), "15–35 min left");
assert.equal(says({ look: "range", lo_at: NOW + 6.4 * MIN, hi_at: NOW + 43 * MIN }), "6–45 min left");
assert.equal(says({ look: "range", lo_at: NOW + 16 * MIN, hi_at: NOW + 160 * MIN }), "15 min–2h 45m left", "over an hour, in hours");
assert.equal(says({ look: "range", lo_at: NOW - MIN, hi_at: NOW + 8 * MIN }), "up to 8 min left", "its low end passed");
// Past it, worked out from the step it's on: about how long, always, never "running long".
assert.equal(says({ look: "about", at: NOW + 15 * MIN }), "~15 min left");
assert.equal(says({ look: "about", at: NOW + 75 * MIN }), "~1h 15m left");
assert.equal(says({ look: "about", at: NOW - 2 * MIN }), "~1 min left", "run out before Cue's next estimate: never under a minute");
// After its DONE: to installed.
assert.equal(says({ look: "after", at: NOW + 25 * MIN }, "finishing", { step: "queued" }), "~25 min to installed");
assert.equal(says({ look: "after", at: NOW + 31 * MIN }, "finishing", { step: "checking" }), "~31 min to installed");
// Nothing said without an estimate, or for what isn't moving on its own.
assert.equal(says(undefined), null);
assert.equal(says({ look: "about", at: NOW + 5 * MIN }, "needs_you"), null);
for (const t of ["Running long", "past"]) assert.ok(!fs.readFileSync(__dirname + "/../ui/desk/time_left.js", "utf8").includes(`"${t}`), `no "${t}" words`);

// The Desk's line: when the last one in is due.
desk.items = [{ id: "5", project: "cue", state: "working" }, { id: "4", project: "cue", state: "finishing", finish: { step: "queued" } }];
desk.left = { 5: { look: "about", at: NOW + 15 * MIN }, 4: { look: "after", at: NOW + 40 * MIN } };
assert.equal(ctx.deskTlDeskWords("cue"), "All in by ~5:40pm");
desk.items = [];
assert.equal(ctx.deskTlDeskWords("cue"), "", "nothing under way: nothing said");
assert.equal(ctx.deskTlDeskHtml("cue"), "", "and no empty box in the head");

// The corner's HTML: one line, and what the minute's tick needs to find it again.
desk.left = { 1: { look: "about", at: NOW + 15 * MIN } };
assert.equal(ctx.deskTlRowHtml({ id: "1", project: "cue", state: "working" }), '<span class="dkn-tl left" data-tl-item="1" data-tl-project="cue"><b>~15 min</b><span> left</span></span>');
assert.equal(ctx.deskTlRowHtml(null), "");
console.log("desk_time_left: ok");
