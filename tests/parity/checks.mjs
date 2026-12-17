// The kinds of check a cell of the agent parity table can name (#1714). A feature row gives each agent
// (claude, pi, codex) one check, or a list of them that must all pass:
//   rust("testing::tests::pi_commands::compact_asks_pi_itself")   a Rust test, its whole path as `cargo test --lib -- --list` says it
//   spec("btw-pi.spec.mjs", "a hosted Pi asks by the way")        a UI spec on the fake bridge, by file and its test's exact title
//   node("tests/pi_extension.test.js")                             a node test file: it passes when it exits 0
//   live("send")                                                   a step of the live run against the real agent CLI (tests/e2e/journeys/agents-live.test.js)
//   cant("why")                                                    the agent truly can't do it: listed with why, never counted as passed
// scripts/agent-parity.mjs runs them all and writes docs/reviews/agent-parity.md.

export const AGENTS = ["claude", "pi", "codex"];

export const rust = (path) => ({ kind: "rust", path });
export const spec = (file, title) => ({ kind: "spec", file: file.endsWith(".spec.mjs") ? file : `${file}.spec.mjs`, title });
export const node = (file) => ({ kind: "node", file });
export const live = (step) => ({ kind: "live", step });
export const cant = (why) => ({ kind: "cant", why });
// No test yet: counted as failing until one is written.
export const todo = (what = "") => ({ kind: "todo", what });

/** A feature row: its name, and each agent's check(s). */
export const feature = (name, cells = { claude: todo(), pi: todo(), codex: todo() }) => {
  for (const a of AGENTS) if (!(a in cells)) throw new Error(`"${name}" has no cell for ${a}`);
  for (const k of Object.keys(cells)) if (!AGENTS.includes(k)) throw new Error(`"${name}": no agent named ${k}`);
  return { name, cells: Object.fromEntries(AGENTS.map((a) => [a, [cells[a]].flat()])) };
};

/** A cell's checks in a few words, for the report. */
export function describe(check) {
  switch (check.kind) {
    case "rust": return `\`${check.path.replace(/^testing::tests::/, "")}\``;
    case "spec": return `\`${check.file}\` "${check.title}"`;
    case "node": return `\`${check.file}\``;
    case "live": return `live: ${check.step}`;
    case "cant": return check.why;
    case "todo": return `no test yet${check.what ? `: ${check.what}` : ""}`;
  }
  return "?";
}
