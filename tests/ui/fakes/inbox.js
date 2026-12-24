// Fakes for the Inbox's records (inbox_list, inbox_mark, the "inbox" event): kept in the page. ?inbox=1 starts with a
// loop's summary (its run is "inb-run": a spec sends that run with "loop-runs"), a message asked for, and an ask
// answered yesterday. ?inbox=files: one message a loop sent with files (two pictures, a page, a file, one missing).
// ?inbox=old (#1673): a message from yesterday, one from four days ago, and a question from the Desk lead four days
// old, still waiting on you. As the real one, inbox_list archives what was left three days (a question waiting on you
// never), Clear all archives the rest but such a question, and Restore brings one back. ?inbox=folded (#1674): one
// message from the Desk lead with two earlier ones about the same item folded into it.
CueBridge.area("inbox", (w) => {
  const rec = (r) => ({ run_id: "", session_id: "", title: "", body: "", said: "", read_ms: null, done_ms: null, ...r });
  const list = w.q.get("inbox") === "1" ? [
    rec({ id: "n1", kind: "loop", run_id: "inb-run", session_id: "s-sweep", title: "Nightly test sweep finished", body: "The check passes after 4 rounds.", at_ms: w.now() - 20 * 60000 }),
    rec({ id: "n2", kind: "msg", session_id: "s-charts", title: "chart-fixes: the two charts you asked about", body: "Both now start at zero.\n\nThe second one also lost its doubled legend.", at_ms: w.now() - 70 * 60000 }),
    rec({ id: "n3", kind: "ask", session_id: "s-docs", title: "docs-site asked to run a command", body: "npm run build:search", said: "Allowed", at_ms: w.now() - 26 * 3600000, read_ms: w.now() - 26 * 3600000, done_ms: w.now() - 26 * 3600000 }),
  ] : w.q.get("inbox") === "files" ? [
    rec({ id: "f1", kind: "msg", run_id: "inb-run", session_id: "s-charts", title: "Latency charts for this week", body: "p95 dropped after Tuesday's cache change.", at_ms: w.now() - 5 * 60000, attachments: [
      { name: "latency.svg", path: "/cue/inbox/f1/0-latency.svg", kind: "svg", size: 2400 },
      { name: "dashboard.png", path: "/cue/inbox/f1/1-dashboard.png", kind: "image", size: 48213 },
      { name: "report.html", path: "/cue/inbox/f1/2-report.html", kind: "html", size: 9120 },
      { name: "raw.csv", path: "/cue/inbox/f1/3-raw.csv", kind: "file", size: 1830000 },
      { name: "trace.json", path: "", kind: "missing", size: 0 },
    ] }),
  ] : w.q.get("inbox") === "old" ? [
    rec({ id: "o1", kind: "msg", session_id: "s-charts", title: "Charts redone", body: "Both start at zero now.", at_ms: w.now() - 26 * 3600000 }),
    rec({ id: "o2", kind: "msg", session_id: "s-sweep", title: "Sweep found nothing", body: "All 312 tests pass.", at_ms: w.now() - 4 * 86400000 }),
    rec({ id: "desk:cue:9:0", kind: "msg", session_id: "s-lead", title: "Release 0.2 now?", body: "Everything on the list has landed.", at_ms: w.now() - 4 * 86400000 - 60000 }),
  ] : w.q.get("inbox") === "folded" ? [
    rec({ id: "desk:cue:when:12:9:0", kind: "msg", session_id: "s-lead", title: "Task #12 is done", body: "Header stays put. It's ready for your check.", at_ms: w.now() - 10 * 60000, earlier: [
      { title: "#12 header fix: one more look", body: "It changes how every chat scrolls.", at_ms: w.now() - 3 * 3600000 },
      { title: "Task #12 waits on you", body: "Say yes in the Desk chat and it lands.", at_ms: w.now() - 50 * 60000 },
    ] }),
  ] : [];
  const sorted = () => [...list].sort((a, b) => b.at_ms - a.at_ms);
  // A question from the Desk lead not yet answered (db/inbox.rs inbox_waits_on_you).
  const waits = (r) => !r.done_ms && r.kind === "msg" && r.id.startsWith("desk:") && /\?(?=\s|$)/.test(`${r.title}\n${r.body}`);
  const sweep = () => {
    for (const r of list) {
      if (!r.done_ms && Math.max(r.at_ms, r.restored_ms || 0) < w.now() - 3 * 86400000 && !waits(r)) Object.assign(r, { done_ms: w.now(), auto_archived: true });
    }
  };
  return {
    inbox_list: () => { sweep(); return sorted(); },
    inbox_clear: () => {
      const at = w.now();
      for (const r of list.filter((x) => !x.done_ms && !waits(x))) Object.assign(r, { done_ms: at, read_ms: r.read_ms || at });
      w.emit("inbox", sorted());
      return null;
    },
    inbox_restore: ({ id }) => {
      const r = list.find((x) => x.id === id && x.done_ms);
      if (!r) return null;
      Object.assign(r, { done_ms: null, auto_archived: false, restored_ms: w.now() });
      w.emit("inbox", sorted());
      return null;
    },
    // A question dismissed (#1944): kept in the Archive as "Dismissed", as hub/inbox.rs inbox_dismiss keeps it.
    inbox_dismiss: ({ key, sid, title, body }) => {
      const at = w.now(), id = `ask:pass:${key}`;
      list.splice(0, list.length, ...list.filter((x) => x.id !== id), { id, kind: "ask", run_id: "", session_id: sid, title, body: String(body).trim(), said: "Dismissed", at_ms: at, read_ms: at, done_ms: at });
      w.emit("inbox", sorted());
      return null;
    },
    inbox_mark: ({ id, read, done }) => {
      // As the real one: each set once (Done reads it too), neither marks it unread again while it isn't Done, one
      // that's gone changes nothing, and the list is sent only when something changed.
      const r = list.find((x) => x.id === id);
      if (!r) return null;
      const was = [r.read_ms, r.done_ms];
      if (read || done) r.read_ms = r.read_ms || w.now();
      else if (!r.done_ms) r.read_ms = null;
      if (done) r.done_ms = r.done_ms || w.now();
      if (r.read_ms !== was[0] || r.done_ms !== was[1]) w.emit("inbox", sorted());
      return null;
    },
  };
});
