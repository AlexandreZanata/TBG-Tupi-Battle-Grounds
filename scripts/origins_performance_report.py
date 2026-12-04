"""Compare equivalent native profile captures without inferring missing metrics."""

import csv
import hashlib
import json
import math
from statistics import mean, median

ASSET_FIELDS = {
    "ECS entities": ("entities",),
    "Mesh entities": ("mesh_entities",),
    "Material instances": ("mesh_materials", "extracted_instances"),
    "GPU image descriptor bytes": ("gpu_image_assets", "descriptor_bytes"),
    "Process RSS at report (bytes)": ("process_memory", "resident_at_report_bytes"),
}


# A legacy client has no report_version and always warms up for five seconds.
LEGACY_WARMUP_SECONDS = 5
SUPPORTED_REPORT_VERSIONS = (1, 2, 3)
# The online client reports its session from version 3 on.
SESSION_REPORT_VERSION = 3
# A walking capture must really move, a stationary one must stay put, and both must start
# near the fixture position. These bound the server-confirmed route the client observed.
WALK_MIN_MOVING_FRACTION = 0.8
WALK_MIN_DISPLACEMENT_CM = 300
STATIONARY_MAX_DISPLACEMENT_CM = 200
START_TOLERANCE_CM = 1000
# A frame cap that was applied cannot be exceeded by more than timer noise.
FRAME_LIMIT_TOLERANCE = 1.05


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path, document):
    path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def normalized(comparison):
    """Manifests written before capture modes existed measured capacity."""
    return {"capture_mode": "capacity", **comparison}


def digest(value):
    text = json.dumps(value, sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def session_problems(session, match):
    """Judge the session the client observed against what the fixture promised."""
    if not isinstance(session, dict) or not isinstance(session.get("route"), dict):
        return ["the client recorded no session observations"]
    problems = []
    frames = session.get("frames")
    if type(frames) is not int or frames <= 0:
        return ["the client observed no frame during the recording"]
    if session.get("disconnects") != 0 or session.get("connected_frames") != frames:
        problems.append("the session was lost during the capture")
    if session.get("missing_local_frames") != 0:
        problems.append("the local player was missing from the server view")
    expected = [match["scenario"]["region"]]
    if session.get("region_keys") != expected or session.get("region_changes") != 0:
        problems.append(f"the session left or never entered region {expected[0]}")
    route = session["route"]
    start = route.get("start_cm")
    target = match["scenario"]["position_cm"]
    if (
        not isinstance(start, list)
        or len(start) != 2
        or math.dist(start, target) > START_TOLERANCE_CM
    ):
        problems.append("the avatar did not start at the fixture position")
    displacement = route.get("max_displacement_cm", math.inf)
    if match["walk"]:
        observed, moving = route.get("observed_seconds", 0), route.get("moving_seconds", 0)
        if not observed or moving / observed < WALK_MIN_MOVING_FRACTION:
            problems.append("the scripted route stalled instead of walking")
        if displacement < WALK_MIN_DISPLACEMENT_CM:
            problems.append("the avatar never left its starting point")
    elif displacement > STATIONARY_MAX_DISPLACEMENT_CM:
        problems.append("the avatar moved during a stationary capture")
    return problems


def run_problems(run, match):
    """Every way one raw report can disagree with the manifest that lists it."""
    problems = []
    version = run.get("report_version", 1)
    if version not in SUPPORTED_REPORT_VERSIONS:
        return [f"unsupported report_version {version!r}"]
    if run.get("build") != "release":
        problems.append("not a release build")
    if run.get("orbit") is not match["walk"]:
        problems.append("the route differs from the manifest")
    if run.get("viewport") != list(map(int, match["resolution"].split("x"))):
        problems.append("the viewport differs from the manifest")
    display = run.get("display") if isinstance(run.get("display"), dict) else {}
    if match["capture_mode"] == "capacity":
        if run.get("vsync") is not False or display.get("frame_limit_fps") is not None:
            problems.append("VSync or a frame limit was active in a capacity capture")
        if version >= 3 and run.get("capture_mode") != "capacity":
            problems.append("the report is not a capacity capture")
    elif version < 3 or run.get("capture_mode") != "presented":
        problems.append("the report does not prove a presented capture")
    else:
        if run.get("vsync") is not (match.get("vsync") == "on"):
            problems.append("VSync differs from the manifest")
        if display.get("frame_limit_fps") != match.get("frame_limit"):
            problems.append("the frame limit differs from the manifest")
    if version == 1:
        if match["warmup"] != LEGACY_WARMUP_SECONDS:
            problems.append("a legacy report always warms up for five seconds")
    else:
        graphics = run.get("graphics") if isinstance(run.get("graphics"), dict) else {}
        capture = run.get("capture") if isinstance(run.get("capture"), dict) else {}
        if graphics.get("preset") != match["preset"]:
            problems.append(f"preset {graphics.get('preset')!r} differs from {match['preset']!r}")
        if capture.get("warmup_seconds") != match["warmup"]:
            problems.append("the warm-up differs from the manifest")
        if capture.get("requested_seconds") != match["duration"]:
            problems.append("the duration differs from the manifest")
    if version >= SESSION_REPORT_VERSION:
        problems += session_problems(run.get("session"), match)
    return problems


def pacing_problems(run, match):
    """A frame limit that was recorded as active must show in the measured frame rate."""
    limit = match.get("frame_limit")
    samples = run.get("frame_ms_samples")
    if match["capture_mode"] != "presented" or not limit or not samples:
        return []
    if any(type(value) not in (int, float) or value <= 0 for value in samples):
        return []
    if 1000 / mean(samples) > limit * FRAME_LIMIT_TOLERANCE:
        return [f"the {limit} FPS limit was not applied to the measured frame rate"]
    return []


def capture_set(directory):
    manifest = read_json(directory / "manifest.json")
    if manifest["schema_version"] != 1 or not manifest["runs"]:
        raise ValueError(f"unsupported or empty capture manifest in {directory}")
    match = normalized(manifest["comparison"])
    runs, paths, identities = [], set(), {}
    for entry in manifest["runs"]:
        path = (directory / entry["report"]).resolve()
        if not path.is_relative_to(directory.resolve()):
            raise ValueError("profile report must be inside its capture directory")
        if path in paths:
            raise ValueError(f"{path.name} is listed as more than one round in {directory}")
        paths.add(path)
        run = read_json(path)
        problems = run_problems(run, match) + pacing_problems(run, match)
        if problems:
            raise ValueError(
                f"profile {entry['report']} does not match its capture manifest in "
                f"{directory}: {'; '.join(problems)}"
            )
        for kind, identity in (
            ("report", digest(run)),
            (
                "frame samples",
                digest(run["frame_ms_samples"]) if run.get("frame_ms_samples") else None,
            ),
            ("finish time", run.get("finished_unix_seconds")),
        ):
            if identity is None:
                continue
            if (kind, identity) in identities:
                raise ValueError(
                    f"{entry['report']} repeats the {kind} of {identities[kind, identity]}: "
                    "rounds must be independent captures"
                )
            identities[kind, identity] = entry["report"]
        runs.append(run)
    adapters = [entry["adapter"] for entry in manifest["runs"]]
    if any(adapter != adapters[0] for adapter in adapters):
        raise ValueError(f"renderer adapter or driver changed across runs in {directory}")
    return manifest, runs, adapters[0]


def unverified(runs):
    """Facts an older report format could not prove, so the comparison states them."""
    gaps = set()
    for run in runs:
        version = run.get("report_version", 1)
        if version < 2:
            gaps.add("preset and capture settings are not recorded by legacy reports")
        if version < SESSION_REPORT_VERSION:
            gaps.add("session, region and route are not observed by this report format")
    return sorted(gaps)


def measured(report, path):
    value = report
    for name in path:
        if not isinstance(value, dict):
            return None
        value = value.get(name)
    return value if type(value) in (int, float) and math.isfinite(value) else None


def timing(run, duration):
    samples = sorted(run["frame_ms_samples"])
    if not samples or any(
        type(sample) not in (int, float) or sample <= 0 or not math.isfinite(sample)
        for sample in samples
    ):
        raise ValueError("frame samples must be finite positive times")
    if run.get("capture", {}).get("frame_samples_discarded", 0) != 0 or sum(
        samples
    ) / 1000 < duration - max(0.5, duration * 0.01):
        raise ValueError("captured frame buffer did not cover the full recording")
    count = len(samples)
    result = {"Mean FPS": 1000 / mean(samples)}
    for percent, key in (
        (0.50, "Frame time p50 (ms)"),
        (0.95, "Frame time p95 (ms)"),
        (0.99, "Frame time p99 (ms)"),
        (0.999, "Frame time p99.9 (ms)"),
    ):
        result[key] = samples[math.ceil(count * percent) - 1]
    for slow, key in ((100, "1% low FPS"), (1000, "0.1% low FPS")):
        result[key] = 1000 / mean(samples[-max(1, count // slow) :])
    return result


def metrics(run, duration, diagnostic):
    result = {name: measured(run, path) for name, path in ASSET_FIELDS.items()}
    if not diagnostic:
        result.update(timing(run, duration))
    return {name: value for name, value in result.items() if value is not None}


def summary(values):
    return {"median": median(values), "min": min(values), "max": max(values), "samples": values}


def paired_metrics(baseline, candidate, inputs, diagnostic):
    runs = [metrics(run, inputs["duration"], diagnostic) for run in baseline + candidate]
    names = sorted(set.intersection(*(set(run) for run in runs)))
    result = []
    for name in names:
        before = summary([run[name] for run in runs[: len(baseline)]])
        after = summary([run[name] for run in runs[len(baseline) :]])
        result.append(
            {
                "metric": name,
                "baseline": before,
                "candidate": after,
                "delta": after["median"] - before["median"],
            }
        )
    return result


def compare(baseline_dir, candidate_dir, out, diagnostic=False):
    before, baseline, before_adapter = capture_set(baseline_dir)
    after, candidate, after_adapter = capture_set(candidate_dir)
    inputs, candidate_inputs = normalized(before["comparison"]), normalized(after["comparison"])
    if inputs != candidate_inputs or before_adapter != after_adapter:
        differing = sorted(
            key
            for key in inputs.keys() | candidate_inputs.keys()
            if inputs.get(key) != candidate_inputs.get(key)
        )
        if before_adapter != after_adapter:
            differing.append("adapter or driver")
        raise ValueError(f"capture conditions differ: {', '.join(differing)}")
    reused = {digest(run) for run in baseline} & {digest(run) for run in candidate}
    reused |= {
        digest(run["frame_ms_samples"]) for run in baseline if run.get("frame_ms_samples")
    } & {digest(run["frame_ms_samples"]) for run in candidate if run.get("frame_ms_samples")}
    if reused:
        raise ValueError("baseline and candidate share a capture: rounds must be independent")
    gaps = unverified(baseline + candidate)
    displays = {run["presentation"] for run in before["runs"] + after["runs"]}
    if not diagnostic and displays != {"accelerated"}:
        raise ValueError(
            "software or unconfirmed presentation. Use --diagnostic for asset and ECS only"
        )
    rows = paired_metrics(baseline, candidate, inputs, diagnostic)
    if not rows:
        raise ValueError("the captures have no common measurements")
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    heading = "Graphics diagnostics" if diagnostic else "Native performance comparison"
    scope = (
        "Asset and ECS counters only. Frame rates and timings are excluded."
        if diagnostic
        else "Paired conditions. Values are medians across runs."
    )
    write_json(
        out / "comparison.json",
        {
            "scope": scope,
            "conditions": inputs,
            "adapter": before_adapter,
            "presentations": sorted(displays),
            "unverified": gaps,
            "baseline": {"revision": before["revision"], "runs": len(baseline)},
            "candidate": {"revision": after["revision"], "runs": len(candidate)},
            "metrics": rows,
        },
    )
    lines = [
        f"# {heading}",
        "",
        scope,
        "",
        f"Scenario `{inputs['scenario']['id']}` at {inputs['resolution']} on {inputs['preset']}.",
        f"Baseline has {len(baseline)} run(s) and candidate has {len(candidate)} run(s).",
        "",
        *([f"Not verifiable from these reports: {'; '.join(gaps)}.", ""] if gaps else []),
        "| Metric | Baseline median (min–max) | Candidate median (min–max) | Delta |",
        "| --- | ---: | ---: | ---: |",
    ]
    with (out / "comparison.csv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream)
        writer.writerow(
            [
                "metric",
                "baseline_median",
                "baseline_min",
                "baseline_max",
                "candidate_median",
                "candidate_min",
                "candidate_max",
                "delta",
            ]
        )
        for row in rows:
            values = [
                row[side][part]
                for side in ("baseline", "candidate")
                for part in ("median", "min", "max")
            ]
            writer.writerow([row["metric"], *values, row["delta"]])
            a, alo, ahi, b, blo, bhi = values
            lines.append(
                f"| {row['metric']} | {a:,.2f} ({alo:,.2f}–{ahi:,.2f}) | "
                f"{b:,.2f} ({blo:,.2f}–{bhi:,.2f}) | {row['delta']:+,.2f} |"
            )
    (out / "comparison.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
