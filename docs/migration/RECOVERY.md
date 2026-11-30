# Recover the Classic baseline

**Exact source** — `51daeee6b887759e6143a556703deed6939244b7`, tree `01e87574c072687fcec711cd68505f4d188b950a`. The local annotated tag is `pre-origins-20261130-51daeee6`. The already published `server-51daeee6b887759e6143a556703deed6939244b7` tag is the remote source ref.

## Source recovery

From the repository, use a fresh destination with sufficient space. Keep the worktree detached if the purpose is recovery alone.

```bash
classic_source=51daeee6b887759e6143a556703deed6939244b7
recovery_dir=$(mktemp -d -t tbg-classic-recovery.XXXXXXXX)
git rev-parse 'refs/tags/pre-origins-20261130-51daeee6^{commit}'
git worktree add --detach "$recovery_dir/source" "$classic_source"
git -C "$recovery_dir/source" rev-parse 'HEAD^{tree}'
git -C "$recovery_dir/source" status --short
```

If the object is missing locally, recover from the existing public tag in a Git clone of the same repository. Compare the resolved commit and tree against the values above before using it.

```bash
classic_source=51daeee6b887759e6143a556703deed6939244b7
git fetch --no-tags origin "refs/tags/server-$classic_source"
test "$(git rev-parse 'FETCH_HEAD^{commit}')" = "$classic_source"
git rev-parse 'FETCH_HEAD^{tree}'
```

Use [the inventory](INVENTORY.md) and the per-path manifest to verify contents and Git modes. The root workspace and `moba/` keep separate lockfiles. After relocation, enter `legacy/tbg-classic/` before running Classic Cargo commands and keep `moba/` next to `crates/`.

## Released packages

The following families were confirmed in public GitHub release metadata. Artifact availability is independent of which packages a production host has activated. The Linux/Windows installers, web/static packages and APK were inventoried by metadata. The exact-base backend package was retrieved in memory and checked against its digest and embedded manifest. See the [evidence](../evidence/P00-CLASSIC-PRESERVATION.md).

| Family | Available public package set | Source |
| --- | --- | --- |
| Desktop `v0.1.4-colossus.10` | Linux AppImage and tarball, Windows setup EXE and ZIP, SHA-256 files and provenance | [GitHub prerelease](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/v0.1.4-colossus.10) |
| Backend | Tarball with server, admin binary and manifest, plus provenance | [Exact-base GitHub prerelease](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/server-51daeee6b887759e6143a556703deed6939244b7) |
| Browser and static | Separate tarballs and provenance | [Browser](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/web-77e6de34c0d28ba0f25f36e04a1003b551932e9d), [static](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/static-77e6de34c0d28ba0f25f36e04a1003b551932e9d) |
| Android beta `v0.1.4-colossus.10-android.58` | ARM64 APK, manifest, checksum and inspection/provenance | [GitHub prerelease](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/android-v0.1.4-colossus.10-android.58) |

Verify the selected package's checksum, source and expected GitHub workflow identity before running or distributing it. Keep personal installations and application data outside the recovery drill. For the historical Unity/Nakama/Python source, see the [historical archive manifest](../../archive/ARCHIVE-MANIFEST.md) and the existing public `pre-tbg20-20261027` tag.

## Baseline commands and data boundaries

The selected source pins Rust 1.99.0, uses MatchContract `w40-r17-3df52af730a4e914`, and has SQLite schema 12. Those values come from the audited source and the exact-base backend package. Some Classic development guide examples describe earlier contracts.

When an existing cache is available, run the focused check from the recovered source root. Use the shared lock and record a deferral on exit 75 or an unavailable cache.

```bash
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 cargo check --locked -p tbg-server --bin tbg-server
```

For the Linux Practice and online smoke, use matching locally built binaries or verified public release binaries unpacked into a temporary location. A build, if needed, uses the same shared lock. Choose an available port, use a fresh SQLite file, and use disposable client preferences and guest identities. The commands below assume matching locally built debug binaries and an available port 18081.

```bash
classic_smoke=$(mktemp -d -t tbg-classic-smoke.XXXXXXXX)
TBG_ADDR=127.0.0.1:18081 TBG_DB="$classic_smoke/classic.sqlite3" \
  TBG_AUTH_ORIGINS=http://127.0.0.1:18081 target/debug/tbg-server &
classic_server_pid=$!
trap 'kill "$classic_server_pid" 2>/dev/null || true' EXIT
curl --fail --silent --show-error --retry 5 --retry-connrefused http://127.0.0.1:18081/health
XDG_DATA_HOME="$classic_smoke/client-data" XDG_CONFIG_HOME="$classic_smoke/client-config" \
  target/debug/tbg-client --server=ws://127.0.0.1:18081/ws
```

Wait for startup before probing `/health`. Complete a Practice match, then use two clients with separate disposable preference paths to observe one local online match. Leave remembered credentials disabled. The P00 environment had no usable target cache and the local sandbox denied socket creation, so these gameplay checks remain pending.

The [Classic deploy guide](../../legacy/tbg-classic/deploy/README.md) describes SQLite backup and restore drills and the [release guide](../../legacy/tbg-classic/docs/RELEASES.md) describes code rollback and candidate promotion. Actual private backup availability, retention and restorability are unknown in P00. A future data recovery drill needs operator-provided authorization and an isolated verified copy, plus SQLite integrity and foreign-key checks. Never use a restore to roll back code over newer player progress. Keep credentials, personal data and databases outside Git.
