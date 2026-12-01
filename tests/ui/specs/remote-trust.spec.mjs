// A session on another machine in a folder Claude Code there doesn't trust (#1196): Cue asks once, on a card in that
// session, "Trust this folder on <machine>?" with Trust and Not now; the one you pick goes back as the card's answer.
import { test, expect } from "./cue.mjs";

const Q = "Trust this folder on box?";

async function trustCard(cue) {
  await cue.change((st, q) => {
    const n4 = st.items.find((i) => i.id === "n4");
    const s = st.sessions.find((x) => x.session_id === n4.session_id);
    if (!s?.machine) throw new Error("n4 is a session on another machine");
    st.items = st.items.filter((i) => i.id !== "n4");
    st.items.push({ ...n4, id: "nt", kind: "question", tool_name: "AskUserQuestion", suggestions: null,
      tool_input: { machine_trust: { machine: s.machine, dir: s.cwd }, questions: [{ question: q, header: "", multiSelect: false, options: [
        { label: "Trust", description: `Claude Code on box trusts ${s.cwd}, as its own “Yes, I trust this folder” would: the commands this project allows run there without asking. Nothing restarts.` },
        { label: "Not now", description: "Not asked again for this folder. Its sessions keep asking before those commands." }] }] } });
  }, Q);
}

for (const [i, label] of [[0, "Trust"], [1, "Not now"]]) {
  test(`a remote folder's trust card offers Trust and Not now, and sends ${label}`, async ({ page, cue }) => {
    await cue.open("board-waiting");
    await trustCard(cue);
    const row = page.locator('.nrow[data-big="nt"]');
    await expect(row).toContainText(Q);
    await row.locator('[data-act="choose"]').click();
    const pane = page.locator(".active-pane");
    await expect(pane.locator(".qc-opt")).toHaveCount(2);
    await expect(pane.locator(".qc-opt").nth(0)).toContainText("Trust");
    await expect(pane.locator(".qc-opt").nth(1)).toContainText("Not now");
    await pane.locator(`[data-pick="0:${i}"]`).click();
    await pane.locator('[data-act="submit-answers"]').click();
    expect((await cue.called("respond", { id: "nt" })).args.decision).toEqual({ behavior: "allow", answers: { [Q]: label } });
  });
}
