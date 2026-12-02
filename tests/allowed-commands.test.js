// Run: node tests/allowed-commands.test.js  (the project's allowed commands, .claude/settings.json, #1272)
// Sessions should build, test and read without an Allow prompt, and be asked only for deletes, pushes and releases.
// Each part of a chain is checked on its own, as Claude Code does: one unlisted part makes the whole command ask.
const assert = require("assert");
const fs = require("fs");

const settings = JSON.parse(fs.readFileSync(__dirname + "/../.claude/settings.json", "utf8"));
const rules = settings.permissions.allow.filter((r) => r.startsWith("Bash(")).map((r) => r.slice(5, -1));

// A rule "X *" matches X alone or X followed by arguments; any other * matches anything; else the command exactly.
function ruleMatches(rule, part) {
  if (rule.endsWith(" *")) {
    const head = rule.slice(0, -2);
    if (part === head || part.startsWith(head + " ")) return true;
  }
  const re = new RegExp("^" + rule.split("*").map((s) => s.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*") + "$");
  return re.test(part);
}
const parts = (cmd) => cmd.split(/&&|\|\||;|\|/).map((p) => p.trim()).filter(Boolean);
const allowed = (cmd) => parts(cmd).every((p) => rules.some((r) => ruleMatches(r, p)));

// ---- everyday building, testing and reading runs without a prompt ----
const everyday = [
  "cargo build --features ext",
  "cargo check --message-format short",
  "cargo test --lib desk:: 2>&1 | tail -20",
  "cargo clippy --all-targets",
  "cargo run -q -p xtask -- check",
  "tests/run.sh unit",
  "tests/run.sh",
  "node tests/diff.test.js",
  "node --test tests/allowed-commands.test.js",
  "node scripts/check-window.mjs",
  "npx playwright test -c tests/ui/playwright.config.mjs desk --reporter=line",
  "scripts/check-private-words.sh",
  "git status --short",
  "git status",
  "git diff --cached --stat",
  "git log --oneline -5 --grep=#1272",
  "git show --stat HEAD",
  "git fetch -q origin",
  "git rev-list --count origin/main..main",
  "git archive HEAD ui tests",
  "git worktree list",
  "git add src-tauri/src/desk/mod.rs",
  "git commit -m message",
  "cd src-tauri",
  "grep -rn Allow ui",
  "rg handed_words src-tauri/src",
  "sed -n 1,40p src-tauri/src/desk/mod.rs",
  "cat package.json",
  "head -20 docs/dev/e2e.md",
  "ls -la .claude",
  "wc -l ui/desk/lead.js",
  "mkdir -p work/shots",
  "ps -p 123 -o pid,etime,command",
  "pgrep -x cue",
  "jq .permissions .claude/settings.json",
  "sqlite3 -readonly cue.db .tables",
  "gh run list --limit 5",
  "cargo test --lib 2>&1 | grep -E 'test result' | tail -3",
];
for (const cmd of everyday) assert.ok(allowed(cmd), `should run without an Allow prompt: ${cmd}`);

// ---- deletes, pushes and releases still ask ----
const mustAsk = [
  "rm -rf target",
  "rm work/x.patch",
  "git push origin main",
  "git push",
  "git push --tags",
  "git tag v1.0.0",
  "git reset --hard origin/main",
  "git clean -fdx",
  "git branch -D old",
  "git worktree remove .claude/worktrees/desk-1",
  "git update-ref -d refs/heads/main",
  "git checkout -- ui/desk/lead.js",
  "git restore ui/desk/lead.js",
  "scripts/release.sh 1.0.0 notes --publish",
  "scripts/release-next.sh",
  "./install.sh --app",
  "npm publish",
  "gh release create v1.0.0",
  "gh release delete v1.0.0",
  "find . -name '*.tmp' -delete",
  "xargs rm",
  "mv ui/a.js ui/b.js",
  "sed -i '' s/a/b/ ui/a.js",
  "kill 123",
  "pkill -f cue",
  // a chain is checked part by part: one delete or push in it makes it ask
  "cargo build && rm -rf target",
  "git status; git push origin main",
  "tests/run.sh unit | xargs rm",
];
for (const cmd of mustAsk) assert.ok(!allowed(cmd), `must still ask before: ${cmd}`);

// ---- push is explicitly kept as an ask, and no allow rule names a deleting, pushing or releasing command ----
assert.ok(settings.permissions.ask.includes("Bash(git push *)"), "git push stays an ask");
for (const r of rules) {
  assert.ok(!/^(rm|rmdir|mv|kill|pkill|killall|sudo|xargs|find|awk|perl|bash|sh|zsh|eval|env|node -e|python3 -c)\b/.test(r) || r === "python3 *",
    `allow rule runs something that can delete or run anything: ${r}`);
  assert.ok(!/push|release[-.]|release (create|delete|upload|edit)|publish|install\.sh|git tag|reset|clean|update-ref|worktree (add|remove)|sed -i/.test(r), `allow rule pushes, releases or rewrites: ${r}`);
}

console.log(`allowed commands: ${everyday.length} everyday commands run, ${mustAsk.length} deletes/pushes/releases still ask`);
