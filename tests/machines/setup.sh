#!/bin/sh
# Turns a plain Ubuntu container into a machine for Cue's machine tests (scripts/test-machines.sh saves the result as
# the image): sshd, nc (the tests reach sshd through `docker exec … nc`, so no port is opened), and a user, dev,
# whose key the test gives at start (start.sh). ~/bin is on dev's login PATH (Ubuntu's .profile): the tests put
# their stand-in agent there. git: the Desk tests (testing/tests/desk_e2e) work a clone of a test project there.
# Claude Code itself (node, npm): a Desk test starts it for real to see the permission mode it runs in (it says so
# in its first line, before any call to the model, so no account is needed).
set -e
apt-get update -qq
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends openssh-server procps netcat-openbsd git ca-certificates nodejs npm >/dev/null
npm install -g --silent @anthropic-ai/claude-code >/dev/null
rm -rf /var/lib/apt/lists/*
mkdir -p /run/sshd
useradd -m -s /bin/bash dev
mkdir -p /home/dev/.ssh /home/dev/bin
chown -R dev:dev /home/dev
cp /setup/start.sh /start.sh
chmod 755 /start.sh
