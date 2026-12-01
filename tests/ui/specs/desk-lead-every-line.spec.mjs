// Every kind of line the hub reads (#1203): none shows as written in the Desk lead's chat. The kinds come from the
// window's list (core/md.js MD_DESK_WORDS), which a Rust test keeps the same as the hub's (heard.rs DESK_WORDS), so a
// new kind added there is covered here without touching this spec.
import { test, expect, openDesk } from "./cue.mjs";

const push = (page, text) => page.evaluate((t) => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: t }); renderMain(); }, text);

// A line of each kind Cue would act on: most take an item first; the few that read otherwise get their own words. A
// TELL DESK, FINDING or LOOP shows once the hub kept it (its band, its card); one it refused stays as written, by design.
const BODY = {
  ITEM: "bug | The list jumps | you'll see: it stays put | done when: it stays put",
  FEATURE: "Faster lists | #d2",
  ROUTE: "#d2 -> new",
  "TELL DESK": "website | look at the list",
  "TELL DESKS": "look at the list",
  FINDING: "website | the list jumps | open it",
  LOOP: "cue | name: Sweep | goal: look | done when: looked",
  SHOW: "#d2",
  CONTEXT: "cue-1 -> keep",
  MERGE: "#d2 into #d3",
  DESIGNS: "#d2 https://example.com/mocks",
  PAUSE: "why: the build is broken",
  RESUME: "why: fixed",
  "DECIDED": "kept it short — fewer words",
};

test("no line Cue reads shows as written in the lead's chat, ANSWER and PASS included", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const d = st.desk.projects.find((p) => p.project === "cue"), at = Math.floor(Date.now() / 1000);
    d.bands = [...(d.bands || []), { from: "cue", to: "website", item: null, text: "the list jumps\nopen it", by: "web-lead", sid: "lead", at, ask: false, answered: 0, asked: 0, reply: false, kind: "finding", from_desk: "Cue", from_project: "cue", aim: "website" }];
    d.decisions.push({ id: "l1", project: "cue", by: "web-lead", sid: "lead", text: "Drafted a loop", at, undo: "none", act: "loop", draft: { project: "cue", name: "Sweep" } });
  });
  await openDesk(page);
  const words = await page.evaluate(() => [...MD_DESK_WORDS]);
  expect(words).toEqual(expect.arrayContaining(["ANSWER", "PASS", "SPLIT", "LANDS", "INSTALL"]));
  const all = [...words, "DECIDED"];
  const lines = all.map((w) => `${w}: ${BODY[w] ?? "#d2 | Not now"}`);
  // Each kind on its own, then all in one reply, plain words around them, as a list item and in bold too.
  for (const l of lines) await push(page, `Plain words before.\n\n${l}`);
  await push(page, ["Handled.", "", ...lines, "", ...all.map((w) => `- **${w}:** ${BODY[w] ?? "#d2 | Not now"}`), "", "Plain words after."].join("\n"));
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Plain words before.");
  await expect(chat).toContainText("Plain words after.");
  const shown = await chat.innerText();
  const raw = all.filter((w) => new RegExp(`(^|\\s|\\*)${w}\\**:`, "m").test(shown));
  expect(raw, `drawn as written:\n${shown}`).toEqual([]);
});

test("the screenshot's ANSWER line leaves the lead's words around it as they are", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await push(page, "I'm answering its folder question with \"Not now\".\n\nANSWER: #d2 | Not now");
  const reply = page.locator(".dk-chat .cv-agent").last();
  await expect(reply).toContainText("I'm answering its folder question with \"Not now\".");
  await expect(reply).not.toContainText("ANSWER");
  await expect(reply).not.toContainText("| Not now");
});

test("an ANSWER with only a placeholder after it stays as written", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await push(page, "Write it as ANSWER: <id> | words, like this:\n\nANSWER: <the item> | words");
  await expect(page.locator(".dk-chat .cv-agent").last()).toContainText("ANSWER: <the item> | words");
});
