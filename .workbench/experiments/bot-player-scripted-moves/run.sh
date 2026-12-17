#!/usr/bin/env bash
# bot-player-scripted-moves: runs srcds_smoke/scripted_moves_smoke.lua on the linux64 server at
# SERVER through run_srcds_smoke_linux.sh, NavGen+ (jaycemod's addons/navgenplus, beside this
# repository) linked into the server's addons for the sprint jumps and unlinked after, and keeps
# what the smoke said in results/<time>.txt.
#
#   run.sh SERVER [SECONDS]
set -euo pipefail

server="$(cd "${1:?usage: run.sh SERVER [SECONDS]}" && pwd)"
seconds="${2:-200}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
navgenplus="$(cd "$root/../jaycemod/addons/navgenplus" && pwd)"
link="$server/garrysmod/addons/navgenplus"

mkdir -p "$here/results"
ln -sfn "$navgenplus" "$link"
trap 'rm -f "$link"' EXIT
"$root/.workbench/bin/run_srcds_smoke_linux.sh" "$server" "$seconds" scripted_moves_smoke.lua \
	| tee "$here/results/$(date +%Y%m%d-%H%M%S).txt"
