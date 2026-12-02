# Desktop release and landing manifest

The tagged workflow builds Linux and Windows from one commit. A new tag produces a GitHub Release draft with two archives and a SHA-256 sidecar for each. The Linux tarball includes the matched server and content. The Windows ZIP contains the desktop client and launcher.

Download both verified archives and both checksum files from the authenticated draft. Use their original bytes, including the Windows sidecar's line endings. For v0.4.0, run the following from the release checkout.

```sh
tag=origins-v0.4.0
asset_dir=$(mktemp -d)
gh release download "$tag" --dir "$asset_dir" --pattern 'tbg-origins-0.4.0-*'
python3 scripts/origins-download-manifest.py "$tag" "$asset_dir"
git diff -- web/landing/downloads.json
```

The helper reads the checked-in manifest, preserves its wire protocol and visual acceptance fields, and computes the archive hashes and all four file sizes locally. It replaces the manifest after both sidecars match their archives. Commit the resulting `web/landing/downloads.json` through the release PR. The v0.3.0 manifest can keep serving the older public release while the v0.4.0 draft builds.

Activate the matching server and confirm that a release client can enter the world. Publish the draft and mark it latest. Deploy the landing from the checkout containing the final manifest and the v0.4.0 site files.

```sh
gh release edit origins-v0.4.0 --draft=false --latest
ops/origins/deploy-landing.sh tupibg-vps origins-site-0.4.0
```

The deploy command points `/srv/tbg/landing/current` to the versioned static site and copies its manifest to `/srv/tbg/downloads/current.json`. Check `https://tupibg.com/downloads.json` and its Linux and Windows archive URLs after promotion. The original native reference captures are linked from the [Survival Frontier report](../evidence/SURVIVAL-FRONTIER-INTEGRATION.md).
