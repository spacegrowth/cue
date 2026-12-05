import { test, expect, openDesk } from "./cue.mjs";
test("dbg", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => {
    const lead = sessionOf("lead"); let at = Date.now() - 600000;
    lead.thread.push({ at_ms: at, role: "you", text: "<desk project=\"cue\">\nDesk lead: web-lead (you)\n</desk>\n\nQueued: #d3 is next for cue-789 (busy with #d2)." });
    lead.thread.push({ at_ms: at + 12000, role: "agent", text: "Fine, waits." });
    renderMain();
  });
  await page.waitForTimeout(500);
  const out = await page.evaluate(() => {
    const s = sessionOf("lead"), ex = conversation(null, s);
    const t = chatLeadTurns(ex);
    return ex.map((e, n) => `${n} ${e.role} ${chatFrom(e)} ${e.decision ? "D" : ""}${e.unsent ? "U" : ""} ${JSON.stringify(t.at.get(n) || null)} ${String(e.text).slice(-40).replace(/\n/g, " ")}`).slice(-12).join("\n");
  });
  console.log(out);
});
