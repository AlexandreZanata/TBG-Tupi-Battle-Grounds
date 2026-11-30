#!/bin/sh
# Issue fresh preview credentials for the companion bots (run by systemd as tbg-origins).
set -eu
directory=/var/lib/tbg-origins/bots
count="${TBG_ORIGINS_BOTS:-6}"
case "$count" in [1-8]) ;; *) echo "TBG_ORIGINS_BOTS must be 1 to 8" >&2; exit 2 ;; esac
umask 077
mkdir -p "$directory"
rm -f "$directory"/*.hex
index=1
while [ "$index" -le "$count" ]; do
	/opt/tbg-origins/current/tbg-world-server issue --preview "$directory/$index.hex"
	index=$((index + 1))
done
