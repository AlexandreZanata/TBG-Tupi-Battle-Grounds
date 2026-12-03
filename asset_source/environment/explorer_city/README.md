# Explorer City architectural library

The [Blender workshop](explorer_city.blend) contains 19 asset collections in metres. The [building plate](buildings.jpg) shows the public facades of all 16 services, rendered from the published LOD0 GLBs. The farm uses its existing enclosure and the new cultivation module. The remaining three collections contain the plaza beacon, bench and planter.

Open the workshop in Blender 4.5 LTS. Each collection has its own local origin, packed PBR material and named material-region vertex groups. Use linked selection in Edit Mode to select an individual timber, roof panel, fossil bone or vessel. Dragging a marked collection from Blender's Asset Browser restores its local placement origin. Recipes and generators are the source for reproducible game exports.

The 12 new public facades face local glTF +Z (Blender −Y). The older vault retains its original orientation. Roofs stand over exterior service counters and open meeting spaces. The bronze exchange dome, clan gable, field tent, palm canopy, forge chimney and orrery are different building forms. The common trim sheet includes regional timber, stone, planks, leather, thatch and rope, plus dyed woven cloth, oxidized bronze, bone, ceramic, botanical and emissive surfaces. The kiln, lanterns and crystal use masked emissive texels on the shared material.

The authored near, middle and distant meshes each occupy one opaque primitive. At a distance, lower-detail roof profiles, vessels, foliage and hardware retain their main silhouettes. The three older buildings keep their existing materials. Their distant meshes keep complete shells in screen-importance order. The GLBs include normal and packed AO/roughness/metallic textures. Their filtered mip tails and shared samplers are handled by the same surface pipeline as the rest of the world.

## Rebuild

From the repository root, run the Asset Factory for the asset IDs being revised. The following example rebuilds one service and its mip tails.

```sh
python3 tools/assets/cli.py build city_frontier_forge_a
python3 tools/assets/world_surfaces/bake.py
```

Use the shared two-thread Blender configuration for the production library and the service plate.

```sh
blender -b --factory-startup --offline-mode -t 2 --python-exit-code 1 -P tools/assets/previews/city_workshop.py -- asset_source/environment/explorer_city/explorer_city.blend
blender -b --factory-startup --offline-mode -t 2 --python-exit-code 1 -P tools/assets/previews/city_models.py -- /tmp/explorer-city-views
python3 tools/assets/previews/city_plate.py /tmp/explorer-city-views asset_source/environment/explorer_city/buildings.jpg
```

The shared construction pieces, material swatches and individual building plans live under [the city generators](../../../tools/assets/generators/explorer_city). The established stable, lodge and bank retain [their outpost generators](../../../tools/assets/generators/outpost_kit).
