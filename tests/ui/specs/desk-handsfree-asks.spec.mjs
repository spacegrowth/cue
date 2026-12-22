// Hands-free answers permission prompts by voice (#1918, chat/handsfree_asks.js). With the headset on, every prompt
// waiting on you (Claude Code's, Pi's and Codex's, a crew member's, a step Ask me before held) is read aloud in a few
// plain words ending "Allow?"; "allow" answers it as its Allow button does, "deny" or "no" as its Deny button does,
// anything else (or nothing) leaves it on screen. One spec per kind of prompt, then deny, an unclear answer, silence,
// two prompts, answered on screen meanwhile, and read only (which never reads them).
import { test, expect, openDesk } from "./cue.mjs";

const hear = (page, p) => page.evaluate((p) => onDictation(p), p);
const T = Date.parse("2026-11-01T12:00:00Z");

/** Settings → Voice → Hands-free with the Desk lead on, then the headset tapped: it listens. */
async function headsetOn(page, cue) {
  await cue.open("desk");
  await openDesk(page);
  await page.keyboard.press("Meta+,");
  await page.locator('[data-act="set-tab"][data-tab="voice"]').click();
  await page.locator('[data-set="voice.hands_free"]').click();
  await page.keyboard.press("Escape");
  const hf = page.locator(".field-lead [data-hf]");
  await hf.click();
  await expect(hf).toContainText("Listening");
  return hf;
}
/** Sessions on other agents, as the Desk's sessions are: "Bug 12" on Pi, "Bug 14" on Codex, "Bug 16" on Claude Code. */
const addSessions = (cue) => cue.change((st) => {
  const like = st.sessions.find((s) => s.session_id === "host");
  for (const [sid, name, harness] of [["pi-1", "Bug 12", "pi"], ["cx-1", "Bug 14", "codex"], ["cc-1", "Bug 16", "claude"]]) {
    st.sessions.push({ ...like, session_id: sid, name, harness, state: "deciding", doing: "", thread: [] });
  }
});
/** A permission card from session `sid`, as the hub makes one. */
const ask = (cue, card) => cue.change((st, c) => {
  st.items.push({ kind: "permission", status: "pending", project: "cue", suggestions: [], created_ms: c.T, thread: [], tool_input: {}, ...c.card });
}, { card, T });
/** Everything said since `from` (each sentence), and every sentence ended so the reading moves on, to its end. */
async function sayAll(page) {
  await expect.poll(() => page.evaluate(() => !!listening)).toBe(true);
  return page.evaluate(() => { const said = []; let n = 0; while (listening && n++ < 20) { said.push(listenUtter?.text); listenUtter.onend(); } return said.join(" "); });
}
/** The prompt read in full and the mic on for the answer ("Allow?" on the headset). */
async function readOut(page, hf) {
  const said = await sayAll(page);
  await expect(hf).toContainText("Allow?");
  return said;
}

// Every kind of permission prompt Cue shows, what hands-free says of it, and that "allow" answers it as Allow does.
const KINDS = [
  // Claude Code
  ["Claude Code: a command with its reason", { id: "k1", session_id: "cc-1", harness: "claude", tool_name: "Bash", tool_input: { command: "cargo test -q --lib", description: "Run the tests" } }, "Bug 16 wants to run the tests. Allow?"],
  ["Claude Code: a command with no reason", { id: "k2", session_id: "cc-1", harness: "claude", tool_name: "Bash", tool_input: { command: "NODE_ENV=test /usr/local/bin/node scripts/build.mjs --fast && echo ok" } }, "Bug 16 wants to run node build. Allow?"],
  ["Claude Code: an edit", { id: "k3", session_id: "cc-1", harness: "claude", tool_name: "Edit", tool_input: { file_path: "/x/cue/ui/chat/listen.js", old_string: "a", new_string: "b" } }, "Bug 16 wants to edit listen. Allow?"],
  ["Claude Code: several edits", { id: "k4", session_id: "cc-1", harness: "claude", tool_name: "MultiEdit", tool_input: { file_path: "/x/cue/README.md", edits: [] } }, "Bug 16 wants to edit README. Allow?"],
  ["Claude Code: a new file", { id: "k5", session_id: "cc-1", harness: "claude", tool_name: "Write", tool_input: { file_path: "/x/cue/docs/plan.md", content: "…" } }, "Bug 16 wants to write plan. Allow?"],
  ["Claude Code: a notebook", { id: "k6", session_id: "cc-1", harness: "claude", tool_name: "NotebookEdit", tool_input: { notebook_path: "/x/cue/look.ipynb" } }, "Bug 16 wants to edit the notebook look. Allow?"],
  ["Claude Code: a read outside its folder", { id: "k7", session_id: "cc-1", harness: "claude", tool_name: "Read", tool_input: { file_path: "/etc/hosts" } }, "Bug 16 wants to read hosts. Allow?"],
  ["Claude Code: a search of files", { id: "k8", session_id: "cc-1", harness: "claude", tool_name: "Grep", tool_input: { pattern: "TODO" } }, "Bug 16 wants to look through files. Allow?"],
  ["Claude Code: a web page", { id: "k9", session_id: "cc-1", harness: "claude", tool_name: "WebFetch", tool_input: { url: "https://www.example.com/docs/a" } }, "Bug 16 wants to open a web page on example.com. Allow?"],
  ["Claude Code: a web search", { id: "k10", session_id: "cc-1", harness: "claude", tool_name: "WebSearch", tool_input: { query: "tauri tray icon" } }, "Bug 16 wants to search the web for tauri tray icon. Allow?"],
  ["Claude Code: an agent", { id: "k11", session_id: "cc-1", harness: "claude", tool_name: "Task", tool_input: { description: "Find the flaky test" } }, "Bug 16 wants to start an agent to find the flaky test. Allow?"],
  ["Claude Code: a skill", { id: "k12", session_id: "cc-1", harness: "claude", tool_name: "Skill", tool_input: { skill: "cue-ui-tests" } }, "Bug 16 wants to use the cue ui tests skill. Allow?"],
  ["Claude Code: an MCP server's tool", { id: "k13", session_id: "cc-1", harness: "claude", tool_name: "mcp__linear__create_issue", tool_input: { title: "x" } }, "Bug 16 wants to use create issue from linear. Allow?"],
  ["Claude Code: a plan", { id: "k14", session_id: "cc-1", harness: "claude", tool_name: "ExitPlanMode", tool_input: { plan: "# Split the parser\n\n1. Move…" } }, "Bug 16 has a plan ready: Split the parser. Allow?"],
  ["Claude Code: another tool", { id: "k15", session_id: "cc-1", harness: "claude", tool_name: "TodoWrite", tool_input: {} }, "Bug 16 wants to use TodoWrite. Allow?"],
  // Pi (its tools in lower case)
  ["Pi: a command", { id: "p1", session_id: "pi-1", harness: "pi", tool_name: "bash", tool_input: { command: "git push origin desk/12" } }, "Bug 12 wants to run git push origin 12. Allow?"],
  ["Pi: an edit", { id: "p2", session_id: "pi-1", harness: "pi", tool_name: "edit", tool_input: { path: "src/main.rs" } }, "Bug 12 wants to edit main. Allow?"],
  ["Pi: a new file", { id: "p3", session_id: "pi-1", harness: "pi", tool_name: "write", tool_input: { path: "notes/todo.md" } }, "Bug 12 wants to write todo. Allow?"],
  ["Pi: an extension's tool", { id: "p4", session_id: "pi-1", harness: "pi", tool_name: "web_search", tool_input: {} }, "Bug 12 wants to use web search. Allow?"],
  // Codex
  ["Codex: a command with its reason", { id: "c1", session_id: "cx-1", harness: "codex", tool_name: "Bash", tool_input: { command: "npm install", description: "Install the packages" } }, "Bug 14 wants to install the packages. Allow?"],
  ["Codex: a command that reaches the internet", { id: "c2", session_id: "cx-1", harness: "codex", tool_name: "Bash", tool_input: { command: "curl -s https://example.com", networkApprovalContext: { host: "example.com" } } }, "Bug 14 wants to reach the internet to run curl example.com. Allow?"],
  ["Codex: a file change", { id: "c3", session_id: "cx-1", harness: "codex", tool_name: "apply_patch", tool_input: { files: ["src/a.rs", "src/b.rs", "src/c.rs"], patch: "…" } }, "Bug 14 wants to edit a and 2 more files. Allow?"],
  ["Codex: more access", { id: "c4", session_id: "cx-1", harness: "codex", tool_name: "Permissions", tool_input: { permissions: {}, description: "Write to the cache folder" } }, "Bug 14 wants more access: Write to the cache folder. Allow?"],
  // A crew member's ask, and Ask me before's own (a push to main)
  ["a crew member's ask", { id: "m1", session_id: "cc-1", harness: "claude", agent_id: "a1", agent_name: "parser-tests", tool_name: "Bash", tool_input: { command: "cargo test", description: "Run the parser tests" } }, "Bug 16's parser-tests wants to run the parser tests. Allow?"],
  ["Ask me before: a push to main", { id: "o1", session_id: "cc-1", harness: "claude", one_way: true, tool_name: "Bash", tool_input: { command: "git push origin main" } }, "Bug 16 wants to run git push origin main. This can't be undone. Allow?"],
];

for (const [what, card, words] of KINDS) {
  test(`read aloud and allowed by voice: ${what} (#1918)`, async ({ page, cue }) => {
    const hf = await headsetOn(page, cue);
    await addSessions(cue);
    await ask(cue, card);
    expect(await readOut(page, hf)).toBe(words);
    // The mic is on for the answer, and what's heard never goes in the box.
    await hear(page, { listening: true });
    await hear(page, { text: "Allow." });
    await cue.called("respond", { id: card.id, decision: { behavior: "allow" } });
    await expect(page.locator(".composer.to-lead textarea")).toHaveValue("");
    expect(await sayAll(page)).toBe("Allowed.");
    // Then back to listening for you.
    await hear(page, { done: true });
    await expect(hf).toContainText("Listening");
  });
}

test("a step Ask me before held while you were away: read, and “allow” answers it as its Allow does (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await cue.change((st, T) => { st.desk.projects.find((d) => d.project === "cue").held = [{ id: "held-1", sid: "host", who: "Bug 20", what: "release", command: "scripts/release.sh 1.2.3", at: T }]; }, T);
  expect(await readOut(page, hf)).toBe("Bug 20 wants to release. This can't be undone. Allow?");
  await hear(page, { text: "allow" });
  await cue.called("desk_held_answer", { id: "held-1", allow: true });
  expect(await sayAll(page)).toBe("Allowed.");
});

test("a prompt in a session's terminal is read and said to be answered there; nothing is listened for (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await ask(cue, { id: "t1", kind: "terminal", session_id: "cc-1", harness: "claude", tool_name: "", message: "A sandboxed command needs network access" });
  expect(await sayAll(page)).toBe("Bug 16 asks something in its terminal. Answer it there.");
  await hear(page, { done: true });
  await expect(hf).toContainText("Listening");
  await hear(page, { text: "allow" });
  await page.waitForTimeout(1200);
  expect(await cue.calls("respond")).toHaveLength(0);
});

test("“deny” and “no” answer it as Deny does (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await ask(cue, { id: "d1", session_id: "pi-1", harness: "pi", tool_name: "bash", tool_input: { command: "rm -rf build" } });
  expect(await readOut(page, hf)).toBe("Bug 12 wants to run rm build. Allow?");
  await hear(page, { text: "Deny." });
  await cue.called("respond", { id: "d1", decision: { behavior: "deny" } });
  expect(await sayAll(page)).toBe("Denied.");
  await hear(page, { done: true });
  await ask(cue, { id: "d2", session_id: "cx-1", harness: "codex", tool_name: "Bash", tool_input: { command: "make clean" } });
  expect(await readOut(page, hf)).toBe("Bug 14 wants to run make clean. Allow?");
  await hear(page, { text: "no" });
  await cue.called("respond", { id: "d2", decision: { behavior: "deny" } });
});

test("an unclear answer leaves it on screen: “allow” said and then more is never an allow (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await ask(cue, { id: "u1", session_id: "cc-1", harness: "claude", tool_name: "Bash", tool_input: { command: "git push origin main" }, one_way: true });
  await readOut(page, hf);
  // "allow" heard first, then the rest of what you meant within the moment it waits: not an allow.
  await hear(page, { text: "allow" });
  await hear(page, { text: "allow it after the tests pass" });
  expect(await sayAll(page)).toBe("Left on screen.");
  expect(await cue.calls("respond")).toHaveLength(0);
  // Still waiting on screen, with its buttons, and not read again.
  expect(await page.evaluate(() => state.items.find((i) => i.id === "u1").status)).toBe("pending");
  await hear(page, { done: true });
  await expect(hf).toContainText("Listening");
  await page.waitForTimeout(500);
  expect(await page.evaluate(() => !!listening)).toBe(false);
  // Words like "yes" or "sure" aren't "allow" either.
  for (const w of ["yes", "sure", "okay", "go ahead", "allowed?"]) expect(await page.evaluate((w) => hfAnswerOf(w), w)).toBe("unclear");
  for (const w of ["Allow.", "allow it", "Yes, allow.", "allow please"]) expect(await page.evaluate((w) => hfAnswerOf(w), w)).toBe("allow");
  for (const w of ["Deny.", "No.", "don't allow", "Do not allow it."]) expect(await page.evaluate((w) => hfAnswerOf(w), w)).toBe("deny");
});

test("nothing said after “Allow?” leaves it on screen (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await ask(cue, { id: "s1", session_id: "cc-1", harness: "claude", tool_name: "Edit", tool_input: { file_path: "/x/a.js" } });
  await readOut(page, hf);
  await page.clock.runFor(10500);
  expect(await sayAll(page)).toBe("Left on screen.");
  expect(await cue.calls("respond")).toHaveLength(0);
});

test("two prompts are read one at a time, each answered before the next is read (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await ask(cue, { id: "a1", session_id: "pi-1", harness: "pi", tool_name: "bash", tool_input: { command: "npm test", description: "Run the tests" } });
  await cue.change((st, T) => st.items.push({ id: "a2", kind: "permission", status: "pending", project: "cue", suggestions: [], thread: [], session_id: "cx-1", harness: "codex", tool_name: "apply_patch", tool_input: { files: ["src/x.rs"] }, created_ms: T + 1000 }), T);
  expect(await readOut(page, hf)).toBe("Bug 12 wants to run the tests. Allow?");
  // The second isn't read while the first waits for its answer.
  expect(await page.evaluate(() => CueBridge.spoken.some((s) => s.includes("Bug 14")))).toBe(false);
  await hear(page, { text: "allow" });
  await cue.called("respond", { id: "a1", decision: { behavior: "allow" } });
  expect(await sayAll(page)).toBe("Allowed.");
  await hear(page, { done: true });
  expect(await readOut(page, hf)).toBe("Bug 14 wants to edit x. Allow?");
  await hear(page, { text: "deny" });
  await cue.called("respond", { id: "a2", decision: { behavior: "deny" } });
  expect((await cue.calls("respond")).length).toBe(2);
});

test("a prompt answered on screen while it waits for your answer: the mic stops and nothing more is sent (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await ask(cue, { id: "e1", session_id: "cc-1", harness: "claude", tool_name: "Bash", tool_input: { command: "ls" } });
  await readOut(page, hf);
  await cue.change((st) => { st.items.find((i) => i.id === "e1").status = "answered"; });
  await hear(page, { done: true });
  await expect(hf).toContainText("Listening");
  await hear(page, { text: "allow" });
  await page.waitForTimeout(1200);
  expect(await cue.calls("respond")).toHaveLength(0);
});

test("a prompt waits while you're mid-sentence, and is read once you've sent (#1918)", async ({ page, cue }) => {
  const hf = await headsetOn(page, cue);
  await addSessions(cue);
  await hear(page, { text: "what's left" });
  await ask(cue, { id: "w1", session_id: "cc-1", harness: "claude", tool_name: "Bash", tool_input: { command: "ls" } });
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => !!listening)).toBe(false);
  await hear(page, { text: "what's left send it" });
  await cue.called("desk_send");
  expect(await readOut(page, hf)).toBe("Bug 16 wants to run ls. Allow?");
});

test("read only never reads permission prompts (#1918)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.keyboard.press("Meta+,");
  await page.locator('[data-act="set-tab"][data-tab="voice"]').click();
  await page.locator('[data-set="voice.hands_free"]').click();
  await page.keyboard.press("Escape");
  await page.locator(".field-lead [data-hfr]").click();
  await expect(page.locator(".field-lead [data-hfr]")).toContainText("Read only");
  await addSessions(cue);
  await ask(cue, { id: "r1", session_id: "cc-1", harness: "claude", tool_name: "Bash", tool_input: { command: "ls" } });
  await page.waitForTimeout(500);
  expect(await page.evaluate(() => CueBridge.spoken.length)).toBe(0);
  expect(await cue.calls("dictate_start")).toHaveLength(0);
});
