# ADR-0074 — Native NPC spoken dialogue

**Status** — Owner direction and recording approval recorded on 2026-12-10.
The owner approved the 1,760 in-game recordings and designated Zyphra's
open-license GitHub documentation as the rights evidence for the default presets.

## Decision

The owner authorizes local ZONOS3-Mini generation for spoken NPC lines. This
supersedes [ADR-0043](ADR-0043-procedural-audio-pilot.md) for that output alone.
Procedural synthesis continues to own creature calls, ambience and effects.
The project uses documented default speaker embeddings for casting auditions.
Imported clips, personal references and recordings of identifiable people are
outside this cast.

Release the visual refinement in PR #204 together with the NPC dialogue review from
the isolated PR branch when the requested gates are met. Publication of
Origins 0.9.6.1 and local installation are owner requests. Publication of
spoken clips requires an explicit, digest-bound listening decision. The recorded licensing
basis covers the shipped supplier presets and excludes personal references.
Release 0.9.6.1 uses the tag-based GitHub prerelease workflow and an isolated
local installation. The live deployment channel requires a separate compatible
authority rollout under C025.
[Recording approval](../evidence/media/origins-npc-dialogue/owner-voice-approval-0.9.6.1.json)

## Content and authority

- **C014-I01/I02.** Authored service NPCs and farm workers carry optional
  all-or-none gender, age band, temperament and voice profile ID in region
  definitions. Older catalogs without this metadata continue to parse.
  Current authored records and every profile must match before packaging.
- The current Chronicles catalog contains 173 quests. Preserve its established
  `giver` and `turn_in` fields and its structure, objectives and reward source.
  Only the auto-accepted welcome has no giver; its turn-in resident anchors
  its dialogue. Validate every Talk objective against a world resident.
- **C020-I01/I03/I05.** Display and speak using the actual journal state or
  the server's result. The client sends the existing Talk, Accept, Deliver
  and Claim intentions. The authority checks interaction distance and owns
  progress and settlement. The protocol stays at 1.34 and the database at
  migration 1022.
- The optional region fields change the packed content identity at catalog
  revision 34. Database fixtures verify the catalog before admission.
  A deployment must qualify its offline rebind against restored data.

## Native playback and distribution

- A dialogue bus has its own gain in the existing mixer. A single spatial
  line can play, with stop on leaving the speaker, changing topic or locale,
  or pressing Skip. Quest captions follow the selected line even when its
  clip is absent. Proximity captions can be disabled independently.
- The review directory is local and separate from game assets. Both packagers
  verify the distribution index against the authored text and digest-matched
  media. Candidate audio is playable in a debug client using an explicit
  review directory. Release builds only load the approved distribution index.
- Proposed audio budget is 64 MiB of mono Vorbis dialogue, one active line,
  a 12-clip decoded cache and six prewarm requests on a region or locale
  change. Proximity barks use a 42-second shared cooldown and 6 m reach.
- Check the [audio provenance](../audio/PROVENANCE.md) and
  [recording workflow](../../tools/audio/dialogue/README.md) for rights
  status, reproducibility and native QA.
