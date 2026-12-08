// Fakes for the Inbox's records (inbox_list, inbox_mark, the "inbox" event): kept in the page. ?inbox=1 starts with a
// loop's summary (its run is "inb-run": a spec sends that run with "loop-runs"), a message asked for, and an ask
// answered yesterday.
CueBridge.area("inbox", (w) => {
  const rec = (r) => ({ run_id: "", session_id: "", title: "", body: "", said: "", read_ms: null, done_ms: null, ...r });
  const list = w.q.get("inbox") === "1" ? [
    rec({ id: "n1", kind: "loop", run_id: "inb-run", session_id: "s-sweep", title: "Nightly test sweep finished", body: "The check passes after 4 rounds.", at_ms: w.now() - 20 * 60000 }),
    rec({ id: "n2", kind: "msg", session_id: "s-charts", title: "chart-fixes: the two charts you asked about", body: "Both now start at zero.\n\nThe second one also lost its doubled legend.", at_ms: w.now() - 70 * 60000 }),
    rec({ id: "n3", kind: "ask", session_id: "s-docs", title: "docs-site asked to run a command", body: "npm run build:search", said: "Allowed", at_ms: w.now() - 26 * 3600000, read_ms: w.now() - 26 * 3600000, done_ms: w.now() - 26 * 3600000 }),
  ] : [];
  const sorted = () => [...list].sort((a, b) => b.at_ms - a.at_ms);
  return {
    inbox_list: () => sorted(),
    inbox_mark: ({ id, read, done }) => {
      // As the real one: each set once (Done reads it too), a false clears nothing, one that's gone changes nothing,
      // and the list is sent only when something changed.
      const r = list.find((x) => x.id === id);
      if (!r) return null;
      const was = [r.read_ms, r.done_ms];
      if (read || done) r.read_ms = r.read_ms || w.now();
      if (done) r.done_ms = r.done_ms || w.now();
      if (r.read_ms !== was[0] || r.done_ms !== was[1]) w.emit("inbox", sorted());
      return null;
    },
  };
});
