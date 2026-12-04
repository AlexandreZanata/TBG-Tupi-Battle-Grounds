#!/usr/bin/env bash
# Build the deployable package and expose verified downloads as a prerelease.
set -euo pipefail
assets=$(realpath "$1")
bins=$(realpath "$2")
version=${RELEASE_TAG#origins-v}
[[ $RELEASE_COMMIT =~ ^[0-9a-f]{40}$ && $(git rev-parse HEAD) == "$RELEASE_COMMIT" ]]
[[ $version == "$(cat packaging/release-version)" ]]
linux="tbg-origins-$version-linux-x86_64.tar.gz"
windows="tbg-origins-$version-windows-x86_64.zip"
dedicated="tbg-origins-$version-dedicated-linux.tar.gz"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
install -m755 "$bins/tbg-world-server" "$bins/tbg-world-edge" "$work/"
install -m644 "$bins/release-contract.json" "$work/"
cp -R content "$work/content"
cp -R ops/origins "$work/ops"
cp -R web/landing "$work/site"
python3 scripts/origins-landing-cache-key.py "$work/site" "$version"
python3 scripts/origins-download-manifest.py "$RELEASE_TAG" "$assets" --output "$work/site/downloads.json"
printf '%s\n' "$RELEASE_COMMIT" > "$work/RELEASE-COMMIT"
(cd "$work" && find . -type f ! -name SHA256SUMS -print0 | sort -z | xargs -0 sha256sum > SHA256SUMS)
tar --sort=name --mtime="@$(git log -1 --format=%ct)" --owner=0 --group=0 --numeric-owner -C "$work" \
    -czf "$assets/$dedicated" RELEASE-COMMIT SHA256SUMS content ops release-contract.json site tbg-world-edge tbg-world-server
notes="$PWD/docs/releases/$RELEASE_TAG.md"
# The release takes its name from the notes heading: "# TBG Origins X.Y.Z — Name".
name=$(sed -n '1s/^# TBG Origins [0-9.]* — //p' "$notes")
if [[ ${ORIGINS_PACKAGE_ONLY:-0} == 1 ]]; then exit 0; fi
# Only the main commit that passed the repository's required CI can authorize a VPS rollout.
for _ in {1..55}; do
    runs=$(gh api --method GET "repos/$GH_REPO/actions/workflows/ci.yml/runs" -f head_sha="$RELEASE_COMMIT" -f event=push -f per_page=10)
    state=$(jq -r '[.workflow_runs[] | select(.head_branch == "main")] | max_by(.run_attempt, .id) | .conclusion // "pending"' <<< "$runs")
    [[ $state != success ]] || break
    [[ $state == pending ]] || { echo "Main CI concluded $state" >&2; exit 1; }
    sleep 10
done
[[ $state == success ]]
if payload=$(gh release view "$RELEASE_TAG" --json isDraft,isPrerelease,targetCommitish); then
    if [[ $(jq -r .isDraft <<< "$payload") != true ]]; then
        [[ $(gh api "repos/$GH_REPO/commits/$RELEASE_TAG" --jq .sha) == "$RELEASE_COMMIT" ]]
        echo 'This release was already staged.'
        exit 0
    fi
    [[ $(jq -r .targetCommitish <<< "$payload") == "$RELEASE_COMMIT" ]]
else
    gh release create "$RELEASE_TAG" --draft --prerelease --target "$RELEASE_COMMIT" \
      --title "TBG Origins v$version${name:+ — $name}" --notes-file "$notes"
fi
# Pin the tag before exposing any downloadable bundle; a conflicting tag is never moved.
if ! gh api "repos/$GH_REPO/git/ref/tags/$RELEASE_TAG" --silent; then
    gh api --method POST "repos/$GH_REPO/git/refs" -f ref="refs/tags/$RELEASE_TAG" -f sha="$RELEASE_COMMIT" --silent
fi
[[ $(gh api "repos/$GH_REPO/commits/$RELEASE_TAG" --jq .sha) == "$RELEASE_COMMIT" ]]
(cd "$assets" && gh release upload "$RELEASE_TAG" "$linux" "$linux.sha256" "$windows" "$windows.sha256" "$dedicated" --clobber)
gh release edit "$RELEASE_TAG" --draft=false --prerelease --latest=false
