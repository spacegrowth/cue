// The machines at the top of the Desk's sessions column follow Desk settings (#1606): a machine added there shows
// (its heading under Idle, and the head's "N machines") at once, and one removed goes at once. An old session the
// Desk once ran on another machine doesn't keep that machine counted.
import { test, expect, openDesk } from "./cue.mjs";

test("adding or removing a Desk's machine changes the sessions column's machines at once (#1606)", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 900 });
  await cue.open("desk");
  await openDesk(page);
  const head = page.locator(".dkn-side .dkn-cnt");
  // A machine's thin line over its rows (#1724): only where it has a session to head.
  const heading = (name) => page.locator(".dkn-side .dkn-ml", { hasText: name });
  const machines = (picked) => ({ machine: "", picked, machines: picked.filter(Boolean).map((name) => ({ name, label: name, full: name, folder: "~/code/cue", at_once: 2 })), at_once: { min: 1, max: 9 } });
  // Only This Mac, with an old session the Desk once ran on another machine.
  await cue.change((st, m) => {
    const d = st.desk.projects.find((x) => x.project === "cue");
    d.machines = m;
    st.sessions.push({ session_id: "s-old", name: "cue-old", project: "cue", cwd: "~/code/cue", machine: "box2", state: "waiting", since_ms: 1, thread: [] });
    d.members.push("s-old");
  }, machines([""]));
  await expect(head).toBeVisible();
  await expect(head).not.toContainText("machines");
  await expect(heading("box2")).toHaveCount(0);
  await expect(heading("this Mac")).toHaveCount(0);
  // A machine added in Desk settings: the count right away, and this Mac's rows now under its line; box1, with no
  // session yet, has no line.
  await cue.change((st, m) => { st.desk.projects.find((x) => x.project === "cue").machines = m; }, machines(["", "box1"]));
  await expect(head).toContainText("2 machines");
  await expect(heading("this Mac").first()).toBeVisible();
  await expect(heading("box1")).toHaveCount(0);
  // And removed again: gone right away.
  await cue.change((st, m) => { st.desk.projects.find((x) => x.project === "cue").machines = m; }, machines([""]));
  await expect(head).not.toContainText("machines");
  await expect(heading("this Mac")).toHaveCount(0);
});
