# Living Identity stage 1: runtime evidence

**Scope** — The game client, the server and the account flow of [ADR-0047](../decisions/ADR-0047-living-identity.md)
on Linux, the visual reference: the character creator, the parametric body in the Asset Lab and in a
live two-client world, the explorer card portrait, crowd cost and the per-look bake. The published
family is covered by the [factory evidence](ORIGINS-LIVING-IDENTITY-FACTORY.md). Windows is not
verified. Nothing is deployed.

## Asset Lab captures

Release client, `--asset-lab --asset identity_human --animation idle --look <hex>` under Xvfb
(screenshots only, never timings), 1280 × 720, the lab's neutral light. Each recipe is one catalog
value away from a preset, so every sheet isolates one feature.

| Case | Evidence |
| --- | --- |
| Short (1.50 m), thin, neutral, muscular, heavy and tall (2.00 m) bodies, both frames | [bodies](media/origins-living-identity/runtime/bodies.jpg) |
| The 16 skin tones, face close-up | [tones](media/origins-living-identity/runtime/tones.jpg) |
| The 12 face shapes, an elder preset and a blue iris | [faces](media/origins-living-identity/runtime/faces.jpg) |
| The 24 hair styles, each with a different catalog colour | [hair](media/origins-living-identity/runtime/hair.jpg) |
| The 12 beard styles, stubble layers and modules | [beards](media/origins-living-identity/runtime/beards.jpg) |
| The 12 tattoos (upper body), 16 paints and 12 scars (face), freckles and wrinkles | [tattoos](media/origins-living-identity/runtime/tattoos.jpg) · [paints](media/origins-living-identity/runtime/paints.jpg) · [scars](media/origins-living-identity/runtime/scars.jpg) |

Every capture rendered without a shader or pipeline error. The masculine and feminine frames differ
through the `frame+` target (narrower shoulders and waist, wider hips); face differences come from
the face shape and sliders, which the frame does not change.

## Live world, two native clients

A disposable loopback world (`scripts/origins-life-justice-demo.sh`), explorer A on a native client,
a raw websocket witness W, and explorer B created through the real account API (`key_register`,
`onboard`, then the one-time `identity` action: B's `identity_setup` read `available`, then `done`).
B's recipe: 2.00 m, heavy, ivory, blue eyes, long copper waves, full beard, thick brows, a tattoo.

| Check | Result | Evidence |
| --- | --- | --- |
| A sees B as the legacy human before the identity is recorded | Pass | [00](media/origins-living-identity/live/00-a-sees-b-legacy-before-identity.jpg) |
| A sees B's custom look on foot and mounted | Pass | [01](media/origins-living-identity/live/01-a-sees-b-custom-on-foot.jpg) · [02](media/origins-living-identity/live/02-a-sees-b-custom-mounted.jpg) · [08](media/origins-living-identity/live/08-a-first-person-b-on-foot-closeup.jpg) · [07](media/origins-living-identity/live/07-a-first-person-b-mounted-closeup.jpg) |
| The look survives B's client restart and an authority restart, and B's own client shows it | Pass | [05](media/origins-living-identity/live/05-a-sees-b-after-authority-restart.jpg) · [06](media/origins-living-identity/live/06-b-own-view-after-authority-restart.jpg) · [18](media/origins-living-identity/live/18-b-after-client-restart.jpg) |
| The look is permanent: a second `identity` returns the stored recipe, revision 1; the legacy `appearance` action is refused (401) and the in-game `SelectAppearance` is rejected (code 6) | Pass | HTTP and wire log |
| A look recorded while in the world shows from the next admission (W saw ordinal 0, then 3) | Pass | wire log |
| Movement snapshots never carry recipe bytes: 1 606 snapshot frames (largest 307 bytes) and none contains B's 48 recipe bytes; W received one 59-byte `Appearance` frame per connection | Pass | wire log; `EntityRow` carries only the ordinal |
| The explorer card shows B's own look on a first connection, after a reattach and with a cold shader cache (`__GL_SHADER_DISK_CACHE=0`, 12 s and 40 s) | Pass | [17](media/origins-living-identity/live/17-b-warm-first-connection-card.jpg) · [18](media/origins-living-identity/live/18-b-after-client-restart-card.jpg) · [19](media/origins-living-identity/live/19-b-cold-shader-cache-12s-card.jpg) · [20](media/origins-living-identity/live/20-b-cold-shader-cache-40s-card.jpg) |
| Ivory without a beard after the light-tone knee | Look sign-off | [21](media/origins-living-identity/live/21-a-first-person-c-ivory-no-beard-face.jpg) |

Frame 06 predates the card portrait and still shows the legacy portrait. The card captures predate
the final portrait light levels (2 400 + 700 lx); they show a blown-out ivory face that the lower
levels address, recapture pending.

## Crowd cost

Release client on the GPU-presented private display (`scripts/origins-private-display.py`, 144 Hz
headless output, RTX 4060 Laptop), `--animation walk --instances N --camera-distance 14 --capture-after
15 --report`, every custom instance a distinct look (`--look varied:7`), all at LOD0. Another front's
client shared the GPU and the load average was 13–14, so the runs are noisy: two repeats of the 50 and
100 cases moved the legacy human between 88 and 160 FPS. Median frame time is the steadier figure.

| Humans | Custom looks: median / p95 ms (FPS) | Legacy `human_base`: median / p95 ms (FPS) |
| --- | --- | --- |
| 1 | 6.15 / 9.7 (171) | 6.15 / 7.8 (164) |
| 10 | 6.28 / 11.8 (167) | 6.20 / 8.3 (143) |
| 25 | 6.77 / 11.5 (167) | 6.17 / 7.7 (158) |
| 50 | 7.0–9.1 / 11.5–15.2 (107–145) | 6.1–6.4 / 9.2–10.0 (142–171) |
| 100 | 11.8–12.5 / 17.9–18.9 (85–96) | 7.3–10.3 / 10.6–16.6 (88–123) |

At 100 humans the scene holds 209 materials (one skin material per look, plus hair) against 2 and
22 % more triangles (2.52 M against 2.06 M) from hair and beard modules. Up to 25 humans the cost is
within the noise of the legacy human; at 100 LOD0 humans it is about 2–4 ms more. In play, mounted
humans beyond the near range drop to LOD1 (4 700 triangles). A quiet-machine rerun is pending.

**Per-look bake:** `cargo test --release -p tbg-world-client --lib -- --ignored adr0047_bake_cost
--nocapture` gives 1.36 ms per look for 24 000 vertices and 31 weighted targets (the family has
13 575), paid once per distinct look and cached by recipe.

## Found and fixed during validation

- The plain Asset Lab panicked at its first frame: `drive_animation` required Pose Lab resources.
- `human_skin.wesl` used the reserved word `target`, so custom looks rendered without their material.
- A client reattaching to a resident explorer never received its life view again (ECO06); the life
  suite now reconnects and fails without the fix.
- The head patch and body differed in albedo and shading normals across the neck seam (factory fix).
- The ivory and sand swatches are brighter than real skin and read chalk-white in field daylight;
  luminance above a knee is halved. Lips keep more blue than green, so light tones get a rose mouth.
- The darkest tone's id was `night_soil`, a euphemism for human waste; it is now `jacaranda`
  (Jacarandá, Rosewood). Recipes store the index, so no look changes.
- The explorer card showed the legacy portrait for a custom look; it now renders the look.

## Tests and builds run

All under the shared lock with two build jobs:

- `cargo test --release -p tbg-world-client --lib -- appearance asset_lab::look riders adr0047
  launcher transport roster sync`: 62 passed, 1 ignored (the bake measurement).
- `cargo test --release -p tbg-world-core --lib appearance`: 2 passed.
- `cargo test --release -p tbg-world-protocol`: every target passed.
- `scripts/origins-db-fixture.sh cargo test --release -p tbg-world-server --test preview_accounts --
  --ignored --test-threads=1`: 5 passed, including both identity cases.
- `scripts/origins-db-fixture.sh cargo test --release -p tbg-world-server --test life_justice_pg --
  --ignored --test-threads=1`: 1 passed.
- `cargo build --release -p tbg-world-loadtest`, `-p tbg-world-server` and `-p tbg-world-client`: built.

## Limits and pending

- Windows, the launcher creator screenshots and a live region change are not verified.
- Owner sign-off on the look. The client draws the factory modules faithfully (compare the factory
  sheets), and these read below the game's standard: full, boxed, long and braided beards are solid
  shells with ragged rims, hair caps read as helmets with a hard fringe, and coils read as bumps. A
  module rework (density layers under sparse alpha-clipped strands) is a factory follow-up. Also
  pending: the frames' subtlety, the extreme builds and ivory in shade (ART-016-I02
  self-intersection at combined extremes is open).
- Crowd timing on a quiet machine, and the graphics tiers (they live on another front).
