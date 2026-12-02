# Origins multiplayer, account and native graphics verification

On 2026-12-02 the release candidates ran against fresh worlds on the Linux reference machine and a private second gameplay service on the VPS. Each server bound gameplay and metrics to loopback. The VPS fixture created its own PostgreSQL 19 cluster, database, users and characters. Local clients connected over an SSH tunnel. The public deployment continued serving during these runs.

## Six independent game clients

The B server SHA-256 was `96c6d56e88ec972b37eccdc4ce97fb02315d525d381bd7db23ab89eeffb9ee2a`. The corrected B test client SHA-256 was `3807229ef243a4294980fe448446113d6ccfd6be2d595c4dfa7f27575500c684`. The B server and content were identical on both hosts. Clients exchanged protocol 1.8.

| Scenario | Linux loopback | Private VPS | Observation |
|---|---:|---:|---|
| PvP and observer agreement | 9 / 9 | 9 / 9 | Six separately authenticated characters agreed on HP, action counter, weapon and life at matching ticks. |
| Motion load | 36 / 36 windows | 36 / 36 windows | All six clients changed direction and continued to see one another throughout the exercise. |
| Player respawns in the PvP scenario | 2 | 2 | The same-tick lethal exchange replaced both character lifetimes and protected both at the base. |
| Delayed simulation ticks / failed AOI projections, PvP and load | 0 / 0 | 0 / 0 | Counts came from each isolated server's metrics endpoint. |

The PvP test exercised an ineligible shot in each direction across the starting boundary, then a legal 1v1 and a tagged player's return to base. After the tag expired it checked that base protection resumed. Two pairs traded shots during the same exchange. A delayed observer paused application reads for 550 ms while the others kept playing. The runner then disconnected and restored a combat session, shot a fleeing character, tried a mounted rear shot, turned and fired, and observed the simultaneous respawns. Its player targets came exclusively from the six supplied credentials.

## Cooperative hunting

Four of the six authenticated players crossed the capital passage. The two remaining players held independent sessions in the capital. On the private VPS all 13 cases passed in one continuous expedition, including all ten hunts, the initial six-player view and outbound and return passage. Every hunt recorded at least two accepted shooters, an XP or wallet change and a newly observed lifetime. The server recorded eight committed transfers, one wallet reward, 49,209 projected views, zero delayed ticks and zero view failures. Ten character respawns occurred during the journey.

| Habitat | Prey | Contributing shooters on the private VPS | Reward observed |
|---|---|---|---|
| Outpost Farm | Juvenile capybara | 2, on foot and mounted | 8 XP |
| Capybara Lagoon | Capybara / elder | 2 / 4 | 20 / 100 XP |
| Capybara Lagoon | Toxodon / ancestral toxodon | 4 / 4 | 60 / 200 XP |
| Toxodon Wallow | Toxodon / ancestral toxodon | 4 / 4 | 60 / 200 XP |
| Terror Bird Roost | Terror bird / alpha | 3 / 4 | 58 / 185 XP |
| Predator Den | Forest encounter creature | 3 | Committed wallet reward |

The ancestral toxodon charged, and riders produced dual attacks during the same hunts. XP in the table is the observed gain for the credited hunter. The other shooters' XP deltas were zero. The first B test driver had aborted a case when it read the new region epoch before the first snapshot of a respawned player. Commit `f3a1de78` lets the driver wait for the authoritative row and regroup.

The Linux loopback expedition completed 11 of 13 cases. The roost rally point crossed an aggressive flock and several hunters respawned before the four could regroup. Its targeted repeat used the same B server and revised only the test driver's roost approach and replacement accounting (`1cd94223`, `46cb1d30`). All four local hunters subsequently defeated the ordinary bird, earned 58 XP and observed a replacement. The group also defeated the alpha, earned 185 XP and observed its replacement. The corrected driver SHA-256 was `c6c2b18382eeb1685c22d8dbd9a55c399bdeefc6798c476e39f5fb197e07cab2`. The dedicated repeat used `TBG_FRONTIER_HUNT_FILTER=terror-bird-roost` with the local `hunt` command.

## Private account service and visible remote motion

The isolated C server SHA-256 was `95d17e6809fee0a03ed8880e23db6a8dc755e3078ea8b332506237051a38056b`. The local upload and remote executable matched. The account scenario passed 26 steps. It registered an email identity, delivered its verification link to a disposable test mailbox, verified and logged in, recovered the same character through a password reset, and logged out. A separate generated key registered an account, chose Relic Scout and opened a real protocol 1.9 world session. A second authenticated client saw that character's chosen appearance. Rotating the key disconnected the first socket. The replacement key restored the same character and appearance. The server refused a revoked key. Both the account and visual runs ended with zero sessions, zero delayed ticks and zero failed view projections. Each fixture confirmed removal of its temporary staging directory. A final remote count found zero candidate staging, PostgreSQL or game-client fixture directories under the three QA prefixes.

A stationary native player observed a second player at the farm. Both reached the site through ordinary game movement before capture. The carbine user dismounted, mounted again and reloaded after shooting a juvenile capybara. The renderer used a private Xvfb display at 1920 × 1080. Each picture records the native window after the foreground action appeared in a real server snapshot.

| Action | Server tick | Evidence |
|---|---:|---|
| Dismount | 510 | [Remote dismount](media/isolated-multiplayer/01-remote-dismount.webp) |
| Mount | 554 | [Remote mount](media/isolated-multiplayer/02-remote-mount.webp) |
| Reload | 616 | [Remote reload](media/isolated-multiplayer/03-remote-reload.webp) |

## Linux Full HD performance

The three captures used Vulkan on an NVIDIA GeForce RTX 4060 Laptop GPU, driver 595.104.02, VSync disabled. Six independent protocol clients observed a seventh native player. Each client submitted ordinary movement intentions. Averages use all measured frame intervals. The 1% low is 1000 divided by the arithmetic mean of the slowest 1% of frame intervals in milliseconds, rounding the number of intervals up. These runs missed the 90 FPS target.

| Build and server | Walk average / 1% low | Farm average / 1% low | Per-peer snapshots containing the seventh mounted player | Unique shoot or dual actions |
|---|---:|---:|---:|---:|
| Previously installed release, private local server | 22.12 / 12.66 | 23.20 / 16.02 | 354–404 | 8 |
| A D3 release, private local server | 21.49 / 12.23 | 23.67 / 17.83 | 411–416 | 8 |
| B release, private VPS | 21.94 / 13.30 | 23.26 / 13.13 | 278–366 | 6 |

The six Python witnesses in these three captures drifted partly in the positive direction. Commit `85c25e11` fixed their signed-axis encoding. All six remained independently authenticated and their overlapping visible snapshots were counted directly. The separate Rust motion-load result used the canonical encoder and verified all 36 alternating-direction windows. These captures cover Linux; Windows and desktop browser frame rates require separate measurements.

## Reproducing the isolated checks

Use the content, client, server and wire version from the same release. Supply a new output directory for each run.

```sh
scripts/origins-frontier-fixture.sh SERVER CONTENT EXAMPLE OUTPUT pvp
scripts/origins-frontier-fixture.sh SERVER CONTENT EXAMPLE OUTPUT hunt
scripts/origins-frontier-fixture.sh SERVER CONTENT EXAMPLE OUTPUT load
scripts/origins-frontier-staging.sh SSH_HOST SERVER CONTENT EXAMPLE OUTPUT pvp
scripts/origins-frontier-staging.sh SSH_HOST SERVER CONTENT EXAMPLE OUTPUT hunt
scripts/origins-frontier-staging.sh SSH_HOST SERVER CONTENT EXAMPLE OUTPUT load
scripts/origins-frontier-staging.sh SSH_HOST SERVER CONTENT EXAMPLE OUTPUT profile CLIENT ASSETS WIRE_MINOR
scripts/origins-frontier-staging.sh SSH_HOST SERVER CONTENT SERVER OUTPUT accounts
scripts/origins-frontier-staging.sh SSH_HOST SERVER CONTENT SERVER OUTPUT pair CLIENT ASSETS
```

The profile needs Python with websockets, Xvfb, xwininfo and a Vulkan device. The paired capture also uses ImageMagick. The local server fixture uses Docker. The VPS fixture uses a separate native PostgreSQL installation and runs candidate binaries as a non-root user. All staging modes generate temporary private credentials and remove them at exit. Evidence contains no passwords, session credentials or mailbox proofs. Raw run outputs on the reference machine are under `/tmp/tbg-rider-validation`.
