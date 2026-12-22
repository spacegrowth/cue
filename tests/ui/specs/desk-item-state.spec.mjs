// One item, one state (#1147): an item whose holder's turn ended on it says the same thing in its head, its row in
// Items, its holder's row on the left and the line under its holder's chat (desk/item_state.js deskItemNow).
import { test, expect, openDesk } from "./cue.mjs";

/** Item d5 held by host, its holder's turn over on it saying `text`, `more` set on the item. */
const endedOn = (cue, text, more = {}) => cue.change((st, [text, more]) => {
  const t0 = Date.now() - 120000;
  Object.assign(st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5"), { state: "working", now_on: true, said: [{ at: t0 + 6000, by: "host-lead", text, sid: "host" }], latest: text, ...more });
  Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "waiting", doing: "", since_ms: t0 + 5000, thread: [{ role: "you", text: "About #d5 (x): go on", at_ms: t0 }, { role: "agent", text, at_ms: t0 + 5000 }] });
}, [text, more]);
/** The four places: the item's head state, its row's sentence and band, its holder's row word, the chat's foot. */
const fourOf = (page, id = "d5") => page.evaluate((id) => {
  const text = (sel) => (document.querySelector(sel)?.textContent || "").replace(/\s+/g, " ").trim();
  const row = document.querySelector(`.dkn-items [data-desk-item="${id}"]`);
  return {
    head: text(".dk-right .dkh-item .dkh-st"),
    row: text(`.dkn-items [data-desk-item="${id}"] .dkn-full`),
    band: row?.closest("[data-dkn-band]")?.dataset.dknBand,
    left: text('.dkn-side [data-desk-chat-of="host"]'),
    foot: text('.dk-right [data-desk-chat="host"] [data-key="where"]'),
  };
}, id);

test("an item pushed and waiting for your release says so in its head, its row, its holder's row and under its chat (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  // Its holder stopped on it (the Desk lead settling the stop), its last words: pushed, waiting for your release.
  await endedOn(cue, "Committed and pushed to main. Waiting for your release.", { stopped: true });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const words = "Pushed · waiting for your release";
  await expect.poll(async () => (await fourOf(page)).head).toBe(words);
  const f = await fourOf(page);
  expect(f.row).toBe(words);                    // not "Stopped · the Desk lead is on it. Next: it commits"
  expect(f.band).toBe("blocked");               // under Asking you (#1586), not Working
  expect(f.left).toContain("#d5 · pushed · waiting for your release");
  expect(f.left).not.toMatch(/\bidle\b/);
  expect(f.foot).toContain(words);
  expect(f.foot).not.toContain("Waiting on you for your reply");
});

test("a stopped item whose holder is idle says Stopped in all four places, with no Next after it (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await endedOn(cue, "Found it: the header centres on the wrong box.", { stopped: true });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect.poll(async () => (await fourOf(page)).head).toBe("Stopped");
  const f = await fourOf(page);
  expect(f.row).toBe("Stopped · the Desk lead is on it");
  expect(f.band).toBe("working");               // its session has it, nobody at it now: Working, in amber (#1586)
  expect(f.left).toContain("#d5 · stopped · the Desk lead is on it");
  expect(f.foot).toContain("Stopped · the Desk lead is on it");
  expect(f.foot).not.toContain("Waiting on you for your reply");
});

/** deskItemNow of item `id` as the window has it now: null, or its short words and whether it waits on you. */
const nowOf = (page, id = "d5") => page.evaluate((id) => { const n = deskItemNow(deskItem("cue", id)); return n && { short: n.short, you: n.you }; }, id);
/** What waits on you on the cue Desk, counted each way the window counts it: the header's chip (hvDeskGoing), Home's
 *  list of Desks (deskWaitingItems), Items' Asking you and Ready to check; Waiting on you's rows; the Progress popover. */
const counts = (page) => page.evaluate(() => {
  const d = deskOf("cue"), ta = deskTaskApprovals(d);
  return { head: hvDeskGoing(d).waits, home: deskWaitingItems(d).length, desk: (({ asks, check }) => asks.length + check.length)(deskGroups("cue", ta)), asks: deskGroups("cue", ta).asks.map((i) => i.id), prog: deskProgress("cue", ta) };
});

test("only a release that waits on you counts: other lines that say release or pushed don't (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const yes = ["Committed and pushed to main. Waiting for your release.", "Pushed. It is up to you to release.", "Pushed to main, ready for your go-ahead to release",
    "Pushed. Waiting for your OK to release.", "Pushed; the release is yours to cut.", "Pushed. Release waits on you.",
    "Pushed. Waiting for you to release it.", "Pushed. Ready for you to release.", "Pushed, no more work, waiting for your release.",
    "Tests didn't fail, pushed to main, waiting for your release.", "Pushed to main, not released yet, waiting for your release."];
  const no = ["Pushed to main; no release needed, you can test it", "Not pushed yet: waiting for the build.", "The header pushed back the list. Release notes updated.",
    "I'll release it once the tests pass.", "Pushed. Waiting for the release build to finish.", "Pushed. Not waiting for a release.",
    "Pushed. Waiting for Sam's release.", "I haven't pushed yet; waiting for your release.", "Not pushed: waiting on your release approval"];
  for (const t of yes) { await endedOn(cue, t, { stopped: true }); expect(await nowOf(page), t).toMatchObject({ you: true }); }
  for (const t of no) { await endedOn(cue, t, { stopped: true }); expect(await nowOf(page), t).toEqual({ short: "Stopped", you: false }); }
});

test("a release that waits on you by your first name counts too, as the sessions are told to call you; someone else's doesn't (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => { st.settings.owner = { ...(st.settings.owner || {}), first: "Robin" }; });
  await openDesk(page);
  for (const t of ["Committed and pushed to main. Waiting for Robin's release.", "Pushed. Waiting for Robin's OK to release.", "Pushed. Waiting on Robin to release.", "Pushed; it's up to Robin to release.", "Pushed, ready for when Robin releases it."]) {
    await endedOn(cue, t, { stopped: true });
    expect(await nowOf(page), t).toMatchObject({ you: true });
  }
  for (const t of ["Pushed. Waiting for Sam's release.", "Pushed. Robin, no release needed."]) {
    await endedOn(cue, t, { stopped: true });
    expect(await nowOf(page), t).toEqual({ short: "Stopped", you: false });
  }
});

test("with its holder at work the item's own words stay: no release state, no Stopped (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await endedOn(cue, "Committed and pushed to main. Waiting for your release.");
  await cue.change((st) => Object.assign(st.sessions.find((x) => x.session_id === "host"), { state: "working", doing: "Editing desk.js", doing_ms: Date.now() - 5000 }));
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  expect(await nowOf(page)).toBeNull();
  await expect.poll(async () => (await fourOf(page)).foot).toContain("Editing desk.js");
  const f = await fourOf(page);
  expect(f.band).toBe("working");
  for (const w of Object.values(f)) expect(w).not.toContain("release");
});

test("an item that waits on something else, not pushed, says Waits in all four places and stays under Working (#1147, #1444, #1586)", async ({ page, cue }) => {
  await cue.open("desk");
  await endedOn(cue, "The fix is in. Waiting for the build to finish.", { waiting: "Waiting for the build to finish." });
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect.poll(async () => (await fourOf(page)).head).toBe("Waiting");
  const f = await fourOf(page);
  expect(f.row).toBe("Waits: Waiting for the build to finish.");
  expect(f.band).toBe("working");
  expect(f.left).toContain("#d5 · waits: Waiting for the build to finish.");
  expect(f.foot).toContain("Waits: Waiting for the build to finish.");
});

test("the pushed item counts once as waiting on you everywhere and is in the Progress popover (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await endedOn(cue, "Found it.", { stopped: true });
  await openDesk(page);
  const before = await counts(page);
  expect(before.asks).not.toContain("d5");
  await endedOn(cue, "Committed and pushed to main. Waiting for your release.", { stopped: true });
  const after = await counts(page);
  expect(after.asks).toContain("d5");
  expect([after.head - before.head, after.home - before.home, after.desk - before.desk]).toEqual([1, 1, 1]);
  expect(after.prog).toContain("Pushed · waiting for your release");
});

test("a session holding two items: its row, its head and its chat speak of the same one; an item's page, of that item (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await endedOn(cue, "Found it.", { stopped: true, updated: 1 });
  // A second item of host's, newer: the one its row is on (desk/sessions.js deskSessItem), pushed and waiting for your release.
  await cue.change((st) => {
    const d = st.desk.projects.find((x) => x.project === "cue"), d5 = d.items.find((i) => i.id === "d5");
    d.items.push({ ...structuredClone(d5), id: "d6b", title: "Second of host's", stopped: false, updated: Math.floor(Date.now() / 1000), said: [{ ...d5.said[0], text: "Pushed to main. Waiting for your release." }] });
  });
  await openDesk(page);
  const sessOn = () => page.evaluate(() => [deskSessOn("host")?.id, deskHeadWord(sessionOf("host"))]);
  expect(await sessOn()).toEqual(["d6b", "Pushed · waiting for your release"]);
  await expect.poll(async () => (await fourOf(page, "d6b")).left).toContain("#d6b · pushed · waiting for your release");
  // d5's page: its head and the line under the chat are d5's, not the other item's.
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  await expect.poll(async () => (await fourOf(page)).head).toBe("Stopped");
  expect((await fourOf(page)).foot).toContain("Stopped · the Desk lead is on it");
  // d6b's page: its own.
  await page.locator('.dkn-items [data-desk-item="d6b"]').first().click();
  await expect.poll(async () => (await fourOf(page, "d6b")).head).toBe("Pushed · waiting for your release");
  expect((await fourOf(page, "d6b")).foot).toContain("Pushed · waiting for your release");
});

test("only the holder's own latest words count: not your note or the lead's, not words its session has said more since (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const t = "Committed and pushed to main. Waiting for your release.";
  await endedOn(cue, "Found it.", { stopped: true });
  await cue.change((st, t) => { st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5").said.push({ at: Date.now(), by: "You", text: t }, { at: Date.now(), by: "The lead", text: t }); }, t);
  expect(await nowOf(page)).toEqual({ short: "Stopped", you: false });
  await endedOn(cue, t, { stopped: true });
  expect(await nowOf(page)).toMatchObject({ you: true });
  await cue.change((st) => st.sessions.find((x) => x.session_id === "host").thread.push({ role: "agent", text: "Looking at the tests again.", at_ms: Date.now() }));
  expect(await nowOf(page)).toEqual({ short: "Stopped", you: false });
});

test("asking you, to check, queued and crew-held items keep their own words (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const t = "Committed and pushed to main. Waiting for your release.";
  for (const more of [{ state: "needs_you" }, { state: "to_check" }, { state: "queued" }, { holder: { kind: "crew", sid: "agent-x", lead_sid: "host", name: "x" } }]) {
    await endedOn(cue, t, more);
    expect(await nowOf(page), JSON.stringify(more)).toBeNull();
  }
});

test("off the Desk the holder's chat keeps its own line: the Board says Waiting on you for your reply (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await endedOn(cue, "Committed and pushed to main. Waiting for your release.", { stopped: true });
  const lines = await page.evaluate(() => {
    const s = sessionOf("host"), was = view, out = { desk: whereNow(null, s) };
    view = "board"; out.board = whereNow(null, s); view = was;
    return out;
  });
  expect(lines.desk).toContain("Pushed · waiting for your release");
  expect(lines.board).toContain("Waiting on you for your reply");
});

test("Before you go lists the pushed item with where it stands and a box to its session, never Looks right (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await endedOn(cue, "Committed and pushed to main. Waiting for your release.", { stopped: true });
  const html = await page.evaluate(() => deskAwayItem(deskItem("cue", "d5"), deskOf("cue")));
  expect(html).toContain("Pushed · waiting for your release");
  expect(html).not.toContain("looks_right");
});

test("a Desk lead holding an item itself keeps its own words in its row, head and chat: they're about the Desk (#1147)", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  const lead = await page.evaluate(() => deskLead(deskOf("cue")).sid);
  await cue.change((st, lead) => {
    const i = st.desk.projects.find((x) => x.project === "cue").items.find((x) => x.id === "d5");
    Object.assign(i, { state: "working", now_on: true, holder: { kind: "lead", sid: lead, name: "lead" }, said: [{ at: Date.now() - 60000, sid: lead, by: "lead", text: "Pushed. Waiting for your release." }] });
    Object.assign(st.sessions.find((x) => x.session_id === lead), { state: "waiting", doing: "" });
  }, lead);
  expect(await page.evaluate((lead) => [deskSessNow(lead), deskSessNowShown(lead)], lead)).toEqual([null, null]);
});
