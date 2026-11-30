# Pilot raptor anatomy: references and stylization

The pilot is a large dromaeosaurid-like mount. Proportions follow published
skeletal reconstructions of *Deinonychus antirrhopus* (Ostrom 1969) and
*Utahraptor ostrommaysi* (Kirkland et al. 1993; Britt et al. 2001
description of the hindlimb) and the general theropod hindlimb
musculature of Hutchinson (2001) and Persons & Currie (2011, caudofemoralis).
Numbers are in `generators/theropod_sr/skeleton.py` and `flesh.py`.

## Followed from the references

| Region | Pilot (at 1.8 m head height) | Basis |
| --- | --- | --- |
| Hip height | 1.12 m (acetabulum) | Large dromaeosaurid hip height of roughly 0.3 of body length |
| Femur : tibia : metatarsus | 0.44 : 0.54 : 0.24 m | Tibia longer than femur, short robust metatarsus |
| Second toe | Raised off the ground with an enlarged sickle claw | Dromaeosaurid digit II |
| Weight-bearing toes | Digits III and IV; digit I small and high | Functionally didactyl foot |
| Thigh | Deep, with the caudofemoralis running into the tail base | Caudofemoralis longus as the main femoral retractor |
| Tail | Long and nearly straight, tapering, about 2.1 m | Stiffened dromaeosaurid tail |
| Arms | Long, folded, three clawed fingers, palms facing inward | Pronation was limited in maniraptorans |
| Chest | Deep ribcage over a lower belly | — |

## Stylization (not a reconstruction claim)

| Change | Why |
| --- | --- |
| Head about 8% larger (`HEAD_STYLE`) and carried higher on an S-neck | Reads as the mount's face from the elevated camera |
| Skin with scales and no feathers | Readability and the project's creature language; dromaeosaurids were feathered |
| Teeth slightly visible through the lip line | Legibility of the bite; the presence of lips in theropods is still debated |
| Thicker neck and thigh masses than lean reconstructions | A riding animal and a stronger silhouette |
| Brow ridges and a slit pupil | Expression at gameplay distance |
| Mouth line kept slightly open (1.5 cm) at rest | The jaw opens without stretching the closed lips |

## Joints and IDs

The rig keeps every `theropod_light_v1` joint name and parent. The rest
positions change with the new anatomy, so the generator is template
`theropod_light_pilot_v2` ([ADR-0022](../decisions/ADR-0022-stylized-realism.md)).
The `raptor_forest` asset ID, the registry animation states (`idle`,
`walk`, `attack`), the clip names and lengths, the 1.4 m/s walk reference
and the bite contact frame are unchanged. The pilot template declares no
sockets yet; AF07 adds the saddle.
