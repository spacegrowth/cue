// Run: node tests/desk_time_left.test.js  (time left on the Desk's rows and its Items card, #1748: ui/desk/time_left.js)
const assert = require("assert");
const fs = require("fs");
const vm = require("vm");

const MIN = 60000, NOW = Date.UTC(2026, 10, 6, 17, 0, 0);
const items = [];
const ctx = {
  esc: (s) => String(s ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;"),
  now: () => NOW,
  deskMs: (s) => (s ? s * 1000 : 0),
  // The pieces of desk.js / progress.js it reads, as they read an item.
  deskProgStamps: (i) => [0, 1, 2, 3, 4, 5].map((k) => +(i.steps || [])[k] || 0),
  deskFinishing: (i) => i.state === "finishing",
  deskLane: (i) => (i.state !== "finishing" ? "" : ["queued", "building"].includes(i.finish?.step) ? "install" : "landing"),
  deskOf: () => ({ items }),
  clockAt: (ms) => { const d = new Date(ms); return `${d.getUTCHours() % 12 || 12}:${String(d.getUTCMinutes()).padStart(2, "0")}pm`; },
};
vm.createContext(ctx);
vm.runInContext(fs.readFileSync(__dirname + "/../ui/desk/time_left.js", "utf8").replace(/^(const|let) /gm, "var "), ctx);
const left = (i) => { const t = ctx.deskTimeLeft(i); return t && `${t.look}: ${t.big} / ${t.small}`; };
const working = (kind, minsAgo, more = {}) => ({ id: "1", kind, title: "A fix", state: "working", steps: [NOW - minsAgo * MIN], ...more });

// At work: its kind's usual range less the time so far, rounded outward (to 5 minutes from 10 up).
assert.equal(left(working("feature", 1)), "left: 15–50 min / left", "a feature 1 minute in: 16–51 less 1");
assert.equal(left(working("bug", 4)), "left: 5–40 min / left", "a bug 4 minutes in: 9–42 less 4");
assert.equal(left(working("task", 20)), "left: up to 115 min / left", "a task past its low end says up to");
assert.equal(left({ ...working("task", 2), title: "Mocks: time left" }), "left: 2–8 min / left", "mocks have their own range");
// Past the top of its range: running long, in amber, and by how much the range was.
assert.equal(left(working("feature", 60)), "long: Running long / past 51m");
assert.equal(left(working("task", 140)), "long: Running long / past 2h 15m");
// A later round counts from when it went back to building, not from when it was first picked up.
assert.equal(left(working("bug", 90, { backs: [{}], steps: [NOW - 90 * MIN, NOW - MIN] })), "left: 8–45 min / left");
// No step times kept: from when it was made.
assert.equal(left({ id: "1", kind: "bug", state: "working", created: (NOW - 4 * MIN) / 1000 }), "left: 5–40 min / left");

// After its DONE: a countdown to installed (2 to land, 30 to install), then running long past 37 minutes.
const done = (minsAgo, step = "queued") => ({ id: "2", kind: "bug", state: "finishing", finish: { step }, steps: [1, 1, 1, NOW - minsAgo * MIN] });
assert.equal(left(done(7)), "after: ~25 min / to installed");
assert.equal(left(done(1, "checking")), "after: ~31 min / to installed");
assert.equal(left(done(33)), "after: ~1 min / to installed", "never under a minute");
assert.equal(left(done(40)), "long: Running long / past 37m");

// Nothing said for what isn't moving on its own: waiting on you, queued, paused, ready to check.
for (const state of ["needs_you", "queued", "paused", "to_check", "done"]) assert.equal(ctx.deskTimeLeft({ id: "3", state, steps: [NOW] }), null, state);

// The Desk's line: when the slowest one with a range ends, and the ones running long by number.
items.push(working("feature", 1, { id: "5" }), { ...done(7), id: "4" }, working("feature", 60, { id: "3" }));
assert.equal(ctx.deskTlDeskWords("cue"), "All in by ~5:50pm · #3 long");
items.splice(0, 2);
assert.equal(ctx.deskTlDeskWords("cue"), "#3 running long", "only long ones: no time to give");
items.length = 0;
assert.equal(ctx.deskTlDeskWords("cue"), "", "nothing under way: nothing said");
assert.match(ctx.deskTlDeskHtml("cue"), / hidden>/);

// The corner's HTML: its look as a class, the two lines, and what the minute's tick needs to find it again.
assert.equal(ctx.deskTlRowHtml({ ...working("bug", 4), project: "cue" }), '<span class="dkn-tl left" data-tl-item="1" data-tl-project="cue"><b>5–40 min</b><span>left</span></span>');
assert.equal(ctx.deskTlRowHtml(null), "");
console.log("desk_time_left: ok");
