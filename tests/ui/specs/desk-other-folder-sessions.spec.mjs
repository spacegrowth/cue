// A Desk's sessions at work in another folder (#1820): items routed with repo: run in that repository, so each
// session's project is that folder's, not the Desk's. They're on the Desk all the same, and its left list shows them,
// each under the lead, as many as its header says are at work.
import { test, expect, openDesk } from "./cue.mjs";

const PB = ["pb1", "pb2", "pb3"];

test("a Desk's three sessions at work in another folder all show in its left list", async ({ page, cue }) => {
  await page.setViewportSize({ width: 1800, height: 1100 });
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st) => {
    const PB = ["pb1", "pb2", "pb3"];
    const host = st.sessions.find((s) => s.session_id === "host");
    st.sessions = st.sessions.filter((s) => s.session_id !== "host");
    const d = st.desk.projects.find((x) => x.project === "cue");
    PB.forEach((sid, n) => {
      st.sessions.push({ ...structuredClone(host), session_id: sid, name: `other ${n + 1}`, project: "other-repo", cwd: "/work/other-repo", state: "working" });
    });
    d.members = ["lead", ...PB];
    // Each holds one of the Desk's items at work, as a repo: route leaves it.
    ["d3", "d5", "d6"].forEach((id, n) => {
      const it = d.items.find((i) => i.id === id);
      it.state = "working";
      it.holder = { kind: "session", sid: PB[n], name: `other ${n + 1}` };
    });
  });
  const side = page.locator(".dkn-side");
  await expect(side.locator(".dkn-cnt")).toContainText("3 working");
  for (const sid of PB) await expect(side.locator(`.dkn-ss[data-desk-chat-of="${sid}"]`)).toBeVisible();
  await expect(side.locator(".dkn-ss[data-desk-chat-of]")).toHaveCount(3);
});
