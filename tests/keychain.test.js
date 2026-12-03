// Run: node tests/keychain.test.js
// No test, and nothing a test runs, may change your real Keychain: add or delete an item, save notarytool
// credentials, make, delete, lock or re-order keychains, or reach into ~/Library/Keychains. This reads the test code
// and the app's code and fails, by file and line, on anything that could, except the few places listed in ALLOWED
// with why each is safe. It reads source only: it never opens a keychain.
//
// (A notarytool profile once seemed to be deleted by the tests, three days running. Nothing deleted it: it had been
// saved where macOS locks it with the screen. docs/dev/releasing.md says how it's saved now. This check keeps the
// other explanation impossible.)
const assert = require("assert");
const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..");
const ME = "tests/keychain.test.js";

// What changes a keychain, or reaches the real one.
const RULES = [
  [/\bsecurity\s+(add|delete|import|create|lock|unlock|set)-[a-z-]+/, "a `security` command that changes a keychain"],
  [/\bsecurity\s+(default|list|login)-keychains?\s+(-d\s+\S+\s+)?-s\b/, "a `security` command that re-orders your keychains"],
  [/\bnotarytool\s+store-credentials\b/, "saving notarytool credentials"],
  [/Library\/Keychains/, "your Keychains folder"],
  [/\b(set|delete)_generic_password\b|\bSecItem(Add|Update|Delete)\b|\bSecKeychain(ItemDelete|Delete)\b/, "a Keychain write from code"],
];

// file → [what the line must contain, why it's safe]. A line of that file with none of its entries still fails.
const ALLOWED = {
  // The app's own key for a cue-host: only the installed Cue (never a test build, never a Cue with CUE_HOME set).
  "src-tauri/src/hosted/host_key.rs": [["set_generic_password(SERVICE, name", "guarded by in_keychain()"]],
  // Opt-in, never part of a test run: the real `claude` signs in from your keychain, linked into its scratch home.
  "tests/real/loops.mjs": [['fs.symlinkSync(path.join(process.env.HOME, "Library/Keychains")', "a link, read by claude's own sign-in"]],
  // The release script against stand-ins: `security` and `xcrun` there are stubs, HOME a folder of the test's own.
  "tests/release/gates.test.sh": [["$WORK/home/Library/Keychains/login.keychain-db", "the test's own folder, never opened"]],
};

const SKIP_DIRS = new Set(["node_modules", "target", "gen", "dist", "baseline", "test-results", "binaries"]);
const TEXT = /\.(rs|js|mjs|cjs|ts|sh|py|json|toml|html|swift|map)$/;

function files(dir, out = []) {
  for (const e of fs.readdirSync(path.join(root, dir), { withFileTypes: true })) {
    const rel = `${dir}/${e.name}`;
    if (e.isSymbolicLink()) continue;
    if (e.isDirectory()) { if (!SKIP_DIRS.has(e.name)) files(rel, out); } else if (TEXT.test(e.name)) out.push(rel);
  }
  return out;
}

const found = [];
for (const file of [...files("tests"), ...files("src-tauri/src"), ...files("src-tauri/xtask"), ...files("src-tauri/tests")]) {
  if (file === ME) continue;
  const lines = fs.readFileSync(path.join(root, file), "utf8").split("\n");
  lines.forEach((line, i) => {
    for (const [re, what] of RULES) {
      if (!re.test(line)) continue;
      if ((ALLOWED[file] || []).some(([has]) => line.includes(has))) continue;
      found.push(`${file}:${i + 1}: ${what}: ${line.trim().slice(0, 140)}`);
    }
  });
}
assert.deepStrictEqual(found, [], `these could change your real Keychain (use a throwaway keychain in a folder of the test's own, or list why it's safe in ALLOWED):\n${found.join("\n")}`);

// The app's one Keychain write stays out of every test: not in a test build, not in a Cue with a folder of its own.
const hostKey = fs.readFileSync(path.join(root, "src-tauri/src/hosted/host_key.rs"), "utf8");
assert.match(hostKey, /fn in_keychain\(\) -> bool \{\s*cfg!\(target_os = "macos"\) && !cfg!\(test\) && std::env::var_os\("CUE_HOME"\)\.is_none\(\)\s*\}/,
  "host_key.rs: in_keychain() must stay false in tests and for a Cue with CUE_HOME set");
for (const call of hostKey.match(/security_framework::passwords::\w+/g) || []) {
  assert.ok(["security_framework::passwords::get_generic_password", "security_framework::passwords::set_generic_password"].includes(call), `host_key.rs: ${call} isn't one of the two guarded calls`);
}
assert.strictEqual((hostKey.match(/if in_keychain\(\)/g) || []).length, (hostKey.match(/security_framework::passwords::/g) || []).length,
  "host_key.rs: every Keychain call sits under its own `if in_keychain()`");

// The rules themselves catch what they're for.
for (const bad of ["security delete-generic-password -s x", "security add-generic-password -s x -w y", "security delete-keychain a", "security create-keychain -p p a",
  "security list-keychains -d user -s a", "security default-keychain -s a", "xcrun notarytool store-credentials p", 'join(home, "Library/Keychains")', "SecItemDelete(q)", "delete_generic_password(a, b)"]) {
  assert.ok(RULES.some(([re]) => re.test(bad)), `no rule catches: ${bad}`);
}
for (const fine of ["security find-identity -v -p codesigning", "security find-generic-password -s x -w", "xcrun notarytool history --keychain-profile p", "security list-keychains"]) {
  assert.ok(!RULES.some(([re]) => re.test(fine)), `a rule catches a read: ${fine}`);
}
console.log("keychain.test.js: ok");
