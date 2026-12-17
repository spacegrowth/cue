#!/usr/bin/env node
// A small MCP server for tests (#1712): `node mcp_test_server.js` speaks over stdio; `--http <port-file>` serves
// Streamable HTTP on a free port (written to <port-file>): plain JSON answers, except tools/call, which answers as an
// event stream, as many servers do. `--auth` refuses every request with 401 (a server that wants a sign-in).
// Tools: echo {text} → "echo: <text>", add {a, b} → the sum, fail → an error result. Every call is logged to
// $MCP_TEST_LOG when it's set, so a test can see the call reached the server.
const fs = require("fs");
const http = require("http");
const readline = require("readline");

const TOOLS = [
  { name: "echo", description: "Say the text back", inputSchema: { type: "object", properties: { text: { type: "string" } }, required: ["text"] } },
  { name: "add", description: "Add two numbers", inputSchema: { type: "object", properties: { a: { type: "number" }, b: { type: "number" } }, required: ["a", "b"] } },
  { name: "fail", description: "Always fails", inputSchema: { type: "object", properties: {} } },
];

function call(name, args) {
  if (process.env.MCP_TEST_LOG) fs.appendFileSync(process.env.MCP_TEST_LOG, JSON.stringify({ name, args }) + "\n");
  if (name === "echo") return { content: [{ type: "text", text: `echo: ${args?.text ?? ""}` }] };
  if (name === "add") return { content: [{ type: "text", text: String(Number(args?.a) + Number(args?.b)) }] };
  if (name === "fail") return { content: [{ type: "text", text: "it failed on purpose" }], isError: true };
  return null;
}

/** The answer to one message, or null for a notification. */
function answer(m) {
  if (m.id === undefined) return null;
  const ok = (result) => ({ jsonrpc: "2.0", id: m.id, result });
  if (m.method === "initialize") return ok({ protocolVersion: m.params?.protocolVersion ?? "2025-06-18", capabilities: { tools: {} }, serverInfo: { name: "cue-test", version: "1" } });
  // Two pages, so a client that reads only the first misses `fail`.
  if (m.method === "tools/list") return ok(m.params?.cursor ? { tools: TOOLS.slice(2) } : { tools: TOOLS.slice(0, 2), nextCursor: "2" });
  if (m.method === "tools/call") {
    const r = call(m.params?.name, m.params?.arguments);
    return r ? ok(r) : { jsonrpc: "2.0", id: m.id, error: { code: -32602, message: `no tool ${m.params?.name}` } };
  }
  if (m.method === "ping") return ok({});
  return { jsonrpc: "2.0", id: m.id, error: { code: -32601, message: `no method ${m.method}` } };
}

const i = process.argv.indexOf("--http");
if (i < 0) {
  const lines = readline.createInterface({ input: process.stdin });
  lines.on("line", (l) => {
    let m;
    try { m = JSON.parse(l); } catch { return; }
    const a = answer(m);
    if (a) process.stdout.write(JSON.stringify(a) + "\n");
  });
} else {
  const auth = process.argv.includes("--auth");
  const server = http.createServer((req, res) => {
    if (auth) { res.writeHead(401, { "www-authenticate": "Bearer" }); return res.end(); }
    if (req.method === "DELETE") { res.writeHead(200); return res.end(); }
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      let m;
      try { m = JSON.parse(body); } catch { res.writeHead(400); return res.end(); }
      const a = answer(m);
      if (!a) { res.writeHead(202); return res.end(); }
      if (m.method === "tools/call") {
        res.writeHead(200, { "content-type": "text/event-stream", "mcp-session-id": "s1" });
        return res.end(`event: message\ndata: ${JSON.stringify(a)}\n\n`);
      }
      res.writeHead(200, { "content-type": "application/json", "mcp-session-id": "s1" });
      res.end(JSON.stringify(a));
    });
  });
  server.listen(0, "127.0.0.1", () => fs.writeFileSync(process.argv[i + 1], String(server.address().port)));
}
