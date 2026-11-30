# AF00 — Universal asset contracts

## Dependencies

The P03 contracts, in particular C014, C022 and C026. C011, C012 and C013 are reviewed for compatibility.

## Objective

Write the canonical rules of the Asset Factory before any generator exists, without inventing behavior that no phase implements.

## Contracts

All of [ART-001 to ART-014](../CONTRACTS.md).

## Affected files

`docs/assets/`, `docs/decisions/ADR-0013-asset-factory.md`, and pointers in `docs/ROADMAP.md`, `docs/contracts/INDEX.md` and `docs/ASSET-PIPELINE.md`.

## Work order

1. Audit the repository and the state of P00 to P13.
2. Fix shared conventions: coordinates, units, origin, IDs, names, states.
3. Write the 14 contracts with invariants, limits, compatibility, errors, tests, paths and evidence.
4. Define the orientation fixture with known points instead of assuming the engine conversion.
5. Add the AF track to the roadmap and record dependencies and parallel fronts.

## Tests and scoped verification

Documentation checks under [validation](../../VALIDATION.md): `git diff --check`, relative links, unique invariant IDs and the C026 state vocabulary.

## Acceptance

Fourteen contracts are written, indexed and compatible with the domain contracts, and each states honestly what is implemented.

## Evidence

[Contract review](../evidence/AF00-CONTRACT-REVIEW.md).

## Limitations

ART-001, ART-002, ART-004 and ART-008 stay Draft until their first assets exist. Every number is proposed.

## Next phase

AF02, then AF01.
