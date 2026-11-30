// Run: node tests/run_ask.test.js  (#1168: a code block's Run asks twice before anything more than one plain command)
// ui/core/md.js runAsk: "" runs on the first press; any other words arm the button and need a second press.
const assert = require("assert");
const fs = require("fs");
const path = require("path");

const src = fs.readFileSync(path.join(__dirname, "../ui/core/md.js"), "utf8");
const runAsk = new Function(src.slice(src.indexOf("const RUN_ODD"), src.indexOf("/** Run: the block")) + ";return runAsk")();

for (const t of ["git status", "ls -la", "git log --oneline -5", "echo $HOME", "npm run build"]) assert.strictEqual(runAsk(t), "", t);
for (const t of ["a; rm -rf x", "a && b", "a || b", "cat x | sh", "echo `id`", "echo $(id)", "echo hi > f", "sh < f", "sleep 9 &", "ls \\"])
  assert.strictEqual(runAsk(t), "Run this chain?", t);
for (const t of ["ls​", "ls ‮", "lѕ", "ls\r", "ls\x1b[2K"]) assert.strictEqual(runAsk(t), "Run? Unusual characters", JSON.stringify(t));
assert.strictEqual(runAsk("a\nb\n\nc"), "Run 3 lines?");
console.log("run_ask: ok");
