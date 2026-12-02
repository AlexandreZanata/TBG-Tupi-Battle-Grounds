#!/usr/bin/env bash
# Publish a complete website and its release download manifest while the game stays connected.
set -euo pipefail

host=${1:-tupibg-vps}
release_id=${2:-origins-site-$(git rev-parse --short HEAD)}
[[ $release_id =~ ^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$ ]]
root=$(cd "$(dirname "$0")/../.." && pwd)
test -s "$root/web/landing/index.html"
test -s "$root/web/landing/downloads.json"
archive=$(mktemp)
trap 'rm -f -- "$archive"' EXIT
tar -C "$root/web/landing" -czf "$archive" .
# Keep standard input available for the remote script over the same SSH connection.
scratch=$(ssh -o BatchMode=yes "$host" 'umask 077; mktemp /var/tmp/tbg-site.XXXXXXXX')
[[ $scratch =~ ^/var/tmp/tbg-site\.[a-zA-Z0-9]{8}$ ]]
ssh -o BatchMode=yes "$host" "cat > '$scratch'" < "$archive"
ssh -o BatchMode=yes "$host" bash -s -- "$release_id" "$scratch" <<'REMOTE'
set -euo pipefail
id=$1 file=$2
site=/srv/tbg/landing
downloads=/srv/tbg/downloads
install -d "$site/releases" "$downloads" /srv/tbg/landing-runtime
exec 9>"$site/.publish.lock"
flock 9
stage=$(mktemp -d "$site/releases/.site.XXXXXXXX")
manifest=$(mktemp "$downloads/.manifest.XXXXXXXX")
cleanup() { rm -rf -- "$stage"; rm -f -- "$manifest" "$file"; }
trap cleanup EXIT
grep -Fq "media-src 'self'" /etc/caddy/tbg-web/sites.caddy
tar -C "$stage" -xzf "$file"
test -s "$stage/index.html"
python3 -m json.tool "$stage/downloads.json" >/dev/null
install -m0644 "$stage/downloads.json" "$manifest"
chmod -R a+rX "$stage"
if [[ -d $site/releases/$id ]]; then
    diff -qr "$stage" "$site/releases/$id" >/dev/null
else
    mv -T "$stage" "$site/releases/$id"
fi
ln -s "releases/$id" "$site/.current.$$"
mv -Tf "$site/.current.$$" "$site/current"
mv -Tf "$manifest" "$downloads/current.json"
systemctl is-active --quiet caddy.service
readlink -e "$site/current"
REMOTE
