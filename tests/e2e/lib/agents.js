// Stand-in agents: a shell line in a pane of the test's tmux server that Cue knows as a Claude Code
// session (its Stop hook reported, with the pane).
import { stopped } from "./hooks.js";
import { waitFor } from "./poll.js";

/** Session `sid` running `command` in its own tmux session (named `sid`), its turn just ended: its
 *  "waiting" card is up. The pane's first process is the agent (`exec` in `command` keeps it the
 *  program itself). Returns the pane and the card. */
export async function agentInTmux(world, sid, command, { message = "done" } = {}) {
  const pane = world.tmux.newSession(sid, command, { CUE_HOME: world.cueHome, HOME: world.home });
  const pid = Number(world.tmux.run("display-message", "-p", "-t", pane, "#{pane_pid}"));
  await world.tell(stopped(sid, { pane, pid, message }));
  const card = await waitFor(async () => (await world.list()).items.find((i) => i.session_id === sid && i.kind === "waiting"), `${sid}'s card`);
  return { pane, card };
}
