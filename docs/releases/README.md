# Desktop releases and the public landing

## Automatic release after merge

1. In the release PR, set both `packaging/build/release-version` and `packaging/release-version` to the next version, such as `0.6.0`, and include `docs/releases/origins-v0.6.0.md`. Its heading, `# TBG Origins 0.6.0 — Name`, also names the GitHub release. Merging the version change into `main` starts the release build. Linux and Windows packages, their checksum sidecars, and the dedicated Linux gateway and authority all come from that integration commit. [Version announcement](../../packaging/release-version) · [Build workflow](../../.github/workflows/origins-release.yml)
2. When the packages and main CI pass, Actions pins `origins-vX.Y.Z` to the commit and exposes the five artifacts as a public prerelease. The dedicated archive includes the complete landing site and a download manifest calculated from the Linux and Windows package bytes. The landing's stylesheets, scripts and dictionaries carry the release version as a cache key, so a returning visitor never mixes two releases. [Staging script](../../scripts/origins-stage-public-release.sh) · [Manifest generator](../../scripts/origins-download-manifest.py) · [Cache key](../../scripts/origins-landing-cache-key.py)
3. **The VPS must have the reviewed pull service installed and its timer enabled.** The service polls public GitHub over outbound HTTPS, verifies the version, commit, sizes and hashes, and invokes the verified candidate’s promotion procedure. An incompatible release waits for active players to leave. The VPS publishes a ready receipt only after checking the current release, the serving edge, health, account access and the candidate gameplay protocol. The receipt includes the exact tag and full commit. [Watcher installation and receipt format](../../ops/origins/RELEASE-PULL.md) · [Public receipt](https://tupibg.com/origins-rollout.json)
4. The promotion workflow checks the public receipt after a successful release build and on its scheduled retries. Once the receipt matches, Actions marks that release stable and Latest. On its next poll, the VPS switches the landing and its Linux and Windows download manifest to the new generation. While it waits, the previous downloads remain available. [Promotion workflow](../../.github/workflows/origins-promote-release.yml) · [Public download manifest](https://tupibg.com/downloads.json)

## Withdrawing an unpublished announcement

The build version supplies the unpackaged launcher's label and the existing browser
asset named `release-version`. The public announcement is optional. If a release
was interrupted before the tag and release were published or accepted, a reviewed
main integration can withdraw the announcement by removing
`packaging/release-version`. The build version stays available, and the release
workflows and host watcher stay idle while the announcement is absent.

A separate reviewed main integration may restore the announcement with its
correction. Its first parent must have a different announcement or none. The
tag, successful main CI for that exact commit, matched archive hashes, and
public rollout receipt are still required.

## Inspecting package bytes

From the release checkout, download the two desktop archives and their sidecars into a temporary directory. The helper verifies each sidecar against its archive and generates a manifest from the original bytes and lengths.

```sh
tag="origins-v$(cat packaging/release-version)"
asset_dir=$(mktemp -d)
gh release download "$tag" --dir "$asset_dir" --pattern '*-x86_64.*'
python3 scripts/origins-download-manifest.py "$tag" "$asset_dir" --output "$asset_dir/downloads.json"
```

Earlier releases used a draft and a separately deployed landing manifest. The original Linux reference captures are linked from the [Survival Frontier report](../evidence/SURVIVAL-FRONTIER-INTEGRATION.md).
