#!/bin/sh
# Exercise upgrade, same-version repair and manual local sessions under a disposable XDG home.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/test home"
export XDG_DATA_HOME="$HOME/data" XDG_CONFIG_HOME="$HOME/config"
package="$tmp/full package"
base="$XDG_DATA_HOME/tbg-origins"
menus="$XDG_DATA_HOME/applications"
mkdir -p "$package/bin" "$package/assets" "$package/share" "$menus" "$XDG_CONFIG_HOME/tbg-origins" "$XDG_DATA_HOME/tbg-origins-local-world"
cp "$root/install.sh" "$package/"
cp "$root/retire-version.py" "$root/tbg-origins-credential" "$root/tbg-origins.png" "$root"/tbg-origins*.desktop "$package/share/"
printf '#!/bin/sh\nprintf "%%s\\n" "$@"\n' > "$package/bin/tbg-world-client"
cp "$package/bin/tbg-world-client" "$package/bin/tbg-world-server"
cp "$root/play-world.sh" "$root/play-local.sh" "$package/"
chmod +x "$package/bin/"*
printf 'asset\n' > "$package/assets/test"
printf 'version deadbeef\nsource deadbeef00000000000000000000000000000000\n' > "$package/VERSION"
(cd "$package" && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS)
mkdir -p "$base/versions/deadbeef"
cp -a "$package/." "$base/versions/deadbeef/"
ln -s "$base/versions/deadbeef" "$base/current"
cp "$package/share/"*.desktop "$menus/"
printf 'unrelated\n' > "$menus/other.desktop"
printf 'public settings\n' > "$XDG_CONFIG_HOME/tbg-origins/settings"
printf 'private save\n' > "$XDG_DATA_HOME/tbg-origins-local-world/save"
chmod 600 "$XDG_CONFIG_HOME/tbg-origins/settings" "$XDG_DATA_HOME/tbg-origins-local-world/save"
printf '0.5.0\n' > "$package/RELEASE"
printf 'version feedface\nsource feedface00000000000000000000000000000000\n' > "$package/VERSION"
(cd "$package" && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS)
"$package/install.sh"
"$base/current/install.sh"
[ -f "$menus/tbg-origins.desktop" ] && [ -f "$menus/other.desktop" ]
[ ! -e "$menus/tbg-origins-world.desktop" ] && [ ! -e "$menus/tbg-origins-local.desktop" ]
[ ! -e "$base/versions/deadbeef" ]
[ "$(cat "$base/current/RELEASE")" = 0.5.0 ]
for file in bin/tbg-world-server play-world.sh play-local.sh share/tbg-origins-local.desktop share/tbg-origins-world.desktop; do
    [ ! -e "$base/current/$file" ]
    [ -f "$package/$file" ]
done
(cd "$base/current" && sha256sum -c --quiet SHA256SUMS)
[ "$("$HOME/.local/bin/tbg-origins")" = "--launcher" ]
[ "$(cat "$XDG_CONFIG_HOME/tbg-origins/settings")" = "public settings" ]
[ "$(cat "$XDG_DATA_HOME/tbg-origins-local-world/save")" = "private save" ]
[ "$(stat -c %a "$XDG_DATA_HOME/tbg-origins-local-world/save")" = 600 ]
echo 'PASS: single online application, previous version retired, manual package and player files preserved'
