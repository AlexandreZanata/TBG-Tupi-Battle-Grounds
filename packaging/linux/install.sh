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
case "$version" in ''|*[!0-9a-f]*) echo "Invalid Origins version" >&2; exit 1;; esac
exec 9>"$home/install.lock"
flock -x 9
stage=$(mktemp -d "$home/versions/.install.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
cp -a "$source/." "$stage/"
(cd "$stage" && sha256sum -c --quiet SHA256SUMS)
target="$home/versions/$version"
if [ -d "$target" ]; then
    if ! cmp -s "$stage/SHA256SUMS" "$target/SHA256SUMS" || ! (cd "$target" && sha256sum -c --quiet SHA256SUMS); then
        mv "$target" "$stage.previous"
        if ! mv -T "$stage" "$target"; then mv -T "$stage.previous" "$target"; exit 1; fi
        rm -rf -- "$stage.previous"
    fi
else
    mv -T "$stage" "$target"
fi
ln -sfnT "$target" "$home/current"
source="$target"
cat > "$HOME/.local/bin/tbg-origins" <<LAUNCH
#!/bin/sh
cd "$home/current" || exit 1
if [ "\$#" -eq 0 ]; then set -- --launcher; fi
exec ./bin/tbg-world-client "\$@"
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
# The signed-in player and private world's data live outside this version directory.
for old in "$home"/versions/*; do
    [ -d "$old" ] && [ ! -L "$old" ] && [ "$old" != "$target" ] || continue
    old_version=${old##*/}
    case "$old_version" in ''|*[!0-9a-f]*) continue;; esac
    [ -x "$old/bin/tbg-world-client" ] && [ -f "$old/VERSION" ] || continue
    grep -Fxq "version $old_version" "$old/VERSION" && rm -rf -- "$old"
done
# The main launcher now connects directly to the same public server.
old_shortcut="$data/applications/tbg-origins-public.desktop"
if [ -f "$old_shortcut" ] && grep -q 'prior-installations/.*tbg-world-client' "$old_shortcut"; then
    rm -f -- "$old_shortcut"
fi
echo "TBG Origins $version installed. Start it from the menu or run: tbg-origins"
