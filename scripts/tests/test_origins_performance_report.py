"""Contract tests for the native performance comparison: it must reject captures that do not
match their manifest instead of averaging them into a comparison.

Run with `python3 -m pytest scripts/tests`.
"""

import copy
import json
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import origins_performance_report as report

DURATION = 2
WARMUP = 1
POSITION = [100.0, 200.0]


def comparison(**changes):
    base = {
        "scenario": {"id": "explorer-city", "region": "capital", "position_cm": POSITION},
        "host": {"platform": "test", "cpu": "test", "logical_cpu_count": 8},
        "presentation": "sway-headless-vulkan-144hz",
        "preset": "High",
        "resolution": "1920x1080",
        "duration": DURATION,
        "warmup": WARMUP,
        "walk": False,
        "audio": "muted",
        "capture_mode": "capacity",
    }
    return {**base, **changes}


def session(**changes):
    base = {
        "frames": 400,
        "connected_frames": 400,
        "disconnects": 0,
        "region_keys": ["capital"],
        "region_changes": 0,
        "missing_local_frames": 0,
        "route": {
            "start_cm": POSITION,
            "end_cm": POSITION,
            "travelled_cm": 0.0,
            "max_displacement_cm": 0.0,
            "observed_seconds": 1,
            "moving_seconds": 0,
        },
    }
    return {**base, **changes}


def run_report(seed, **changes):
    """One valid current-format (version 3) report; `seed` keeps rounds independent."""
    samples = [round(5.0 + ((index * 7 + seed * 31) % 997) * 0.0001, 4) for index in range(400)]
    base = {
        "report_version": 3,
        "build": "release",
        "finished_unix_seconds": 1_700_000_000 + seed * 100,
        "vsync": False,
        "orbit": False,
        "capture_mode": "capacity",
        "viewport": [1920, 1080],
        "graphics": {"preset": "High", "configuration": {"render_scale": 1.0}},
        "display": {"preferences": {}, "frame_limit_fps": None},
        "capture": {
            "warmup_seconds": WARMUP,
            "requested_seconds": DURATION,
            "frame_samples_discarded": 0,
        },
        "session": session(),
        "entities": 8000 + seed,
        "mesh_entities": 5000,
        "frame_ms_samples": samples,
    }
    return {**base, **changes}


def legacy_report(seed):
    run = run_report(seed)
    for key in ("report_version", "graphics", "capture", "session", "display", "capture_mode"):
        del run[key]
    del run["finished_unix_seconds"]
    return run


def write_set(directory, runs, **match_changes):
    directory.mkdir(parents=True)
    entries = []
    for index, run in enumerate(runs, 1):
        name = f"run-{index:02}.json"
        (directory / name).write_text(json.dumps(run), encoding="utf-8")
        entries.append(
            {
                "report": name,
                "presentation": "accelerated",
                "adapter": {"name": "GPU", "driver": "1", "driver_info": "x", "backend": "Vulkan"},
            }
        )
    manifest = {
        "schema_version": 1,
        "comparison": comparison(**match_changes),
        "revision": "abc1234",
        "client_sha256": "0" * 64,
        "runs": entries,
    }
    (directory / "manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
    return directory


def pair(tmp_path, baseline, candidate, **match_changes):
    return (
        write_set(tmp_path / "baseline", baseline, **match_changes),
        write_set(tmp_path / "candidate", candidate, **match_changes),
    )


def three(**changes):
    return lambda offset: [run_report(offset + index, **changes) for index in range(3)]


def test_valid_pair_is_compared_and_states_nothing_unverified(tmp_path):
    baseline, candidate = pair(tmp_path, three()(0), three()(10))
    report.compare(baseline, candidate, tmp_path / "out")
    result = json.loads((tmp_path / "out" / "comparison.json").read_text())
    assert result["unverified"] == []
    assert result["conditions"]["capture_mode"] == "capacity"
    assert {row["metric"] for row in result["metrics"]} >= {"Mean FPS", "1% low FPS"}


@pytest.mark.parametrize(
    ("changes", "message"),
    [
        ({"graphics": {"preset": "Low", "configuration": {"render_scale": 1.0}}}, "preset"),
        (
            {"capture": {"warmup_seconds": 9, "requested_seconds": DURATION}},
            "warm-up differs",
        ),
        (
            {"capture": {"warmup_seconds": WARMUP, "requested_seconds": 30}},
            "duration differs",
        ),
        ({"build": "debug"}, "release"),
        ({"vsync": True}, "VSync or a frame limit"),
        ({"orbit": True}, "route differs"),
        ({"viewport": [1280, 720]}, "viewport"),
        ({"report_version": 9}, "unsupported report_version"),
    ],
)
def test_a_report_that_disagrees_with_its_manifest_is_rejected(tmp_path, changes, message):
    runs = three()(0)
    runs[1] = run_report(1, **changes)
    directory = write_set(tmp_path / "baseline", runs)
    with pytest.raises(ValueError, match=message):
        report.capture_set(directory)


def test_the_same_report_listed_as_three_rounds_is_rejected(tmp_path):
    directory = write_set(tmp_path / "baseline", three()(0))
    manifest = json.loads((directory / "manifest.json").read_text())
    for entry in manifest["runs"]:
        entry["report"] = "run-01.json"
    (directory / "manifest.json").write_text(json.dumps(manifest))
    with pytest.raises(ValueError, match="more than one round"):
        report.capture_set(directory)


def test_a_copied_capture_saved_as_three_rounds_is_rejected(tmp_path):
    only = run_report(5)
    directory = write_set(tmp_path / "baseline", [only, copy.deepcopy(only), copy.deepcopy(only)])
    with pytest.raises(ValueError, match="independent"):
        report.capture_set(directory)


def test_rounds_with_the_same_samples_under_edited_metadata_are_rejected(tmp_path):
    first = run_report(5)
    second = run_report(6)
    second["frame_ms_samples"] = list(first["frame_ms_samples"])
    directory = write_set(tmp_path / "baseline", [first, second])
    with pytest.raises(ValueError, match="frame samples"):
        report.capture_set(directory)


def test_a_candidate_built_from_baseline_reports_is_rejected(tmp_path):
    baseline = three()(0)
    baseline_dir, candidate_dir = pair(tmp_path, baseline, copy.deepcopy(baseline))
    for index, run in enumerate(three()(0), 1):
        # Distinct finish times keep the per-set checks quiet; the samples are still shared.
        run["finished_unix_seconds"] += 7_000
        (candidate_dir / f"run-{index:02}.json").write_text(json.dumps(run))
    with pytest.raises(ValueError, match="share a capture"):
        report.compare(baseline_dir, candidate_dir, tmp_path / "out")


def test_legacy_reports_are_accepted_but_the_gaps_are_stated(tmp_path):
    legacy = [legacy_report(index) for index in range(3)]
    baseline = write_set(tmp_path / "baseline", legacy, warmup=5)
    candidate = write_set(
        tmp_path / "candidate", [legacy_report(10 + i) for i in range(3)], warmup=5
    )
    report.compare(baseline, candidate, tmp_path / "out")
    result = json.loads((tmp_path / "out" / "comparison.json").read_text())
    assert any("legacy" in gap for gap in result["unverified"])
    assert any("session" in gap for gap in result["unverified"])


def test_a_legacy_report_cannot_satisfy_a_longer_warmup(tmp_path):
    directory = write_set(
        tmp_path / "baseline", [legacy_report(index) for index in range(3)], warmup=15
    )
    with pytest.raises(ValueError, match="five seconds"):
        report.capture_set(directory)


def walking_route(moving, observed=10, displacement=800.0):
    return {
        "start_cm": POSITION,
        "end_cm": [POSITION[0] + displacement, POSITION[1]],
        "travelled_cm": displacement * 3,
        "max_displacement_cm": displacement,
        "observed_seconds": observed,
        "moving_seconds": moving,
    }


@pytest.mark.parametrize(
    ("walk", "observed", "message"),
    [
        (False, session(disconnects=1, connected_frames=300), "session was lost"),
        (False, session(missing_local_frames=4), "missing from the server view"),
        (False, session(region_keys=["capital", "outer-forest"], region_changes=1), "region"),
        (False, session(region_keys=["outer-forest"]), "region"),
        (False, session(route={**session()["route"], "start_cm": [9000.0, 9000.0]}), "fixture"),
        (False, session(route=walking_route(10)), "stationary capture"),
        (True, session(route=walking_route(3)), "route stalled"),
        (True, session(route=walking_route(10, displacement=50.0)), "never left"),
        (False, None, "no session observations"),
    ],
)
def test_the_observed_session_must_match_the_requested_scenario(tmp_path, walk, observed, message):
    run = run_report(1, orbit=walk, session=observed)
    directory = write_set(tmp_path / "baseline", [run], walk=walk)
    with pytest.raises(ValueError, match=message):
        report.capture_set(directory)


def test_a_walk_that_really_moved_is_accepted(tmp_path):
    runs = [run_report(i, orbit=True, session=session(route=walking_route(9))) for i in range(3)]
    manifest, loaded, _ = report.capture_set(write_set(tmp_path / "baseline", runs, walk=True))
    assert len(loaded) == 3
    assert manifest["comparison"]["walk"] is True


def presented(seed, limit, vsync, fps_samples=None):
    changes = {
        "capture_mode": "presented",
        "vsync": vsync,
        "display": {"preferences": {}, "frame_limit_fps": limit},
    }
    if fps_samples is not None:
        changes["frame_ms_samples"] = [
            round(fps_samples + ((index * 7 + seed * 31) % 997) * 0.0001, 4) for index in range(400)
        ]
    return run_report(seed, **changes)


def test_a_presented_capture_keeps_its_vsync_and_frame_limit(tmp_path):
    runs = [presented(i, 60, True, fps_samples=16.6) for i in range(3)]
    directory = write_set(
        tmp_path / "baseline", runs, capture_mode="presented", vsync="on", frame_limit=60
    )
    manifest, loaded, _ = report.capture_set(directory)
    assert manifest["comparison"]["capture_mode"] == "presented"
    assert len(loaded) == 3


@pytest.mark.parametrize(
    ("run", "message"),
    [
        (presented(1, 120, True, fps_samples=16.6), "frame limit differs"),
        (presented(1, 60, False, fps_samples=16.6), "VSync differs"),
        (presented(1, 60, True, fps_samples=5.0), "not applied"),
        (run_report(1), "does not prove a presented capture"),
    ],
)
def test_a_presented_capture_rejects_pacing_that_was_not_applied(tmp_path, run, message):
    directory = write_set(
        tmp_path / "baseline", [run], capture_mode="presented", vsync="on", frame_limit=60
    )
    with pytest.raises(ValueError, match=message):
        report.capture_set(directory)


def test_software_presentation_is_rejected_without_the_diagnostic_flag(tmp_path):
    baseline, candidate = pair(tmp_path, three()(0), three()(10))
    manifest = json.loads((candidate / "manifest.json").read_text())
    for entry in manifest["runs"]:
        entry["presentation"] = "software"
    (candidate / "manifest.json").write_text(json.dumps(manifest))
    with pytest.raises(ValueError, match="software or unconfirmed"):
        report.compare(baseline, candidate, tmp_path / "out")
    report.compare(baseline, candidate, tmp_path / "diagnostic", diagnostic=True)
