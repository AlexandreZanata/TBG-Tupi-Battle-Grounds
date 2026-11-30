# P00 — Classic preservation evidence

## Local source and remote custody

Observed on 2026-11-30. GitHub was queried read-only. The original local `origin/main` remote-tracking ref was left at `b480721d7e62c6eadf432f5dabff7745e35df6a7`. A fetch without tags or a FETCH_HEAD update retrieved the missing source objects.

```text
remote HEAD / refs/heads/main                       51daeee6b887759e6143a556703deed6939244b7
remote refs/tags/server-51daeee6b887759e6143a556703deed6939244b7
                                                   51daeee6b887759e6143a556703deed6939244b7
local refs/tags/pre-origins-20261130-51daeee6         e8ce11b30ceb9801e741dbba7b748824993951c7
local refs/tags/pre-origins-20261130-51daeee6 peeled  51daeee6b887759e6143a556703deed6939244b7
source tree                                        01e87574c072687fcec711cd68505f4d188b950a
```

Source proof comes from `git ls-remote --symref`, `git cat-file -t` returning `tag` for the local annotation, and `git rev-parse <ref>^{commit}` and `git rev-parse HEAD^{tree}`. The source is [GitHub commit 51daeee6](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/commit/51daeee6b887759e6143a556703deed6939244b7).

The public MOBA refs `phase/p76-moba-core` and `phase/p77-moba-roles-vision-map` resolved to `5fce24db7921c71c1959367924fd809418b125d6` and `b7771f2b99ee8673078ed30ecc5789c0b4acab4b`. Both passed `git merge-base --is-ancestor` against the selected source. The source tree includes `moba/` and `docs/moba/`. The public historical tag `pre-tbg20-20261027` peeled to `00d415a56047d5e129e77dc5beabb856828356f6`.

## Published release families

The public GitHub release API listed the following most recent matching candidates observed per family, with `draft=false` and `prerelease=true`. Times are GitHub's UTC timestamps. A source ref is separate from host promotion.

| Family | Tag and published time | Remote Git source |
| --- | --- | --- |
| Backend | `server-51daeee6b887759e6143a556703deed6939244b7`, 2026-11-15 17:43:03Z | `51daeee6b887759e6143a556703deed6939244b7` |
| Native desktop | `v0.1.4-colossus.10`, 2026-11-15 14:04:58Z | `77e6de34c0d28ba0f25f36e04a1003b551932e9d` |
| Browser | `web-77e6de34c0d28ba0f25f36e04a1003b551932e9d`, 2026-11-15 14:07:53Z | `77e6de34c0d28ba0f25f36e04a1003b551932e9d` |
| Static | `static-77e6de34c0d28ba0f25f36e04a1003b551932e9d`, 2026-11-15 14:03:14Z | `77e6de34c0d28ba0f25f36e04a1003b551932e9d` |
| Android | `android-v0.1.4-colossus.10-android.58`, 2026-11-15 14:09:15Z | `77e6de34c0d28ba0f25f36e04a1003b551932e9d` |

The backend package `tbg-backend-51daeee6b887759e6143a556703deed6939244b7.tar.gz` had 5,371,816 bytes and verified SHA-256 `8ae944a7fe294e1c991fab494ace1f5c79f3b033cd30c99a1691da988d5f7d00`. A read-only tar inspection found the embedded source SHA, Linux x86_64 target, package manifest schema 1, server version 0.1.0, protocol 40, MatchContract `w40-r17-3df52af730a4e914`, and database schema 12. Both embedded file checksums matched. Independently computing the Classic gameplay source hash reproduced the MatchContract. No executable was extracted or run. Signature/attestation verification and activation receipts were outside this check. [Public backend release](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/releases/tag/server-51daeee6b887759e6143a556703deed6939244b7).

## Source integrity

The manifest records 4,026 tracked paths and 3,990 distinct Git blobs totaling 162,227,978 tracked bytes by path. The audit recomputed Git object IDs and raw SHA-256 from the stored blob bytes. Modes were 3,984 regular and 42 executable paths. The scan found zero symlinks, gitlinks or LFS pointer blobs. A `git archive` stream from the annotated tag listed the root and MOBA manifests, root license, and pinned toolchain. See the [P00 inventory](../../migration-staging/INVENTORY.md) and [manifest](../../migration-staging/PRESERVATION-MANIFEST.tsv).
