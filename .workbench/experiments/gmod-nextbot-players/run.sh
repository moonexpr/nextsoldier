#!/usr/bin/env bash
# gmod-nextbot-players: runs this folder's players_smoke.lua on the linux64 server at SERVER
# through run_srcds_smoke_linux.sh (which finds smokes in .workbench/bin/srcds_smoke/, so the file
# is linked there for the run under a name no other smoke has, and unlinked after), and keeps what
# the smoke said in results/<time>.txt. CHECKOUT (default this repository) is the checkout whose
# modules are built and whose Lua the server runs: a clean worktree of a commit, while this tree
# is being edited.
#
#   [CHECKOUT=DIR] run.sh SERVER [SECONDS]
set -euo pipefail

server="$(cd "${1:?usage: [CHECKOUT=DIR] run.sh SERVER [SECONDS]}" && pwd)"
seconds="${2:-40}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "${CHECKOUT:-$here/../../..}" && pwd)"
smoke="gmod_nextbot_players_smoke.lua"
link="$root/.workbench/bin/srcds_smoke/$smoke"

mkdir -p "$here/results"
ln -sfn "$here/players_smoke.lua" "$link"
trap 'rm -f "$link"' EXIT
echo "[run] checkout $(git -C "$root" rev-parse --short HEAD)"
"$root/.workbench/bin/run_srcds_smoke_linux.sh" "$server" "$seconds" "$smoke" \
	| tee "$here/results/$(date +%Y%m%d-%H%M%S).txt"
