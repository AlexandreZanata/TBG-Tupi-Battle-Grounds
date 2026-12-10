#!/bin/sh
# Build the Linux beta folder from a release binary and the published assets.
# Usage: packaging/linux/package.sh <release tbg-world-client> <output directory> [matching release server for local sessions]
set -eu
binary="$1"
output="$2"
root="$(cd "$(dirname "$0")/../.." && pwd)"
python3 "$root/tools/audio/dialogue/publish.py" check-release
version="$(git -C "$root" rev-parse --short HEAD)"
name="tbg-origins-linux-beta-$version"
target="$output/$name"
rm -rf "$target"
mkdir -p "$target/bin" "$target/share"
install -m 0755 "$binary" "$target/bin/tbg-world-client"
strip "$target/bin/tbg-world-client"
# The registry and every published model; Blender sources stay in the repository.
cp -r "$root/assets" "$target/assets"
if [ -n "${3:-}" ]; then
    install -m 0755 "$3" "$target/bin/tbg-world-server"
    strip "$target/bin/tbg-world-server"
    install -m 0755 "$root/packaging/linux/play-local.sh" "$root/packaging/linux/play-world.sh" "$target/"
    install -m 0644 "$root/packaging/linux/tbg-origins-local.desktop" "$root/packaging/linux/tbg-origins-world.desktop" "$target/share/"
    install -m 0644 "$root/compose.origins.yaml" "$target/"
    install -m 0644 "$root/packaging/linux/LOCAL-WORLD.md" "$target/share/"
    mkdir -p "$target/scripts"
    install -m 0755 "$root/scripts/origins-db-fixture.sh" "$root/scripts/origins-postgres-init.sh" "$target/scripts/"
    cp -r "$root/content" "$target/content"
fi
install -m 0644 "$root/packaging/linux/tbg-origins.desktop" "$root/packaging/linux/tbg-origins.png" "$target/share/"
install -m 0755 "$root/packaging/linux/install.sh" "$target/install.sh"
install -m 0644 "$root/packaging/linux/retire-version.py" "$target/share/"
# Owner-only helper: renews the preview credential over SSH (ADR-0023).
install -m 0755 "$root/packaging/linux/tbg-origins-credential" "$target/share/tbg-origins-credential"
printf 'version %s\nsource %s\n' "$version" "$(git -C "$root" rev-parse HEAD)" > "$target/VERSION"
release_tag=${RELEASE_TAG:-$(git -C "$root" tag --points-at HEAD --list 'origins-v*' | sort -V | tail -n 1)}
if [ -n "$release_tag" ]; then
    printf '%s\n' "$release_tag" | grep -Eq '^origins-v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(\.[0-9]+){0,2}$' || { echo "Invalid Origins release tag" >&2; exit 1; }
    printf '%s\n' "${release_tag#origins-v}" > "$target/RELEASE"
    if [ "${ORIGINS_CANDIDATE_INSTALL:-0}" = 1 ]; then
        printf 'channel candidate\n' >> "$target/VERSION"
    fi
fi
(cd "$target" && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS)
tar -C "$output" -czf "$output/$name.tar.gz" "$name"
echo "$target"
