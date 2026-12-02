#!/bin/sh
# Install this TBG Origins Linux beta for the current user (no root needed).
# Run from the unpacked folder: ./install.sh
set -eu
source="$(cd "$(dirname "$0")" && pwd)"
(cd "$source" && sha256sum -c --quiet SHA256SUMS)
version="$(sed -n 's/^version //p' "$source/VERSION")"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
home="$data/tbg-origins"
mkdir -p "$home/versions" "$HOME/.local/bin" "$data/applications" "$data/icons/hicolor/256x256/apps"
rm -rf "$home/versions/$version"
cp -r "$source" "$home/versions/$version"
ln -sfn "$home/versions/$version" "$home/current"
cat > "$HOME/.local/bin/tbg-origins" <<LAUNCH
#!/bin/sh
cd "$home/current" || exit 1
if [ "\$#" -eq 0 ] && [ -z "\${TBG_ORIGINS_SERVER:-}" ] && [ -x ./play-world.sh ]; then
    exec ./play-world.sh
fi
exec ./bin/tbg-world-client --launcher "\$@"
LAUNCH
chmod 755 "$HOME/.local/bin/tbg-origins"
install -m 0755 "$source/share/tbg-origins-credential" "$HOME/.local/bin/tbg-origins-credential"
sed "s|^Exec=.*|Exec=$HOME/.local/bin/tbg-origins|" "$source/share/tbg-origins.desktop" > "$data/applications/tbg-origins.desktop"
if [ -x "$source/play-local.sh" ]; then
    sed "s|^Exec=.*|Exec=\"$home/current/play-local.sh\"|" "$source/share/tbg-origins-local.desktop" > "$data/applications/tbg-origins-local.desktop"
elif [ -f "$data/applications/tbg-origins-local.desktop" ]; then
    rm -f "$data/applications/tbg-origins-local.desktop"
fi
if [ -x "$source/play-world.sh" ]; then
    sed "s|^Exec=.*|Exec=\"$home/current/play-world.sh\"|" "$source/share/tbg-origins-world.desktop" > "$data/applications/tbg-origins-world.desktop"
elif [ -f "$data/applications/tbg-origins-world.desktop" ]; then
    rm -f "$data/applications/tbg-origins-world.desktop"
fi
install -m 0644 "$source/share/tbg-origins.png" "$data/icons/hicolor/256x256/apps/tbg-origins.png"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" >/dev/null 2>&1 || true
# Keep the three newest versions.
ls -1t "$home/versions" | tail -n +4 | while read -r old; do rm -rf "$home/versions/$old"; done
echo "TBG Origins $version installed. Start it from the menu or run: tbg-origins"
