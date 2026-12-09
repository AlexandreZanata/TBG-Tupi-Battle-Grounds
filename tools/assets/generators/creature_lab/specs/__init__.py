"""Creature Lab anatomical specs, one module per body family.

`generators.creature_lab.species` is the façade that joins them into the
`SPECIES` table; `base` holds the shared spec builders. Every spec is authored
near life size in meters, so the recipe's `length_m` rescales it by about 1.
"""
