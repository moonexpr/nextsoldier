#!/usr/bin/env bash
# A live smoke run of gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll on GMod's win64
# dedicated server, under Wine in Docker: builds both DLLs (the engine with the `probe` feature,
# so EventProbe is in it) with cargo-xwin,
# installs it and srcds_smoke/ns_smoke.lua into the server at SERVER (fetch_server_dll.sh's
# DIR), runs gm_construct for SECONDS (default 60), and prints the "[smoke]" lines the smoke file
# keeps in garrysmod/data/ns_smoke.txt.
#
#   .workbench/bin/run_srcds_smoke.sh SERVER [SECONDS]
#
# Needs Docker running, cargo-xwin, and foundation's crate checked out beside the repository.
set -euo pipefail

server="$(cd "${1:?usage: run_srcds_smoke.sh SERVER [SECONDS]}" && pwd)"
seconds="${2:-60}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"

(cd "$root/native" && cargo xwin build --release --target x86_64-pc-windows-msvc --workspace \
	--features nextbot2/probe >&2)
mkdir -p "$server/garrysmod/lua/bin" "$server/garrysmod/addons/ns_smoke/lua/autorun/server"
for binary in nextbot2 nextsoldier; do
	cp "$root/native/target/x86_64-pc-windows-msvc/release/$binary.dll" \
		"$server/garrysmod/lua/bin/gmsv_${binary}_win64.dll"
done
cp "$here/srcds_smoke/ns_smoke.lua" "$server/garrysmod/addons/ns_smoke/lua/autorun/server/ns_smoke.lua"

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
rm -f "$server/garrysmod/data/ns_smoke.txt"
out="$(mktemp)"
# srcds_console_win64 under a pseudo-terminal: srcds_win64 alone exits under Wine when it finds
# no console to read
docker run --rm --network host -v "$server:/gmod" nextsoldier-srcds-wine bash -c \
	"timeout $seconds script -qfc 'wine srcds_console_win64.exe -console -game garrysmod +map gm_construct +maxplayers 4 -nocrashdialog +sv_lan 1 +sv_hibernate_think 1' /dev/null" \
	>"$out" 2>&1 || true
rm -f "$out"
cat "$server/garrysmod/data/ns_smoke.txt" 2>/dev/null || echo "[smoke] no data/ns_smoke.txt: the addon never ran"
