// The UI tests' world says api-server, web-app, a machine with a long name and so on. For the website every one of
// those becomes a made-up shop's name (world.mjs's shopfront and friends): each answer and each event the fake bridge
// hands the window passes through this table first. Session ids aren't renamed (the window sends them back).
const PAIRS = [
  ["agent-relay", "checkout-flow"], ["order-engine", "payments"], ["filings-bot", "newsletter-bot"], ["backtester", "image-resizer"],
  ["data-pipeline", "catalog-import"], ["web-app", "shopfront"], ["api-server", "orders-api"], ["me@my-long-ubuntu-box.lan", "test-box"],
  // Machines short enough that a Board card shows the whole name (test-server came out "test-…erver").
  ["my-long-ubuntu-box", "test-box"], ["build-box", "ci-box"], ["chart_lines", "search_index"], ["tests/lines", "tests/search"],
  ["quotes endpoint", "products endpoint"], ["the order router so partial fills reuse the same broker session", "checkout so retries reuse the same payment session"],
  ["make the line detector survive data gaps", "make the importer skip broken rows"], ["broker", "payment"], ["relay:list", "npm run report"], ["per executor", "per session"], ["Each executor's", "Each session's"], ["an executor is retired", "a session is closed"], ["the successor", "the next one"], ["Quotes", "Prices"], ["quotes", "prices"],
];
// Whole messages about other kinds of work, each replaced by a line about the shop (the rest of the string with it).
const LINES = [
  ["Pulled the latest annual report", "Drafted this week's newsletter from the changelog into `drafts/`."],
  ["The backtest for the breakout setup finished", "The thumbnail benchmark finished: resizing is 3x faster with the new cache."],
];

// What the window sends back is put back the other way, so the fakes know the names they gave (machines, projects).
const BACK = [["ci-box", "build-box"], ["checkout-flow", "agent-relay"], ["payments", "order-engine"], ["newsletter-bot", "filings-bot"],
  ["image-resizer", "backtester"], ["catalog-import", "data-pipeline"], ["shopfront", "web-app"], ["orders-api", "api-server"]];

/** Installs the renaming in the page before its scripts run (page.addInitScript). */
export const renameInPage = (page) => page.addInitScript(([pairs, lines, back]) => {
  const esc = (s) => s.replace(/[.*+?^${}()|[\]\\/]/g, "\\$&");
  const rename = (v) => {
    if (v == null || (typeof v !== "object" && typeof v !== "string")) return v;
    let j = JSON.stringify(v);
    for (const [from, to] of lines) j = j.replace(new RegExp(`${esc(from)}(?:[^"\\\\]|\\\\.)*`, "g"), to);
    for (const [from, to] of pairs) j = j.replace(new RegExp(esc(from), "g"), to);
    // alerts is also a session id: renamed only where it's a name, a project or a folder.
    j = j.replace(/(?<!(?:_id|Id|"sid|"session)":)"alerts"/g, '"notifier"').replace(/\/alerts\b/g, "/notifier");
    return JSON.parse(j);
  };
  let tauri;
  Object.defineProperty(window, "__TAURI__", {
    configurable: true,
    get: () => tauri,
    set: (t) => {
      const invoke = t.core.invoke, listen = t.event.listen;
      const unname = (a) => { if (a == null) return a; let j = JSON.stringify(a); for (const [from, to] of back) j = j.split(`"${from}"`).join(`"${to}"`); return JSON.parse(j); };
      t.core.invoke = (cmd, args) => invoke(cmd, unname(args)).then(rename);
      t.event.listen = (name, f) => listen(name, (e) => f(rename(e)));
      tauri = t;
    },
  });
}, [PAIRS, LINES, BACK]);
