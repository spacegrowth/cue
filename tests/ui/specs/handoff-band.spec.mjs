// Cue's hand-off of a session as its cache runs out (#1132): its "Hand off: write a short note…" draws in the session's
// chat as the Desk lead's hand-off band (desk-earlier-leads.spec): Cue did it, why, and where the work went: the fresh
// session it went on in, a fresh session still to come for one holding work, or no new session for one holding
// nothing. Never your bubble. Hand-off note opens the note in Read.
import { test, expect } from "./cue.mjs";

const ASK = "Hand off: write a short note so a fresh session can carry on from here.\n\nPut it in HANDOFF-eng.md at the project root (the git top level, else this folder), replacing any older one.";

/** eng's chat on the Board: its ask from Cue, its reply; its hand-off record `ho`; `holds`: it holds an open Desk item. */
async function engHandedOff(page, cue, ho, holds) {
  await cue.open("board-waiting");
  await cue.change((st, [ask, ho, holds]) => {
    const s = st.sessions.find((x) => x.session_id === "eng");
    const t0 = Date.now() - 600000;
    s.thread = [
      { role: "you", text: "Refactor the order router", at_ms: t0 },
      { role: "agent", text: "Done.", at_ms: t0 + 60000 },
      { role: "you", text: ask, cue: true, kind: "handoff", at_ms: t0 + 120000 },
      { role: "agent", text: "The note is in HANDOFF-eng.md.", at_ms: t0 + 180000 },
    ];
    st.skill_handoffs = { eng: { skill: "cue:handoff", sent_ms: t0 + 120000, continued_ms: 0, resume: false, note_ms: 0, note: "", next: "", ...ho } };
    if (holds) st.desk = { projects: [{ project: "order-engine", items: [{ id: "d9", title: "Router", kind: "bug", state: "working", holder: { kind: "session", sid: "eng", name: "eng" } }] }] };
  }, [ASK, ho, holds]);
  await page.evaluate(() => setActive(null, "eng"));
  const chat = page.locator(".active-pane");
  await expect(chat.locator(".cv-you-text")).toHaveText(["Refactor the order router"]);
  await expect(chat.locator("[data-chat]")).not.toContainText("write a short note");
  // The reply to it stays under the band.
  await expect(chat.locator("[data-chat]")).toContainText("The note is in HANDOFF-eng.md.");
  const band = chat.locator(".hoff-sess");
  await expect(band).toHaveCount(1);
  return { band, name: await page.evaluate(() => nameOf("eng", "order-engine")) };
}

test("a session holding nothing: the band says Cue did it as its cache ran out, and that no new session was needed", async ({ page, cue }) => {
  const { band, name } = await engHandedOff(page, cue, { ahead: 4 }, false);
  await expect(band.locator(".dk-hoff-a")).toHaveText(`${name} wrote a hand-off note`);
  await expect(band.locator(".dk-hoff-b")).toHaveText(/^\d\d:\d\d · Cue did it: its cache ran out · no new session was needed: it holds no work$/);
  // Its note: the file Cue asked for, opened in Read from the session's folder.
  await band.locator(".dk-hoff-note").click();
  await expect.poll(() => cue.calls("read_doc").then((c) => c.map((a) => a.args.path))).toEqual(["HANDOFF-eng.md"]);
});

test("a session holding work: the band names the fresh session it goes on in, and the note Cue saw written", async ({ page, cue }) => {
  const { band, name } = await engHandedOff(page, cue, { ahead: 4, next: "api", continued_ms: Date.now() - 60000, note: "/src/order-engine/HANDOFF-eng.md" }, true);
  const to = await page.evaluate(() => nameOf("api", "api-server"));
  await expect(band.locator(".dk-hoff-a")).toHaveText(`Handed off from ${name} to ${to}`);
  await expect(band.locator(".dk-hoff-b")).toHaveText(new RegExp(`^\\d\\d:\\d\\d · Cue did it: its cache ran out · the work goes on in ${to}$`));
  await expect(band.locator(".dk-hoff-note")).toHaveAttribute("data-note", "/src/order-engine/HANDOFF-eng.md");
});

test("a session holding work, its note not written yet: the band says a fresh session takes its work next", async ({ page, cue }) => {
  const { band, name } = await engHandedOff(page, cue, { ahead: 5 }, true);
  await expect(band.locator(".dk-hoff-a")).toHaveText(`Handing ${name} off to a fresh session`);
  await expect(band.locator(".dk-hoff-b")).toHaveText(/ · Cue did it: its context grew too big · a fresh session takes its work once the note is written$/);
});
