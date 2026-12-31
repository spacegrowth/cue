// The top of an item's chat says what the task is (#2088): on its page and in its session's own chat, the first row is
// its kind and number, its title, what it's about in plain words, who filed it and when, when work started, the plan,
// what happened since (sent back, moved, done) and one quiet button, What Cue sent, opening the exact text Cue sent
// the session. However long the chat, it's the first row. Cue's later messages (the lead's note, a send-back) open
// their exact text the same way; the hand-off is a short card, not the whole brief.
import { test, expect, openDesk } from "./cue.mjs";
import { NOW } from "./clock.mjs";
import { mkdirSync } from "node:fs";

const SHOT = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAFklEQVR4nGP4z8DwnwGIGRgY/jMwAAA6/wP9mE6OsgAAAABJRU5ErkJggg==";
const ABOUT = "The Canvas button does nothing in a session that runs on another machine. This makes it open there too.";
const BRIEF = ["Desk item #d5 (bug): Hosted sessions can't open the canvas", `About: ${ABOUT}`,
  "You'll see: A hosted session opens the canvas like any other.", "Done when: desk.spec checks it",
  "PLAN: #d5 | <your plan in a few plain lines>", "Say DONE: #d5 on a line of its own when it's done."].join("\n");
const OLD_BRIEF = "Desk item #d5 (bug): Hosted sessions can't open the canvas\nThe first brief, to web-2.";
const PLAN = "1. Find why the click is dropped for hosted sessions.\n2. Send the open through the host.\n3. Test it in light and dark.";

/** Sets fields on d5 (held by host): `f` runs in the page's state with the item. */
const setD5 = (cue, fields) => cue.change((st, f) => {
  const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5");
  Object.assign(it, f);
}, { created: Math.round(T(95) / 1000), ...fields });
const T = (min) => NOW - min * 60000;
const STATES = {
  new: { state: "queued", holder: null, steps: [], stints: [], about: ABOUT, from: "you", filed_from: { text: "Hosted sessions can't open the canvas: the button does nothing.", images: [SHOT], at: T(90) } },
  work: { about: ABOUT, steps: [T(80)], plan: PLAN, plan_at: T(75), plan_by: "host", plans_was: [{ text: "1. Look at the click.", at: T(78), by: "host" }], briefs: [{ at: T(80), to: "host", text: BRIEF }] },
  back: { about: ABOUT, steps: [T(80)], plan: PLAN, plan_at: T(75), plan_by: "host", briefs: [{ at: T(80), to: "host", text: BRIEF }],
    moves: [{ at: T(30), kind: "sent_back", from: "you", to: "host", why: "The button opens it, but the dark theme is white." }] },
  moved: { about: ABOUT, steps: [T(80)], plan: PLAN, plan_at: T(75), plan_by: "host", briefs: [{ at: T(80), to: "web-2", text: OLD_BRIEF }, { at: T(40), to: "host", text: BRIEF }],
    moves: [{ at: T(40), kind: "moved", from: "web-2", to: "host", why: "web-2 ran out of room; host knows the host side." }] },
  done: { about: ABOUT, steps: [T(80)], plan: PLAN, plan_at: T(75), plan_by: "host", briefs: [{ at: T(80), to: "host", text: BRIEF }], state: "done", done_at: Math.round(T(5) / 1000) },
};
const top = (page) => page.locator('.dk-right .dk-chat > :first-child');
const openItem = async (page) => { await page.locator('.dkn-items [data-desk-item="d5"]').first().click(); };

test("an item's page starts with what it is: kind and number, title, about, who filed it and when, started, the plan", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await setD5(cue, STATES.work);
  await openDesk(page);
  await openItem(page);
  const t = top(page);
  await expect(t).toHaveClass(/dkn-itop/);
  await expect(t.locator(".dkn-itop-h")).toHaveText("Bug #d5");
  await expect(t.locator(".dkn-itop-h svg")).toHaveCount(1);
  await expect(t.locator(".dkn-itop-t")).toHaveText("Hosted sessions can't open the canvas");
  await expect(t.locator(".dkn-itop-about")).toHaveText(ABOUT);
  await expect(t.locator(".dkn-itop-facts")).toContainText("Filed by web-lead");
  await expect(t.locator(".dkn-itop-facts")).toContainText("Started");
  await expect(t.locator('[data-top="plan"] .dkn-itop-plan')).toHaveText(PLAN);
  await expect(t.locator('[data-top="plan"]')).toContainText("By host-lead");
  // Earlier plans, quietly: one click.
  await expect(t.locator(".dkn-itop-plans")).toHaveCount(0);
  await t.locator(".mg-lk", { hasText: "Earlier plans · 1" }).click();
  await expect(top(page).locator(".dkn-itop-plans")).toContainText("1. Look at the click.");
  // The technical brief isn't in the summary: only behind What Cue sent, whole.
  await expect(top(page)).not.toContainText("Done when");
  await expect(top(page)).not.toContainText("PLAN: #d5");
  await top(page).locator(".mg-lk", { hasText: "What Cue sent" }).click();
  await expect(top(page).locator(".dkn-itop-sent")).toHaveText(BRIEF);
  await expect(page.locator(".dk-right [title]")).toHaveCount(0);
});

test("no about yet: its you'll-see line says what it is, never an empty heading", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await openItem(page);
  await expect(top(page).locator(".dkn-itop-about")).toHaveText("A hosted session opens the canvas like any other.");
});

test("at work with no plan it says so plainly; before it starts there's no plan part", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await setD5(cue, { steps: [T(10)] });
  await openDesk(page);
  await openItem(page);
  await expect(top(page).locator('[data-top="plan"]')).toHaveText(/The plan\s*host-lead hasn't written its plan yet\./);
  await setD5(cue, STATES.new);
  await expect(page.locator('.dk-right [data-desk-chat="item:d5"] > :first-child')).toHaveClass(/dkn-itop/);
  const t = page.locator('.dk-right [data-desk-chat="item:d5"] > :first-child');
  await expect(t.locator('[data-top="plan"]')).toHaveCount(0);
  await expect(t.locator(".dkn-itop-facts")).toContainText("Filed by You");
  await expect(t.locator(".dkn-itop-facts")).toContainText("Not started yet");
  // Your words and picture it was filed from, under it as before, the picture opening full size.
  await expect(t.locator(".dkn-iasked .thumb img")).toHaveCount(1);
});

test("what happened since: sent back and moved with when and why, done last; from its stints when the hub keeps no moves", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await setD5(cue, STATES.back);
  await openDesk(page);
  await openItem(page);
  const story = top(page).locator(".dkn-itop-story li");
  await expect(story).toHaveCount(1);
  await expect(story.first()).toContainText("Sent back to host-lead");
  await expect(story.first()).toContainText("The button opens it, but the dark theme is white.");
  await setD5(cue, { ...STATES.moved, moves: undefined, stints: [{ sid: "web-2", from: T(80), until: T(40) }, { sid: "host", from: T(40), until: null }],
    backs: [{ why: "Not yet: still white.", at_ms: T(20) }], state: "done", done_at: Math.round(T(5) / 1000) });
  await expect(story).toHaveCount(3);
  await expect(story.nth(0)).toContainText("Moved from web-2 to host-lead");
  await expect(story.nth(1)).toContainText("Sent back");
  await expect(story.nth(1)).toContainText("Not yet: still white.");
  await expect(story.nth(2)).toContainText("Done");
});

test("What Cue sent shows the latest brief whole, and an earlier one when picked", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await setD5(cue, STATES.moved);
  await openDesk(page);
  await openItem(page);
  await top(page).locator(".mg-lk", { hasText: "What Cue sent" }).click();
  await expect(top(page).locator(".dkn-itop-sent")).toHaveText([BRIEF]);
  await top(page).locator(".mg-lk", { hasText: /^Earlier · to web-2/ }).click();
  await expect(top(page).locator(".dkn-itop-sent")).toHaveText([BRIEF, OLD_BRIEF]);
  await top(page).locator(".mg-lk", { hasText: "Hide what Cue sent" }).click();
  await expect(top(page).locator(".dkn-itop-sent")).toHaveCount(0);
});

test("its session's own chat starts with it too, however long the chat, on Codex and Pi as on Claude Code", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await setD5(cue, STATES.work);
  await openDesk(page);
  for (const harness of ["claude", "codex", "pi"]) {
    await cue.change((st, [h, at]) => {
      const s = st.sessions.find((x) => x.session_id === "host");
      s.harness = h;
      s.thread = Array.from({ length: 60 }, (_, n) => ({ role: n % 2 ? "assistant" : "you", text: `Message ${n}`, at_ms: at + n * 1000 }));
    }, [harness, T(60)]);
    await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
    const t = page.locator('.dk-right [data-desk-chat="host"] > :first-child');
    await expect(t, harness).toHaveClass(/dkn-itop/);
    await expect(t.locator(".dkn-itop-t")).toHaveText("Hosted sessions can't open the canvas");
    // Its top is reached by scrolling to it: nothing to load by hand first.
    const reached = await page.evaluate(() => {
      const c = document.querySelector('.dk-right [data-desk-chat="host"]');
      let sc = c;
      while (sc && !(/(auto|scroll)/.test(getComputedStyle(sc).overflowY) && sc.scrollHeight > sc.clientHeight)) sc = sc.parentElement;
      if (!sc) return "no scroller";
      sc.scrollTop = 0;
      const a = c.firstElementChild.getBoundingClientRect(), b = sc.getBoundingClientRect();
      return a.top >= b.top - 1 && a.top < b.bottom;
    });
    expect(reached, harness).toBe(true);
  }
});

test("Cue's hand-off reads short: title and what it's about, its whole text behind What Cue sent", async ({ page, cue }) => {
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await page.evaluate(([text, at]) => { sessionOf("host").thread.push({ at_ms: at, role: "you", text }); deskShow({ kind: "chat", sid: "host" }); }, [BRIEF, T(1)]);
  await page.locator('.dk-right [data-desk-c-stab="activity"]').click();
  const card = page.locator(".dk-right .dkn-sact .mg-hand");
  await expect(card.locator(".dk-hand-t")).toHaveText("Hosted sessions can't open the canvas");
  await expect(card.locator(".dk-hand-a")).toHaveText(ABOUT);
  await expect(card).not.toContainText("You'll see");
  await expect(card).not.toContainText("PLAN:");
  await card.locator(".mg-lk", { hasText: "What Cue sent" }).click();
  await expect(page.locator(".dk-right .dkn-sact .mg-hand .dk-hand-full")).toHaveText(BRIEF);
});

test("the lead's note in a session's chat opens Cue's exact text", async ({ page, cue }) => {
  const NOTE = "Note from the Desk lead on Desk item #d5 (Hosted sessions can't open the canvas): Check the dark theme too.\nIf there's more to do on it after all, say so.";
  await cue.open("desk", { frozen: true });
  await openDesk(page);
  await page.evaluate(([text, at]) => { sessionOf("host").thread.push({ at_ms: at, role: "you", text }); deskShow({ kind: "chat", sid: "host" }); }, [NOTE, T(1)]);
  const band = page.locator('.dk-right [data-desk-chat="host"] [data-lead-note="got"]');
  await expect(band).toHaveCount(1);
  await band.locator(".mg-lk", { hasText: "What Cue sent" }).click();
  await expect(page.locator('.dk-right [data-desk-chat="host"] [data-lead-note="got"] .dk-note-full')).toHaveText(NOTE);
});

/** Scrolled to the chat's top, and kept there once earlier messages have come in and the chat has settled. */
const atTop = async (page, loc) => {
  await expect.poll(async () => {
    await page.waitForTimeout(150);
    return loc.evaluate((el) => { el.scrollIntoView({ block: "start" }); const c = el.closest(".dkn-spm") || document.body, a = el.getBoundingClientRect(); return a.top >= c.getBoundingClientRect().top - 2 && a.top < window.innerHeight / 2; });
  }).toBe(true);
  await page.waitForTimeout(300);
  await loc.evaluate((el) => el.scrollIntoView({ block: "start" }));
};
// The after shots for #2088's review: each state on the item's page and in its session's chat, light and dark. An
// ordinary run saves them in its own output folder, so it changes nothing git keeps; the review's pictures in
// docs/reviews/2088-after change only when asked for on purpose (CUE_REVIEW_SHOTS=1).
for (const scheme of ["light", "dark"]) {
  test(`after shots (${scheme})`, async ({ page, cue }) => {
    const dir = process.env.CUE_REVIEW_SHOTS === "1" ? "docs/reviews/2088-after" : test.info().outputPath("2088-after");
    mkdirSync(dir, { recursive: true });
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1400, height: 1000 });
    await cue.open("desk", { frozen: true });
    await openDesk(page);
    for (const [name, f] of Object.entries(STATES)) {
      await cue.open("desk", { frozen: true });
      await setD5(cue, f);
      await openDesk(page);
      await openItem(page);
      const first = page.locator(".dk-right .dk-chat > :first-child");
      await expect(first).toHaveClass(/dkn-itop/);
      await atTop(page, first);
      await page.mouse.move(0, 0);
      await page.locator(".dk-right").screenshot({ path: `${dir}/${name}-item-${scheme}.png`, animations: "disabled", caret: "hide" });
      if (name === "new") continue;   // no session has it yet: no session chat
      await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
      const s = page.locator('.dk-right [data-desk-chat="host"] > :first-child');
      await expect(s).toHaveClass(/dkn-itop/);
      await atTop(page, s);
      await page.locator(".dk-right").screenshot({ path: `${dir}/${name}-session-${scheme}.png`, animations: "disabled", caret: "hide" });
    }
  });
}
