#!/bin/sh
# Operator: issue one 24-hour preview credential and print it once.
# Usage on the host: sudo /opt/tbg-origins/current/ops/issue-credential.sh
set -eu
umask 077
file="$(mktemp -u /var/lib/tbg-origins/credential.XXXXXX)"
runuser -u tbg-origins -- env $(grep -v '^#' /etc/tbg-origins/server.env | xargs) \
	/opt/tbg-origins/current/tbg-world-server issue --preview "$file" >/dev/null 2>&1
cat "$file"
rm -f "$file"
