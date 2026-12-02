#!/usr/bin/env bash
# Deploy static TBG Origins Dino Storm landing page and release metadata atomically to tupibg-vps.
set -eu

HOST="${1:-tupibg-vps}"
RELEASE_ID="${2:-origins-v0.2.1-$(git rev-parse --short HEAD)}"
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
LANDING_SRC="$ROOT/web/landing"
REMOTE_DIR="/srv/tbg/landing/releases/$RELEASE_ID"

test -f "$LANDING_SRC/index.html"
test -f "$LANDING_SRC/downloads.json"

tar -C "$LANDING_SRC" -czf - . | ssh -o BatchMode=yes "$HOST" "
set -eu
mkdir -p '$REMOTE_DIR' /srv/tbg/downloads /srv/tbg/landing-runtime
tar -C '$REMOTE_DIR' -xzf -
chmod -R a+rX '$REMOTE_DIR'
ln -sfn 'releases/$RELEASE_ID' /srv/tbg/landing/current
cp '$REMOTE_DIR/downloads.json' /srv/tbg/downloads/current.json
chmod 0644 /srv/tbg/downloads/current.json

# Ensure CSP permits local self-hosted MP4 gameplay reels.
if ! grep -q \"media-src 'self'\" /etc/caddy/tbg-web/sites.caddy; then
  cp /etc/caddy/tbg-web/sites.caddy \"/etc/caddy/tbg-web/sites.caddy.bak-\$(date +%Y%m%d%H%M%S)\"
  sed -i \"s|img-src 'self';|img-src 'self'; media-src 'self';|\" /etc/caddy/tbg-web/sites.caddy
  caddy validate --config /etc/caddy/Caddyfile
  systemctl reload caddy
fi

ls -ld /srv/tbg/landing/current
systemctl is-active tbg-origins.service tbg-origins-bots.service
"
echo "Deployed $RELEASE_ID cleanly to $HOST"
