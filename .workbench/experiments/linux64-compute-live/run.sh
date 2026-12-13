#!/usr/bin/env bash
# linux64-compute-live: builds both modules, installs them and ns_compute.lua into the linux64
# server at SERVER, runs gm_construct through one level change, and keeps what the addon said
# (results/compute.txt) beside whose code GMod's path cost slot pointed at over the run
# (results/slot.txt).
#
#   run.sh SERVER [SECONDS]
set -euo pipefail

server="$(cd "${1:?usage: run.sh SERVER [SECONDS]}" && pwd)"
seconds="${2:-150}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
slot=0x19e1910

(cd "$root/native" && cargo build --release --workspace --features nextbot2/probe >&2)
addon="$server/garrysmod/addons/ns_compute/lua/autorun/server"
mkdir -p "$server/garrysmod/lua/bin" "$addon" "$here/results"
for binary in nextbot2 nextsoldier; do
	cp "$root/native/target/release/lib$binary.so" \
		"$server/garrysmod/lua/bin/gmsv_${binary}_linux64.dll"
done
cp "$here/ns_compute.lua" "$addon/ns_compute.lua"
# the smoke run's addon would spawn its own bots into this one
rm -f "$server/garrysmod/addons/ns_smoke/lua/autorun/server/ns_smoke.lua"
rm -f "$server/garrysmod/data/ns_compute.txt" "$server/garrysmod/data/ns_compute_stage.txt"

(cd "$server" && LD_LIBRARY_PATH="$server/bin/linux64:$server/linux64" \
	timeout --signal=KILL "$seconds" ./bin/linux64/srcds -game garrysmod -console -norestart \
	+gamemode sandbox +map gm_construct +maxplayers 4 +sv_lan 1 +sv_hibernate_think 1 -nohltv \
	>"$server/ns_compute_console.log" 2>&1) &
pid=""
for _ in $(seq 100); do
	for candidate in $(pgrep -f "bin/linux64/srcds" || true); do
		if grep -q "/server.so" "/proc/$candidate/maps" 2>/dev/null; then pid="$candidate"; fi
	done
	[ -n "$pid" ] && break
	sleep 0.1
done
if [ -n "$pid" ]; then
	python3 "$here/slot.py" "$pid" "$slot" "$seconds" >"$here/results/slot.txt" &
	watcher=$!
	# done once the second load has spoken, or the server is gone
	while kill -0 "$pid" 2>/dev/null; do
		grep -q -E "\[compute\]	(done|FAIL	no engine)" "$server/garrysmod/data/ns_compute.txt" 2>/dev/null && break
		sleep 1
	done
	sleep 2
	kill -KILL "$pid" 2>/dev/null || true
	wait "$watcher" 2>/dev/null || true
fi
wait 2>/dev/null || true
cp "$server/garrysmod/data/ns_compute.txt" "$here/results/compute.txt" 2>/dev/null \
	|| echo "[compute] no data/ns_compute.txt: the addon never ran" >"$here/results/compute.txt"
cat "$here/results/compute.txt"
echo "--- slot $slot of server.so"
cat "$here/results/slot.txt" 2>/dev/null || echo "not watched: the server never mapped server.so"
