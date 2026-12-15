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

function needsGate(toolName: string, input: any, mode: Gate): boolean {
	if (mode === "off") return false;
	if (mode === "all") return ["bash", "write", "edit"].includes(toolName);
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

/**
 * Ask me before (Cue's hub/guard.rs): a command that may be one of the steps its project's Desk asks first about (a
 * push, a release, deleting files) goes to Cue before it runs, with the branch checked out here. Cue answers
 * "pass" at once when it isn't asked about; else its card waits for your click. A yes skips the usual gate (you
 * already said yes); a no blocks. Its card closed without a click, or Cue gone once reached, blocks too; only a Cue
 * never reached leaves it to the usual gate.
 */
const MAYBE_GUARDED = /\b(git|rm|rmdir|unlink|shred|trash|srm|find|gh|npm|pnpm|yarn|cargo|twine|gem|poetry|flit|release\.sh|drop|truncate|delete)\b/i;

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
	if (event.toolName !== "bash" || !(MAYBE_GUARDED.test(command) || MAYBE_TESTS.test(command))) return undefined;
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
	pi.on("before_agent_start", async (e, ctx) => {
		sendEvent(ctx, "active", e.prompt ?? "");
		return undefined;
	});
	pi.on("agent_start", async (_e, ctx) => sendEvent(ctx, "active"));
	pi.on("agent_end", async (_e, ctx) => {
		sendEvent(ctx, "stopped", lastAssistant, turn);
		turn = [];
		hooked = false;
	});
	pi.on("session_shutdown", async (_e, ctx) => {
		shuttingDown = true;
		replySock?.destroy();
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
					return ctx.getCommands().map((c) => ({ name: c.name, description: c.description ?? "", source: c.source }));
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
