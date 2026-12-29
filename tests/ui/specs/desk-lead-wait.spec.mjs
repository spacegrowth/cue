// "Checking…" in the Desk lead's chat (#2064): one live line at the foot, with the working line, only while the lead
// waits on something for your newest request still unanswered; gone when the answer comes, when what it waited on ends,
// or when the lead's turn ends with nothing left to wait for. Never a row of its own per reply. A reply that only acted
// says once what was done. Item d5 is host-lead's, at work, in the desk scenario.
import { test, expect, openDesk } from "./cue.mjs";

const MIN = 60000;
/** The lead's thread: `msgs`, each { at: minutes ago, text, … } (`reqs`, `took`: minutes ago too), and its state. */
const lay = (cue, msgs, lead = {}) => cue.change((st, [msgs, lead, MIN]) => {
  const s = st.sessions.find((x) => x.session_id === "lead"), t = (m) => st.zz0 - m * MIN;
  st.zz0 ??= Date.now();
  s.thread = msgs.map(({ at, reqs, took, ...m }) => ({ images: [], ...m, at_ms: t(at), ...(reqs ? { reqs: reqs.map(t) } : {}), ...(took ? { took: took.map(t) } : {}) }));
  Object.assign(s, { state: "waiting", doing: "", turn_answers: "", turn_took: [], ...lead });
}, [msgs, lead, MIN]);
const you = (at, text) => ({ at, role: "you", text, reqs: [at] });
const lead = (at, text, req, took = [req]) => ({ at, role: "agent", text, answers: "you", reqs: [req], took });
const answer = (at, text, req, kind = "answer") => ({ at, role: "you", cue: true, kind, text, reqs: [req] });

test.beforeEach(async ({ cue }) => {
  await cue.open("desk");
  await cue.override("session_log_page", () => []);
  await cue.override("transcript_page", () => []);
});
const chatOf = (page) => page.locator(".dk-chat");
const waitOf = (page) => page.locator(".dk-chat .dk-wait");

test("several replies that only looked things up, in a row: one Checking line at the foot, none as a message", async ({ page, cue }) => {
  await lay(cue, [you(9, "Why is it slow?"), lead(8, "SHOW: #d2", 9), answer(7, "#d2 in full, as you asked:\nx", 9), lead(6, "SHOW: #d3", 9, [7]),
    answer(5, "#d3 in full, as you asked:\nx", 9), lead(4, "SHOW: #d5", 9, [5]), answer(3, "#d5 in full, as you asked:\nx", 9)], { state: "working", turn_answers: "you" });
  await openDesk(page);
  await expect(chatOf(page).getByText(/Checking/)).toHaveCount(1);
  await expect(waitOf(page)).toContainText("Checking #d5…");
  await expect(chatOf(page).locator(".cv-rv", { hasText: "Checking" })).toHaveCount(0);
  await expect(chatOf(page).getByText("Thinking", { exact: true })).toHaveCount(0);
});

test("its answer has come: no Checking anywhere, also in a chat opened later", async ({ page, cue }) => {
  await lay(cue, [you(9, "Is the retry item done?"), lead(8, "SHOW: #d2", 9), answer(7, "#d2 in full, as you asked:\nx", 9), lead(6, "Yes, it's ready to check.", 9, [7])]);
  await openDesk(page);
  await expect(chatOf(page)).toContainText("Yes, it's ready to check.");
  await expect(chatOf(page)).not.toContainText("Checking");
  await expect(chatOf(page)).not.toContainText("Looked at");
});

test("the lead's turn ended with nothing written: no Checking left, one line says what it did", async ({ page, cue }) => {
  await lay(cue, [you(9, "Is the retry item done?"), lead(8, "SHOW: #d2", 9), { at: 7, role: "you", cue: true, kind: "answer", text: "#d2 in full, as you asked:\nx" }]);
  await openDesk(page);
  await expect(chatOf(page).locator(".dk-did")).toHaveText("Looked at Feature #d2");
  await expect(chatOf(page)).not.toContainText("Checking");
});

test("a reply that only acted says what was done, never Checking", async ({ page, cue }) => {
  await lay(cue, [you(9, "Get the canvas bug going"), lead(8, "START: #d5 | why: you asked\nROUTE: #d3 -> host-lead | why: same files", 9)]);
  await openDesk(page);
  await expect(chatOf(page).locator(".dk-did")).toHaveCount(1);
  await expect(chatOf(page).locator(".dk-did")).toHaveText("Started Bug #d5 · Gave Feature #d3 to host-lead");
  await expect(chatOf(page)).not.toContainText("Checking");
});

test("notes to one session, reply after reply, for one request: said once; a closed item's note never reads Checking", async ({ page, cue }) => {
  await lay(cue, [you(9, "Tell it to carry on"), lead(8, "NOTE: #d5 | carry on", 9), answer(7, "From host-lead on #d5 (Host page):\nok", 9, "question"), lead(6, "NOTE: #d5 | thanks", 9, [7]),
    you(5, "And the old one?"), lead(4, "NOTE: #zz9 | leave it as it is", 5)]);
  await openDesk(page);
  await expect(chatOf(page).locator(".dk-did")).toHaveText(["Sent to host-lead", "Sent to #zz9's session"]);
  await expect(chatOf(page)).not.toContainText("Checking");
});

test("two requests waiting on sessions: one line, for the newest; that one answered, the older one's still waiting", async ({ page, cue }) => {
  const thread = [you(9, "Did the footer change?"), lead(8, "I'll ask.\nNOTE: #d5 | did you change the footer?", 9), you(7, "Is search in?"), lead(6, "Asking too.\nNOTE: #d3 | is search in?", 7)];
  await lay(cue, thread);
  await openDesk(page);
  await expect(waitOf(page)).toHaveCount(1);
  await expect(waitOf(page).locator(".cv-what")).toHaveText("Checking with search-centre…");
  await expect(chatOf(page)).not.toContainText("Waiting on you for your reply");
  await lay(cue, [...thread, answer(5, "From search-centre on #d3 (Search):\nyes", 7, "question"), lead(4, "Search is in.", 7, [5])]);
  await expect(waitOf(page).locator(".cv-what")).toHaveText("Checking with host-lead…");
  await lay(cue, [...thread, answer(5, "From search-centre on #d3 (Search):\nyes", 7, "question"), lead(4, "Search is in.", 7, [5]), answer(3, "From host-lead on #d5 (Host page):\nno", 9, "question"), lead(2, "The footer is as it was.", 9, [3])]);
  await expect(waitOf(page)).toHaveCount(0);
});

test("the lead at work on your next message: its working line alone; a day later nothing is still checking", async ({ page, cue }) => {
  const asked = [you(9, "Did the footer change?"), lead(8, "I'll ask.\nNOTE: #d5 | did you change the footer?", 9)];
  await lay(cue, [...asked, you(1, "And the header?")], { state: "working", turn_answers: "you" });
  await openDesk(page);
  await expect(chatOf(page).getByText("Thinking", { exact: true })).toHaveCount(1);
  await expect(waitOf(page)).toHaveCount(0);
  await lay(cue, [you(1501, "Did the footer change?"), lead(1500, "I'll ask.\nNOTE: #d5 | did you change the footer?", 1501)]);
  await expect(chatOf(page).locator(".cv-agent", { hasText: "I'll ask." })).toHaveCount(1);
  await expect(chatOf(page)).not.toContainText("Checking");
});

test("hands-free reads none of these lines, only the answer", async ({ page, cue }) => {
  await lay(cue, [you(9, "Is it done?"), lead(8, "SHOW: #d2", 9), answer(7, "#d2 in full, as you asked:\nx", 9), lead(6, "NOTE: #d5 | carry on", 9, [7]), answer(5, "From host-lead on #d5 (Host page):\nok", 9, "question"), lead(4, "Yes, it's done.", 9, [5])]);
  await openDesk(page);
  expect(await page.evaluate(() => hfReplies(sessionOf("lead")).map((r) => r.text))).toEqual(["Yes, it's done."]);
});
