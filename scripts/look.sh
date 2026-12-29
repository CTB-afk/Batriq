#!/usr/bin/env bash
# Opens the app without a screen, on made-up data and with made-up members, so that it can be looked at and pressed from outside.
# Nothing of the owner is touched, and nobody is asked. Usage: scripts/look.sh <folder under .test-data> [port]
set -e
cd "$(dirname "$0")/.."
root=$(pwd -W 2>/dev/null || pwd)
export BATRIQ_DATA="$root/.test-data/$1" BATRIQ_PIPE="\\\\.\\pipe\\BatriqLook-$1"
# the copy in this folder finishes whole projects, as the made-up members in scripts/pretend do
# each window has its own members: a state.json beside them says who is out of usage or not signed in
members=".test-data/look-members-$1"
mkdir -p "$members"
cp -u target/look/debug/examples/fake_member.exe "$members/"
export BATRIQ_FAKE="$root/$members/fake_member.exe" BATRIQ_DOWNLOADS="$root/.test-data/$1-downloads" BATRIQ_FAKE_BRAIN="$root/.test-data/$1-brain"
mkdir -p "$BATRIQ_DATA" "$BATRIQ_DOWNLOADS" "$BATRIQ_FAKE_BRAIN"
export SLINT_EMIT_DEBUG_INFO=1 SLINT_MCP_PORT="${2:-9315}" SLINT_BACKEND="${LOOK_BACKEND:-headless}"
# LOOK_EXE opens a window that was built before, to compare the two
if [ -n "$LOOK_EXE" ]; then exec "$LOOK_EXE"; fi
exec cargo run -q -p batriq-desktop --features slint/mcp --target-dir target/look
