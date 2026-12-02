#!/bin/sh
# Install this TBG Origins Linux beta for the current user (no root needed).
# Run from the unpacked folder: ./install.sh
set -eu
source="$(cd "$(dirname "$0")" && pwd)"
(cd "$source" && sha256sum -c --quiet SHA256SUMS)
version="$(sed -n 's/^version //p' "$source/VERSION")"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
install_dir="$data/tbg-origins"
mkdir -p "$install_dir/versions" "$HOME/.local/bin" "$data/applications" "$data/icons/hicolor/256x256/apps"
case "$version" in ''|*[!0-9a-f]*) echo "Invalid Origins version" >&2; exit 1;; esac
exec 9>"$install_dir/install.lock"
flock -x 9
stage=$(mktemp -d "$install_dir/versions/.install.XXXXXX")
trap 'rm -rf -- "$stage"' EXIT
cp -a "$source/." "$stage/"
(cd "$stage" && sha256sum -c --quiet SHA256SUMS)
target="$install_dir/versions/$version"
retire_files() {
    if command -v python3 >/dev/null 2>&1; then
        python3 "$source/share/retire-version.py" "$1" "$2"
    fi
}
if [ -L "$target" ]; then
    echo "Version path is a symbolic link: $target" >&2
    exit 1
elif [ -d "$target" ]; then
    if ! cmp -s "$stage/SHA256SUMS" "$target/SHA256SUMS" || ! (cd "$target" && sha256sum -c --quiet SHA256SUMS); then
        mv "$target" "$stage.previous"
        if ! mv -T "$stage" "$target"; then mv -T "$stage.previous" "$target"; exit 1; fi
        retire_files "$stage.previous" "$version"
        if [ -d "$stage.previous" ]; then
            unique=${stage##*/.install.}
            retained="$install_dir/preserved/$version-$unique"
            mkdir -p "$install_dir/preserved"
            mv -T "$stage.previous" "$retained"
            echo "Preserved previous personal or modified files in $retained"
        fi
    fi
else
    mv -T "$stage" "$target"
fi
ln -sfnT "$target" "$install_dir/current"
source="$target"
# POSIX single-quote the installation path once so the wrapper keeps its original XDG location.
literal=$(printf '%s' "$install_dir/current" | sed "s/'/'\\\\''/g")
{
    printf "#!/bin/sh\ncd '%s' || exit 1\n" "$literal"
    cat <<'LAUNCH'
if [ "$#" -eq 0 ]; then set -- --launcher; fi
exec ./bin/tbg-world-client "$@"
LAUNCH
} > "$HOME/.local/bin/tbg-origins"
chmod 755 "$HOME/.local/bin/tbg-origins"
install -m 0755 "$source/share/tbg-origins-credential" "$HOME/.local/bin/tbg-origins-credential"
write_desktop() {
    # Desktop entries decode string escapes before splitting a quoted Exec argument.
    executable=$(printf '%s' "$2" | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\\\&/g' -e 's/%/%%/g')
    while IFS= read -r line; do
        case "$line" in
            Exec=*) printf 'Exec="%s"\n' "$executable" ;;
            *) printf '%s\n' "$line" ;;
        esac
    done < "$source/share/$1" > "$data/applications/$1"
}
write_desktop tbg-origins.desktop "$HOME/.local/bin/tbg-origins"
if [ -x "$source/play-local.sh" ]; then
    write_desktop tbg-origins-local.desktop "$install_dir/current/play-local.sh"
elif [ -f "$data/applications/tbg-origins-local.desktop" ]; then
    rm -f "$data/applications/tbg-origins-local.desktop"
fi
if [ -x "$source/play-world.sh" ]; then
    write_desktop tbg-origins-world.desktop "$install_dir/current/play-world.sh"
elif [ -f "$data/applications/tbg-origins-world.desktop" ]; then
    rm -f "$data/applications/tbg-origins-world.desktop"
fi
install -m 0644 "$source/share/tbg-origins.png" "$data/icons/hicolor/256x256/apps/tbg-origins.png"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$data/applications" >/dev/null 2>&1 || true
# The signed-in player and private world's data live outside this version directory.
for old in "$install_dir"/versions/*; do
    [ -d "$old" ] && [ ! -L "$old" ] && [ "$old" != "$target" ] || continue
    old_version=${old##*/}
    case "$old_version" in ''|*[!0-9a-f]*) continue;; esac
    [ -x "$old/bin/tbg-world-client" ] && [ -f "$old/VERSION" ] || continue
    retire_files "$old" "$old_version"
done
# The main launcher now connects directly to the same public server.
old_shortcut="$data/applications/tbg-origins-public.desktop"
if [ -f "$old_shortcut" ] && grep -q 'prior-installations/.*tbg-world-client' "$old_shortcut"; then
    rm -f -- "$old_shortcut"
fi
echo "TBG Origins $version installed. Start it from the menu or run: tbg-origins"
