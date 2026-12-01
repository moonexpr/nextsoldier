#!/usr/bin/env bash
# Fetches GMod's Windows dedicated server (app 4020, about 7 GB) with SteamCMD in Docker, and
# prints the win64 server.dll the crate's binary tests read:
#
#   NEXTSOLDIER_SERVER_DLL="$(.workbench/bin/fetch_server_dll.sh DIR)" cargo test
#
# DIR is where the server is installed (made if missing); run again to update it. Docker must be
# running. Host networking passes an HTTPS proxy in the environment through to SteamCMD.
set -euo pipefail

dir="${1:?usage: fetch_server_dll.sh DIR}"
mkdir -p "$dir"
dir="$(cd "$dir" && pwd)"
chmod 777 "$dir" # the image runs SteamCMD as its own user

proxy=()
for var in HTTPS_PROXY HTTP_PROXY https_proxy http_proxy; do
	if [[ -n "${!var:-}" ]]; then proxy+=(-e "$var=${!var}"); fi
done

docker run --rm --network host "${proxy[@]}" -v "$dir:/gmod" cm2network/steamcmd:latest \
	/home/steam/steamcmd/steamcmd.sh \
	+@sSteamCmdForcePlatformType windows +force_install_dir /gmod \
	+login anonymous +app_update 4020 +quit >&2

dll="$dir/garrysmod/bin/win64/server.dll"
[[ -f "$dll" ]] || { echo "no win64 server.dll under $dir" >&2; exit 1; }
echo "$dll"
