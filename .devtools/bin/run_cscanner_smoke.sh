#!/usr/bin/env bash
# A live smoke run of nextbot_cscanner on GMod's win64 dedicated server under Wine, with no
# Docker: builds gmsv_nextsoldier_win64.dll with cargo-xwin, mounts this repository and
# foundation's (beside it) into the server at SERVER (fetch_server_dll.sh's DIR, or a steamcmd
# +@sSteamCmdForcePlatformType windows +app_update 4020) as addons, installs
# srcds_smoke/cscanner_smoke.lua, runs gm_construct for SECONDS (default 40), and prints the
# "[smoke]" lines it keeps in garrysmod/data/cscanner_smoke.txt. VARIANT, if given, is one of
# cscanner_smoke.lua's (plain, noloco, nophys, noaction, trace).
#
#   .devtools/bin/run_cscanner_smoke.sh SERVER [SECONDS] [VARIANT]
#
# Needs wine64 (Ubuntu's wine, at /usr/lib/wine/wine64 there; WINE64 says where else), cargo-xwin
# with the x86_64-pc-windows-msvc target, and `script`.
set -euo pipefail

server="$(cd "${1:?usage: run_cscanner_smoke.sh SERVER [SECONDS] [VARIANT]}" && pwd)"
seconds="${2:-40}"
variant="${3:-}"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
foundation="$(cd "$root/../foundation" && pwd)"
gmod="$server/garrysmod"

(cd "$root/native" && cargo xwin build --release --target x86_64-pc-windows-msvc >&2)
mkdir -p "$gmod/lua/bin" "$gmod/data" "$gmod/addons/cscanner_smoke/lua/autorun/server"
cp "$root/native/target/x86_64-pc-windows-msvc/release/nextsoldier.dll" "$gmod/lua/bin/gmsv_nextsoldier_win64.dll"
ln -sfn "$root" "$gmod/addons/nextsoldier"
ln -sfn "$foundation" "$gmod/addons/foundation"
cp "$here/srcds_smoke/cscanner_smoke.lua" "$gmod/addons/cscanner_smoke/lua/autorun/server/cscanner_smoke.lua"
printf '%s\n' "$variant" >"$gmod/data/cscanner_smoke_variant.txt"

# Ubuntu's Wine 9 aborts as its server starts ("free(): invalid pointer") where the user's
# runtime directory is missing, as it is in a container
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
export WINEDEBUG=-all WINEPREFIX="${WINEPREFIX:-$HOME/.wine-srcds}"

# a result left by an earlier run must not pass for this one's
rm -f "$gmod/data/cscanner_smoke.txt"
# srcds_console_win64 under a pseudo-terminal: srcds_win64 alone exits under Wine when it finds
# no console to read
(cd "$server" && timeout "$seconds" script -qfc "${WINE64:-/usr/lib/wine/wine64} srcds_console_win64.exe -console -game garrysmod \
	+map gm_construct +maxplayers 4 -nocrashdialog +sv_lan 1 +sv_hibernate_think 1 -condebug" /dev/null \
	>/dev/null 2>&1) || true
cat "$gmod/data/cscanner_smoke.txt" 2>/dev/null || echo "[smoke] no data/cscanner_smoke.txt: the addon never ran"
