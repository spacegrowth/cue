/**
 * Cue extension for Pi.
 *
 * Pi has no permission prompts of its own, so this extension is the gate: for the tool calls
 * chosen by Cue's config.json (~/Library/Application Support/dev.spacegrowth.cue) it asks BOTH the terminal and Cue at once — whichever you answer
 * first wins, and the other side is closed. It also adds an `ask_user` tool (multiple-choice
 * questions answerable from Cue) and tells Cue when a session finishes and is waiting for you.
 *
 * Config (config.json in Cue's data folder), all optional:
 *   { "pi": { "gate": "dangerous" } }
 *   gate: "dangerous" (default: rm -rf, sudo, force-push, …) | "all" (every bash/write/edit) | "off"
 *
 * If Cue isn't running, gated calls fall back to the terminal prompt alone.
 *
 * Hosted by Cue (CUE_HOSTED=1 and CUE_PI_SESSION naming this Pi's --session-id: Pi in RPC mode, no terminal), Cue reads the session's turns and dialogs from Pi's
 * own output, so this extension doesn't report them, and it asks Cue alone through a dialog of Pi's (askHosted),
 * not Cue's socket; there's no terminal to race.
 */
import type { ExtensionAPI, ExtensionContext } from "@earendil-works/pi-coding-agent";
import { Type } from "typebox";
import { execFileSync, spawn } from "node:child_process";
import * as fs from "node:fs";
import * as net from "node:net";
import * as os from "node:os";
import * as path from "node:path";
import * as readline from "node:readline";

const CUE_HOME = process.env.CUE_HOME || path.join(os.homedir(), "Library", "Application Support", "dev.spacegrowth.cue");
const SOCK = path.join(CUE_HOME, "cue.sock");
/** The session Pi was started on (`--session-id <id>`), if it was named. */
function startedOn(argv: string[]): string {
	const i = argv.indexOf("--session-id");
	return i >= 0 ? (argv[i + 1] ?? "") : "";
}
// Hosted only when Cue started this very Pi (#1679): CUE_HOSTED and CUE_PI_SESSION are passed on to everything run
// inside a hosted session, a Pi a tool starts there too, which has no dialog for Cue to answer; Cue names the session
// it started, so only the Pi on that session is it.
const HOSTED = process.env.CUE_HOSTED === "1" && !!process.env.CUE_PI_SESSION && process.env.CUE_PI_SESSION === startedOn(process.argv);
/** A Pi you started yourself on a machine Cue reaches over SSH: no Cue (nor its socket) there, but the hook Cue set up
 * (~/.cue/cue-hook), which hands its events and Ask me before's checks to Cue as it does Claude Code's there. */
const MACHINE_HOOK = path.join(os.homedir(), ".cue", "cue-hook");
const ON_MACHINE = !HOSTED && !process.env.CUE_HOME && !fs.existsSync(SOCK) && fs.existsSync(MACHINE_HOOK);
/** Turn events Cue reads from a hosted Pi's output itself. */
const TURN_EVENTS = ["active", "stopped", "ended"];

// A command that gets asked about in "dangerous" mode. A pattern list, not a parser: it errs towards
// asking (a `-rf` in an argument asks too), never towards silence on the plain forms below.
const DANGEROUS = [
	// Deleting trees: rm with -r and -f together or as separate flags in either order, or --recursive;
	// find that deletes or hands its matches to rm; Python's rmtree.
	/\brm\s+(-[a-z]*r[a-z]*f|-[a-z]*f[a-z]*r|--recursive)\b/i,
	/\brm\b(\s+-\S+)*\s+-[a-z]*r[a-z]*(\s+-\S+)*\s+-[a-z]*f/i,
	/\brm\b(\s+-\S+)*\s+-[a-z]*f[a-z]*(\s+-\S+)*\s+-[a-z]*r/i,
	/\bfind\b.*\s(-delete\b|-exec\s+rm\b)/,
	/shutil\.rmtree/,
	// Running as root, or a shell string whose contents this list can't see into.
	/\bsudo\b/,
	/\b(sh|bash|zsh|dash)\s+(-\S+\s+)*-[a-z]*c\b/,
	// Rewriting history or throwing work away in git.
	/\bgit\s+push\b.*(\s--force(-with-lease)?\b|\s-f\b)/,
	/\bgit\s+reset\s+--hard\b/,
	/\bgit\s+clean\b.*\s-[a-z]*f/,
	// Changing ownership or modes across a tree, or opening everything up.
	/\b(chmod|chown)\s+(-\S+\s+)*-[a-zA-Z]*R\b/,
	/\b(chmod|chown)\b.*\b777\b/,
	// Writing to disks or formatting them.
	/\bmkfs\b|\bdd\s+if=|>\s*\/dev\/(sd|disk|nvme|hd)/,
	// Dropping data in a database.
	/\b(drop|truncate)\s+(table|database)\b/i,
];

type Gate = "dangerous" | "all" | "off";

function gateMode(): Gate {
	// One session started with its permissions skipped (Cue's + New session → Skip all): off for it alone, not for a
	// Pi started inside it.
	const own = HOSTED ? process.env.CUE_PI_GATE : undefined;
	if (own === "all" || own === "off" || own === "dangerous") return own;
	try {
		const g = JSON.parse(fs.readFileSync(path.join(CUE_HOME, "config.json"), "utf8"))?.pi?.gate;
		if (g === "all" || g === "off" || g === "dangerous") return g;
	} catch {}
	return "dangerous";
}

// How they write (Cue's Settings → Chat, #1741): the words for each choice, word for word as Cue's own
// (src-tauri/src/reply_style.rs SHORT and FOLD; a test there checks they match). Full says nothing.
const REPLY_STYLE: Record<string, string> = {
	short: "How you write (Cue's setting, Short): answer in a few plain lines, the result first. No headings, tables or long lists, and no detail nobody asked for: whoever wants more will ask. Lines Cue reads (DONE:, CHECK:, DECIDED:, ITEM:, ASK:, ROUTE: and the like) still go in whole, each on a line of its own.",
	fold: "How you write (Cue's setting, Short + full): start every reply with a few plain lines, the result first. When there's more to say, then write a line holding only <!-- full reply --> and after it the full reply, as you'd write it anyway: Cue hides that line and folds the full reply under the short lines. A reply that's short already needs no such line. Lines Cue reads (DONE:, CHECK:, DECIDED:, ITEM:, ASK:, ROUTE: and the like) still go in whole, each on a line of its own, after that line when there is one.",
};

/** The words for how this turn's reply is written, from Cue's config.json now (Short + full when it's never been set):
 *  none under Full, with no config.json (Pi on another machine), or for a Desk lead's message (its Desk block says it). */
export function replyStyleWords(prompt: string, configText: string | null): string {
	if (configText == null || /^\s*<desk[ >]/.test(prompt)) return "";
	let style = "fold";
	try {
		const s = JSON.parse(configText)?.reply?.style;
		if (typeof s === "string") style = s;
	} catch {}
	return REPLY_STYLE[style] ?? (style === "full" ? "" : REPLY_STYLE.fold);
}

function readConfigText(): string | null {
	try {
		return fs.readFileSync(path.join(CUE_HOME, "config.json"), "utf8");
	} catch {
		return null;
	}
}

function needsGate(toolName: string, input: any, mode: Gate): boolean {
	if (mode === "off") return false;
	// An MCP server's tool asks too (Claude Code asks about those).
	if (mode === "all") return ["bash", "write", "edit"].includes(toolName) || toolName.startsWith("mcp__");
	return toolName === "bash" && DANGEROUS.some((p) => p.test(String(input?.command ?? "")));
}

let tty = "";
function origin(ctx: ExtensionContext) {
	if (!tty) {
		try {
			const t = execFileSync("ps", ["-o", "tty=", "-p", String(process.pid)], { encoding: "utf8" }).trim();
			tty = t && t !== "??" ? `/dev/${t}` : "";
		} catch {}
	}
	return {
		harness: "pi",
		session_id: ctx.sessionManager.getSessionId(),
		// Its conversation file (Pi writes it with the first reply): what Cue reads its edits and lines from.
		transcript_path: ctx.sessionManager.getSessionFile() ?? "",
		cwd: ctx.cwd,
		tty,
		agent_pid: process.pid,
		term_program: process.env.TERM_PROGRAM ?? "",
		iterm_session_id: process.env.ITERM_SESSION_ID ?? "",
		tmux_pane: process.env.TMUX ? (process.env.TMUX_PANE ?? "") : "",
		// Hosted: Cue started it, with no terminal; its asks are answered only in Cue.
		...(HOSTED ? { hosted: true } : {}),
	};
}

function textOf(message: any): string {
	const c = message?.content;
	if (typeof c === "string") return c;
	if (Array.isArray(c)) return c.filter((b: any) => b?.type === "text").map((b: any) => b.text).join("\n");
	return "";
}

/** Fire-and-forget event. Never throws, never blocks Pi for more than a moment. */
/** A tool call in plain words, the way Cue says it for Claude Code and Codex too. */
function describeTool(name: string, input: any): string {
	const first = (t: unknown) => String(t ?? "").split("\n").map((l) => l.trim()).find(Boolean) ?? "";
	const cut = (t: string, n: number) => (t.length > n ? t.slice(0, n) + "…" : t);
	const file = (p: unknown) => String(p ?? "").split("/").pop() || "a file";
	switch (name) {
		case "bash": case "powershell": return `Running: ${cut(first(input?.command), 90)}`;
		case "edit": case "write": return `Editing ${file(input?.path)}`;
		case "read": return `Reading ${file(input?.path)}`;
		case "grep": return `Searching: ${cut(first(input?.pattern), 60)}`;
		case "find": case "ls": return `Looking through ${file(input?.path) || "files"}`;
		default: return `Using ${name}`;
	}
}

function sendEvent(ctx: ExtensionContext, event: string, message = "", turn?: { text: string; hooked: boolean }[]) {
	if (HOSTED && TURN_EVENTS.includes(event)) return;
	try {
		// CUE_DRIVEN_BY: set by a tool that runs this session for another agent (its finished turns are that agent's to handle).
		const drivenBy = (process.env.CUE_DRIVEN_BY || "").trim();
		const line = JSON.stringify({ type: "event", event, message, ...(turn?.length ? { turn } : {}), ...(drivenBy ? { driven_by: drivenBy } : {}), ...origin(ctx) });
		if (ON_MACHINE) return viaHook(["pi", "pi"], line);
		const s = net.createConnection(SOCK);
		s.on("error", () => {});
		s.setTimeout(500, () => s.destroy());
		s.end(line + "\n");
	} catch {}
}

/** On a machine: `line` to Cue's hook there (machines/hooks/scripts.rs), which hands it to Cue; what it printed back. */
function viaHook(args: string[], line: string): Promise<string> {
	return new Promise((resolve) => {
		let out = "";
		try {
			const c = spawn(MACHINE_HOOK, args, { stdio: ["pipe", "pipe", "ignore"] });
			c.on("error", () => resolve(""));
			c.stdout?.on("data", (d) => (out += d));
			c.on("close", () => resolve(out));
			c.stdin?.on("error", () => {});
			c.stdin?.end(line);
		} catch {
			resolve("");
		}
	});
}

/** The ChatGPT plan's limits, as each reply reports them (#1682), for the usage meter on Cue's Board. */
type UsageWindow = { pct: number; minutes: number; resets_ms?: number };
/** A limit's reset as ms: a time (seconds, or ms if that big) or seconds from now. */
function resetMs(at: unknown, after: unknown): number | undefined {
	const n = (v: unknown) => (typeof v === "number" ? v : typeof v === "string" && v.trim() ? Number(v) : NaN);
	const t = n(at);
	if (Number.isFinite(t) && t > 0) return t > 1e12 ? t : t * 1000;
	const s = n(after);
	return Number.isFinite(s) && s >= 0 ? Date.now() + s * 1000 : undefined;
}
function usageWindow(pct: unknown, minutes: unknown, resets: number | undefined): UsageWindow | null {
	const p = Number(pct), m = Number(minutes);
	if (!Number.isFinite(p) || p < 0 || !Number.isFinite(m) || m <= 0) return null;
	return { pct: p, minutes: m, ...(resets ? { resets_ms: resets } : {}) };
}
/** From ChatGPT's response headers (`x-codex-primary-used-percent`, …-window-minutes, …-reset-at or -reset-after-seconds). */
export function usageFromHeaders(headers: Record<string, string>): UsageWindow[] {
	const h: Record<string, string> = {};
	for (const [k, v] of Object.entries(headers ?? {})) h[k.toLowerCase()] = v;
	return ["primary", "secondary"].flatMap((w) => {
		const k = (s: string) => h[`x-codex-${w}-${s}`];
		if (k("used-percent") === undefined) return [];
		const one = usageWindow(k("used-percent"), k("window-minutes"), resetMs(k("reset-at"), k("reset-after-seconds")));
		return one ? [one] : [];
	});
}
/** From a ChatGPT stream event carrying the limits (`codex.rate_limits`: `rate_limits.primary.used_percent`, …). */
export function usageFromEvent(data: any): UsageWindow[] {
	if (typeof data?.type !== "string" || !data.type.includes("rate_limits")) return [];
	const limits = data.rate_limits ?? data;
	// Other named buckets belong to particular models, not the plan (as Codex's own logs: logs/codex_usage.rs).
	const id = limits?.limit_id ?? limits?.metered_limit_name;
	if (typeof id === "string" && id && id !== "codex") return [];
	return ["primary", "secondary"].flatMap((w) => {
		const l = limits?.[w];
		const one = l && usageWindow(l.used_percent, l.window_minutes, resetMs(l.reset_at ?? l.resets_at, l.reset_after_seconds ?? l.resets_in_seconds));
		return one ? [one] : [];
	});
}
let lastUsage = "";
/** Kept in Cue's folder for the Board (logs/codex_usage.rs `pi_read`); only on this Mac, where Cue's folder is. */
function reportUsage(windows: UsageWindow[]) {
	if (!windows.length || ON_MACHINE) return;
	const key = JSON.stringify(windows.map((w) => [w.pct, w.minutes]));
	if (key === lastUsage) return;
	lastUsage = key;
	try {
		const file = path.join(CUE_HOME, "chatgpt-usage.json");
		const tmp = `${file}.${process.pid}.tmp`;
		fs.writeFileSync(tmp, JSON.stringify({ at_ms: Date.now(), windows }));
		fs.renameSync(tmp, file);
	} catch {}
}
const CHATGPT = "openai-codex";

type CueAnswer = { behavior: string; message?: string; answers?: Record<string, string> };

/**
 * Open an Ask on Cue. `answer` resolves with Cue's decision, or never (Cue not running, or
 * cancelled). Survives a Cue restart by re-asking. `resolvedElsewhere()` tells Cue the
 * terminal answered; `close()` drops it.
 */
function askCue(ask: object) {
	// On a machine there's no Cue socket to ask on: only the terminal can answer.
	if (ON_MACHINE) return { answer: never as Promise<CueAnswer>, resolvedElsewhere(_b: string) {}, close() {} };
	let sock: net.Socket | undefined;
	let finished = false;
	let tries = 0;
	const answer = new Promise<CueAnswer>((resolve) => {
		const connect = () => {
			if (finished) return;
			try {
				const s = net.createConnection(SOCK);
				sock = s;
				s.on("error", () => {});
				s.on("connect", () => {
					tries = 0;
					s.write(JSON.stringify({ type: "ask", ...ask }) + "\n");
				});
				// The reader passes the socket's errors on; unheard, a refused connection (Cue restarting) would crash Pi.
				const lines = readline.createInterface({ input: s });
				lines.on("error", () => {});
				lines.on("line", (line) => {
					try {
						const m = JSON.parse(line);
						if (m.type === "decision") {
							finished = true;
							resolve(m);
						}
						if (m.type === "cancel") finished = true;
					} catch {}
				});
				// Cue quit or restarted while we wait: re-ask when it's back (about 15 minutes of retries).
				s.on("close", () => {
					if (!finished && tries++ < 450) setTimeout(connect, 2000);
				});
			} catch {}
		};
		connect();
	});
	return {
		answer,
		resolvedElsewhere(behavior: string) {
			finished = true;
			try {
				sock?.end(JSON.stringify({ type: "resolved", by: "terminal", behavior }) + "\n");
			} catch {}
		},
		close() {
			finished = true;
			sock?.destroy();
		},
	};
}

const never = new Promise<never>(() => {});

// ---------- MCP servers (#1712) ----------
// Pi has no MCP of its own, so this extension is its MCP client: it reads the servers Claude Code would run in this
// folder (the same config files), starts each, and gives Pi their tools as `mcp__<server>__<tool>`, as Claude Code
// names them. Each server's state goes to Cue for its MCP servers list: hosted, as Pi's status line `cue:mcp` (Cue
// reads it from Pi's output, here or on a machine); a terminal Pi on this Mac, as `pi-mcp/<session>.json` in Cue's
// folder. Cue turns one off or on, or reconnects it, with `/cue-mcp {"action":…,"server":…}` (hosted) or a `mcp`
// message on its connection (terminal). Off is kept in the conversation, so a restart keeps it off. A server on the
// web that wants a sign-in is signed in to by Pi itself (#1714: "sign-in" gives Cue the link, below).

type McpDef = { type?: string; command?: string; args?: string[]; env?: Record<string, string>; url?: string; headers?: Record<string, string>; cwd?: string; oauth?: { clientId?: string } };
type McpStatus = "pending" | "connected" | "failed" | "needs-auth" | "disabled";
type McpTool = { name: string; description?: string; inputSchema?: any };
export type McpFound = { name: string; scope: string; def: McpDef; off: boolean };
/** A server as it runs: `off` now (Claude Code's off, or Cue's here), `offInClaude` Claude Code's alone. */
type McpServer = McpFound & { offInClaude: boolean; status: McpStatus; error?: string; tools: McpTool[]; conn?: McpConn; tries: number; challenge?: string };
/** Servers turned off, or on over Claude Code's off, from Cue in this conversation. */
type McpHere = { off: string[]; on: string[] };

function readJson(p: string): any {
	try {
		return JSON.parse(fs.readFileSync(p, "utf8"));
	} catch {
		return null;
	}
}
const defsIn = (v: any): [string, McpDef][] => (v && typeof v === "object" ? (Object.entries(v).filter(([, d]) => d && typeof d === "object") as [string, McpDef][]) : []);
const strings = (v: any): string[] => (Array.isArray(v) ? v.filter((s) => typeof s === "string") : []);

/** The folder Claude Code keys `projects[…]` by: the nearest one holding `.git`, else `cwd` (logs/mcp.rs project_key). */
function projectKey(cwd: string): string {
	for (let d = cwd; ; d = path.dirname(d)) {
		if (fs.existsSync(path.join(d, ".git"))) return d;
		if (path.dirname(d) === d) return cwd;
	}
}

/** `*` matches any run of characters, the rest literally. */
function glob(pattern: string, text: string): boolean {
	const re = new RegExp(`^${pattern.split("*").map((p) => p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join(".*")}$`);
	return re.test(text);
}

/**
 * The servers Claude Code runs for a session in `cwd` (logs/mcp.rs reads the same): yours (`mcpServers` in
 * ~/.claude.json), this folder's (`projects[<repo>].mcpServers`), then every `.mcp.json` from `cwd` up that its settings
 * approve; the first of a name wins. Ones turned off in Claude Code here (`disabledMcpServers`) are listed off; ones a
 * settings file's `deniedMcpServers` names are left out, as Claude Code never loads them.
 */
export function mcpFound(cwd: string, home = os.homedir()): McpFound[] {
	const cfg = readJson(path.join(home, ".claude.json")) ?? {};
	const key = projectKey(cwd);
	const proj = cfg.projects?.[key] ?? {};
	const settings = [path.join(home, ".claude", "settings.json"), ...[key, cwd].flatMap((d) => ["settings.json", "settings.local.json"].map((f) => path.join(d, ".claude", f)))]
		.filter((f, i, all) => all.indexOf(f) === i)
		.concat(home === os.homedir() ? ["/Library/Application Support/ClaudeCode/managed-settings.json"] : [])
		.map(readJson)
		.filter(Boolean);
	const sources = [proj, ...settings];
	const all = sources.some((s) => s.enableAllProjectMcpServers === true);
	const approved = new Set(sources.flatMap((s) => strings(s.enabledMcpjsonServers)));
	const refused = new Set(sources.flatMap((s) => strings(s.disabledMcpjsonServers)));
	const off = new Set(strings(proj.disabledMcpServers));
	const denied = settings.flatMap((s) => (Array.isArray(s.deniedMcpServers) ? s.deniedMcpServers : []));
	const blocked = (name: string, d: McpDef) => {
		const command = [d.command, ...strings(d.args)].filter(Boolean);
		return denied.some(
			(e: any) =>
				e?.serverName === name ||
				(typeof e?.serverUrl === "string" && !!d.url && glob(e.serverUrl, d.url)) ||
				(Array.isArray(e?.serverCommand) && command.length > 0 && e.serverCommand.join("\0") === command.join("\0")),
		);
	};
	const jsons: string[] = [];
	for (let d = cwd; ; d = path.dirname(d)) {
		const f = path.join(d, ".mcp.json");
		if (fs.existsSync(f)) jsons.push(f);
		if (path.dirname(d) === d) break;
	}
	const found: McpFound[] = [];
	const add = (name: string, scope: string, def: McpDef) => {
		if (found.some((f) => f.name === name) || blocked(name, def)) return;
		found.push({ name, scope, def, off: off.has(name) });
	};
	for (const [n, d] of defsIn(cfg.mcpServers)) add(n, "user", d);
	for (const [n, d] of defsIn(proj.mcpServers)) add(n, "local", d);
	for (const f of jsons) for (const [n, d] of defsIn(readJson(f)?.mcpServers)) if (!refused.has(n) && (all || approved.has(n))) add(n, "project", d);
	return found;
}

/** `${VAR}` and `${VAR:-default}` filled in from the environment, as Claude Code does in `.mcp.json`. */
export function expandEnv<T>(v: T, env: Record<string, string | undefined> = process.env): T {
	if (typeof v === "string") return v.replace(/\$\{([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}/g, (_m, k, dflt) => env[k] ?? dflt ?? "") as T;
	if (Array.isArray(v)) return v.map((x) => expandEnv(x, env)) as T;
	if (v && typeof v === "object") return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, expandEnv(x, env)])) as T;
	return v;
}

/** A server wants a sign-in: its 401's `WWW-Authenticate`, which may say where its sign-in is described. */
class McpNeedsAuth extends Error {
	challenge: string;
	constructor(challenge: string | null) {
		super("it needs a sign-in");
		this.challenge = challenge ?? "";
	}
}

// ---------- Signing in to a server on the web (the MCP spec's authorization: OAuth 2.1 with PKCE) ----------
// A server that answers 401 is signed in to as Claude Code does: where its sign-in is (its protected-resource
// metadata, then its authorization server's), a client registered for Pi when it offers that, PKCE, the browser sent
// to its sign-in page, which ends on a page this extension listens on at 127.0.0.1 (or, from another device, the
// address it ended on pasted back), and the code traded for tokens. The tokens are Pi's own, kept per server in
// `mcp-auth.json` in Pi's agent folder (0600; never Claude Code's), sent as the Bearer token, refreshed when they run
// out, and forgotten on sign-out.

type McpAuth = { access_token: string; refresh_token?: string; expires_at?: number; token_endpoint: string; client_id: string; client_secret?: string; resource: string };
/** Where Pi's sign-ins to MCP servers are kept (PI_CODING_AGENT_DIR moves ~/.pi/agent, as it does Pi's own files). */
export const mcpAuthFile = () => path.join(process.env.PI_CODING_AGENT_DIR || path.join(os.homedir(), ".pi", "agent"), "mcp-auth.json");
/** A sign-in is kept under the server's name and address, so another server of that name never gets it. */
const authKey = (name: string, url: string) => `${name} ${url}`;
/** Every sign-in kept: none when there's no file; null when it's there but can't be read (never written over). */
function authAll(): Record<string, McpAuth> | null {
	let text: string;
	try {
		text = fs.readFileSync(mcpAuthFile(), "utf8");
	} catch (e: any) {
		return e?.code === "ENOENT" ? {} : null;
	}
	try {
		const v = JSON.parse(text);
		return v && typeof v === "object" && !Array.isArray(v) ? v : null;
	} catch {
		return null;
	}
}
const authGet = (name: string, url: string): McpAuth | undefined => authAll()?.[authKey(name, url)];
function authSet(name: string, url: string, a: McpAuth | undefined) {
	const all = authAll();
	if (!all) throw new Error(`${mcpAuthFile()} can't be read, so Pi won't write over the sign-ins in it: mend or move it`);
	const k = authKey(name, url);
	if (!a && !(k in all)) return;
	if (a) all[k] = a;
	else delete all[k];
	const file = mcpAuthFile();
	fs.mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 });
	const tmp = `${file}.${process.pid}.tmp`;
	fs.writeFileSync(tmp, JSON.stringify(all, null, 2), { mode: 0o600 });
	fs.chmodSync(tmp, 0o600);
	fs.renameSync(tmp, file);
}
const b64url = (b: Uint8Array) => Buffer.from(b).toString("base64url");
/** How long a sign-in server gets to answer one request. */
const AUTH_ASK_MS = 15_000;
async function getJson(url: string): Promise<any> {
	try {
		const r = await fetch(url, { headers: { accept: "application/json", "mcp-protocol-version": MCP_PROTOCOL }, signal: AbortSignal.timeout(AUTH_ASK_MS) });
		return r.ok ? await r.json() : null;
	} catch {
		return null;
	}
}

/** An address a server gave for its sign-in, if it's on the web (http or https): anything else is refused, since Cue opens the link. */
export function authWebUrl(v: unknown, base?: string): string {
	let u: URL;
	try {
		u = new URL(String(v), base);
	} catch {
		throw new Error("it doesn't say where to sign in");
	}
	if (u.protocol !== "http:" && u.protocol !== "https:") throw new Error("it doesn't say where to sign in");
	return u.toString();
}

/** Where `serverUrl`'s sign-in is: its authorization server's endpoints, the scope to ask for, the resource it is. */
async function authFind(serverUrl: string, challenge: string) {
	const u = new URL(serverUrl);
	const at = u.pathname.replace(/\/$/, "");
	const said = /resource_metadata="([^"]+)"/.exec(challenge)?.[1];
	let prm: any = null;
	for (const m of [said === undefined ? undefined : authWebUrl(said, serverUrl), `${u.origin}/.well-known/oauth-protected-resource${at}`, `${u.origin}/.well-known/oauth-protected-resource`]) if (m && !prm) prm = await getJson(m);
	const named = prm?.authorization_servers?.[0];
	// With no protected-resource metadata, an older server (the spec's 2025-03-26) is its own authorization server.
	const issuer = new URL(named === undefined ? u.origin : authWebUrl(named));
	const ip = issuer.pathname.replace(/\/$/, "");
	let as: any = null;
	for (const m of ip ? [`/.well-known/oauth-authorization-server${ip}`, `/.well-known/openid-configuration${ip}`, `${ip}/.well-known/openid-configuration`] : ["/.well-known/oauth-authorization-server", "/.well-known/openid-configuration"])
		if (!as) as = await getJson(issuer.origin + m);
	// And if it describes nothing at all: its endpoints where that spec puts them, on the server's own site. A sign-in
	// server it names whose metadata can't be read is never guessed at.
	if (!as && !prm) as = { authorization_endpoint: `${u.origin}/authorize`, token_endpoint: `${u.origin}/token`, registration_endpoint: `${u.origin}/register` };
	if (!as?.authorization_endpoint || !as.token_endpoint) throw new Error("it doesn't say where to sign in");
	const endpoints = {
		authorization_endpoint: authWebUrl(as.authorization_endpoint),
		token_endpoint: authWebUrl(as.token_endpoint),
		registration_endpoint: as.registration_endpoint ? authWebUrl(as.registration_endpoint) : undefined,
	};
	const scope = /scope="([^"]+)"/.exec(challenge)?.[1] ?? (Array.isArray(prm?.scopes_supported) ? prm.scopes_supported.join(" ") : "");
	return { as: endpoints, scope, resource: String(prm?.resource ?? serverUrl) };
}

async function authToken(endpoint: string, form: Record<string, string>): Promise<any> {
	const r = await fetch(endpoint, { method: "POST", headers: { "content-type": "application/x-www-form-urlencoded", accept: "application/json" }, body: new URLSearchParams(form).toString(), signal: AbortSignal.timeout(AUTH_ASK_MS) });
	const v: any = await r.json().catch(() => null);
	if (!r.ok || !v?.access_token) throw new Error(`its sign-in refused the ${form.grant_type === "refresh_token" ? "refresh" : "code"}: ${v?.error_description ?? v?.error ?? r.status}`);
	return v;
}
const authFrom = (v: any, base: Omit<McpAuth, "access_token">): McpAuth => ({
	...base,
	access_token: String(v.access_token),
	refresh_token: v.refresh_token ?? base.refresh_token,
	expires_at: v.expires_in ? Date.now() + Number(v.expires_in) * 1000 : undefined,
});

/** Server `name`'s token to send: refreshed first when it has run out (or `force`: the server refused it). */
async function authBearer(name: string, url: string, force = false): Promise<string | undefined> {
	const a = authGet(name, url);
	if (!a) return undefined;
	if (!force && (!a.expires_at || a.expires_at > Date.now() + 30_000)) return a.access_token;
	if (!a.refresh_token) return force ? undefined : a.access_token;
	try {
		const extra: Record<string, string> = a.client_secret ? { client_secret: a.client_secret } : {};
		const next = authFrom(await authToken(a.token_endpoint, { grant_type: "refresh_token", refresh_token: a.refresh_token, client_id: a.client_id, resource: a.resource, ...extra }), a);
		authSet(name, url, next);
		return next.access_token;
	} catch {
		return undefined;
	}
}

/** A sign-in under way: the link to open; `finish` takes the address the browser ended on (true: signed in). */
type McpSigning = { url: string; finish: (callback: string) => Promise<boolean>; close: () => void };

/** Start signing in to server `name` at `serverUrl`; `done` once its tokens are kept (or with why it didn't work). */
async function authStart(name: string, serverUrl: string, challenge: string, clientId: string | undefined, done: (err?: string) => void): Promise<McpSigning> {
	const { as, scope, resource } = await authFind(serverUrl, challenge);
	const http = await import("node:http");
	let finish: (cb: string) => Promise<boolean> = async () => false;
	const srv = http.createServer(async (req, res) => {
		const ok = (req.url ?? "").startsWith("/callback") ? await finish(`http://127.0.0.1${req.url}`) : false;
		res.writeHead(ok ? 200 : 400, { "content-type": "text/html; charset=utf-8", connection: "close" });
		res.end(ok ? "<p>Signed in: Pi has it now. You can close this tab.</p>" : "<p>That sign-in didn't work. Sign in again from Cue's MCP servers list.</p>");
	});
	await new Promise<void>((ok, no) => {
		srv.once("error", no);
		srv.listen(0, "127.0.0.1", () => ok());
	});
	const redirect = `http://127.0.0.1:${(srv.address() as any).port}/callback`;
	const close = () => {
		clearTimeout(timer);
		// The page being answered still gets its answer; nothing else is heard.
		srv.close();
		(srv as any).closeIdleConnections?.();
	};
	const timer = setTimeout(() => {
		close();
		done("it wasn't finished in 10 minutes");
	}, 600_000);
	timer.unref?.();
	let client_id = clientId ?? "";
	let client_secret: string | undefined;
	try {
		if (!client_id) {
			if (!as.registration_endpoint) throw new Error("its sign-in doesn't let Pi register itself: give it a client id (`oauth.clientId` in its config)");
			const r = await fetch(as.registration_endpoint, {
				method: "POST",
				headers: { "content-type": "application/json", accept: "application/json" },
				body: JSON.stringify({ client_name: "Cue's Pi", redirect_uris: [redirect], grant_types: ["authorization_code", "refresh_token"], response_types: ["code"], token_endpoint_auth_method: "none" }),
				signal: AbortSignal.timeout(AUTH_ASK_MS),
			});
			const v: any = await r.json().catch(() => null);
			if (!r.ok || !v?.client_id) throw new Error(`its sign-in didn't register Pi (${r.status})`);
			client_id = String(v.client_id);
			client_secret = v.client_secret ?? undefined;
		}
	} catch (e) {
		close();
		throw e;
	}
	const verifier = b64url(globalThis.crypto.getRandomValues(new Uint8Array(32)));
	const challenged = b64url(new Uint8Array(await globalThis.crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier))));
	const state = b64url(globalThis.crypto.getRandomValues(new Uint8Array(16)));
	const link = new URL(as.authorization_endpoint);
	const params: Record<string, string> = { response_type: "code", client_id, redirect_uri: redirect, code_challenge: challenged, code_challenge_method: "S256", state, resource };
	if (scope) params.scope = scope;
	for (const [k, v] of Object.entries(params)) link.searchParams.set(k, v);
	let used = false;
	finish = async (cb) => {
		let q: URL;
		try {
			q = new URL(cb.trim());
		} catch {
			return false;
		}
		if (used || q.searchParams.get("state") !== state) return false;
		used = true;
		try {
			const code = q.searchParams.get("code");
			if (!code) throw new Error(`its sign-in said no: ${q.searchParams.get("error_description") ?? q.searchParams.get("error") ?? "no code"}`);
			const extra: Record<string, string> = client_secret ? { client_secret } : {};
			const v = await authToken(as.token_endpoint, { grant_type: "authorization_code", code, redirect_uri: redirect, client_id, code_verifier: verifier, resource, ...extra });
			authSet(name, serverUrl, authFrom(v, { token_endpoint: as.token_endpoint, client_id, client_secret, resource }));
			done();
			return true;
		} catch (e: any) {
			done(String(e?.message ?? e));
			return false;
		} finally {
			close();
		}
	};
	return { url: link.toString(), finish, close };
}

const MCP_PROTOCOL = "2025-06-18";
/** How long a server gets to start and list its tools (Claude Code's MCP_TIMEOUT, else 30 s). */
const MCP_CONNECT_MS = Number(process.env.MCP_TIMEOUT) || 30_000;
/** How long one tool call may take (Claude Code's MCP_TOOL_TIMEOUT, else 10 minutes). */
const MCP_CALL_MS = Number(process.env.MCP_TOOL_TIMEOUT) || 600_000;

/** One connection to a server: JSON-RPC requests and their answers, over its stdio or the web. */
abstract class McpConn {
	private next = 1;
	private waiting = new Map<number, { ok: (v: any) => void; no: (e: Error) => void }>();
	closed = false;
	onClose: (why: string) => void = () => {};
	protected abstract send(msg: object): Promise<void>;
	abstract close(): void;
	/** A message from the server: an answer to one of ours, or a request of its own (only ping is answered). */
	protected received(m: any) {
		if (m?.id !== undefined && m.method) {
			void this.send(m.method === "ping" ? { jsonrpc: "2.0", id: m.id, result: {} } : { jsonrpc: "2.0", id: m.id, error: { code: -32601, message: "Not supported by Cue's Pi client" } }).catch(() => {});
			return;
		}
		const w = typeof m?.id === "number" ? this.waiting.get(m.id) : undefined;
		if (!w) return;
		this.waiting.delete(m.id);
		if (m.error) w.no(new Error(String(m.error.message ?? "the server refused")));
		else w.ok(m.result);
	}
	protected failAll(why: string) {
		for (const w of this.waiting.values()) w.no(new Error(why));
		this.waiting.clear();
	}
	request(method: string, params: object, ms: number, signal?: AbortSignal): Promise<any> {
		if (this.closed) return Promise.reject(new Error("the server isn't connected"));
		const id = this.next++;
		return new Promise((ok, no) => {
			const timer = setTimeout(() => done(new Error(`no answer in ${Math.round(ms / 1000)} s`)), ms);
			const abort = () => {
				void this.send({ jsonrpc: "2.0", method: "notifications/cancelled", params: { requestId: id, reason: "stopped" } }).catch(() => {});
				done(new Error("stopped"));
			};
			const done = (e?: Error, v?: any) => {
				clearTimeout(timer);
				signal?.removeEventListener("abort", abort);
				this.waiting.delete(id);
				e ? no(e) : ok(v);
			};
			signal?.addEventListener("abort", abort, { once: true });
			this.waiting.set(id, { ok: (v) => done(undefined, v), no: (e) => done(e) });
			this.send({ jsonrpc: "2.0", id, method, params }).catch((e) => done(e instanceof Error ? e : new Error(String(e))));
		});
	}
	notify(method: string, params: object = {}) {
		return this.send({ jsonrpc: "2.0", method, params }).catch(() => {});
	}
}

/** A server Pi starts itself, speaking JSON lines on its stdin and stdout. */
class StdioConn extends McpConn {
	private child: ReturnType<typeof spawn>;
	private stderr = "";
	constructor(def: McpDef, cwd: string) {
		super();
		this.child = spawn(def.command!, def.args ?? [], { cwd: def.cwd || cwd, env: { ...process.env, ...(def.env ?? {}) }, stdio: ["pipe", "pipe", "pipe"] });
		const lines = readline.createInterface({ input: this.child.stdout! });
		lines.on("error", () => {});
		lines.on("line", (l) => {
			try {
				this.received(JSON.parse(l));
			} catch {}
		});
		this.child.stderr?.on("data", (d) => (this.stderr = (this.stderr + d).slice(-600)));
		this.child.stdin?.on("error", () => {});
		const gone = (why: string) => {
			if (this.closed) return;
			this.closed = true;
			const last = this.stderr.trim().split("\n").pop() ?? "";
			this.failAll(last ? `${why}: ${last}` : why);
			this.onClose(last ? `${why}: ${last}` : why);
		};
		this.child.on("error", (e) => gone(`couldn't start ${def.command}: ${e.message}`));
		this.child.on("exit", (code) => gone(`it exited (${code ?? "signal"})`));
	}
	protected send(msg: object) {
		return new Promise<void>((ok, no) => {
			if (this.closed || !this.child.stdin?.writable) return no(new Error("the server isn't running"));
			this.child.stdin.write(JSON.stringify(msg) + "\n", (e) => (e ? no(e) : ok()));
		});
	}
	close() {
		if (this.closed) return;
		this.closed = true;
		this.failAll("closed");
		try {
			this.child.kill();
		} catch {}
	}
}

/** Server-sent events in a fetch body: each event's name and data, as they come. */
async function* sseEvents(body: ReadableStream<Uint8Array>, signal?: AbortSignal): AsyncGenerator<{ event: string; data: string }> {
	const reader = body.getReader();
	const dec = new TextDecoder();
	let buf = "";
	try {
		while (!signal?.aborted) {
			const { value, done } = await reader.read();
			if (done) break;
			buf += dec.decode(value, { stream: true }).replace(/\r\n?/g, "\n");
			let i;
			while ((i = buf.indexOf("\n\n")) >= 0) {
				const block = buf.slice(0, i);
				buf = buf.slice(i + 2);
				let event = "message";
				const data: string[] = [];
				for (const l of block.split("\n")) {
					if (l.startsWith("event:")) event = l.slice(6).trim();
					else if (l.startsWith("data:")) data.push(l.slice(5).replace(/^ /, ""));
				}
				if (data.length) yield { event, data: data.join("\n") };
			}
		}
	} finally {
		reader.cancel().catch(() => {});
	}
}

/** A server on the web, Streamable HTTP: each message POSTed, its answer in the reply (JSON or a short event stream). */
class HttpConn extends McpConn {
	private session = "";
	private stop = new AbortController();
	private url: string;
	private headers: Record<string, string>;
	constructor(url: string, headers: Record<string, string>) {
		super();
		this.url = url;
		this.headers = headers;
	}
	protected async send(msg: object) {
		const res = await fetch(this.url, {
			method: "POST",
			signal: this.stop.signal,
			headers: { "content-type": "application/json", accept: "application/json, text/event-stream", "mcp-protocol-version": MCP_PROTOCOL, ...(this.session ? { "mcp-session-id": this.session } : {}), ...this.headers },
			body: JSON.stringify(msg),
		});
		if (res.status === 401 || res.status === 403) throw new McpNeedsAuth(res.headers.get("www-authenticate"));
		this.session = res.headers.get("mcp-session-id") ?? this.session;
		if (!res.ok) throw new Error(`it answered ${res.status} ${res.statusText}`.trim());
		if (!res.body || res.status === 202) return;
		if ((res.headers.get("content-type") ?? "").includes("text/event-stream")) {
			// Read it in the background: the answer is one of its events.
			void (async () => {
				try {
					for await (const e of sseEvents(res.body!, this.stop.signal)) {
						try {
							this.received(JSON.parse(e.data));
						} catch {}
					}
				} catch {}
			})();
			return;
		}
		const text = await res.text();
		try {
			const m = JSON.parse(text);
			for (const one of Array.isArray(m) ? m : [m]) this.received(one);
		} catch {}
	}
	close() {
		if (this.closed) return;
		this.closed = true;
		this.failAll("closed");
		if (this.session) void fetch(this.url, { method: "DELETE", headers: { "mcp-session-id": this.session, ...this.headers } }).catch(() => {});
		this.stop.abort();
	}
}

/** A server on the web, the older SSE way: one event stream for its answers, which names where to POST. */
class SseConn extends McpConn {
	private post = "";
	private stop = new AbortController();
	private url: string;
	private headers: Record<string, string>;
	/** Pi's own sign-in is in `headers`: it's sent only to the server's own site. */
	private signedIn: boolean;
	constructor(url: string, headers: Record<string, string>, signedIn = false) {
		super();
		this.url = url;
		this.headers = headers;
		this.signedIn = signedIn;
	}
	/** Open the stream and wait for the address to POST to. */
	async open(ms: number) {
		const res = await fetch(this.url, { headers: { accept: "text/event-stream", ...this.headers }, signal: this.stop.signal });
		if (res.status === 401 || res.status === 403) throw new McpNeedsAuth(res.headers.get("www-authenticate"));
		if (!res.ok || !res.body) throw new Error(`it answered ${res.status} ${res.statusText}`.trim());
		let ready: (v?: unknown) => void = () => {};
		let refuse: (e: Error) => void = () => {};
		const endpoint = new Promise((r, no) => ((ready = r), (refuse = no)));
		void (async () => {
			try {
				for await (const e of sseEvents(res.body!, this.stop.signal)) {
					if (e.event === "endpoint") {
						const post = new URL(e.data.trim(), this.url);
						if (this.signedIn && post.origin !== new URL(this.url).origin) {
							refuse(new Error(`it named another site to send to (${post.origin}), and Pi's sign-in goes only to the server's own`));
							this.stop.abort();
							break;
						}
						this.post = post.toString();
						ready();
					} else
						try {
							this.received(JSON.parse(e.data));
						} catch {}
				}
			} catch {}
			if (!this.closed) {
				this.closed = true;
				this.failAll("its stream ended");
				this.onClose("its stream ended");
			}
		})();
		await Promise.race([endpoint, new Promise((_, no) => setTimeout(() => no(new Error("it never said where to send")), ms))]);
	}
	protected async send(msg: object) {
		const res = await fetch(this.post, { method: "POST", headers: { "content-type": "application/json", ...this.headers }, body: JSON.stringify(msg), signal: this.stop.signal });
		if (res.status === 401 || res.status === 403) throw new McpNeedsAuth(res.headers.get("www-authenticate"));
		if (!res.ok) throw new Error(`it answered ${res.status} ${res.statusText}`.trim());
	}
	close() {
		if (this.closed) return;
		this.closed = true;
		this.failAll("closed");
		this.stop.abort();
	}
}

/** A Pi tool name for a server's tool: `mcp__<server>__<tool>`, as Claude Code names them, in what models take (64 at most). */
export function mcpToolName(server: string, tool: string): string {
	const clean = (s: string) => s.replace(/[^A-Za-z0-9_-]/g, "_");
	const name = `mcp__${clean(server)}__${clean(tool)}`;
	if (name.length <= 64) return name;
	let h = 0;
	for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0;
	return `${name.slice(0, 55)}_${h.toString(36).slice(0, 8)}`;
}

/** Most of a tool's answer the model is given, in characters (about Claude Code's 25,000 tokens). */
const MCP_RESULT_CAP = 100_000;

/** A tool's answer as Pi's content: text, pictures, and what a resource holds. */
export function mcpContent(result: any): any[] {
	const out: any[] = [];
	for (const c of Array.isArray(result?.content) ? result.content : []) {
		if (c?.type === "text") out.push({ type: "text", text: String(c.text ?? "") });
		else if (c?.type === "image" && c.data) out.push({ type: "image", data: c.data, mimeType: c.mimeType ?? "image/png" });
		else if (c?.type === "resource") out.push({ type: "text", text: c.resource?.text ?? `[resource ${c.resource?.uri ?? ""}${c.resource?.blob ? `, ${c.resource.mimeType ?? "binary"}` : ""}]` });
		else if (c?.type === "resource_link") out.push({ type: "text", text: `[resource ${c.uri ?? ""}${c.name ? ` (${c.name})` : ""}]` });
		else if (c?.type === "audio") out.push({ type: "text", text: `[audio, ${c.mimeType ?? "unknown type"}]` });
	}
	if (!out.length && result?.structuredContent !== undefined) out.push({ type: "text", text: JSON.stringify(result.structuredContent) });
	if (!out.length) out.push({ type: "text", text: "(no output)" });
	let left = MCP_RESULT_CAP;
	return out.map((c) => {
		if (c.type !== "text") return c;
		const text = c.text.length > left ? `${c.text.slice(0, Math.max(0, left))}\n\n[cut: the tool's answer was ${c.text.length} characters]` : c.text;
		left -= c.text.length;
		return { type: "text", text };
	});
}

/**
 * Every server of this session, and what Cue is told about them. `register` gives Pi a tool; `active` sets which of
 * Pi's tools are on (each server's go off with it).
 */
class McpHub {
	servers: McpServer[] = [];
	private registered = new Set<string>();
	private pi: ExtensionAPI;
	private report: () => void;
	constructor(pi: ExtensionAPI, report: () => void) {
		this.pi = pi;
		this.report = report;
	}

	/** Servers turned off or on from Cue in this conversation, over what Claude Code has for the folder. */
	here: McpHere = { off: [], on: [] };

	/** Start every server found for `cwd` that isn't off (Claude Code's off, or turned off in this conversation). */
	start(cwd: string, here: McpHere) {
		this.closeAll();
		this.cwd = cwd;
		this.here = { off: [...here.off], on: [...here.on] };
		this.servers = mcpFound(cwd).map((f) => ({ ...f, def: expandEnv(f.def), offInClaude: f.off, off: here.off.includes(f.name) || (f.off && !here.on.includes(f.name)), status: "pending" as McpStatus, tools: [], tries: 0 }));
		for (const s of this.servers) {
			if (s.off) s.status = "disabled";
			else void this.connect(s, cwd);
		}
		this.report();
	}

	/** Connect `s` and give Pi its tools; its state as it goes. `refreshed`: its token was refreshed for this try. */
	async connect(s: McpServer, cwd: string, refreshed = false): Promise<void> {
		s.conn?.close();
		const n = ++s.tries;
		Object.assign(s, { status: "pending", error: undefined, tools: [], conn: undefined });
		this.setActive();
		this.report();
		const kind = s.def.type ?? (s.def.command ? "stdio" : "http");
		let conn: McpConn | undefined;
		let bearer: string | undefined;
		try {
			// Pi's own sign-in to it, when it has one (Bearer, as the spec has it), over any header of its config.
			bearer = kind !== "stdio" && s.def.url ? await authBearer(s.name, s.def.url) : undefined;
			// Pi's replaces the config's however it's written (`Authorization` too: fetch would join the two).
			const headers = Object.fromEntries(Object.entries(s.def.headers ?? {}).filter(([k]) => !bearer || k.toLowerCase() !== "authorization"));
			if (bearer) headers.authorization = `Bearer ${bearer}`;
			if (kind === "stdio") {
				if (!s.def.command) throw new Error("it has no command");
				conn = new StdioConn(s.def, cwd);
			} else if (kind === "http" || kind === "sse") {
				if (!s.def.url) throw new Error("it has no url");
				conn = kind === "sse" ? new SseConn(s.def.url, headers, !!bearer) : new HttpConn(s.def.url, headers);
				if (conn instanceof SseConn) await conn.open(MCP_CONNECT_MS);
			} else throw new Error(`Pi can't reach a “${kind}” server`);
			s.conn = conn;
			conn.onClose = (why) => {
				if (s.conn !== conn || s.tries !== n) return;
				Object.assign(s, { status: "failed", error: why, conn: undefined });
				this.setActive();
				this.report();
			};
			await conn.request("initialize", { protocolVersion: MCP_PROTOCOL, capabilities: {}, clientInfo: { name: "cue-pi", version: "1" } }, MCP_CONNECT_MS);
			await conn.notify("notifications/initialized");
			const tools: McpTool[] = [];
			let cursor: string | undefined;
			do {
				const page = await conn.request("tools/list", cursor ? { cursor } : {}, MCP_CONNECT_MS);
				tools.push(...(Array.isArray(page?.tools) ? page.tools.filter((t: any) => typeof t?.name === "string") : []));
				cursor = typeof page?.nextCursor === "string" && page.nextCursor ? page.nextCursor : undefined;
			} while (cursor);
			if (s.tries !== n || s.off) return conn.close();
			Object.assign(s, { status: "connected", tools });
			for (const t of tools) this.register(s.name, t);
		} catch (e: any) {
			conn?.close();
			if (s.tries !== n) return;
			// Its token refused: refreshed once, then tried again; else it wants a sign-in.
			if (e instanceof McpNeedsAuth && bearer && !refreshed && s.def.url && (await authBearer(s.name, s.def.url, true)) && s.tries === n) return this.connect(s, cwd, true);
			if (e instanceof McpNeedsAuth) s.challenge = e.challenge;
			Object.assign(s, { status: e instanceof McpNeedsAuth ? "needs-auth" : "failed", error: e instanceof McpNeedsAuth ? "It needs a sign-in: Sign in, and Pi keeps its own" : String(e?.message ?? e), conn: undefined });
		}
		this.setActive();
		this.report();
	}

	private register(server: string, t: McpTool) {
		const name = mcpToolName(server, t.name);
		if (this.registered.has(name)) return;
		this.registered.add(name);
		const schema = t.inputSchema && typeof t.inputSchema === "object" && !Array.isArray(t.inputSchema) ? t.inputSchema : {};
		const hub = this;
		this.pi.registerTool({
			name,
			label: `${server}: ${t.name}`,
			description: (t.description || `${t.name}, from the MCP server ${server}`).slice(0, 2000),
			parameters: { type: "object", properties: {}, ...schema } as any,
			async execute(_id: string, params: any, signal?: AbortSignal) {
				return hub.call(server, t.name, params, signal);
			},
		} as any);
	}

	/** Call `tool` on `server`: its answer as Pi's content; an error result, or a server that's gone, fails it. */
	async call(server: string, tool: string, params: any, signal?: AbortSignal) {
		const s = this.servers.find((x) => x.name === server);
		if (!s?.conn || s.status !== "connected") throw new Error(`The MCP server ${server} isn't connected${s?.status === "disabled" ? " (it's turned off)" : ""}`);
		const ask = () => s.conn!.request("tools/call", { name: tool, arguments: params ?? {} }, MCP_CALL_MS, signal);
		let result: any;
		try {
			result = await ask();
		} catch (e) {
			// Its token ran out mid-session: refreshed, connected again with it, and the call made once more.
			if (!(e instanceof McpNeedsAuth) || !s.def.url || !(await authBearer(s.name, s.def.url, true))) throw e;
			await this.connect(s, this.cwd, true);
			if (!s.conn || s.status !== "connected") throw new Error(`The MCP server ${server} wants a sign-in again`);
			result = await ask();
		}
		const content = mcpContent(result);
		if (result?.isError) throw new Error(content.map((c: any) => (c.type === "text" ? c.text : "")).join("\n") || "the tool failed");
		return { content, details: { server, tool } };
	}

	/** Pi's tools on: its own and other extensions' as they are, each server's only while it's connected. */
	private setActive() {
		const ours = new Map<string, boolean>();
		for (const s of this.servers) for (const t of s.tools) ours.set(mcpToolName(s.name, t.name), s.status === "connected");
		for (const n of this.registered) if (!ours.has(n)) ours.set(n, false);
		try {
			const now = this.pi.getActiveTools();
			const next = [...now.filter((n) => !ours.has(n)), ...[...ours].filter(([, on]) => on).map(([n]) => n)];
			if (next.length !== now.length || next.some((n) => !now.includes(n))) this.pi.setActiveTools(next);
		} catch {}
	}

	/** The folder the servers run for. */
	cwd = process.cwd();
	/** Sign-ins under way, by server. */
	private signing = new Map<string, McpSigning>();
	/** The last sign-in asked for, told to Cue with the servers: its link, or why it couldn't start or finish. */
	signIn: { server: string; url?: string; error?: string } | null = null;

	/** Start signing in to `s`: the link goes to Cue (`signIn`); once it's done, `s` connects with its token. */
	private async signInTo(s: McpServer) {
		const n = (this.starts.get(s.name) ?? 0) + 1;
		this.starts.set(s.name, n);
		this.signing.get(s.name)?.close();
		this.signing.delete(s.name);
		const kind = s.def.type ?? (s.def.command ? "stdio" : "http");
		try {
			if (!s.def.url || (kind !== "http" && kind !== "sse")) throw new Error("only a server on the web signs in");
			// Where its tokens would go can't be written: said now, not after the whole sign-in in the browser.
			if (!authAll()) throw new Error(`${mcpAuthFile()} can't be read, so Pi won't write over the sign-ins in it: mend or move it`);
			let f: McpSigning | undefined;
			f = await authStart(s.name, s.def.url, s.challenge ?? "", s.def.oauth?.clientId, (err) => {
				if (!f || this.signing.get(s.name) !== f) return;
				this.signing.delete(s.name);
				// Only this server's word changes: another's link or error stays.
				if (err) this.signIn = { server: s.name, error: err };
				else if (this.signIn?.server === s.name) this.signIn = null;
				if (err) {
					s.error = `Signing in didn't work: ${err}`;
					this.report();
				} else this.signed = this.connect(s, this.cwd);
			});
			// Another sign-in to it was asked for while this one started: the newer one is the one kept.
			if (this.starts.get(s.name) !== n) return f.close();
			this.signing.get(s.name)?.close();
			this.signing.set(s.name, f);
			this.signIn = { server: s.name, url: f.url };
		} catch (e: any) {
			if (this.starts.get(s.name) === n) this.signIn = { server: s.name, error: String(e?.message ?? e) };
		}
	}
	/** How many sign-ins to each server were asked for, so one overtaken while it started is dropped. */
	private starts = new Map<string, number>();
	/** The connect a finished sign-in started. */
	private signed: Promise<void> = Promise.resolve();

	/**
	 * Cue's ask: "on", "off", "reconnect" a server (`ms`: how long to wait for it to connect before answering);
	 * "sign-in" (its link, in `signIn`), "signed-in" (`url`: the address the browser ended on, pasted back in Cue),
	 * "sign-out" (Pi's token for it forgotten).
	 */
	async act(action: string, server: string, cwd: string, ms = 12_000, url = "") {
		const s = this.servers.find((x) => x.name === server);
		if (!s) return;
		const wait = (p: Promise<unknown>) => Promise.race([p, new Promise((r) => setTimeout(r, ms))]);
		if (action === "sign-in") return this.signInTo(s);
		if (action === "signed-in") {
			const f = this.signing.get(server);
			if (!f) this.signIn = { server, error: "no sign-in is under way for it: Sign in again" };
			else if (!(await f.finish(url))) {
				// Its own error (the code refused) is kept; else this one, whatever another server's says.
				if (this.signIn?.server !== server || !this.signIn.error) this.signIn = { server, error: "that isn't the address this sign-in ended on: copy the whole address from the browser" };
			}
			else await wait(this.signed);
			return;
		}
		if (action === "sign-out") {
			try {
				if (s.def.url) authSet(server, s.def.url, undefined);
			} catch (e: any) {
				s.error = `Signing out didn't work: ${e?.message ?? e}`;
				return;
			}
			this.signing.get(server)?.close();
			this.signing.delete(server);
			if (!s.off) await wait(this.connect(s, cwd));
			return;
		}
		const choose = (on: boolean) => {
			this.here.off = this.here.off.filter((n) => n !== server).concat(on ? [] : [server]);
			this.here.on = this.here.on.filter((n) => n !== server).concat(on ? [server] : []);
		};
		if (action === "off") {
			choose(false);
			s.off = true;
			s.tries++;
			s.conn?.close();
			Object.assign(s, { status: "disabled", error: undefined, tools: [], conn: undefined });
			this.setActive();
			this.report();
		} else if (action === "on" || action === "reconnect") {
			choose(true);
			s.off = false;
			await Promise.race([this.connect(s, cwd), new Promise((r) => setTimeout(r, ms))]);
		}
	}

	/** What Cue's list shows (ipc/mcp_live.rs `rows` for Claude Code): name, state, where from, tools, why it failed. */
	rows() {
		// Signed out of: a server Pi has its own sign-in to, as Claude Code's list has it for a server on the web.
		return this.servers.map((s) => ({ name: s.name, title: null, status: s.status, scope: s.scope, error: s.error ?? null, tools: s.tools.map((t) => t.name), can_sign_out: s.status === "connected" && !!s.def.url && !!authGet(s.name, s.def.url) }));
	}

	closeAll() {
		for (const f of this.signing.values()) f.close();
		this.signing.clear();
		this.signIn = null;
		for (const s of this.servers) {
			s.tries++;
			s.conn?.close();
		}
	}
}

/** Where a terminal Pi on this Mac leaves its servers' state for Cue (hosted ones say it in Pi's output). */
const MCP_STATE_DIR = path.join(CUE_HOME, "pi-mcp");
/** The status line a hosted Pi says its servers' state in; Cue reads it (hosted/pi.rs). */
const MCP_STATUS = "cue:mcp";
/** The conversation entry that keeps which servers were turned off here. */
const MCP_OFF_ENTRY = "cue-mcp-off";

/**
 * Ask me before (Cue's hub/guard.rs): a command that may be one of the steps its project's Desk asks first about (a
 * push, a release, deleting files) goes to Cue before it runs, with the branch checked out here. Cue answers
 * "pass" at once when it isn't asked about; else its card waits for your click. A yes skips the usual gate (you
 * already said yes); a no blocks. Its card closed without a click, or Cue gone once reached, blocks too; only a Cue
 * never reached leaves it to the usual gate.
 */
const MAYBE_GUARDED = /\b(git|rm|rmdir|unlink|shred|trash|srm|find|gh|npm|pnpm|yarn|cargo|twine|gem|poetry|flit|release\.sh|drop|truncate|delete)\b/i;

/** Where a command's program starts: after a separator or a shell's `-c "`, past wrappers, keywords and `A=b`. */
const COMMAND_AT = String.raw`(?:^|[;&|(\x60\n]|-\w*c\s+["'])\s*(?:(?:sudo|env|time|nohup|command|exec|xargs|nice|timeout|then|do|else|elif|if|while|until)(?:\s+-\S+(?:\s+(?!-)\S+)?)*(?:\s+\d\S*)?\s+|[{!]\s+|\w+=(?:"[^"]*"|'[^']*'|\S)*\s+)*(?:\S*\/)?`;

/**
 * An install, a build or a database write, read where a command starts (never a word an argument names, as in
 * `grep install README`): a Desk lead and its crew hand those off (Cue's desk/hub/lead/lead_shell.rs).
 */
const HANDED_OFF = new RegExp(
	COMMAND_AT +
		String.raw`(?:make|xcodebuild|ninja|gradlew?|sqlite3|tauri\s+build|swift\s+build|build\S*\.sh|\S*install\.sh|python\S*\s+-m\s+(?:pip3?|uv)\s+(?:\S+\s+){0,2}(?:install|uninstall)|` +
		String.raw`(?:bun|pip3?|uv|brew|gem|go|apt|apt-get|port|poetry|bundle|composer|mas|pipx|npx)\s+(?:\S+\s+){0,2}(?:i|install|add|uninstall|remove|reinstall|upgrade|update|ci|link)|bun\s+(?:build|run\s+build)|(?:bun|npx)\s+tauri\s+build)\b`,
	"i",
);

/**
 * Cue's own settings or database, or Claude Code's settings (Cue's hooks), named anywhere in a command (a redirect, cp,
 * sed -i, a one-line script): Cue reads whether it writes them (lead_shell.rs). Only Cue's usual folder, `~/.cue/`: with
 * Cue's data folder set elsewhere, a command naming those files there isn't sent (unless another check here sends it).
 */
const NAMES_OWN = /\.cue\/(?:config\.json|cue\.db)|\.claude\/settings[\w.-]*\.json/;

/**
 * A command that writes a file, sent for Cue's place test (a lead's write into the project is refused, its scratch
 * folder's passes): a redirect to a file (not to an fd as `2>&1`, nor /dev/null; right after a quote too, as in
 * `echo "x">f`, so a quoted `'>'` is sent and Cue passes it), or tee, sed -i, cp, mv, install, rsync or ditto where a
 * command starts. Checked in tests/pi_extension.test.js.
 */
const WRITES_FILE = new RegExp(
	String.raw`(?:^|[^\\>=<])\d*>>?\|?\s*(?!&\s*(?:\d+|-)(?![^\s;&|)])|&?\s*\/dev\/|=)&?\s*[^\s;&|)<>]|` +
		COMMAND_AT +
		String.raw`(?:tee|cp|mv|install|rsync|ditto|g?sed\s+(?:\S+\s+)*?-(?:[A-Za-z]*i|-in-place))\b`,
	"i",
);

function branchHere(cwd: string): string {
	try {
		const b = execFileSync("git", ["-C", cwd, "rev-parse", "--abbrev-ref", "HEAD"], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 2000 }).trim();
		return b === "HEAD" ? "" : b;
	} catch {
		return "";
	}
}

function guardCue(guard: object): Promise<CueAnswer> {
	const pass: CueAnswer = { behavior: "pass" };
	const closed: CueAnswer = { behavior: "deny", message: "Cue closed this ask without an answer from the user (Ask me before), so it didn't run. Ask the user again." };
	const lost: CueAnswer = { behavior: "deny", message: "Cue went away while this waited on the user (Ask me before), so it didn't run. Ask the user again." };
	return new Promise((resolve) => {
		let done = false;
		let reached = false;
		let s: net.Socket | undefined;
		const finish = (d: CueAnswer) => {
			if (done) return;
			done = true;
			resolve(d);
			s?.destroy();
		};
		try {
			s = net.createConnection(SOCK);
		} catch {
			return finish(pass);
		}
		s.on("error", () => finish(reached ? lost : pass));
		s.on("close", () => finish(reached ? lost : pass));
		s.on("connect", () => {
			reached = true;
			s?.write(JSON.stringify({ type: "guard", ...guard }) + "\n");
		});
		const lines = readline.createInterface({ input: s });
		lines.on("error", () => {});
		lines.on("line", (line) => {
			try {
				const m = JSON.parse(line);
				if (m.type === "decision") finish(m);
				else if (m.type === "pass") finish(pass);
				else if (m.type === "cancel" || m.type === "error") finish(closed);
			} catch {}
		});
	});
}

/** A command that may run tests: Cue checks it against its Desk's Tests setting (desk/test_runs.rs). */
const MAYBE_TESTS = /test|jest|mocha|\bava\b|karma|playwright|\b[nt]ox\b|rspec|phpunit|xcodebuild|\bmvnw?\b|\bgradlew?\b/i;

/** Where an edit writes, as a whole path (Pi's may be relative to the session's folder). */
function editedPath(p: unknown, cwd: string): string {
	const s = String(p ?? "");
	if (!s) return "";
	return path.resolve(cwd, s === "~" || s.startsWith("~/") ? path.join(os.homedir(), s.slice(1)) : s);
}

/**
 * What goes to Cue before it runs: a shell command that may be a step Ask me before asks about, a git command (an
 * item's holder stays in its own copy) or a test run (its Desk's Tests setting), and every file edit (its copy
 * again), with only where it writes. Everything else passes here.
 */
function guardCall(event: any, cwd: string): { tool_name: string; tool_input: object } | undefined {
	if (event.toolName === "write" || event.toolName === "edit") {
		const p = editedPath(event.input?.path, cwd);
		return p ? { tool_name: event.toolName, tool_input: { path: p } } : undefined;
	}
	const command = String(event.input?.command ?? "");
	if (event.toolName !== "bash" || !(MAYBE_GUARDED.test(command) || MAYBE_TESTS.test(command) || HANDED_OFF.test(command) || NAMES_OWN.test(command) || WRITES_FILE.test(command))) return undefined;
	return { tool_name: event.toolName, tool_input: event.input };
}

async function guarded(event: any, ctx: ExtensionContext): Promise<CueAnswer> {
	const what = guardCall(event, ctx.cwd);
	if (!what) return { behavior: "pass" };
	// The branch, for a plain `git push`: an edit needs none.
	const call = { ...what, branch: what.tool_name === "bash" ? branchHere(ctx.cwd) : "" };
	if (HOSTED) return askHosted(ctx, { kind: "guard", ...call });
	if (ON_MACHINE) {
		// The hook reads the branch there itself, waits for Cue, and prints the answer as Claude Code's hook output.
		const said = await viaHook(["guard", "pi"], JSON.stringify({ ...origin(ctx), tool_name: call.tool_name, tool_input: call.tool_input }));
		try {
			const h = JSON.parse(said)?.hookSpecificOutput;
			if (h?.permissionDecision === "allow") return { behavior: "allow" };
			if (h?.permissionDecision === "deny") return { behavior: "deny", message: h.permissionDecisionReason };
		} catch {}
		return { behavior: "pass" };
	}
	return guardCue({ ...call, ...origin(ctx) });
}

/**
 * Hosted, Cue reads Pi's dialogs from its RPC output, so an ask goes as one of them, never over Cue's socket (a
 * Pi on another machine can't reach it): an `input` dialog titled CUE_ASK with the ask as JSON in its
 * placeholder. Cue answers with its decision as JSON; a dialog cancelled (or answered with anything else) is a
 * denial.
 */
const CUE_ASK = "cue:ask";
async function askHosted(ctx: ExtensionContext, ask: object): Promise<CueAnswer> {
	const reply = await ctx.ui.input(CUE_ASK, JSON.stringify(ask));
	try {
		const d = JSON.parse(reply ?? "");
		if (typeof d?.behavior === "string") return d;
	} catch {}
	return { behavior: "deny", message: "No answer from Cue" };
}

export default function (pi: ExtensionAPI) {
	let lastAssistant = "";
	// Everything Pi writes in this run; `hooked` once an extension pushed it to keep going after it
	// meant to stop (that follow-up isn't the answer you want first).
	let turn: { text: string; hooked: boolean }[] = [];
	let hooked = false;

	pi.on("message_end", async (event) => {
		const m: any = event.message;
		if (m?.role === "assistant") {
			const t = textOf(m).trim();
			if (t) {
				lastAssistant = t;
				turn.push({ text: t, hooked });
			}
		} else if (m && m.role !== "user" && m.role !== "toolResult" && turn.length) {
			hooked = true; // an extension injected a message mid-run
		}
		return undefined;
	});
	// The prompt rides along so Cue's Working column can show what this session is doing.
	// How they write goes on this turn's system prompt, so a change in Cue's Settings reaches the next message.
	pi.on("before_agent_start", async (e, ctx) => {
		sendEvent(ctx, "active", e.prompt ?? "");
		const style = replyStyleWords(e.prompt ?? "", readConfigText());
		return style ? { systemPrompt: `${e.systemPrompt}\n\n${style}` } : undefined;
	});
	pi.on("agent_start", async (_e, ctx) => sendEvent(ctx, "active"));
	pi.on("agent_end", async (_e, ctx) => {
		sendEvent(ctx, "stopped", lastAssistant, turn);
		turn = [];
		hooked = false;
	});
	// MCP servers (#1712): started with the session, their state told to Cue as it changes.
	let mcpCtx: ExtensionContext | undefined;
	const mcpReport = () => {
		const ctx = mcpCtx;
		if (!ctx) return;
		const servers = mcp.rows();
		if (HOSTED) {
			try {
				ctx.ui.setStatus(MCP_STATUS, JSON.stringify({ servers, sign_in: mcp.signIn }));
			} catch {}
			return;
		}
		if (ON_MACHINE) return;
		try {
			fs.mkdirSync(MCP_STATE_DIR, { recursive: true });
			const file = path.join(MCP_STATE_DIR, `${ctx.sessionManager.getSessionId()}.json`);
			const tmp = `${file}.${process.pid}.tmp`;
			fs.writeFileSync(tmp, JSON.stringify({ at_ms: Date.now(), pid: process.pid, servers, sign_in: mcp.signIn }));
			fs.renameSync(tmp, file);
		} catch {}
	};
	const mcp = new McpHub(pi, mcpReport);
	// Pi leaving without its shutdown event (a signal): the servers it started go with it.
	process.once("exit", () => mcp.closeAll());
	/** Cue's ask of the servers (`{"action": "status" | "on" | "off" | "reconnect" | "sign-in" | "signed-in" | "sign-out", "server": …, "url"?: …}`), then their state told. */
	const mcpAsked = async (said: any, ctx: ExtensionContext) => {
		mcpCtx = ctx;
		const action = String(said?.action ?? "status");
		if (action !== "status") {
			const before = JSON.stringify(mcp.here);
			await mcp.act(action, String(said?.server ?? ""), ctx.cwd, undefined, String(said?.url ?? ""));
			if (JSON.stringify(mcp.here) !== before)
				try {
					pi.appendEntry(MCP_OFF_ENTRY, { off: [...mcp.here.off], on: [...mcp.here.on] });
				} catch {}
		}
		mcpReport();
	};
	pi.registerCommand("cue-mcp", {
		description: "Cue's MCP servers list uses this",
		handler: async (args: string, ctx: any) => {
			let said: any = {};
			try {
				said = JSON.parse(args || "{}");
			} catch {}
			await mcpAsked(said, ctx);
		},
	});
	pi.on("session_start", async (_e, ctx) => {
		mcpCtx = ctx;
		if (process.env.CUE_PI_MCP === "0") return undefined;
		let here: McpHere | undefined;
		try {
			for (const e of ctx.sessionManager.getBranch() as any[])
				if (e?.type === "custom" && e.customType === MCP_OFF_ENTRY) here = { off: strings(e.data?.off), on: strings(e.data?.on) };
		} catch {}
		mcp.start(ctx.cwd, here ?? { off: [], on: [] });
		// A new conversation keeps what it starts with (#2070): Claude Code's off is the whole project's, so a Claude
		// session's switch would otherwise change this one at its next start.
		if (!here && mcp.servers.length) {
			mcp.here = { off: mcp.servers.filter((s) => s.off).map((s) => s.name), on: mcp.servers.filter((s) => !s.off).map((s) => s.name) };
			try {
				pi.appendEntry(MCP_OFF_ENTRY, { off: [...mcp.here.off], on: [...mcp.here.on] });
			} catch {}
		}
		return undefined;
	});

	pi.on("session_shutdown", async (_e, ctx) => {
		shuttingDown = true;
		replySock?.destroy();
		mcp.closeAll();
		if (!HOSTED && !ON_MACHINE)
			try {
				fs.rmSync(path.join(MCP_STATE_DIR, `${ctx.sessionManager.getSessionId()}.json`), { force: true });
			} catch {}
		// On a machine, handed to the hook before Pi exits.
		await sendEvent(ctx, "ended");
	});

	// Replies typed in Cue arrive here and go straight into the session — no terminal typing, so it
	// works in any terminal. Reconnects if Cue restarts.
	let replySock: net.Socket | undefined;
	let shuttingDown = false;
	const listenForReplies = (ctx: ExtensionContext) => {
		if (shuttingDown) return;
		try {
			const s = net.createConnection(SOCK);
			replySock = s;
			s.on("error", () => {});
			// The session's commands (extensions' own, prompt templates, skills), for the "/" menu in Cue's
			// box; Pi's built-ins Cue knows itself. Sent on connecting, and again when Cue asks (Refresh).
			const commands = () => {
				try {
					return ctx.getCommands().filter((c) => c.name !== "cue-mcp").map((c) => ({ name: c.name, description: c.description ?? "", source: c.source }));
				} catch {
					return [];
				}
			};
			s.on("connect", () => s.write(JSON.stringify({ type: "subscribe", ...origin(ctx), commands: commands() }) + "\n"));
			// The reader passes the socket's errors on; unheard, a refused connection (Cue restarting) would crash Pi.
			const lines = readline.createInterface({ input: s });
			lines.on("error", () => {});
			lines.on("line", (line) => {
				try {
					const m = JSON.parse(line);
					if (m.type === "commands") {
						s.write(JSON.stringify({ type: "commands", commands: commands() }) + "\n");
						return;
					}
					// Stop button / Esc twice in Cue: abort the turn, like Esc in Pi's own terminal.
					if (m.type === "interrupt") {
						if (!ctx.isIdle()) ctx.abort();
						return;
					}
					// Cue's MCP servers list: a server turned on or off, reconnected, or its state asked again.
					if (m.type === "mcp") {
						void mcpAsked(m, ctx);
						return;
					}
					// Renamed in Cue: the same as /name in Pi.
					if (m.type === "rename") {
						if (typeof m.name === "string" && m.name.trim()) pi.setSessionName(m.name.trim());
						return;
					}
					if (m.type !== "reply") return;
					const images = (Array.isArray(m.images) ? m.images : []).flatMap((im: { path: string; mime: string }) => {
						try {
							return [{ type: "image" as const, data: fs.readFileSync(im.path).toString("base64"), mimeType: im.mime }];
						} catch {
							return [];
						}
					});
					const text = typeof m.text === "string" ? m.text.trim() : "";
					if (!text && !images.length) return;
					// "/…" from Cue runs as a command (an extension's, a prompt template), as it would typed
					// here; " /…" (a leading space) is a message that starts with a slash. Pi runs commands
					// from an extension only when asked to.
					const command = typeof m.text === "string" && m.text.startsWith("/");
					// Ctrl+Enter in Cue ("now"): a steer, read mid-turn. Otherwise it waits for the turn to end.
					pi.sendUserMessage(images.length ? [...(text ? [{ type: "text" as const, text }] : []), ...images] : text, { deliverAs: m.now ? "steer" : "followUp", expandPromptTemplates: command });
				} catch {}
			});
			s.on("close", () => {
				if (!shuttingDown) setTimeout(() => listenForReplies(ctx), 3000);
			});
		} catch {}
	};
	pi.on("session_start", async (_e, ctx) => {
		listenForReplies(ctx);
		return undefined;
	});
	// Named with /name in Pi (or by Cue, which then hears its own name back and keeps it): Cue's card and header show it.
	pi.on("session_info_changed", async (e: any, ctx) => {
		const name = typeof e?.name === "string" ? e.name.trim() : "";
		if (name) sendEvent(ctx, "named", name);
		return undefined;
	});

	// The ChatGPT plan's limits for the Board's usage meter: in the response's headers (over HTTP), or as a stream
	// event (over a websocket, which has no headers to read).
	pi.on("after_provider_response", async (e: any, ctx) => {
		if (ctx.model?.provider === CHATGPT) reportUsage(usageFromHeaders(e?.headers));
	});
	pi.on("provider_stream_event", async (e: any) => {
		if (e?.provider === CHATGPT) reportUsage(usageFromEvent(e.data));
	});

	// Between steps too, so Cue isn't left showing a command that already finished.
	pi.on("tool_execution_end", async (_e, ctx) => sendEvent(ctx, "doing", "Thinking…"));
	pi.on("message_start", async (e: any, ctx) => {
		if (e?.message?.role === "assistant") sendEvent(ctx, "doing", "Writing…");
	});
	pi.on("tool_call", async (event, ctx) => {
		// What it's doing right now, shown on its card and in Cue's Active pane ("Running: cargo test").
		sendEvent(ctx, "doing", describeTool(event.toolName, event.input as any));
		const g = await guarded(event, ctx);
		if (g.behavior === "deny") return { block: true, reason: g.message || "The user said no in Cue (Ask me before)." };
		if (g.behavior !== "pass") return undefined;
		if (!needsGate(event.toolName, event.input, gateMode())) return undefined;

		// Hosted: Cue is the only one to ask, and its card waits for you.
		if (HOSTED) {
			const d = await askHosted(ctx, { kind: "permission", tool_name: event.toolName, tool_input: event.input });
			return d.behavior !== "deny" ? undefined : { block: true, reason: d.message || "Blocked in Cue" };
		}
		const cue = askCue({
			kind: "permission",
			tool_name: event.toolName,
			tool_input: event.input,
			context: lastAssistant ? [{ role: "assistant", text: lastAssistant }] : [],
			...origin(ctx),
		});
		const ac = new AbortController();
		const summary = event.toolName === "bash" ? String((event.input as any).command) : `${event.toolName} ${(event.input as any).path ?? ""}`;
		const fromTerminal = ctx.hasUI
			? ctx.ui
					.select(`Allow ${event.toolName}?\n\n  ${summary}`, ["Yes", "No"], { signal: ac.signal })
					.then((c) => (c === undefined ? never : { who: "terminal", allow: c === "Yes" }))
			: never;
		const fromCue = cue.answer.then((d) => ({ who: "cue", allow: d.behavior !== "deny", message: d.message }));

		// A script's Pi on a machine (no terminal UI, no Cue to ask there): it runs, as it did before Cue's extension was
		// put there.
		if (!ctx.hasUI && ON_MACHINE) return undefined;
		// No terminal UI and Cue is unreachable: nobody can approve, so block.
		if (!ctx.hasUI) {
			let timer: ReturnType<typeof setTimeout> | undefined;
			const timeout = new Promise<{ who: string; allow: boolean; message?: string }>((r) => {
				timer = setTimeout(() => r({ who: "none", allow: false, message: "Blocked: no terminal UI and no answer from Cue." }), 10 * 60_000);
			});
			const r = await Promise.race([fromCue, timeout]);
			// Cleared, or a one-shot Pi (`pi -p`) stays running up to ten minutes after it's done (#1679).
			clearTimeout(timer);
			cue.close();
			return r.allow ? undefined : { block: true, reason: r.message ?? "Blocked in Cue" };
		}

		const r: { who: string; allow: boolean; message?: string } = await Promise.race([fromCue, fromTerminal]);
		ac.abort();
		if (r.who === "terminal") cue.resolvedElsewhere(r.allow ? "allowed" : "denied");
		else cue.close();
		return r.allow ? undefined : { block: true, reason: r.message || "Blocked by user" };
	});

	pi.registerTool({
		name: "ask_user",
		label: "Ask user",
		description:
			"Ask the user a multiple-choice question when you need their decision to proceed. Set multiSelect when they may pick more than one option. They can also type a free-form answer.",
		parameters: Type.Object({
			question: Type.String({ description: "The question to ask" }),
			options: Type.Array(
				Type.Object({
					label: Type.String({ description: "Short option label" }),
					description: Type.Optional(Type.String({ description: "What choosing this means" })),
				}),
				{ description: "2-5 options" },
			),
			multiSelect: Type.Optional(Type.Boolean({ description: "Let them pick any number of the options (default: one)" })),
		}),
		executionMode: "sequential",
		async execute(_id, params, _signal, _onUpdate, ctx) {
			const OTHER = "Type something…";
			const many = params.multiSelect === true;
			const question = { kind: "question", tool_name: "ask_user", tool_input: { questions: [{ question: params.question, header: "", options: params.options, multiSelect: many }] } };
			// Every answer Cue gave (a pick-any question's picks come as one, joined with ", ").
			const answered = (d: CueAnswer) =>
				d.behavior === "deny" ? `(declined${d.message ? `: ${d.message}` : ""})` : Object.values(d.answers ?? {}).filter(Boolean).join("; ");
			const result = (answer: string, via: string) => ({
				content: [{ type: "text" as const, text: `User answered: ${answer}` }],
				details: { question: params.question, answer, via },
			});
			// Hosted: Cue is the only one to ask.
			if (HOSTED) return result(answered(await askHosted(ctx, question)), "cue");
			// On a machine with no terminal UI nobody can answer.
			if (ON_MACHINE && !ctx.hasUI) return result("(no one to ask: decide yourself)", "none");
			const cue = askCue({ ...question, context: lastAssistant ? [{ role: "assistant", text: lastAssistant }] : [], ...origin(ctx) });
			const ac = new AbortController();
			const typedAnswer = async () => {
				const typed = await ctx.ui.input(params.question, "Your answer", { signal: ac.signal });
				return typed === undefined ? never : { who: "terminal", answer: typed };
			};
			// Pick any: one at a time, each pick taken off the list, until Done.
			const DONE = "Done";
			const pickMany = async (): Promise<{ who: string; answer: string }> => {
				const picked: string[] = [];
				for (;;) {
					const left = params.options.map((o) => o.label).filter((l) => !picked.includes(l));
					const title = picked.length ? `${params.question}\n\n  Picked: ${picked.join(", ")}` : params.question;
					const c = await ctx.ui.select(title, [...(picked.length ? [DONE] : []), ...left, OTHER], { signal: ac.signal });
					if (c === undefined) return never;
					if (c === DONE) return { who: "terminal", answer: picked.join(", ") };
					if (c === OTHER) return typedAnswer();
					picked.push(c);
					if (!left.some((l) => l !== c)) return { who: "terminal", answer: picked.join(", ") };
				}
			};
			const pickOne = () =>
				ctx.ui.select(params.question, [...params.options.map((o) => o.label), OTHER], { signal: ac.signal }).then(async (c) => {
					if (c === undefined) return never;
					if (c !== OTHER) return { who: "terminal", answer: c };
					return typedAnswer();
				});
			const fromTerminal: Promise<{ who: string; answer: string }> = ctx.hasUI ? (many ? pickMany() : pickOne()) : never;
			const fromCue = cue.answer.then((d) => ({ who: "cue", answer: answered(d) }));
			const r = await Promise.race([fromCue, fromTerminal]);
			ac.abort();
			if (r.who === "terminal") cue.resolvedElsewhere(`answered “${r.answer}”`);
			else cue.close();
			return result(r.answer, r.who);
		},
	});
}
