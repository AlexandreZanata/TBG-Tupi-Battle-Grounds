# Raptor full-body reference pass

This experimental `raptor_forest` pass uses a single left-facing full-body concept as the visual target. The built-in image generator combined the original cranial concept with the previous Blender profile as design references. The generated plate has SHA-256 `b8f8c4c5c0d6139427c00a4fea8f79782533355289583e26dcb96988fac017e5`. The plate guided modeling and look development by eye. [ART-014](../assets/contracts/ART-014-licensing-and-provenance.md)

## Anatomy and surface

- The muzzle extends roughly 105 mm ahead of its original cage. The palate, teeth, and dentary share the same stretch. A curved resting lip seam covers the tooth rows and emphasizes the fuller rear jaw.
- The tail extends roughly 240 mm and carries more mass along its base. A broader scapular transition connects the neck to the ribs. The thigh, calf, hock and forelimb have more distinct profiles, and the raised sickle claw has a fuller hook.
- The brow and nape have raised scute rows in the high-poly geometry. Region-specific scale orientation and the charcoal, moss olive and taupe surface pattern carry into the baked normal, color and ORM maps.
- The review scene saves a named armature pose and camera for the concept angle. Rendering that Blender file reproduces the delivered profile. The production rig uses its original bind pose, socket transforms and motion clips.

## Regeneration

Run from the worktree root. Structural validation still uses the rigged SR template documented in the previous pass. [Asset validation procedure](RAPTOR-ANATOMY-REFINEMENT.md)

```bash
raptor_out=/tmp/tbg-raptor-reference-v2/model
raptor_tool=tools/assets/generators/creature_realism/raptor
blender -b -t 10 --factory-startup --python-exit-code 1 --python "$raptor_tool/__init__.py" -- "$raptor_out" --recipe asset_source/creature_realism/raptor/raptor_forest_cr.json
blender -b -t 4 --factory-startup --python-exit-code 1 --python tools/assets/previews/raptor_reference_pose.py -- "$raptor_out/raptor_canonical_gameready.blend" "$raptor_out/raptor_reference_pose.blend" "$raptor_out/../review/blender-profile.png"
```

## Evidence and review

The first high-poly review revealed a flat front cap. A second sculpt pass rounded the premaxilla and chin, widened the eyelid aperture slightly and tapered the relief on the nape. The revised Blender close-up carries the sculpt's amber eye, nearly closed mouth and the rounded muzzle silhouette. The scale tips are lower and the naris is shallower than in the concept.

The exported GLB spans 4.245 m and measures 1.793 m high at rest. It contains 8,814 triangles, 2 materials and 6 maps and is 14,877,680 bytes. The Asset Factory inspector returned zero findings. The deformation audit examined 15 poses across seven clips, with zero degenerate triangles and both sockets at unit scale. A direct comparison with the previous export found identical rest world matrices, joint hierarchy and animation sample times.

The saved review scene was reopened in Blender and rendered from its named camera. The concept still shows more prominent neck plates, heavier toe and hock relief, and a darker local palette than the Blender asset.

In-game presentation on Linux, Windows and desktop web, including motion with mounted equipment, remains pending promotion approval.
