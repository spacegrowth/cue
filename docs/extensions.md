# Extensions

An extension brings a page of its own: as a tab in the open session, beside Chat, or in the Extensions
panel (the button beside the terminal's in the top bar) for what isn't about one chat, or both. (What a session
changed is Cue's own Files tab, not an extension.)

## Install one

1. In Cue, click the **Extensions** button in the top bar (beside the terminal's), and in **Installed**
   click **Open the folder**.
2. Copy the extension's folder in (the folder with `manifest.json` in it; unzip it first if it came as
   a zip). Its folder name is its name: letters, digits, `-` and `_`.
3. Click **Look again**. It's listed, switched off, with what it asks to do.
4. Switch it on.

Nothing in an extension runs until you switch it on. Switching it on approves what its manifest asks
for at that moment; Cue keeps that in its own settings, not in the extension's folder. If an update
asks for more, it's switched off again, with the new asks listed, until you switch it back on.
Settings also lists the last commands each one ran (all of them are in `extensions.log` in Cue's
folder).

To update one you added, copy the new version over the old folder. Cue notices changed files and
reloads its page (when you come back to Cue, open Settings, or click **Look again**).

## Make one

An extension is a folder:

```
my-ext/
  manifest.json
  index.html        and whatever .js, .css and images it loads
```

### Your first extension

A tab that says hello to the open session. Make a folder `hello` with these three files:

`manifest.json`

```json
{
  "title": "Hello",
  "tab": "Hello",
  "version": "0.1.0",
  "capabilities": ["sessions.read"]
}
```

`index.html`

```html
<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <link rel="stylesheet" href="cueext://localhost/_cue/cue.css">
  <script src="cueext://localhost/_cue/cue.js"></script>
  <script src="hello.js" defer></script>
</head>
<body style="padding: 20px">
  <h2 id="name">Open a session</h2>
  <p class="muted" id="folder"></p>
</body>
</html>
```

`hello.js`

```js
// Shows the open session's name and folder, and keeps up as you switch sessions.
function show(s) {
  document.getElementById("name").textContent = s ? `Hello, ${s.name}` : "Open a session";
  document.getElementById("folder").textContent = s ? s.folder : "";
}
cue.on("session", show);
cue.ready.then(async () => show(await cue.session()));
```

Then in Cue: the **Extensions** button in the top bar, **Installed**, **Open the folder**, and put
`hello` in it. Click **Look again**, switch **Hello** on, and open a session: it has a **Hello** tab with
its name. Change `hello.js` and come back to Cue: the page reloads with your change.

### When something goes wrong

A page has no console you can see. An error on it (one thrown, or a promise nobody catches) shows in
red under **Last it did** on its card in **Installed**, and in `extensions.log` in Cue's folder.
`cue.log("…")` writes a line of your own there.

### manifest.json

```json
{
  "title": "My extension",
  "tab": "Mine",
  "version": "0.1.0",
  "entry": "index.html",
  "capabilities": ["sessions.read", "git.read"]
}
```

| Field | |
|---|---|
| `title` | Its name in Settings. |
| `tab` | Its tab's label in a session, beside Chat, for what's about one session (Diff). |
| `panel` | Its label in the Extensions panel (the button beside the terminal's in the top bar), for what isn't about one chat (containers). An extension can have a tab, a panel, or both. |
| `add` | With `panel`: also offered under New session → + Add, opening the panel on it (e.g. "A new container"). |
| `version` | Shown in Settings. |
| `entry` | The page the tab opens. Default `index.html`. |
| `programs` | With `programs.run`: the installed programs it runs, by name, e.g. `["mutagen", "gh"]`. |
| `capabilities` | What it asks to do (below). Leave it out to ask for nothing. |

| Capability | Lets it |
|---|---|
| `sessions.read` | Know the open session: its name, folder, machine, state, and where its turns began. |
| `git.read` | Read git in the open session's folders, on this Mac or its machine, through `cue.git`. Cue runs fixed, read-only commands and checks every argument; the extension can't change anything. |
| `programs.run` | Run its `programs`, as installed on this Mac, without a shell. Switching it on asks you once more, its programs listed. |

`programs.run` is for your own tools: a sync tool, your company's command-line tool.
Cue runs only programs installed on the Mac, by name (never a path, nor a file from an extension's
folder), never a shell or a script interpreter (`sh`, `bash`, `python`, `node`, `osascript`…), never a
program whose arguments alone can start any command (`git`, `find`, `awk`, `make`, `ssh`, `npm`,
`docker`, `tar`, `sudo`, editors and the like: the full list is `RUNS_ANYTHING` in
`src-tauri/src/extensions.rs`), and each run for at most 10 minutes. One it lists anyway is shown apart
on the approval screen, as never run, and a run of it is refused and logged. A program you approve can
still do a lot (a cloud tool can change your accounts): approve only extensions you trust, as you would a
script you install. Use `git.read` for git.

### The page

The tab shows your page in a sandboxed frame. It can load its own scripts, styles and images, but it
can't reach Cue's window or the network (no requests, sockets or WebRTC), or fetch anything (its own files included: put data in a
script); it talks to Cue only through Cue's helper. Load the helper, and Cue's stylesheet if you want its look
(its colors follow Cue's light and dark):

```html
<link rel="stylesheet" href="cueext://localhost/_cue/cue.css">
<script src="cueext://localhost/_cue/cue.js"></script>
<script src="main.js" defer></script>
```

Scripts must be files of your own (no inline `<script>`). Your page loads when Cue starts and stays
loaded while Cue runs, so its tab can show a count before it's opened.

### cue.js

Every call returns a promise, and fails with a message saying why when the manifest didn't ask for it.

| Call | |
|---|---|
| `cue.ready` | Resolves once Cue has answered (with its theme, already applied). |
| `cue.session()` | The open session, or `null` (needs `sessions.read`). |
| `cue.on("session", f)` | `f(session)` whenever the open session changes, or anything about it does (needs `sessions.read`). |
| `cue.on("theme", f)` | `f(theme)` when Cue's look changes. |
| `cue.run(program, args, { cwd })` | Runs one of your `programs` (needs `programs.run`). Resolves to `{ code, stdout, stderr, ms }`. |
| `cue.git(sessionId, op, params)` | Read-only git in the open session's folder (needs `git.read`). `op` is `toplevel`; `diff` with `{ against }` (`"HEAD"` or a commit, e.g. `turn_from.commit`); `untracked`; `new_file` with `{ path }` (relative to the repo); or `edited`: every file the session edited with its edit tools, wherever it is, each with its changes not yet committed (`{ files: [{ path, new, diff }] }`). The others resolve to `{ code, stdout }`. |
| `cue.badge(sessionId, text)` | Short text on your tab for that session, e.g. `"4 +98 −9"`. `""` clears it. |
| `cue.toast(text)` | A short message in Cue. |
| `cue.log(text)` | A line in `extensions.log`. |

A session looks like this:

```json
{
  "id": "…", "name": "api-refactor", "folder": "/Users/me/code/api", "machine": "",
  "state": "waiting", "agent": "claude",
  "turn_from": { "root": "/Users/me/code/api", "commit": "3f9a1c2…", "untracked": ["notes.md", "build/"] },
  "session_from": { "root": "/Users/me/code/api", "commit": "8b04e7d…", "untracked": [] }
}
```

`machine` is empty for a session on this Mac. `turn_from` is where the latest turn began and
`session_from` where its first turn began: a git snapshot of the folder then (diff against `commit`;
`untracked` were the untracked files, a folder untracked as a whole as one entry ending in `/`, as `git status`
shows it), or `null` outside a git repository.

### Trying it out

Put the folder in Cue's extensions folder, click **Look again**, switch it on, and open a session.
After you change its files, come back to Cue (or click **Look again**) and its page reloads.
