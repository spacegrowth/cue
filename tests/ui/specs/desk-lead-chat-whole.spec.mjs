// Every message in the Desk lead's chat stays whole and in place (#1762): what the lead is writing shows as its reply
// will once its turn ends (its Short + full fold, its Desk lines out), so nothing shrinks then; a reply whose short
// lines say nothing shows whole; a turn its background work woke goes where its reply will go from the start, never
// drawn in the chat and then moved to Activity; a long reply shows to its end; and each stays as it was after a redraw.
import { test, expect, openDesk } from "./cue.mjs";

const SUMMARY = '<desk project="cue">\nDesk lead: web-lead (you)\nNeeds routing:\nNone.\n</desk>\n\n';
const SHORT = "Two items are open.\nBoth are at work.";
const FULL = "What each is:\n\n- #d5 the header, at work in cue-teams\n- #d6 the footer\n\nNothing waits on you.";
const FOLDED = `${SHORT}\n\n<!-- full reply -->\n\n${FULL}`;

/** The lead's thread `msgs` ({ role, text, … } at a minute apart, from 20 minutes ago) and its state; Cue's log empty. */
async function leadThread(cue, msgs, state = "waiting") {
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
  const t0 = await cue.page.evaluate(() => Date.now() - 20 * 60000);
  const thread = msgs.map((m, k) => ({ images: [], ...m, at_ms: t0 + k * 60000 }));
  await cue.change((st, [thread, state]) => {
    Object.assign(st.sessions.find((x) => x.session_id === "lead"), { thread, state, ...(state === "working" ? { doing: "Writing…", doing_ms: Date.now() - 5000 } : {}) });
  }, [thread, state]);
  return { t0, thread };
}
/** The lead's step feed: one turn from `at`, a step then `say` (its words so far), as version `v`. */
async function leadSays(cue, page, at, say, v) {
  const turns = [{ at_ms: at, prompt: "", more: 0, items: [
    { t: "step", id: `s${v}`, kind: "run", verb: "Ran", subject: "git status --short", mono: true, result: "done", bad: false, done: true, at_ms: at + 5000 },
    ...(say ? [{ t: "say", text: say, at_ms: at + 10000 }] : []),
  ] }];
  await cue.override("session_steps", ({ sessionId }, [turns, v]) => (sessionId !== "lead" ? { version: v, turns: [] } : { version: v, turns }), [turns, v]);
  await expect.poll(() => page.evaluate((v) => (stepFeeds.get("lead")?.version || 0) >= v && (renderMain(), true), v)).toBe(true);
}
/** Its turn ends with `text` (stamped as answering `answers`), at its prompt. */
const turnEnds = (cue, at, text, answers) => cue.change((st, [at, text, answers]) => {
  const s = st.sessions.find((x) => x.session_id === "lead");
  s.thread.push({ role: "agent", text, at_ms: at, images: [], answers });
  Object.assign(s, { state: "waiting", doing: "" });
}, [at, text, answers]);
/** Another session's change: the whole window redraws, the lead's chat with it. */
const redraw = (cue) => cue.change((st) => { st.sessions.find((x) => x.session_id === "host").state = "waiting"; });

test("a Short + full reply the lead is writing shows its short lines and Full reply, open by the same key once its turn ends", async ({ page, cue }) => {
  await cue.open("desk");
  const { t0 } = await leadThread(cue, [{ role: "you", text: `${SUMMARY}What's open?` }], "working");
  await openDesk(page);
  await leadSays(cue, page, t0 + 1000, FOLDED, 2);
  const chat = page.locator(".dk-chat");
  // While it writes: the short lines, the fold closed, the rest hidden; never the whole text that then shrinks.
  await expect(chat).toContainText("Both are at work.");
  await expect(chat.getByText("Nothing waits on you.")).toBeHidden();
  const live = chat.locator(".stx .rf-btn");
  await expect(live).toHaveCount(1);
  await expect(chat).not.toContainText("<!--");
  await live.click();
  await expect(chat.getByText("Nothing waits on you.")).toBeVisible();
  // The turn ends with the same words: the reply shows them the same way, its fold still open; no copy left in the steps.
  await turnEnds(cue, t0 + 20000, FOLDED, "you");
  const msg = chat.locator(".cv-agent", { hasText: "Two items are open." });
  await expect(msg).toHaveCount(1);
  await expect(msg.locator(".cv-text").first()).toContainText("Both are at work.");
  await expect(msg.locator(".rf-btn")).toHaveAttribute("aria-expanded", "true");
  await expect(msg.locator(".rf-full")).toContainText("Nothing waits on you.");
  await expect(chat.locator(".stx .rf-btn")).toHaveCount(0);
  await redraw(cue);
  await expect(msg.locator(".rf-full")).toBeVisible();
  await expect(msg.locator(".cv-text").first()).toContainText("Both are at work.");
});

test("the lead's words while it writes show without their Desk lines, as its reply does after", async ({ page, cue }) => {
  await cue.open("desk");
  const { t0 } = await leadThread(cue, [{ role: "you", text: `${SUMMARY}Who takes the header?` }], "working");
  await openDesk(page);
  const said = "cue-teams takes the header: it knows that code.\nROUTE: #d5 -> cue-teams | why: it knows the header";
  await leadSays(cue, page, t0 + 1000, said, 2);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("cue-teams takes the header");
  await expect(chat).not.toContainText("ROUTE:");
  await expect(chat).not.toContainText("why: it knows the header");
  await turnEnds(cue, t0 + 20000, said, "you");
  const msg = chat.locator(".cv-agent", { hasText: "cue-teams takes the header" });
  await expect(msg).toHaveCount(1);
  await expect(chat).not.toContainText("ROUTE:");
  await redraw(cue);
  await expect(msg).toContainText("it knows that code.");
});

test("a reply whose short lines are only Desk lines shows its full part whole, never just a Full reply button", async ({ page, cue }) => {
  await cue.open("desk");
  await leadThread(cue, [
    { role: "you", text: `${SUMMARY}Route the header?` },
    { role: "agent", text: `ROUTE: #d5 -> cue-teams | why: it knows the header\n<!-- full reply -->\n${FULL}`, answers: "you" },
  ]);
  await openDesk(page);
  const chat = page.locator(".dk-chat");
  const msg = chat.locator(".cv-agent", { hasText: "What each is:" });
  await expect(msg).toHaveCount(1);
  await expect(msg.getByText("Nothing waits on you.")).toBeVisible();
  await expect(msg.locator(".rf-btn")).toHaveCount(0);
  // The fold line first, nothing above it: the same.
  await page.evaluate((full) => { sessionOf("lead").thread.push({ role: "you", text: "and?", at_ms: Date.now() - 60000, images: [] }, { role: "agent", text: `<!-- full reply -->\n${full.replace("Nothing waits", "Still nothing waits")}`, at_ms: Date.now() - 30000, images: [], answers: "you" }); renderMain(); }, FULL);
  const second = chat.locator(".cv-agent", { hasText: "Still nothing waits on you." });
  await expect(second.getByText("Still nothing waits on you.")).toBeVisible();
  await expect(second.locator(".rf-btn")).toHaveCount(0);
});

test("a turn its background work woke after a reply to Cue's notice stays out of the chat while it works and once it ends", async ({ page, cue }) => {
  await cue.open("desk");
  const { t0 } = await leadThread(cue, [
    { role: "you", text: `${SUMMARY}What's left?` },
    { role: "agent", text: "Only #d6.", answers: "you" },
    { role: "you", text: "#d5 (Header) finished: it's ready for your check.", cue: true },
    { role: "agent", text: "ROUTE: #d5 -> cue-fb | why: its check is next", answers: "cue" },
  ], "working");
  await openDesk(page);
  const woke = "Its crew member reported: the header test passes.";
  await leadSays(cue, page, t0 + 4 * 60000, woke, 2);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".cv-agent", { hasText: "Only #d6." })).toHaveCount(1);
  await expect(chat).not.toContainText("header test passes");
  await expect(chat.locator(".stx-line", { hasText: "git status --short" })).toHaveCount(0);
  // Its reply comes in, stamped as the turn before (sessions/answers.rs): Activity's, as it was all along.
  await turnEnds(cue, t0 + 5 * 60000, woke, "cue");
  await redraw(cue);
  await expect(chat).not.toContainText("header test passes");
  await expect(chat.locator(".cv-agent", { hasText: "Only #d6." })).toHaveCount(1);
});

test("a turn its background work woke after a reply to you shows in the chat while it works and stays once it ends", async ({ page, cue }) => {
  await cue.open("desk");
  const { t0 } = await leadThread(cue, [
    { role: "you", text: `${SUMMARY}What's left?` },
    { role: "agent", text: "Only #d6; I asked an agent to look at it.", answers: "you" },
  ], "working");
  await openDesk(page);
  const woke = "The agent I started finished: #d6 is small.";
  await leadSays(cue, page, t0 + 2 * 60000, woke, 2);
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("#d6 is small.");
  await turnEnds(cue, t0 + 3 * 60000, woke, "you");
  const msg = chat.locator(".cv-agent", { hasText: "#d6 is small." });
  await expect(msg).toHaveCount(1);
  await redraw(cue);
  await expect(msg).toHaveCount(1);
  await expect(chat.locator(".cv-agent", { hasText: "I asked an agent" })).toHaveCount(1);
});

test("a long reply shows to its very end, and stays whole after a redraw", async ({ page, cue }) => {
  await cue.open("desk");
  const para = "The tick counts a retry as busy while its timer is set, so a lost retry never runs again until Cue restarts.\n\n";
  const long = `A lost retry never runs again.\n<!-- full reply -->\n${para.repeat(150)}THE VERY END of the full reply.`;
  await leadThread(cue, [{ role: "you", text: `${SUMMARY}Why does the retry stall?` }, { role: "agent", text: long, answers: "you" }]);
  await openDesk(page);
  const msg = page.locator(".dk-chat .cv-agent", { hasText: "A lost retry never runs again." });
  await msg.locator(".rf-btn").click();
  await expect(msg.locator(".rf-full")).toContainText("THE VERY END of the full reply.");
  await redraw(cue);
  await expect(msg.locator(".rf-full")).toContainText("THE VERY END of the full reply.");
});

test("a new Desk's hello gives way to its lead's first reply, which stays in the chat though it answers Cue's start message", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const hello = "Hi, I'm setting up cue's Desk. This is how it runs; it changes as you tell me. You can talk to me now.";
  await page.evaluate(() => older.set(deskOf(deskSelection()).lead.sid, { msgs: [], anchor: 0, done: true, tdone: true, busy: false }));
  const t0 = await page.evaluate(() => Date.now() - 60000);
  // Just started: Cue's start message in its thread, at work, the hello in its chat.
  await cue.change((st, [hello, t0]) => {
    const d = st.desk.projects.find((x) => x.lead?.sid && x.lands);
    Object.assign(d, { hello, items: [] });
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    Object.assign(s, { state: "working", thread: [{ role: "you", text: `${'<desk project="cue">\nNeeds routing:\nNone.\n</desk>\n\n'}You run cue's Desk now, a new one.`, cue: true, kind: "brief", images: [], at_ms: t0 }] });
  }, [hello, t0]);
  const chat = page.locator(".dk-chat");
  await expect(chat.locator(".dk-hello")).toContainText("Hi, I'm setting up");
  // Its first reply comes in, stamped by the hub as answering Cue (its turn took only that start message).
  await cue.change((st, [hello, t0]) => {
    const d = st.desk.projects.find((x) => x.lead?.sid && x.lands);
    const s = st.sessions.find((x) => x.session_id === d.lead.sid);
    s.thread.push({ role: "agent", text: hello, at_ms: t0 + 20000, images: [], answers: "cue", took: [t0] });
    s.state = "waiting";
  }, [hello, t0]);
  await expect(chat.locator(".dk-hello")).toHaveCount(0);
  const first = chat.locator(".cv-agent", { hasText: "Hi, I'm setting up" });
  await expect(first).toHaveCount(1);
  await expect(first).toBeVisible();
  await redraw(cue);
  await expect(first).toBeVisible();
});
