// Fakes for the Inbox's records (inbox_list, inbox_mark, the "inbox" event): kept in the page. ?inbox=1 starts with a
// loop's summary (its run is "inb-run": a spec sends that run with "loop-runs"), a message asked for, and an ask
// answered yesterday. ?inbox=files: one message a loop sent with files (two pictures, a page, a file, one missing).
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
  ] : [];
  const sorted = () => [...list].sort((a, b) => b.at_ms - a.at_ms);
  return {
    inbox_list: () => sorted(),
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
