"""Encode the Blender motion-study frames with their matching original creature sounds."""

import argparse
import subprocess
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[3]
AUDIO = ROOT / "assets/audio/sfx/creatures"
SPECIES = ("ancestral_brontosaurus", "tyrannosaurus_rex")
NAMES = ("Ancestral Brontosaurus", "Tyrannosaurus rex")
# Each twelve-sample shot lasts 1.5 seconds in the comparative reel. Impact
# offsets below are normalized from the authored clip's contact markers.
SHOTS = [
    ("Breathing", "breath_01", 0.0),
    ("Idle", "breath_01", 0.0),
    ("Walk", "step_01", 0.0),
    ("Walk", "step_01", 0.0),
    ("Turn left", "step_02", 0.12),
    ("Turn right", "step_02", 0.12),
    ("Grazing", "graze_01", 0.18),
    ("Scenting", "breath_02", 0.14),
    ("Heavy stomp", "attack_02", 1.5 * 26 / 66),
    ("Bite", "attack_01", 1.5 * 10 / 30),
    ("Tail sweep", "attack_01", 1.5 * 16 / 50),
    ("Roar", "call_01", 0.13),
    ("Collapse", "bodyfall_01", 0.86),
    ("Collapse", "bodyfall_01", 0.92),
]


def encode(frames, output):
    width, height = Image.open(frames / "000.png").size
    command = [
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "error",
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        f"{width}x{height}",
        "-framerate",
        "8",
        "-i",
        "pipe:0",
    ]
    filters = []
    for idx, (_, event, offset) in enumerate(SHOTS):
        path = AUDIO / f"{SPECIES[idx % 2]}_{event}.ogg"
        command.extend(["-i", str(path)])
        duration = 1.49 - offset
        delay = round(1000 * (idx * 1.5 + offset))
        filters.append(
            f"[{idx + 1}:a]atrim=duration={duration:.3f},afade=t=out:"
            f"st={max(0, duration - 0.18):.3f}:d=0.18,adelay={delay}:all=1[a{idx}]"
        )
    mixed = "".join(f"[a{i}]" for i in range(len(SHOTS)))
    filters.append(
        mixed + f"amix=inputs={len(SHOTS)}:normalize=0:dropout_transition=0,apad[audio]"
    )
    command.extend(
        [
            "-filter_complex",
            ";".join(filters),
            "-map",
            "0:v",
            "-map",
            "[audio]",
            "-t",
            "21",
            "-r",
            "24",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-crf",
            "20",
            "-preset",
            "fast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "96k",
            "-movflags",
            "+faststart",
            str(output),
        ]
    )
    font = ImageFont.truetype("DejaVuSans.ttf", 16)
    title = ImageFont.truetype("DejaVuSans-Bold.ttf", 16)
    with subprocess.Popen(command, stdin=subprocess.PIPE) as process:
        for idx in range(len(SHOTS) * 12):
            frame = Image.open(frames / f"{idx:03}.png").convert("RGB")
            label = SHOTS[idx // 12][0]
            species = NAMES[(idx // 12) % 2]
            draw = ImageDraw.Draw(frame, "RGBA")
            text_width = title.getlength(species) + font.getlength(label) + 35
            draw.rounded_rectangle(
                (15, height - 39, 17 + text_width, height - 12),
                radius=3,
                fill=(22, 30, 24, 200),
            )
            draw.text((23, height - 35), species, font=title, fill=(239, 236, 217))
            draw.text(
                (33 + title.getlength(species), height - 35),
                label,
                font=font,
                fill=(211, 210, 187),
            )
            process.stdin.write(frame.tobytes())
        process.stdin.close()
        if process.wait() != 0:
            raise RuntimeError("ffmpeg could not encode the titan reel")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("frames", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    encode(args.frames, args.output)
