#!/usr/bin/env bash
# A live smoke run of gmsv_nextbot2_linux64.dll and gmsv_nextsoldier_linux64.dll on GMod's own
# linux64 dedicated server (the x86-64 branch of app 4020), with no container: builds both
# modules (the engine with the `probe` feature), installs them and a smoke file (SMOKE, a file in
# srcds_smoke/, default ns_smoke.lua) into the server at SERVER, runs gm_construct for SECONDS
# (default 60), and prints the "[smoke]" lines the smoke file keeps in garrysmod/data/ns_smoke.txt.
# The server's own output is left in SERVER/ns_smoke_console.log. A smoke other than ns_smoke.lua
# reads the addon's Lua: this repository and foundation's (beside it) are linked into the server's
# addons for the run, and unlinked after.
#
#   .workbench/bin/run_srcds_smoke_linux.sh SERVER [SECONDS] [SMOKE]
set -euo pipefail

server="$(cd "${1:?usage: run_srcds_smoke_linux.sh SERVER [SECONDS] [SMOKE]}" && pwd)"
seconds="${2:-60}"
smoke="${3:-ns_smoke.lua}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
addons="$server/garrysmod/addons"

[[ -f "$here/srcds_smoke/$smoke" ]] || { echo "no smoke file srcds_smoke/$smoke" >&2; exit 2; }
(cd "$root/native" && cargo build --release --workspace --features nextbot2/probe >&2)
mkdir -p "$server/garrysmod/lua/bin" "$addons/ns_smoke/lua/autorun/server"
for binary in nextbot2 nextsoldier; do
	cp "$root/native/target/release/lib$binary.so" \
		"$server/garrysmod/lua/bin/gmsv_${binary}_linux64.dll"
done
rm -f "$addons/ns_smoke/lua/autorun/server/"*.lua
cp "$here/srcds_smoke/$smoke" "$addons/ns_smoke/lua/autorun/server/$smoke"
if [[ "$smoke" != ns_smoke.lua ]]; then
	ln -sfn "$root" "$addons/nextsoldier"
	ln -sfn "$(cd "$root/../foundation" && pwd)" "$addons/foundation"
	trap 'rm -f "$addons/nextsoldier" "$addons/foundation"' EXIT
fi

# a result left by an earlier run must not pass for this one's
rm -f "$server/garrysmod/data/ns_smoke.txt"
(cd "$server" && LD_LIBRARY_PATH="$server/bin/linux64:$server/linux64" \
	timeout --signal=KILL "$seconds" ./bin/linux64/srcds -game garrysmod -console -norestart \
	+gamemode sandbox +map gm_construct +maxplayers 4 +sv_lan 1 +sv_hibernate_think 1 -nohltv \
	>"$server/ns_smoke_console.log" 2>&1) || true
cat "$server/garrysmod/data/ns_smoke.txt" 2>/dev/null || echo "[smoke] no data/ns_smoke.txt: the addon never ran"
