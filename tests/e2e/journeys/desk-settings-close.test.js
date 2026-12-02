// A Desk's settings box (#1258's calm view: its title, three lines, a box to tell the lead, an Esc at its top right)
// closes in the real window the ways a box does (#1247): Esc, a click outside it, and its Close. The Desk is made
// as New Desk makes one (Start Desk), so it has what a just-made Desk has; the box is opened each way there is
// (the Desk's Settings under its counts, the Desks menu's "Desk settings…", the side list's gear). In Chromium on the
// fake bridge it closes (tests/ui/specs); here it's WKWebView and the real Cue.
// A Desk made today always saves "Pushing to main" in its Ask me before (ui/desk/home.js:401-403), so the first
// journey covers today's new Desk; the second covers a Desk on a project whose Ask me before was answered before #1258.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { journey } from "../lib/journey.js";
import { waitFor } from "../lib/poll.js";

/** A stand-in agent on PATH, so the Desk's lead never starts a real one: it only waits. */
function standIns(world) {
  const bin = path.join(world.root, "bin");
  fs.mkdirSync(bin);
  for (const name of ["claude", "codex", "pi"]) fs.writeFileSync(path.join(bin, name), "#!/bin/sh\nexec sleep 600\n", { mode: 0o755 });
  // First on PATH, the rest as it is (node, tmux, git): the stand-ins are found before any real agent.
  return [bin, process.env.PATH || ""].filter(Boolean).join(":");
}

/** A project folder: a git repository with one commit. */
function project(world) {
  const dir = path.join(world.root, "proj");
  fs.mkdirSync(dir);
  const git = (...a) => execFileSync("git", ["-C", dir, ...a], { stdio: "ignore", env: { ...process.env, HOME: world.home, GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@t", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@t" } });
  git("init", "-q", "-b", "main");
  fs.writeFileSync(path.join(dir, "README.md"), "e2e\n");
  git("add", ".");
  git("commit", "-qm", "first");
  return dir;
}

/** New Desk → its folder and name → Start Desk, as you'd do it; the new Desk's id once its lead and settings are in. */
async function startDesk(world, folder, name) {
  await world.ui.run(() => deskNewOpen());
  await (await world.ui.find("#nd-folder")).setValue(folder);
  await (await world.ui.find("#nd-name")).setValue(name);
  // Its Start Desk, once it takes a click (it waits for a name and a folder that's there; ui/desk/home.js ndFoot).
  await world.ui.waitUntil(() => !!document.querySelector('.nd-acts button[type="submit"]:not([disabled])'), "Start Desk ready to click");
  await world.ui.click('.nd-acts button[type="submit"]:not([disabled])');
  return world.ui.waitUntil((n) => {
    const d = (state.desk?.projects || []).find((x) => x.name === n);
    return d?.lead && d.lands?.lines?.length && !document.querySelector(".nd-scrim") && (d.id || d.project);
  }, "the new Desk with its lead and its settings lines", 30_000, name);
}

/** Where focus is and what the box holds, read in the window. */
const look = (world) => world.ui.run(() => {
  const dlg = document.querySelector(".ld-dialog"), a = document.activeElement;
  const where = !a || a === document.body ? "body" : a.closest?.(".ld-tell-box") || a.classList?.contains("ld-tell-box") ? "tell box" : dlg?.contains(a) ? "elsewhere in the box" : `outside the box (${a.tagName.toLowerCase()}${a.className ? "." + String(a.className).split(" ").join(".") : ""})`;
  return { open: !!dlg, scrim: !!document.querySelector(".ld-scrim"), calm: !!dlg?.classList.contains("ld-calm"), title: dlg?.querySelector("#ld-title")?.textContent || "", focus: where, leaving: !!lands?.leaving, changed: !!(lands && landsChanged(lands)), set: !!lands };
});

/** Every call of the box's Esc (landsEscape, from app/keys.js keyDeleteAsk) and of its leave (landsLeave), with what it
 *  found: so a failure says whether the key reached the box and why it stayed. */
const watchHandlers = (world) => world.ui.run(() => {
  window.__ld = [];
  if (!window.__ldWrapped) {
    window.__ldWrapped = true;
    const esc = window.landsEscape, leave = window.landsLeave;
    window.landsEscape = function () { const r = esc.apply(this, arguments); window.__ld.push({ fn: "landsEscape", took: r }); return r; };
    window.landsLeave = function () {
      const before = lands && { changed: landsChanged(lands), set: landsSetChanged(lands), ask: landsAskChanged(lands), mach: landsMachChanged(lands), model: landsModelChanged(lands), on: landsOnChanged(lands), busy: !!lands.busy };
      leave.apply(this, arguments);
      window.__ld.push({ fn: "landsLeave", before, after: lands ? { leaving: !!lands.leaving } : "closed" });
    };
    window.addEventListener("keydown", (e) => window.__ld.push({ fn: "keydown", key: e.key, target: e.target?.className || e.target?.tagName }), true);
  }
});

const opens = {
  "its Settings under the counts": async (world, id) => {
    await world.ui.run(() => DESK_CLICKS.desk2bSessions());
    await world.ui.click(`.dk-strip .dk-ab [data-lands-change="${id}"]`);
  },
  "the Desks menu's Desk settings…": async (world, id) => {
    await world.ui.click("[data-hv-menu]");
    await world.ui.click(`[data-hv-desk-set="${id}"]`);
  },
  "the side list's gear": async (world, id) => {
    await world.ui.click(`[data-desk-c-gear="${id}"]`);
  },
};

const closes = {
  Esc: (world) => world.ui.b.keys("Escape"),
  "a click outside it": (world) => world.ui.b.action("pointer").move({ x: 6, y: 120, origin: "viewport" }).down().up().perform(),
  "its Close": (world) => world.ui.click('.ld-dialog [data-ld="close"]'),
};

/** Every way of opening the box, each closed every way; fails naming each time it stayed open, with where focus was
 *  and what the box's handlers did. CUE_E2E_SAY=1 prints every time. */
async function openAndCloseEveryWay(world, id) {
  await watchHandlers(world);
  const seen = [];
  for (const [opened, open] of Object.entries(opens)) {
    for (const [how, close] of Object.entries(closes)) {
      // The Desk itself, nothing over it.
      await world.ui.run((d) => { lands = null; DESK_CLICKS.deskGo?.({ dataset: { deskGo: d } }); renderMain(); }, id);
      try {
        await open(world, id);
        await world.ui.waitUntil(() => !!document.querySelector(".ld-dialog"), "the box open");
      } catch (e) {
        seen.push({ opened, how, gone: false, error: `couldn't open: ${e.message.split("\n")[0]}` });
        continue;
      }
      const atOpen = await look(world);
      await world.ui.run(() => { window.__ld = []; });
      await close(world);
      let gone = true;
      await waitFor(() => look(world).then((l) => !l.open && !l.scrim), "the box gone", { timeout: 3_000 }).catch(() => { gone = false; });
      const after = await look(world);
      const calls = await world.ui.run(() => window.__ld);
      seen.push({ opened, how, gone, atOpen, after, calls });
    }
  }
  if (process.env.CUE_E2E_SAY) console.log(JSON.stringify(seen, null, 1));
  const stuck = seen.filter((s) => !s.gone);
  assert.deepEqual(stuck, [], `the box stayed open ${stuck.length} of ${seen.length} times:\n${JSON.stringify(stuck, null, 1)}`);
}

/** A private Cue whose agents are stand-ins, and a new Desk on a fresh project made with New Desk; its id. */
async function newDesk(world) {
  await world.quit();
  await world.launch({ PATH: standIns(world) });
  return startDesk(world, project(world), "Close test");
}

journey("a just-made Desk's settings box closes on Esc, a click outside and its Close, however it was opened", async (world) => {
  await openAndCloseEveryWay(world, await newDesk(world));
});

// A Desk on a project whose Ask me before was answered before #1258 without "Pushing to main": a setting left over
// from then, saved here directly on purpose (nothing in today's window saves one). The box's third line reads the
// same ("Asks you before a release or deleting anything."), and it must close the same.
journey("the settings box of a Desk on a project asked before without a push to main closes too", async (world) => {
  const id = await newDesk(world);
  const askProject = await world.ui.run((d) => deskOf(d).ask_before.project, id);
  await world.ui.run((p) => { invoke("ask_before_set", { project: p, kinds: ["release", "data"] }); }, askProject);
  await world.ui.waitUntil((p) => JSON.stringify(state.settings.project.oneway.set?.[p]) === '["release","data"]', "the project's Ask me before saved", 10_000, askProject);
  await openAndCloseEveryWay(world, id);
});
