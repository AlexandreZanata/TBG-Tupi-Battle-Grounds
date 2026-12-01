"""Create the `theropod_light_v1` Game Rig at the new rest pose and bind the skin."""

from generators.sculpt import rigging
from generators.theropod_family import PARENTS


def create(root, bones):
    """One deform-only armature with the family's joint names and hierarchy."""
    return rigging.create(root, bones, PARENTS, "Theropod")


def bind(body, armature, weights):
    """Parent the skin to the rig and write the precomputed weights."""
    rigging.bind(body, armature, weights, PARENTS, "Theropod")
