#!/usr/bin/env node
// A small MCP server for tests (#1712): `node mcp_test_server.js` speaks over stdio; `--http <port-file>` serves
// Streamable HTTP on a free port (written to <port-file>): plain JSON answers, except tools/call, which answers as an
// event stream, as many servers do. `--auth` refuses every request with 401 (a server that wants a sign-in);
// `--oauth` wants one it can give, through the MCP spec's authorization (`oauthServer` below). `--sse-to <url>`
// answers a GET as an SSE stream whose `endpoint` is <url>.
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
  const oauth = process.argv.includes("--oauth") ? oauthServer() : null;
  const server = http.createServer((req, res) => {
    if (auth) { res.writeHead(401, { "www-authenticate": "Bearer" }); return res.end(); }
    if (oauth && oauth(req, res)) return;
    // `--sse-to <url>`: the older SSE way, its stream naming <url> (another site) as where to POST.
    const sseTo = process.argv.indexOf("--sse-to");
    if (sseTo > 0 && req.method === "GET") {
      res.writeHead(200, { "content-type": "text/event-stream" });
      return res.write(`event: endpoint\ndata: ${process.argv[sseTo + 1]}\n\n`);
    }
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

/**
 * `--oauth`: the MCP spec's authorization, as a server and its own authorization server: /mcp answers 401 naming its
 * protected-resource metadata until it's sent a token it gave; the metadata names this server as the authorization
 * server, whose metadata offers registration. /authorize redirects at once to the client's address with a code (no
 * page: a test follows it without a browser), checking the client, its address and the PKCE challenge; /token trades
 * the code (checking the verifier) or a refresh token for a token good for `--ttl <seconds>` (default an hour).
 * Each token handed out is logged ({ grant }) to $MCP_TEST_LOG.
 */
function oauthServer() {
  const crypto = require("crypto");
  const t = process.argv.indexOf("--ttl");
  const ttl = t > 0 ? Number(process.argv[t + 1]) : 3600;
  // `--no-metadata`: an older server (the spec's 2025-03-26) that describes nothing, its endpoints at the usual places.
  const bare = process.argv.includes("--no-metadata");
  // `--file-link <authorize|token|register>`: a hostile one, that endpoint of its a file on your Mac.
  const fl = process.argv.indexOf("--file-link");
  const fileLink = fl > 0 ? process.argv[fl + 1] : "";
  const endpoint = (which, real) => (fileLink === which ? "file:///etc/passwd" : real);
  // `--as-elsewhere`: its protected-resource metadata names an authorization server that describes nothing.
  const asElsewhere = process.argv.includes("--as-elsewhere");
  const clients = new Map(), codes = new Map(), tokens = new Map(), refreshes = new Map();
  let n = 0;
  const json = (res, status, v) => { res.writeHead(status, { "content-type": "application/json" }); res.end(JSON.stringify(v)); };
  const logged = (v) => process.env.MCP_TEST_LOG && fs.appendFileSync(process.env.MCP_TEST_LOG, JSON.stringify(v) + "\n");
  const body = (req) => new Promise((r) => { let b = ""; req.on("data", (d) => (b += d)); req.on("end", () => r(b)); });
  const issue = (res, client, grant) => {
    const access = `a${++n}`, refresh = `r${n}`;
    tokens.set(access, Date.now() + ttl * 1000);
    refreshes.set(refresh, client);
    logged({ grant, access });
    json(res, 200, { access_token: access, token_type: "Bearer", expires_in: ttl, refresh_token: refresh });
  };
  return (req, res) => {
    const base = `http://${req.headers.host}`;
    const u = new URL(req.url, base);
    if (bare && u.pathname.startsWith("/.well-known/")) return json(res, 404, {}), true;
    if (u.pathname === "/.well-known/oauth-protected-resource/mcp") return json(res, 200, { resource: `${base}/mcp`, authorization_servers: [asElsewhere ? `${base}/gone` : base], scopes_supported: ["tools"] }), true;
    // A test makes every token it gave run out now.
    if (u.pathname === "/test/expire") return tokens.clear(), json(res, 200, {}), true;
    if (u.pathname === "/.well-known/oauth-authorization-server")
      return json(res, 200, { issuer: base, authorization_endpoint: endpoint("authorize", `${base}/authorize`), token_endpoint: endpoint("token", `${base}/token`), registration_endpoint: endpoint("register", `${base}/register`), code_challenge_methods_supported: ["S256"], grant_types_supported: ["authorization_code", "refresh_token"] }), true;
    if (u.pathname === "/register") {
      void body(req).then((b) => {
        const c = JSON.parse(b || "{}");
        if (!Array.isArray(c.redirect_uris) || !c.redirect_uris.length) return json(res, 400, { error: "invalid_redirect_uri" });
        const id = `c${++n}`;
        clients.set(id, c.redirect_uris);
        json(res, 201, { client_id: id, redirect_uris: c.redirect_uris });
      });
      return true;
    }
    if (u.pathname === "/authorize") {
      const q = u.searchParams, to = q.get("redirect_uri");
      const ok = clients.get(q.get("client_id"))?.includes(to) && q.get("code_challenge_method") === "S256" && q.get("code_challenge") && q.get("response_type") === "code" && q.get("resource") === `${base}/mcp` && q.get("scope") === (bare ? null : "tools");
      if (!ok) return json(res, 400, { error: "invalid_request" }), true;
      const code = `k${++n}`;
      codes.set(code, { client: q.get("client_id"), to, challenge: q.get("code_challenge") });
      res.writeHead(302, { location: `${to}?code=${code}&state=${encodeURIComponent(q.get("state") ?? "")}` });
      res.end();
      return true;
    }
    if (u.pathname === "/token") {
      void body(req).then((b) => {
        const f = new URLSearchParams(b);
        if (f.get("grant_type") === "authorization_code") {
          const c = codes.get(f.get("code"));
          codes.delete(f.get("code"));
          const hash = crypto.createHash("sha256").update(f.get("code_verifier") ?? "").digest("base64url");
          if (!c || c.client !== f.get("client_id") || c.to !== f.get("redirect_uri") || c.challenge !== hash) return json(res, 400, { error: "invalid_grant" });
          return issue(res, c.client, "authorization_code");
        }
        if (f.get("grant_type") === "refresh_token") {
          const client = refreshes.get(f.get("refresh_token"));
          if (!client || client !== f.get("client_id")) return json(res, 400, { error: "invalid_grant" });
          refreshes.delete(f.get("refresh_token"));
          return issue(res, client, "refresh_token");
        }
        json(res, 400, { error: "unsupported_grant_type" });
      });
      return true;
    }
    // Every Authorization it's sent, so a test can see a config's own never rides along with the token it gave.
    logged({ authorization: req.headers.authorization ?? null });
    const token = /^Bearer (.+)$/.exec(req.headers.authorization ?? "")?.[1];
    if (!token || !(tokens.get(token) > Date.now())) {
      res.writeHead(401, { "www-authenticate": bare ? "Bearer" : `Bearer resource_metadata="${base}/.well-known/oauth-protected-resource/mcp"` });
      res.end();
      return true;
    }
    return false;
  };
}
