// An item sent on to a fresh session (#1147): its page's chat is all of the item's story, each earlier holder's work on
// it first, a hand-off band ("Handed off from host-lead to cue-d5-2"), then the session that has it now. Never drawn
// shorter once it showed more, however often Cue's state comes in; and scrolled up to read, it stays where you are
// while the status line under it ticks ("Waiting on you · Ns").
import { test, expect, openDesk } from "./cue.mjs";

const H = 3600e3;
/** #d5 moved from host-lead to a fresh session, cue-d5-2, which waits on you: its thread the last 3 messages, more of
 *  its own in Cue's log before them; host-lead's work on it in its log, between its two stints' times.
 *  `fresh`: all of cue-d5-2's messages are in its thread (its log has nothing before them, as for a session just
 *  started), and its log lags: what leaves the thread isn't in it yet; each read after the first answers `lateMs` later. */
async function handedOn(cue, page, { fresh = false, lateMs = 0, failFirst = false, harness = "claude" } = {}) {
  await cue.open("desk");
  await cue.change((st, harness) => {
    const H = 3600e3, t = Date.now(), d = st.desk.projects.find((x) => x.project === "cue"), it = d.items.find((i) => i.id === "d5");
    const base = st.sessions.find((x) => x.session_id === "host");
    const said = (n, at) => ({ at_ms: at, role: n % 2 ? "agent" : "you", text: n % 2 ? `Fresh reply ${n}` : `Fresh ask ${n}` });
    st.sessions.push({ ...base, session_id: "fresh", name: "cue-d5-2", state: "waiting", doing: "", since_ms: t - 60e3, harness, thread: [7, 8, 9].map((n) => said(n, t - (10 - n) * 60e3)) });
    Object.assign(it, { holder: { kind: "session", sid: "fresh", name: "cue-d5-2" }, moved_from: { kind: "session", sid: "host", name: "host-lead" }, former_holders: ["host"],
      stints: [{ sid: "host", from: t - 9 * H, until: t - 2 * H }, { sid: "fresh", from: t - 2 * H }] });
  }, harness);
  await cue.override("transcript_page", () => []);
  await cue.override("session_log_page", ({ sessionId, beforeMs }, { fresh, lateMs }) => {
    if (sessionId !== "fresh") return [];
    if (fresh) {
      globalThis.__freshReads = (globalThis.__freshReads || 0) + 1;
      return globalThis.__freshReads > 1 && lateMs ? new Promise((ok) => setTimeout(() => ok([]), lateMs)) : [];
    }
    const H = 3600e3, t = Date.now();
    return Array.from({ length: 7 }, (_, n) => ({ at_ms: t - 2 * H + n * 60e3, role: n % 2 ? "agent" : "you", text: n % 2 ? `Fresh reply ${n}` : `Fresh ask ${n}` })).filter((e) => e.at_ms < beforeMs);
  }, { fresh, lateMs });
  await cue.override("session_log", ({ sessionId }, failFirst) => {
    const H = 3600e3, t = Date.now();
    if (sessionId !== "host") return [];
    // `failFirst`: the first read of it fails (Cue busy, the log locked).
    if (failFirst && !globalThis.__heldFailed) { globalThis.__heldFailed = true; return Promise.reject("busy"); }
    return [
      { at_ms: t - 10 * H, role: "agent", text: "Before the item: another job." },
      { at_ms: t - 9 * H + 1000, role: "you", text: "Fix the canvas for hosted sessions." },
      { at_ms: t - 8 * H, role: "agent", text: "Host found the canvas opener skips hosted ones." },
      ...Array.from({ length: 30 }, (_, n) => ({ at_ms: t - 7 * H + n * 60e3, role: n % 2 ? "agent" : "you", text: n % 2 ? `Host reply ${n}` : `Host ask ${n}` })),
      { at_ms: t - 1 * H, role: "agent", text: "After the item: on something else." },
    ];
  }, failFirst);
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  return page.locator('.dk-right [data-desk-chat="fresh"]');
}
/** What the chat shows, top to bottom: "band" for a hand-off, else each message's words. */
const shown = (chat) => chat.evaluate((c) => [...c.querySelectorAll(".dk-hoff, .cv-you-text, .cv-agent .cv-text, .cv-agent .msg")].filter((e) => !e.parentElement.closest(".cv-agent .msg")).map((e) => e.classList.contains("dk-hoff") ? "band" : e.textContent.trim()));

test("an item's chat shows its earlier holder's work above the hand-off band, then its holder's, and never fewer", async ({ page, cue }) => {
  const chat = await handedOn(cue, page);
  const band = chat.locator(".dk-hoff");
  await expect(band).toHaveCount(1);
  await expect(band.locator(".dk-hoff-a")).toHaveText("Handed off from host-lead to cue-d5-2");
  await expect(chat.locator(".dk-earlier")).toContainText("Host found the canvas opener skips hosted ones.");
  await expect(chat).toContainText("Fresh ask 0");
  await expect(chat).toContainText("Fresh reply 9");
  // Only what it did on the item: not host-lead's work before it or after it moved on.
  await expect(chat).not.toContainText("Before the item");
  await expect(chat).not.toContainText("After the item");
  const all = await shown(chat);
  const at = (w) => all.findIndex((x) => x.includes(w));
  expect(at("Fix the canvas for hosted sessions.")).toBeLessThan(at("band"));
  expect(at("Host reply 29")).toBeLessThan(at("band"));
  expect(at("band")).toBeLessThan(at("Fresh ask 0"));
  expect(at("Fresh ask 0")).toBeLessThan(at("Fresh reply 9"));
  // Its holder's start is the band: no "Start of the conversation" under it.
  await expect(chat.locator(".cv-older")).toHaveCount(0);
  await expect(chat).not.toContainText("Start of the conversation");
  // State pushes (the status line, the holder's steps, a reply): every draw shows at least as much as the one before.
  let most = all.length;
  for (let n = 0; n < 8; n++) {
    // A new reply in: the thread keeps its last 3, so its oldest leaves it (Cue's log has it, the chat keeps it).
    await cue.change((st, n) => {
      const s = st.sessions.find((x) => x.session_id === "fresh");
      s.since_ms = Date.now() - n * 1000;
      if (n === 3) s.thread = [...s.thread.slice(1), { at_ms: Date.now(), role: "agent", text: "Fresh reply 11" }];
    }, n);
    await page.waitForTimeout(150);
    const now = await shown(chat);
    expect(now.length).toBeGreaterThanOrEqual(most);
    most = Math.max(most, now.length);
  }
  await expect(chat.locator(".dk-hoff")).toHaveCount(1);
  await expect(chat).toContainText("Fresh reply 7");
  await expect(chat).toContainText("Fresh reply 11");
});

/** cue-d5-2's thread: its oldest message leaves it and `text` comes in. */
const trim = (cue, text) => cue.change((st, text) => { const s = st.sessions.find((x) => x.session_id === "fresh"); s.thread = [...s.thread.slice(1), { at_ms: Date.now(), role: "agent", text }]; }, text);

test("a fresh holder's messages that leave its thread stay in the item's chat, though its log had nothing before them", async ({ page, cue }) => {
  // All of cue-d5-2's messages were in its thread when its chat opened: the first read of its log found nothing
  // before them, and the log hasn't caught up with what leaves the thread.
  const chat = await handedOn(cue, page, { fresh: true });
  await expect(chat).toContainText("Fresh reply 7");
  await expect(chat.locator(".dk-hoff")).toHaveCount(1);
  await expect(chat).not.toContainText("Start of the conversation");
  await trim(cue, "Fresh reply 10");
  await expect(chat).toContainText("Fresh reply 10");
  await page.waitForTimeout(300);
  for (const w of ["Fresh reply 7", "Fresh ask 8", "Fresh reply 9", "Fresh reply 10"]) await expect(chat).toContainText(w);
  await expect(chat).not.toContainText("Start of the conversation");
});

test("a second message leaving the thread while the log is still being read stays too", async ({ page, cue }) => {
  const chat = await handedOn(cue, page, { fresh: true, lateMs: 3000 });
  await expect(chat).toContainText("Fresh reply 7");
  // The first leaves: a read of the log goes out and answers late; the second leaves meanwhile.
  await trim(cue, "Fresh reply 10");
  await expect(chat).toContainText("Fresh reply 10");
  await trim(cue, "Fresh reply 11");
  await expect(chat).toContainText("Fresh reply 11");
  await page.waitForTimeout(200);
  for (const w of ["Fresh reply 7", "Fresh ask 8"]) await expect(chat).toContainText(w);
  // The read answers (the log still without them): they stay.
  await page.clock.runFor(3500);
  await page.waitForTimeout(200);
  for (const w of ["Fresh reply 7", "Fresh ask 8", "Fresh reply 9", "Fresh reply 10", "Fresh reply 11"]) await expect(chat).toContainText(w);
});

test("scrolled up in an item's chat, it stays where you are as its thread trims and new replies come in", async ({ page, cue }) => {
  const chat = await handedOn(cue, page, { fresh: true });
  await expect(chat.locator(".dk-earlier")).toContainText("Host reply 29");
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight < 24)).toBe(true);
  await chat.hover();
  await page.mouse.wheel(0, -500);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeGreaterThan(300);
  const top = await chat.evaluate((c) => c.scrollTop);
  for (let n = 10; n < 14; n++) {
    await page.clock.runFor(1000);
    await trim(cue, `Fresh reply ${n}\n\n${"A longer reply that takes room. ".repeat(12)}`);
    await page.waitForTimeout(200);
  }
  expect(Math.abs((await chat.evaluate((c) => c.scrollTop)) - top)).toBeLessThan(4);
});

test("scrolled up in an item's chat, it stays there while its waiting line ticks", async ({ page, cue }) => {
  const chat = await handedOn(cue, page);
  await expect(chat.locator(".dk-earlier")).toContainText("Host reply 29");
  await expect(chat).toContainText("Waiting on you");
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight < 24)).toBe(true);
  // A wheel of yours, up.
  await chat.hover();
  await page.mouse.wheel(0, -600);
  await expect.poll(() => chat.evaluate((c) => c.scrollHeight - c.scrollTop - c.clientHeight)).toBeGreaterThan(300);
  const top = await chat.evaluate((c) => c.scrollTop);
  // The clock runs: the status line ticks, Cue's state comes in, the Desk's lead chat beside it keeps at its end.
  for (let n = 0; n < 4; n++) {
    await page.clock.runFor(1000);
    await cue.change((st, n) => {
      const l = st.sessions.find((x) => x.session_id === "lead");
      l.doing = `Step ${n}`;
      l.thread = [...l.thread, { at_ms: Date.now(), role: "agent", text: `Lead note ${n}\n\nmore\n\nmore` }];
      st.sessions.find((x) => x.session_id === "fresh").since_ms = Date.now() - n * 1000;
    }, n);
    await page.waitForTimeout(150);
  }
  expect(Math.abs((await chat.evaluate((c) => c.scrollTop)) - top)).toBeLessThan(4);
  await expect(chat).toContainText("Waiting on you");
});

test("an item that went A, B, then back to A shows A's first stretch once, above B, and each band at its time", async ({ page, cue }) => {
  await cue.open("desk");
  await cue.change((st) => {
    const H = 3600e3, t = (globalThis.__t = Date.now()), d = st.desk.projects.find((x) => x.project === "cue"), it = d.items.find((i) => i.id === "d5");
    const host = st.sessions.find((x) => x.session_id === "host");
    Object.assign(host, { state: "waiting", doing: "", thread: [{ at_ms: t - 30 * 60e3, role: "you", text: "Host back ask" }, { at_ms: t - 20 * 60e3, role: "agent", text: "Host back reply" }] });
    st.sessions.push({ ...host, session_id: "fresh", name: "cue-d5-2", thread: [] });
    Object.assign(it, { holder: { kind: "session", sid: "host", name: "host-lead" }, moved_from: { kind: "session", sid: "fresh", name: "cue-d5-2" }, former_holders: ["host", "fresh"],
      stints: [{ sid: "host", from: t - 9 * H, until: t - 5 * H }, { sid: "fresh", from: t - 5 * H, until: t - 2 * H }, { sid: "host", from: t - 2 * H }] });
  });
  await cue.override("transcript_page", () => []);
  // host-lead's log: its first stretch on the item, then back on it (the start of that, then its thread).
  const hostLog = () => { const H = 3600e3, t = globalThis.__t; return [
    { at_ms: t - 8 * H, role: "you", text: "Host first ask" }, { at_ms: t - 8 * H + 60e3, role: "agent", text: "Host first reply" },
    { at_ms: t - 2 * H - 30e3, role: "agent", text: "Host before it came back" },
    { at_ms: t - 2 * H + 1000, role: "you", text: "Host back start" }, { at_ms: t - 2 * H + 60e3, role: "agent", text: "Host back first reply" },
    { at_ms: t - 30 * 60e3, role: "you", text: "Host back ask" }, { at_ms: t - 20 * 60e3, role: "agent", text: "Host back reply" }]; };
  await cue.override("session_log_page", ({ sessionId, beforeMs }, src) => (sessionId === "host" ? (0, eval)(`(${src})`)().filter((e) => e.at_ms < beforeMs) : []), hostLog.toString());
  await cue.override("session_log", ({ sessionId }, src) => {
    const H = 3600e3, t = globalThis.__t;
    if (sessionId === "host") return (0, eval)(`(${src})`)();
    // cue-d5-2's work, and a message just after it let the item go (B's stint over: not pulled into A's by its lead-in).
    if (sessionId === "fresh") return [{ at_ms: t - 4 * H, role: "agent", text: "Fresh middle work" }, { at_ms: t - 2 * H + 30e3, role: "agent", text: "Fresh after it let go" }];
    return [];
  }, hostLog.toString());
  await openDesk(page);
  await page.locator('.dkn-items [data-desk-item="d5"]').first().click();
  const chat = page.locator('.dk-right [data-desk-chat="host"]');
  await expect(chat.locator(".dk-hoff .dk-hoff-a")).toHaveText(["Handed off from host-lead to cue-d5-2", "Handed off from cue-d5-2 to host-lead"]);
  await expect(chat).toContainText("Host back first reply");
  await expect(chat).toContainText("Fresh middle work");
  await page.waitForTimeout(300);
  const all = await shown(chat);
  expect(all.filter((x) => x === "Host first ask")).toHaveLength(1);
  expect(all.filter((x) => x === "Host first reply")).toHaveLength(1);
  expect(all.filter((x) => x === "Host back start")).toHaveLength(1);
  const at = (w) => all.indexOf(w), bands = all.flatMap((x, n) => (x === "band" ? [n] : []));
  expect(at("Host first reply")).toBeLessThan(bands[0]);
  expect(bands[0]).toBeLessThan(at("Fresh middle work"));
  expect(at("Fresh middle work")).toBeLessThan(bands[1]);
  expect(bands[1]).toBeLessThan(at("Host back start"));
  await expect(chat).not.toContainText("Fresh after it let go");
  // Its lead-in reaches no further back than where B's stint ended.
  await expect(chat).not.toContainText("Host before it came back");
  // Each band's time: when the item passed to the next holder.
  const hm = await page.evaluate(() => [5, 2].map((h) => new Date(globalThis.__t - h * 3600e3).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", hour12: false })));
  await expect(chat.locator(".dk-hoff .dk-hoff-b")).toHaveText([`${hm[0]} · the item passed to a fresh session`, `${hm[1]} · the item passed to a fresh session · what you write here goes to it now`]);
  await expect(chat).not.toContainText("Start of the conversation");
});

test("an earlier holder's log that couldn't be read is asked for again a few seconds later", async ({ page, cue }) => {
  const chat = await handedOn(cue, page, { failFirst: true });
  await expect(chat.locator(".dk-hoff")).toHaveCount(1);
  await expect(chat).not.toContainText("Host found the canvas opener skips hosted ones.");
  await expect(chat.locator(".dk-held")).toContainText("Loading host-lead's messages");
  await page.clock.runFor(6000);
  await expect(chat.locator(".dk-earlier")).toContainText("Host found the canvas opener skips hosted ones.");
});

test("a Codex holder's chat has no Start of the conversation under the band", async ({ page, cue }) => {
  const chat = await handedOn(cue, page, { harness: "codex" });
  await expect(chat.locator(".dk-hoff")).toHaveCount(1);
  await expect(chat).toContainText("Fresh ask 0");
  await page.waitForTimeout(300);
  await expect(chat.locator(".cv-older")).toHaveCount(0);
  await expect(chat).not.toContainText("Start of the conversation");
});

// #1339: an item that moved to a fresh session. Its page says where it went and links there, a question asked on it
// goes to the session that has it now, and the old session's own chat says where the item went.
test("a moved item's page links to the session that has it now, and your question goes there", async ({ page, cue }) => {
  const chat = await handedOn(cue, page);
  const band = chat.locator(".dk-hoff");
  await expect(band.locator(".dk-hoff-b")).toContainText("what you write here goes to it now");
  await expect(band.locator('.dk-hoff-a [data-desk-chat-of="fresh"]')).toHaveText("cue-d5-2");
  await page.locator(".dk-right .foot:not(.held) .composer textarea").fill("Does it open on the second try too?");
  await page.locator(".dk-right [data-desk-send]").click();
  await cue.called("desk_item_act", { id: "d5", act: "note", text: "Does it open on the second try too?" });
  await expect.poll(() => page.evaluate(() => deskOf("cue").decisions.find((c) => c.item_id === "d5" && c.delivery)?.delivery.session_id)).toBe("fresh");
});

test("the session an item moved off says in its own chat where the item went", async ({ page, cue }) => {
  await handedOn(cue, page);
  await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
  const old = page.locator('.dk-right [data-desk-chat="host"]');
  const moved = old.locator('.dk-moved[data-moved="d5"]');
  await expect(moved).toHaveCount(1);
  await expect(moved.locator(".dk-hoff-a")).toContainText("moved to cue-d5-2");
  await expect(moved.locator(".dk-hoff-b")).toContainText("what you write on its page goes there now");
  await moved.locator('[data-desk-chat-of="fresh"]').click();
  await expect(page.locator('.dk-right [data-desk-chat="fresh"]')).toHaveCount(1);
});

for (const scheme of ["light", "dark"]) {
  test(`the "moved to" line reads in Cue's own colors (${scheme})`, async ({ page, cue }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await handedOn(cue, page);
    await page.evaluate(() => deskShow({ kind: "chat", sid: "host" }));
    const moved = page.locator('.dk-right [data-desk-chat="host"] .dk-moved[data-moved="d5"]');
    await expect(moved).toHaveCount(1);
    // #1613: the item's name took the panel's colours (dark on the green band in light) on a line of its own.
    const look = await moved.evaluate((m) => {
      const v = (n) => { const p = document.createElement("i"); p.style.color = `var(${n})`; m.append(p); const c = getComputedStyle(p).color; p.remove(); return c; };
      const a = m.querySelector(".dk-hoff-a"), about = a.querySelector(".dk-about"), r = (e) => e.getBoundingClientRect();
      return { bg: getComputedStyle(m).backgroundColor, wantBg: (() => { const p = document.createElement("i"); p.style.background = "var(--bg)"; m.append(p); const c = getComputedStyle(p).backgroundColor; p.remove(); return c; })(),
        title: getComputedStyle(about).color, num: getComputedStyle(about.querySelector("b")).color, icon: getComputedStyle(about.querySelector(".dk-kic")).color,
        onBg: v("--on-bg"), muted: v("--on-bg-muted"), oneLine: Math.abs(r(about).top - r(a.querySelector(".dk-ref")).top) < 4 };
    });
    expect(look.bg).toBe(look.wantBg);
    expect(look.num).toBe(look.onBg);
    expect(look.title).toBe(look.muted);
    expect(look.icon).toBe(look.muted);
    expect(look.oneLine).toBe(true);
    await moved.screenshot({ path: test.info().outputPath(`moved-${scheme}.png`) });
    // A long title wraps: where the item went is never cut off.
    await page.setViewportSize({ width: 900, height: 600 });
    const who = moved.locator('[data-desk-chat-of="fresh"]');
    const cut = await who.evaluate((w) => { const a = w.closest(".dk-hoff-a"); return w.getBoundingClientRect().right > a.getBoundingClientRect().right + 1 || a.scrollWidth > a.clientWidth; });
    expect(cut).toBe(false);
  });
}

test("an earlier holder that's closed is drawn as the agent it was, from its stint's harness (#1713)", async ({ page, cue }) => {
  const chat = await handedOn(cue, page);
  await expect(chat.locator(".dk-earlier")).toContainText("Host found the canvas opener skips hosted ones.");
  // Each draw of an earlier holder's messages, with the agent it's drawn as.
  await page.evaluate(() => {
    const orig = chatHtml;
    globalThis.__drawnAs = [];
    chatHtml = function (it, s, h, ...rest) {
      if (String(s?.session_id || "").startsWith("held:host:")) globalThis.__drawnAs.push(h);
      return orig(it, s, h, ...rest);
    };
  });
  // host-lead is closed now: Cue no longer has its session, only its stint, which says it was a Codex.
  await cue.change((st) => {
    st.sessions = st.sessions.filter((x) => x.session_id !== "host");
    const it = st.desk.projects.find((x) => x.project === "cue").items.find((i) => i.id === "d5");
    it.stints[0].harness = "codex";
  });
  await expect.poll(() => page.evaluate(() => globalThis.__drawnAs.at(-1))).toBe("codex");
});
