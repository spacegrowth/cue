// A loop the Desk lead drafted (#583, its LOOP: line): its chat shows the move, then the add-on's loop card for the
// draft (Start loop, Edit, Not now), given as the Desk's own (desk:<project>), never as the lead's chat: a loop
// started from it gets a session of its own. Without the add-on, the move's line alone.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";

const draft = { name: "Forecast fixes", project: "weather", folder: "/Users/me/weather", goal: "Make the forecast tests pass", done_when: "every forecast test passes", check: "npm test", decisions: "every", rounds: 4, time_min: 60, spend_usd: 8 };
const move = { id: "l1", project: "cue", item_id: null, by: "web-lead", sid: "lead", text: "Drafted \"Forecast fixes\" for weather, for you to start", why: "", at: Math.floor((NOW - 60 * 1000) / 1000), undo: "none", act: "loop", draft };

test("a loop the lead drafted shows in its chat as the move and the add-on's card for the draft", async ({ page, cue }) => {
  await cue.open("desk");
  // The add-on's card, as a stand-in: what it was given to draw.
  await page.evaluate(() => {
    addOn.reply = (sid, text) => {
      const m = /^```cue-loop\n([\s\S]*)\n```$/.exec(text);
      return { text: m ? "" : text, after: m ? `<div class="lp-test-card" data-sid="${sid}">${m[1].replace(/</g, "&lt;")}</div>` : "" };
    };
  });
  await openDesk(page);
  await cue.change((st, mv) => { st.desk.projects.find((p) => p.project === "cue").decisions.push(mv); }, move);
  const row = page.locator('.dk-chat .dk-act[data-key="act:l1"]');
  await expect(row.locator(".mg-lh")).toHaveText("Drafted \"Forecast fixes\" for weather, for you to start");
  const card = row.locator(".lp-test-card");
  await expect(card).toHaveAttribute("data-sid", "desk:cue");
  expect(JSON.parse(await card.textContent())).toEqual(draft);
});

test("without the add-on a drafted loop is its line alone", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, mv) => { st.desk.projects.find((p) => p.project === "cue").decisions.push(mv); }, move);
  const row = page.locator('.dk-chat .dk-act[data-key="act:l1"]');
  await expect(row.locator(".mg-lh")).toHaveText("Drafted \"Forecast fixes\" for weather, for you to start");
  await expect(row).not.toContainText("cue-loop");
});

// #970: the reply that drafted it shows its words without the LOOP line, the draft's card sits right under that reply
// (the move keeps whole seconds, so its own time can fall before the reply's), and the card reads at the chat's size.
test("the drafting reply hides its LOOP line, the card sits under it, its rows at the chat's text size", async ({ page, cue }) => {
  await cue.open("desk");
  await page.evaluate(() => {
    addOn.reply = (sid, text) => {
      const m = /^```cue-loop\n([\s\S]*)\n```$/.exec(text);
      return { text: m ? "" : text, after: m ? `<div class="lp-rec"><div class="lp-kv"><span class="lp-kv-k">Done when</span><span class="lp-kv-v lp-test-v">every forecast test passes</span></div></div>` : "" };
    };
  });
  await openDesk(page);
  const line = "LOOP: weather | name: Forecast fixes | goal: Make the forecast tests pass | done when: every forecast test passes | check: npm test | rounds: 4 | time: 60 | spend: $8 | decisions: every";
  await cue.change((st, a) => {
    st.desk.projects.find((p) => p.project === "cue").decisions.push(a.move);
    const lead = st.sessions.find((s) => s.session_id === "lead");
    lead.thread.push({ role: "agent", at_ms: a.move.at * 1000 + 400, text: `Here's a loop for the forecast tests.\n\n${a.line}` });
  }, { move, line });
  const chat = page.locator(".dk-chat");
  await expect(chat).toContainText("Here's a loop for the forecast tests.");
  await expect(chat).not.toContainText("LOOP:");
  await expect(chat).not.toContainText("goal: Make the forecast tests pass");
  const row = chat.locator('.dk-act[data-key="act:l1"]');
  await expect(row.locator(".lp-rec")).toHaveCount(1);
  const words = chat.locator("p", { hasText: "Here's a loop for the forecast tests." });
  expect(await words.evaluate((w, r) => !!(w.compareDocumentPosition(r) & Node.DOCUMENT_POSITION_FOLLOWING), await row.elementHandle())).toBe(true);
  const size = (l) => l.evaluate((e) => getComputedStyle(e).fontSize);
  const body = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--type-body").trim());
  expect(await size(words)).toBe(await size(row.locator(".lp-test-v")));
  expect(await size(row.locator(".lp-kv-k"))).toBe(await size(words));
  expect(body).not.toBe("");
  await expect(page.locator(".dk-board [title]")).toHaveCount(0);
});

test("a LOOP line Cue made no card for stays as its words", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await page.evaluate(() => { sessionOf("lead").thread.push({ at_ms: Date.now(), role: "agent", text: "LOOP: nowhere | name: Lost | goal: x | done when: y" }); renderMain(); });
  await expect(page.locator(".dk-chat")).toContainText("LOOP: nowhere");
});

// #978, #1686: the lead drafted the same loop three times; Not now on one puts away only that card, through a redraw
// and a reload; the others stay, and one it drafts after that shows.
test("Not now on one of the lead's drafts of a loop puts away only that card, kept through a redraw and a reload", async ({ page, cue }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  const moves = [1, 2, 3].map((n) => ({ ...move, id: `l${n}`, at: move.at - (3 - n) * 60, draft: { ...draft, rounds: n + 2 } }));
  const show = async () => {
    await openDesk(page);
    await cue.change((st, mv) => { st.desk.projects.find((p) => p.project === "cue").decisions.push(...mv); }, moves);
    await expect(page.locator('.dk-chat .dk-act[data-key="act:l3"] .mg-lh')).toHaveCount(1);
  };
  await cue.open("desk");
  await show();
  const cards = page.locator(".dk-chat .dk-act .lp-rec");
  await expect(cards).toHaveCount(3);
  const left = async () => {
    await expect(cards).toHaveCount(2);
    await expect(page.locator('.dk-chat .dk-act[data-key="act:l3"] .lp-rec')).toHaveCount(0);
  };
  await page.locator('.dk-chat .dk-act[data-key="act:l3"] [data-lp-dhide]').click();
  await left();
  await page.evaluate(() => renderMain());
  await expect(page.locator('.dk-chat .dk-act[data-key="act:l1"] .mg-lh')).toHaveCount(1);
  await left();
  await page.reload();
  await page.locator('#app [data-view="board"]').waitFor();
  await show();
  await left();
  // Drafted again after Not now: offered anew.
  await cue.change((st, mv) => { st.desk.projects.find((p) => p.project === "cue").decisions.push({ ...mv, at: Math.floor(Date.now() / 1000) + 5 }); }, { ...move, id: "l4", draft: { ...draft, rounds: 5 } });
  await expect(page.locator('.dk-chat .dk-act[data-key="act:l4"] .lp-rec')).toHaveCount(1);
  await expect(cards).toHaveCount(3);
});

// #1037: Start loop on the lead's draft card opens the new loop's page on Loops, picked in the list.
test("Start loop on the lead's draft card opens the new loop's page, picked in Loops", async ({ page, cue }) => {
  await cue.open("desk");
  await openDesk(page);
  await cue.change((st, mv) => { st.desk.projects.find((p) => p.project === "cue").decisions.push(mv); }, move);
  const start = page.locator('.dk-chat .dk-act[data-key="act:l1"] .lp-rec [data-lp-dstart]');
  await expect(start).toHaveText("Start loop");
  await start.click();
  expect((await cue.called("loop_start_draft")).args).toMatchObject({ sessionId: "desk:cue", draft: { goal: draft.goal } });
  const ids = await page.evaluate(() => ({ run: loopRuns[0].id, loop: loopRuns[0].loop_id }));
  const mid = page.locator(".lpv-mid[data-loop-page]");
  await expect(mid).toHaveAttribute("data-loop-page", ids.loop);
  await expect(mid).toHaveAttribute("data-run", ids.run);
  await expect(mid.locator(".dkh-n")).toHaveText("Forecast fixes");
  await expect(page.locator(".lpv-row.on")).toHaveAttribute("data-lp-sel", ids.loop);
});
