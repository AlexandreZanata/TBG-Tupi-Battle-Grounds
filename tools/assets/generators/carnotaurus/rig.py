"""Create the `carnotaurus_heavy_v1` Game Rig and bind skin weights."""

from generators.carnotaurus_family import PARENTS
from generators.sculpt import rigging


def create(root, bones):
    return rigging.create(root, bones, PARENTS, "Carnotaurus")


def bind(body, armature, weights):
    rigging.bind(body, armature, weights, PARENTS, "Carnotaurus")
