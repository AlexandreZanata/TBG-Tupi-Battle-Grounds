# Origins asset pipeline

The Technical Preview needs an original mounted avatar, a readable creature,
and simple capital and forest scenes with clear targets, passages and attack
feedback. Choose an original stylized direction informed by South American
fantasy and nature. The art direction is proposed until reviewed against a
playable reference. Design for elevated framing and readable silhouettes.
Consult [World design](WORLD-DESIGN.md) and
[C022](contracts/C022-rendering-and-presentation.md) for scene and display
acceptance.

## Authoring and intake

1. Define the asset's role and stable ID in the reviewed manifest. Separate
   authoritative navigation, movement and combat definitions from their
   visual counterparts under [C014](contracts/C014-content-and-assets.md).
   Use the simplest procedural mesh or reviewed local asset needed for the
   preview. Ship only preview content needed by its supported route.
2. Retain editable sources in an Origins location and keep export metadata
   with the asset. Record source and revision, creator, applicable license,
   modification and distribution rights, source and export hashes, tools and
   settings, and the required notices. Preserve [project license](../LICENSE)
   attribution and apply each third-party license to its own material.
3. Record any proposed reuse in the [reuse matrix](migration/REUSE-MATRIX.md).
   Approval covers the specific material and its terms. Reviewed static
   material can be copied into Origins with provenance and notices where
   permitted. Runtime imports from Classic and the historical archive stay
   out of Origins. Use original design and cleared inputs. Assets, names,
   distinctive designs, text and music from another game stay out of the
   preview.
4. Validate the definition and the asset before packaging. A future importer
   records exporter version, source scale and orientation, pivot, render
   bounds, rig links where applicable, color space, texture channels,
   animation timing. Check manifest and referenced paths,
   actual file hash, byte bounds, supported features and required license
   fields. Invalid required inputs stop packaging or loading rather than
   drift silently.
5. Check the selected route on Linux, then compare matching Windows and
   desktop web evidence under C022-I02 and C022-I06. Record manifest revision,
   inspected scene, packaged source and build identity, measured budgets and
   defects. Keep large exports and generated outputs outside Git under the
   repository's validation and artifact rules.

A suggested evidence record names `AssetId`, purpose/definition references,
source path or origin, creator, license and notice location, import tools and
settings, payload digest and acceptance evidence. Presentational mesh sizes,
draw submissions, decoded resource memory and frame timing derive from the
[C022 budgets](contracts/C022-rendering-and-presentation.md#limits-and-open-decisions).

## Candidate formats and optimizations

- Consider glTF 2.0 with GLB for a packaged model, scene or animation when
  real content needs that exchange format. Review importer features and
  exporter settings, then validate samples with the Khronos validator and
  actual Linux, Windows and browser loader captures. File conformance and
  engine/device support are separate checks. [Khronos glTF](https://www.khronos.org/gltf/),
  [Khronos glTF Validator](https://github.com/KhronosGroup/glTF-Validator)
- Consider LOD, instancing, culling and streaming after measurement identifies
  an asset-size, submission or memory problem. Test frame timing, loading,
  level transitions and visible output under the same required preview
  scenarios. Streaming must coexist with a complete, ready client view and
  may not hide a replicated entity's gameplay-relevant feedback.
- Consider KTX2 via `KHR_texture_basisu` only after the chosen loader and
  destination GPU/browser capabilities are verified for the needed textures.
  Validate visually equivalent output, texture bounds and a shared content
  fallback before adoption. [Khronos extension specification](https://github.com/KhronosGroup/glTF/tree/main/extensions/2.0/Khronos/KHR_texture_basisu)

## Asset Factory

The [Asset Factory](assets/ROADMAP.md) implements this pipeline under
[ADR-0015](decisions/ADR-0015-asset-factory.md) and the
[asset contracts](assets/CONTRACTS.md). An agent produces an asset in this
order:

1. Read the contracts that apply and choose the anatomical family.
2. Create or edit a recipe under `asset_source/`.
3. Run `python3 tools/assets/cli.py build <id>` and read the metrics.
4. Run `preview <id>` and judge the real renders.
5. Fix the recipe or the template, never the limit.
6. Run `validate <id>` and `registry --check`.
7. Inspect the asset in the Asset Lab with
   `cargo run -p tbg-world-client -- --asset-lab --asset <id>`.
8. Record evidence under `docs/assets/evidence/` and commit on the
   authorized branch.

GLB is the delivery format. The initial gameplay route uses the registry
bindings for the starter mount and forest creature. The desktop web build
copies the published asset directory and loads the same GLBs through Bevy.
See the [P11 evidence](evidence/P11-DESKTOP-PRESENTATION.md) for the files
requested on the route and separate platform observations.
