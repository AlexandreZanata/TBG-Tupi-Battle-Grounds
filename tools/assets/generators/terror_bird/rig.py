"""Create the `terror_bird_v1` avian Game Rig and bind weights."""

from generators.sculpt import rigging
from generators.terror_bird_family import PARENTS


def create(root, bones):
    return rigging.create(root, bones, PARENTS, "TerrorBird")


def bind(body, armature, weights):
    rigging.bind(body, armature, weights, PARENTS, "TerrorBird")
