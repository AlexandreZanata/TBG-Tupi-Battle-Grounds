"""Keep contact timing in authored 30 Hz clips and a portable presentation-side manifest."""

import json
from pathlib import Path
import bpy
from .. import sauropod_colossal_family as sauropod
from .. import theropod_colossal_family as theropod


def markers(asset_id):
    if asset_id == "ancestral_brontosaurus":
        gait = ("hind_l", "fore_r", "hind_r", "fore_l")
        return {
            "Walk": [(foot, 18 * i) for i, foot in enumerate(gait)],
            "FastWalk": [(foot, 13 * i) for i, foot in enumerate(gait)],
            "Stomp": [("impact", sauropod.STOMP_CONTACT_FRAME)],
            "HeavyStomp": [("impact", sauropod.HEAVY_STOMP_CONTACT_FRAME)],
            "TailSweep": [("strike", sauropod.TAIL_SWEEP_CONTACT_FRAME)],
        }
    return {
        "Walk": [("hind_l", 0), ("hind_r", 27)],
        "Run": [("hind_l", 0), ("hind_r", 16)],
        "Charge": [("hind_l", 0), ("hind_r", 14)],
        "Bite": [("bite", theropod.BITE_CONTACT_FRAME)],
        "HeavyBite": [("bite", theropod.HEAVY_BITE_CONTACT_FRAME)],
        "Roar": [("gape", theropod.ROAR_PEAK_FRAME)],
        "TailSweep": [("strike", theropod.TAIL_SWEEP_CONTACT_FRAME)],
    }


def publish(asset_id, out_dir):
    clips = markers(asset_id)
    for clip, labels in clips.items():
        for label, frame in labels:
            bpy.data.actions[clip].pose_markers.new(label).frame = frame
    if out_dir is not None:
        doc = {
            "schema_version": 1,
            "fps": 30,
            "clips": {
                clip: [{"contact": label, "frame": frame} for label, frame in labels]
                for clip, labels in clips.items()
            },
        }
        (Path(out_dir) / "contacts.json").write_text(json.dumps(doc, indent=2) + "\n")
