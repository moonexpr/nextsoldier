#!/usr/bin/env bash
# A live smoke run of nextbot_cscanner on GMod's win64 dedicated server, under Wine in Docker:
# builds gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll with cargo-xwin, installs them and
# srcds_smoke/cscanner_smoke.lua into the server at SERVER (fetch_server_dll.sh's DIR), mounts this
# repository and foundation's (beside it) into it as addons, runs gm_construct for SECONDS
# (default 40), and prints the "[smoke]" lines the smoke file keeps in
# garrysmod/data/cscanner_smoke.txt. VARIANT, if given, is one of cscanner_smoke.lua's (plain,
# noloco, nophys, noaction, trace).
#
#   .workbench/bin/run_cscanner_smoke.sh SERVER [SECONDS] [VARIANT]
#
# Needs Docker running, cargo-xwin, and foundation's repository checked out beside this one.
set -euo pipefail

server="$(cd "${1:?usage: run_cscanner_smoke.sh SERVER [SECONDS] [VARIANT]}" && pwd)"
seconds="${2:-40}"
variant="${3:-}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
foundation="$(cd "$root/../foundation" && pwd)"
gmod="$server/garrysmod"

(cd "$root/native" && cargo xwin build --release --target x86_64-pc-windows-msvc --workspace >&2)
mkdir -p "$gmod/lua/bin" "$gmod/data" "$gmod/addons/cscanner_smoke/lua/autorun/server"
for binary in nextbot2 nextsoldier; do
	cp "$root/native/target/x86_64-pc-windows-msvc/release/$binary.dll" "$gmod/lua/bin/gmsv_${binary}_win64.dll"
done
cp "$here/srcds_smoke/cscanner_smoke.lua" "$gmod/addons/cscanner_smoke/lua/autorun/server/cscanner_smoke.lua"
printf '%s\n' "$variant" >"$gmod/data/cscanner_smoke_variant.txt"

# behind a proxy, the image's apt-get reaches the archive only through it
proxy=()
for var in HTTPS_PROXY HTTP_PROXY https_proxy http_proxy NO_PROXY no_proxy; do
	if [[ -n "${!var:-}" ]]; then proxy+=(--build-arg "$var=${!var}"); fi
done
# built again only when missing or older than its Dockerfile: a run need not reach Docker Hub,
# which refuses anonymous pulls past its rate limit
built=$(docker image inspect -f '{{.Created}}' nextsoldier-srcds-wine 2>/dev/null || true)
if [[ -z "$built" || $(date -d "$built" +%s) -lt $(stat -c %Y "$here/srcds-wine.Dockerfile") ]]; then
	docker build -q --network host "${proxy[@]}" -t nextsoldier-srcds-wine -f "$here/srcds-wine.Dockerfile" "$here" >&2
fi

# a result left by an earlier run must not pass for this one's
rm -f "$gmod/data/cscanner_smoke.txt"
# srcds_console_win64 under a pseudo-terminal: srcds_win64 alone exits under Wine when it finds
# no console to read
docker run --rm --network host -v "$server:/gmod" -v "$root:/gmod/garrysmod/addons/nextsoldier:ro" \
	-v "$foundation:/gmod/garrysmod/addons/foundation:ro" nextsoldier-srcds-wine bash -c \
	"timeout $seconds script -qfc 'wine srcds_console_win64.exe -console -game garrysmod +map gm_construct +maxplayers 4 -nocrashdialog +sv_lan 1 +sv_hibernate_think 1' /dev/null" \
	>/dev/null 2>&1 || true
cat "$gmod/data/cscanner_smoke.txt" 2>/dev/null || echo "[smoke] no data/cscanner_smoke.txt: the addon never ran"
