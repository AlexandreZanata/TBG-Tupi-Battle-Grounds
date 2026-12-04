"""Compare equivalent native profile captures without inferring missing metrics."""

import csv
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


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write_json(path, document):
    path.write_text(json.dumps(document, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def capture_set(directory):
    manifest = read_json(directory / "manifest.json")
    if manifest["schema_version"] != 1 or not manifest["runs"]:
        raise ValueError(f"unsupported or empty capture manifest in {directory}")
    runs = []
    for entry in manifest["runs"]:
        path = (directory / entry["report"]).resolve()
        if not path.is_relative_to(directory.resolve()):
            raise ValueError("profile report must be inside its capture directory")
        run = read_json(path)
        match = manifest["comparison"]
        if (
            run["build"] != "release"
            or run["vsync"] is not False
            or run["orbit"] is not match["walk"]
            or run["viewport"] != list(map(int, match["resolution"].split("x")))
        ):
            raise ValueError(f"profile does not match its capture manifest in {directory}")
        runs.append(run)
    adapters = [entry["adapter"] for entry in manifest["runs"]]
    if any(adapter != adapters[0] for adapter in adapters):
        raise ValueError(f"renderer adapter or driver changed across runs in {directory}")
    return manifest, runs, adapters[0]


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
    inputs = before["comparison"]
    if inputs != after["comparison"] or before_adapter != after_adapter:
        differing = sorted(
            key
            for key in inputs.keys() | after["comparison"].keys()
            if inputs.get(key) != after["comparison"].get(key)
        )
        if before_adapter != after_adapter:
            differing.append("adapter or driver")
        raise ValueError(f"capture conditions differ: {', '.join(differing)}")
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
