#!/usr/bin/env bash
# The program's file all alone in an empty folder, on new data: what came with the app has to be inside it. Usage: alone.sh, then LOOK_PORT=9317 press.py
set -e
cd "$(dirname "$0")/.."
root=$(pwd -W 2>/dev/null || pwd)
SLINT_EMIT_DEBUG_INFO=1 cargo build -q -p batriq-desktop --features slint/mcp --target-dir target/look
rm -rf .test-data/alone .test-data/alone-data; mkdir -p .test-data/alone .test-data/alone-data
cp target/look/debug/Batriq.exe .test-data/alone/
export BATRIQ_DATA="$root/.test-data/alone-data" BATRIQ_PIPE='\\.\pipe\BatriqAlone' BATRIQ_OLD="$root/.test-data/real" BATRIQ_FAKE="$root/.test-data/look-members/fake_member.exe" BATRIQ_FAKE_BRAIN="$root/.test-data/alone-data"
export SLINT_MCP_PORT=9317 SLINT_BACKEND=headless
cd .test-data/alone && exec ./Batriq.exe
