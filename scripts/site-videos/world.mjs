// The made-up world the videos show: a web shop ("shopfront") and its API ("orders-api"), their sessions and a Desk with
// a day's work on it. Nothing here is anyone's real project, machine or name. Applied over the UI tests' "desk" scenario
// (its settings kept) with cue.change.

/** Replaces the scenario's projects, sessions and Desk with the made-up ones; `now` is the page's clock (ms). */
export function shopWorld(st, now) {
  const s = Math.floor(now / 1000);
  const ses = (id, name, extra = {}) => ({
    agent_pid: 9100000 + id.length, agents: 0, background: 0, cwd: "/work/shopfront", doing_ms: 0, driven_by: "", harness: "claude", hosted: true,
    iterm_session_id: "", kitty_listen_on: "", kitty_window_id: "", machine: "", project: "shopfront", prompt: "", queued: null, segments: [],
    session_id: id, since_ms: now - 20 * 60000, state: "idle", team: [], term_program: "", thread: [], tmux_pane: "", tty: "",
    transcript_path: `/Users/me/.claude/projects/-work-shopfront/${id}.jsonl`, wezterm_pane: "", name, ...extra,
  });
  st.projects = {
    "/work/shopfront": { key: "/work/shopfront", name: "shopfront", own: "shopfront", root: "/work/shopfront", top: "/work/shopfront" },
    "/work/orders-api": { key: "/work/orders-api", name: "orders-api", own: "orders-api", root: "/work/orders-api", top: "/work/orders-api" },
  };
  st.branches = { "/work/shopfront": "main", "/work/orders-api": "main" };
  st.items = [];
  st.history = [];
  st.sessions = [
    ses("lead", "shopfront-lead", {
      since_ms: now - 2 * 60000,
      thread: [
        { at_ms: now - 95 * 60000, role: "you", text: "Morning. Search feels slow on the product list, and the size chart is cut off on small screens." },
        { at_ms: now - 94 * 60000, role: "agent", text: "Added both.\n\n**Search results come in faster** went to **search-speed**.\n\n**Size chart fits small screens** is a small CSS change: it waits after search, since both touch the product page." },
        { at_ms: now - 30 * 60000, role: "you", text: "Thanks. Anything for me?" },
        { at_ms: now - 29 * 60000, role: "agent", text: "Nothing yet. **search-speed** is on step 2 of 3; it'll tell me when it's done and I'll put it in front of you to check." },
      ],
    }),
    ses("search", "search-speed", { state: "working", since_ms: now - 26 * 60000, doing: "Running the tests", doing_ms: now - 4 * 60000, prompt: "#12 Search results come in faster",
      thread: [{ at_ms: now - 26 * 60000, role: "you", text: "#12 Search results come in faster." }, { at_ms: now - 8 * 60000, role: "agent", text: "The list asked the server once per letter. It now waits until you stop typing. Running the tests." }] }),
    ses("cart", "cart-fix", { since_ms: now - 50 * 60000, thread: [{ at_ms: now - 70 * 60000, role: "you", text: "#9 Coupon field accepts spaces." }, { at_ms: now - 52 * 60000, role: "agent", text: "Done: spaces are trimmed before the code is checked. Landed." }] }),
    ses("api", "api-tests", { project: "orders-api", cwd: "/work/orders-api", since_ms: now - 3 * 3600000, thread: [] }),
  ];
  const item = (id, kind, title, state, extra = {}) => ({ project: "shopfront", id, kind, title, state, see: "", done_when: "", after: null, after_why: "", latest: "", ask: null,
    files: [], done_at: null, from: "you", holder: null, created: s - 3600, updated: s - 600, ...extra });
  st.desk = {
    installed_ms: now - 30 * 86400000,
    projects: [{
      project: "shopfront", lead: { sid: "lead", name: "shopfront-lead", state: "live" }, members: ["lead", "search", "cart"], checks: [],
      decisions: [{ project: "shopfront", item_id: "12", why: "Typing fast sent a request per letter.", undo: "can", id: "c1", call: true, by: "search-speed", sid: "search", text: "Wait 200 ms after the last key before searching", at: s - 480 }],
      items: [
        item("12", "feature", "Search results come in faster", "working", { holder: { kind: "session", sid: "search", name: "search-speed" }, latest: "step 2 of 3", see: "Type in Search on the product list: results come in as you type, without a pause.", created: s - 5640, updated: s - 480, files: ["src/search/list.ts"] }),
        item("13", "bug", "Size chart is cut off on small screens", "queued", { after: "12", after_why: "both change the product page", holder: { kind: "lead", sid: "lead", name: "shopfront-lead" }, from: "shopfront-lead", created: s - 5600, updated: s - 5600 }),
        item("9", "bug", "Coupon field accepts spaces", "done", { done_at: s - 3100, holder: { kind: "session", sid: "cart", name: "cart-fix" }, created: s - 7400, updated: s - 3100, commit: "4be19c0" }),
        item("8", "task", "Product photos load at the right size", "done", { done_at: s - 7900, holder: { kind: "session", sid: "cart", name: "cart-fix" }, created: s - 11000, updated: s - 7900, commit: "a73d2e1" }),
        item("7", "feature", "Free-shipping line in the cart", "done", { done_at: s - 10200, holder: { kind: "lead", sid: "lead", name: "shopfront-lead" }, created: s - 14000, updated: s - 10200, commit: "91c0b7f" }),
      ],
    }],
  };
}
