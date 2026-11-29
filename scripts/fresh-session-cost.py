#!/usr/bin/env python3
"""What fresh Desk item sessions spend before their first edit, from Claude Code's session records.

  scripts/fresh-session-cost.py [days=7] [--since YYYY-MM-DD]

Reads ~/.claude/projects/<this checkout's folder>/*.jsonl, keeps the sessions whose first message is a
"Desk item #" brief, and prints: tool calls and context tokens before the first Edit/Write, totals, how
many sessions loaded a project skill, and how many spent calls re-learning each topic the skills in
.claude/skills cover (docs/fresh-session-skills.md has the numbers from before the skills).
"""
import glob, json, os, re, statistics as st, sys, time
from datetime import datetime

args = sys.argv[1:]
since = None
if "--since" in args:
    since = datetime.fromisoformat(args[args.index("--since") + 1]).timestamp()
    args = [a for i, a in enumerate(args) if a != "--since" and (i == 0 or args[i - 1] != "--since")]
days = float(args[0]) if args else 7
cut = since or time.time() - days * 86400
top = os.popen("git rev-parse --show-toplevel").read().strip() or os.getcwd()
root = os.path.expanduser("~/.claude/projects/" + re.sub(r"[^A-Za-z0-9]", "-", top))

TOPICS = {
    "how to run the UI specs": r"(playwright\.config|specs/cue\.mjs|(sed -n|grep) .*tests/run\.sh|package\.json|ls .*tests/ui)",
    "where scenarios and fakes are": r"(scenarios/|fakes/)",
    "how to see a screen": r"(zz-|screenshot|shots/|screencapture)",
    "reading the live app": r"(cue\.sock|cue\.db)",
    "finding the earlier item's work": r"git (log .*--grep|show )",
    "making a worktree (refused)": r"git worktree add",
}

def text(i):
    return i.get("command") or i.get("file_path") or i.get("pattern") or json.dumps(i)[:200]

rows = []
for f in glob.glob(root + "/*.jsonl"):
    if os.path.getmtime(f) < cut:
        continue
    first, calls, seen, ctx = None, [], set(), []
    for line in open(f, errors="replace"):
        try:
            d = json.loads(line)
        except ValueError:
            continue
        t = d.get("type")
        if first is None and t in ("queue-operation", "user"):
            c = d.get("content") if t == "queue-operation" else d.get("message", {}).get("content")
            if isinstance(c, list):
                c = " ".join(x.get("text", "") for x in c if isinstance(x, dict))
            if isinstance(c, str) and c.strip():
                first = c
        if t == "assistant" and not d.get("isSidechain"):
            m = d["message"]
            if d.get("requestId") not in seen:
                seen.add(d.get("requestId"))
                u = m.get("usage") or {}
                ctx.append((len(calls), u.get("input_tokens", 0) + u.get("cache_read_input_tokens", 0) + u.get("cache_creation_input_tokens", 0)))
            calls += [(b["name"], b.get("input", {})) for b in m.get("content", []) if b.get("type") == "tool_use"]
    if not (first or "").startswith("Desk item #"):
        continue
    fe = next((i for i, (n, _) in enumerate(calls) if n in ("Edit", "Write", "NotebookEdit")), None)
    pre = calls if fe is None else calls[:fe]
    rows.append(dict(
        edited=fe is not None, pre=len(pre), calls=len(calls),
        pre_tok=sum(t for i, t in ctx if fe is None or i <= fe), tok=sum(t for _, t in ctx),
        skill=any(n == "Skill" and str(i.get("skill", "")).startswith("cue-") or n == "Read" and "/.claude/skills/" in text(i) for n, i in calls),
        topics={k: sum(bool(re.search(p, n + " " + text(i))) for n, i in pre) for k, p in TOPICS.items()},
    ))

ed = [r for r in rows if r["edited"]]
print(f"{len(rows)} Desk item sessions since {datetime.fromtimestamp(cut):%Y-%m-%d}, {len(ed)} of them edited files")
if not ed:
    sys.exit()
med = lambda k, rs=ed: st.median(r[k] for r in rs)
print(f"before the first edit: {med('pre'):.0f} tool calls, {med('pre_tok')/1e6:.1f}M context tokens (medians)")
print(f"whole session: {med('calls'):.0f} tool calls, {med('tok')/1e6:.1f}M context tokens (medians)")
print(f"sessions that used a project skill: {sum(r['skill'] for r in rows)}")
for k in TOPICS:
    print(f"  {k}: {sum(1 for r in ed if r['topics'][k])} sessions, {sum(r['topics'][k] for r in ed)} calls before the first edit")
