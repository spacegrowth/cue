// The Desk's sessions column lists a session's crew under it only while a member works or asks you (#1937). Before,
// every member with files still to commit had a line there, so a lead with seven reviewed members and one stopped
// listed all eight above the three at work ("reviewed", "reviewed", …). The reviewed, stopped and finished ones are
// in the lead's own chat, under its Reviews, Done and All chips.
import { test, expect, openDesk } from "./cue.mjs";

/** Session `sid`'s crew: two at work, one reviewed with files to commit, one stopped with files, one asking you. */
const crew = (cue, sid) => cue.change((st, sid) => {
  const s = st.sessions.find((x) => x.session_id === sid), t = Date.now();
  const m = (name, state, x = {}) => Object.assign({ agent_id: `id-${name}`, call: `call-${name}`, name, state, started_ms: t - 20 * 60000, ended_ms: state === "working" ? 0 : t - 60000, files: ["src/a.rs"], summary: "", step: state === "working" ? "Running the tests" : "", what: `the ${name} part`, asked: "Do your part." }, x);
  s.team = [
    m("smtp-client", "reviewed", { findings: ["1. src/a.rs:3 — should-fix — x."], recommendation: "send fixes", fix_rounds: 1, uncommitted: true }),
    m("imap-client", "stopped", { uncommitted: true }),
    m("hang-hunt", "working"),
    m("engine-p1s-5", "working"),
  ];
}, sid);

test("the Desk's sessions column lists only the crew at work under a session", async ({ cue, page }) => {
  await cue.open("desk");
  await crew(cue, "host");
  await openDesk(page);
  const names = page.locator(`.dkn-cr[data-lead="host"] .dkn-nm`);
  await expect(names).toHaveText(["hang-hunt", "engine-p1s-5"]);
  await expect(page.locator(`.dkn-cr[data-lead="host"]`)).not.toContainText(["reviewed"]);
  // One that finishes its work leaves the column; its lead's chat still has it.
  await cue.change((st) => { const t = st.sessions.find((x) => x.session_id === "host").team.find((m) => m.name === "hang-hunt"); t.state = "done"; t.uncommitted = true; });
  await expect(names).toHaveText(["engine-p1s-5"]);
});
