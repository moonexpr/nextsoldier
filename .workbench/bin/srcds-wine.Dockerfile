# GMod's win64 dedicated server under Wine, for a live run of gmsv_nextbot2_win64.dll and gmsv_nextsoldier_win64.dll.
# The server itself is mounted at /gmod (fetch_server_dll.sh installs it); this image is
# only Wine. Built and run by run_srcds_smoke.sh.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive WINEDEBUG=-all WINEPREFIX=/wine
RUN apt-get update \
	&& apt-get install -y --no-install-recommends wine64 wine ca-certificates \
	&& rm -rf /var/lib/apt/lists/* \
	&& wineboot --init 2>/dev/null; wineserver -w || true

WORKDIR /gmod
