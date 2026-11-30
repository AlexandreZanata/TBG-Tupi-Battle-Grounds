#!/bin/sh
# Build the Linux beta folder from a release binary and the published assets.
# Usage: packaging/linux/package.sh <release tbg-world-client> <output directory>
set -eu
binary="$1"
output="$2"
root="$(cd "$(dirname "$0")/../.." && pwd)"
version="$(git -C "$root" rev-parse --short HEAD)"
name="tbg-origins-linux-beta-$version"
target="$output/$name"
rm -rf "$target"
mkdir -p "$target/bin" "$target/share"
install -m 0755 "$binary" "$target/bin/tbg-world-client"
strip "$target/bin/tbg-world-client"
# The registry and every published model; Blender sources stay in the repository.
cp -r "$root/assets" "$target/assets"
install -m 0644 "$root/packaging/linux/tbg-origins.desktop" "$root/packaging/linux/tbg-origins.png" "$target/share/"
install -m 0755 "$root/packaging/linux/install.sh" "$target/install.sh"
# Owner-only helper: renews the preview credential over SSH (ADR-0023).
install -m 0755 "$root/packaging/linux/tbg-origins-credential" "$target/share/tbg-origins-credential"
printf 'version %s\nsource %s\n' "$version" "$(git -C "$root" rev-parse HEAD)" > "$target/VERSION"
(cd "$target" && find . -type f ! -name SHA256SUMS | sort | xargs sha256sum > SHA256SUMS)
tar -C "$output" -czf "$output/$name.tar.gz" "$name"
echo "$target"
