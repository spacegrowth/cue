#!/bin/bash
# Refuse to publish words that must never be in this public repo: names, hosts, private projects.
# Checks the code at HEAD (vendored libraries and lock files' checksums aside), its file names, and every commit not
# yet on the remote: the lines each one adds, its files' names and its message, since a word removed later is still in
# the pushed history. Nothing goes out unchecked: no list, an empty one, or a git that can't be read fails it.
#
# The words live outside the repo, one per line (# starts a comment), in ~/.cue/private-words/<owner>/<name>.txt for
# the GitHub repo origin is, so every clone and worktree on this Mac uses the same ones. Cue's landing check reads the
# same file (src-tauri/src/desk/word_list.rs). PRIVATE_WORDS names another file.
#
#   scripts/check-private-words.sh                   HEAD's code + the commits since origin/main
#   scripts/check-private-words.sh <base>            the commits since <base> instead
#   scripts/check-private-words.sh --text "<text>"   this text too (a release's notes, not in a commit yet)
#
# Use it as a pre-push hook too: ln -s ../../scripts/check-private-words.sh .git/hooks/pre-push
set -uo pipefail
stop() { echo "private words not checked: $*"; exit 1; }
cd "$(git rev-parse --show-toplevel)" || exit 1

text=""
if [ "${1:-}" = "--text" ]; then text="${2:-}"; set --; fi

words="${PRIVATE_WORDS:-}"
if [ -z "$words" ]; then
  repo="$(git config --get remote.origin.url | sed -nE 's#^(https?://github\.com/|(ssh://)?git@github\.com[:/]|git://github\.com/)([^/]+/[^/]+)$#\3#p' | sed 's/\.git$//')"
  [ -n "$repo" ] || stop "origin isn't a GitHub repo, so there's no knowing which list is its own. Name one with PRIVATE_WORDS=<file>"
  words="$HOME/.cue/private-words/$repo.txt"
fi
[ -e "$words" ] || stop "there is no list of private words at $words. Make it, one word a line, and run again"
[ -r "$words" ] || stop "the list of private words at $words can't be read"
pattern="$(sed -E 's/^[[:space:]]+//; s/[[:space:]]+$//' "$words" | grep -v '^\(#\|$\)')"
[ -n "$pattern" ] || stop "the list of private words at $words is empty. Put them in it, one a line, and run again"

base="${1:-origin/main}"
case "$base" in -*|origin) base=origin/main ;; esac   # run as a pre-push hook, $1 is the remote's name
# No such base (a clone with no remote yet): every commit is still to be published.
if git rev-parse -q --verify "$base^{commit}" >/dev/null; then range="$base..HEAD"; else range=HEAD; base="the start"; fi
theirs=(':(exclude)ui/vendor/*' ':(exclude)*Cargo.lock' ':(exclude)*package-lock.json')
found=0

# The lines of $1 with a private word.
hits() { printf '%s\n' "$1" | grep -i -F -f <(printf '%s\n' "$pattern") | cut -c1-200; }
# What $2 (its lines with a private word) is in: $1.
report() { [ -z "$2" ] || { echo "$1:"; printf '%s\n' "$2" | sed 's/^/  /'; found=1; }; }

# The code as it is now, and its files' names.
code="$(git grep -n -i -I -F -f <(printf '%s\n' "$pattern") HEAD -- . "${theirs[@]}")"
[ $? -le 1 ] || stop "git couldn't search the code at HEAD"
report "in the code at HEAD" "$(printf '%s' "$code" | cut -c1-200)"
names="$(git ls-tree -r --name-only HEAD)" || stop "git couldn't list the files at HEAD"
report "in a file's name at HEAD" "$(hits "$names")"
report "in the text given" "$(hits "$text")"

# Each commit not yet pushed: its message, and the lines and files' names it adds.
commits="$(git rev-list "$range")" || stop "git couldn't list the commits since $base"
for c in $commits; do
  message="$(git log -1 --format=%B "$c")" || stop "git couldn't read commit $c"
  diff="$(git show --format= --no-color --no-ext-diff "$c" -- . "${theirs[@]}")" || stop "git couldn't read commit $c"
  report "in commit $(git log -1 --format=%h "$c")'s message" "$(hits "$message")"
  report "in commit $(git log -1 --format=%h "$c")" "$(hits "$(printf '%s\n' "$diff" | grep '^+')")"
done
if [ "$found" = 1 ]; then
  echo "private words found: take them out (rewrite the unpushed commits) before publishing"
  exit 1
fi
echo "no private words in HEAD or the $(git rev-list --count "$range") commits since $base"
