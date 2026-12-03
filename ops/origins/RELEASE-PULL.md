# Origins public release watcher

The host polls the public GitHub API every six minutes. It uses the existing authority installer, Caddy roots and rollout journal. Python 3.11 or newer and systemd are required.

## Install on the host

Run from the reviewed checkout as root. The service stays idle until `packaging/release-version` exists on the repository's `main` branch and the matching public release has its complete dedicated archive.

```sh
install -d -m0755 /usr/local/lib/tbg-origins/release-pull
install -m0644 ops/origins/release_pull*.py /usr/local/lib/tbg-origins/release-pull/
install -m0644 ops/origins/systemd/tbg-origins-release-pull.{service,timer} /etc/systemd/system/
systemctl daemon-reload
systemctl enable --now tbg-origins-release-pull.timer
```

The timer uses outbound HTTPS. The host needs no GitHub credential. Inspect one run with `journalctl -u tbg-origins-release-pull.service -n 50`. To check immediately, run `systemctl start tbg-origins-release-pull.service`. To suspend polling, stop and disable the timer. An authority operation already underway remains the responsibility of the rollout journal.

## Announcement and receipt

The version contains one semantic version such as `0.6.0`. The `origins-v0.6.0` tag must point to the first-parent integration commit that introduced that value on main. The watcher checks the asset's published byte count and SHA-256, rejects links and unusual tar members, checks every regular file against `SHA256SUMS`, and requires `RELEASE-COMMIT` to match the full tag SHA. The Linux and Windows downloads in the bundled site must match the public release assets.

A presentation-only update can retain the live authority. The existing installer classifies authority updates, handles incompatible sessions and can return 75. A deferred candidate stays staged while players remain active. A failed authority, account or protocol probe prevents a candidate receipt.

The workflow may mark a release stable and Latest when the public `https://tupibg.com/origins-rollout.json` matches all four fields below. JSON member order is immaterial.

```json
{"schema":1,"status":"ready","tag":"origins-v0.6.0","commit":"0123456789abcdef0123456789abcdef01234567"}
```

The receipt is published after the edge serves the selected authority, the account options work, and the candidate's real gameplay HELLO with the exact catalog returns AdmissionDenied for a reserved credential. The old landing and downloads remain available through the prerelease. After GitHub exposes the release as stable and Latest, the watcher swaps `/srv/tbg/landing/current` to its completed site. The existing Caddy downloads root uses `/srv/tbg/downloads/current.json` as a symlink to `../landing/current/downloads.json`, so both requests select the same generation. Retrying a step after a restart reuses verified staged content and existing receipts.

## Targeted local verification

```sh
python3 -B -m unittest discover -s ops/origins/tests -p test_release_pull.py -v
systemd-analyze verify ops/origins/systemd/tbg-origins-release-pull.{timer,service}
python3 -B ops/origins/release_pull_probe.py /path/to/fixture-release --port 18787
```

The last command requires a running disposable edge with a matching authority and catalog. The default edge port used by the service is 8787.
