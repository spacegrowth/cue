// Run: node tests/rules.test.js
// docs/rules/README.md holds the rules for behaviour that kept flipping, each with the tests that pin it (#1382). This
// checks every test it names still exists where it says, so a rule can't lose its test without the page changing too:
// a Rust test as `fn <name>(` in its file, a window test by its name's words in its spec. Every rule names at least one.
const assert = require("assert");
const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..");
const page = fs.readFileSync(path.join(root, "docs/rules/README.md"), "utf8");

const rules = page.split(/^## (?=\d+\. )/m).slice(1);
assert.ok(rules.length >= 7, `docs/rules/README.md lists its rules as "## 1. …": found ${rules.length}`);

const missing = [];
let named = 0;
for (const rule of rules) {
  const title = rule.split("\n")[0];
  const tests = [...rule.matchAll(/^- `([^`]+)` · `([^`]+)`$/gm)];
  if (!tests.length) missing.push(`${title}: names no test`);
  for (const [, file, name] of tests) {
    named++;
    const at = path.join(root, file);
    if (!fs.existsSync(at)) { missing.push(`${title}: ${file} is gone`); continue; }
    const src = fs.readFileSync(at, "utf8");
    const found = file.endsWith(".rs") ? new RegExp(`\\bfn ${name}\\(`).test(src) : src.includes(name);
    if (!found) missing.push(`${title}: ${file} has no test "${name}"`);
  }
}
assert.deepStrictEqual(missing, [], `docs/rules/README.md names tests that don't exist:\n  ${missing.join("\n  ")}`);
console.log(`rules: ${rules.length} rules, ${named} tests, all there`);
