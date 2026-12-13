#!/usr/bin/env bash
# linux64-addon-live: builds foundation's and NextSoldier's linux64 binaries, mounts both addons
# and ns_addon.lua on the linux64 server at SERVER, runs gm_construct in sandbox until the addon
# says done, and keeps what it said (results/addon.txt) and the console's errors
# (results/console_errors.txt).
#
#   run.sh SERVER FOUNDATION [SECONDS]
#
# FOUNDATION is a checkout of moonexpr/foundation.
set -euo pipefail

server="$(cd "${1:?usage: run.sh SERVER FOUNDATION [SECONDS]}" && pwd)"
foundation="$(cd "${2:?usage: run.sh SERVER FOUNDATION [SECONDS]}" && pwd)"
seconds="${3:-180}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"

(cd "$root/native" && cargo build --release --workspace >&2)
(cd "$foundation/native" && cargo build --release >&2)
addons="$server/garrysmod/addons"
mkdir -p "$server/garrysmod/lua/bin" "$addons/ns_addon/lua/autorun/server" "$here/results"
cp "$root/native/target/release/libnextbot2.so" "$server/garrysmod/lua/bin/gmsv_nextbot2_linux64.dll"
cp "$root/native/target/release/libnextsoldier.so" "$server/garrysmod/lua/bin/gmsv_nextsoldier_linux64.dll"
cp "$foundation/native/target/release/libfoundation.so" "$server/garrysmod/lua/bin/gmsv_foundation_linux64.dll"
ln -sfn "$root" "$addons/nextsoldier"
ln -sfn "$foundation" "$addons/foundation"
cp "$here/ns_addon.lua" "$addons/ns_addon/lua/autorun/server/ns_addon.lua"
# the other experiments' addons would spawn their own bots into this one
rm -f "$addons/ns_smoke/lua/autorun/server/ns_smoke.lua" "$addons/ns_compute/lua/autorun/server/ns_compute.lua"
rm -f "$server/garrysmod/data/ns_addon.txt"

(cd "$server" && LD_LIBRARY_PATH="$server/bin/linux64:$server/linux64" \
	timeout --signal=KILL "$seconds" ./bin/linux64/srcds -game garrysmod -console -norestart \
	+gamemode sandbox +map gm_construct +maxplayers 4 +sv_lan 1 +sv_hibernate_think 1 -nohltv \
	>"$server/ns_addon_console.log" 2>&1) &
runner=$!
while kill -0 "$runner" 2>/dev/null; do
	if grep -q "\[addon\]	done" "$server/garrysmod/data/ns_addon.txt" 2>/dev/null; then
		pkill -KILL -f "bin/linux64/srcds -game garrysmod" || true
		break
	fi
	sleep 2
done
wait "$runner" 2>/dev/null || true
cp "$server/garrysmod/data/ns_addon.txt" "$here/results/addon.txt" 2>/dev/null \
	|| echo "[addon] no data/ns_addon.txt: the addon never ran" >"$here/results/addon.txt"
grep -n -i -E "lua error|\[ERROR\]|couldn't include|attempt to|stack traceback|segmentation|panicked" \
	"$server/ns_addon_console.log" >"$here/results/console_errors.txt" || true
cat "$here/results/addon.txt"
echo "--- console errors: $(wc -l <"$here/results/console_errors.txt")"
head -40 "$here/results/console_errors.txt"
