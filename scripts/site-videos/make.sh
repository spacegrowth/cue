#!/bin/sh
# The website's two videos and its screenshots, made again from Cue's own window on made-up projects
# (docs/reviews/site-videos.md): site/media/desk.mp4 and loop.mp4 (H.264), a still of each (desk-poster.jpg, loop-poster.jpg), and
# site/shots/*.png (all but the voice island and captions, which the Mac draws). Needs the UI tests' browser
# (npm ci) and Swift (Xcode's command line tools). Frames are kept in $TMPDIR/cue-site-videos.
set -e
cd "$(dirname "$0")/../.."
frames="${TMPDIR:-/tmp}/cue-site-videos"
mkdir -p site/media
FRAMES="$frames" POSTERS=site/media SHOTS_OUT=site/shots npx playwright test -c scripts/site-videos/playwright.config.mjs
# Written beside the frames, then copied: the writer can leave a temporary file next to what it writes.
for v in desk loop; do
  swift scripts/site-videos/encode.swift "$frames/$v" "$frames/$v.mp4" 30 900000
  cp "$frames/$v.mp4" "site/media/$v.mp4"
done
ls -l site/media
