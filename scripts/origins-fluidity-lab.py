#!/usr/bin/env python3
"""Fluidity lab: frame pacing, prediction and presented motion of one native client.

    origins-fluidity-lab.py run --repo DIR --client BIN --server BIN --out DIR [--scenario explorer-city]
        [--loadtest BIN --crowd 25] [--delay 25 --jitter 30] [--seconds 30] [--walk]
        [--detail Ultra] [--size 1920x1080] [--sway-root DIR] [--env KEY=VALUE ...]
        [--beside COMMAND]
    origins-fluidity-lab.py report RUN_DIR... [--json [--region-epochs]]

`run` starts a disposable loopback PostgreSQL, migrates it, issues development credentials,
seeds the world clock and every character's position, serves the authority, optionally adds
loadtest bots and a loopback relay that delays and bunches traffic, and records one client
profile with `TBG_FRAME_TIMELINE` on a private GPU-presented Sway output. `report` reads the
timeline and renderer diagnostics: frame-time percentiles, low FPS, render scopes, hitch counts,
snapshot cadence, prediction corrections and presented speed. Nothing touches public
services or the desktop session. Compare builds in interleaved runs: the host is shared. The
`load` and `vram` columns show a run that shared the CPU or the GPU with another job.
With `--json`, an optional Mesa Vulkan overlay `vulkan.csv` beside the run is also summarized.
With `--region-epochs`, include a four-second pacing window per observed region epoch change.
Reports match the ordered profile window to the frame timeline before attributing motion.
Historical timeline-only captures retain an estimated window labeled in the output.
"""

import argparse
import csv
import fcntl
import http.client
import itertools
import json
import math
import os
import re
import shlex
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time
from bisect import bisect_left, bisect_right
from contextlib import contextmanager
from pathlib import Path

from origins_remote_motion import IDENTIFIERS, summarize_player_motion

RELAY = Path(__file__).with_name("origins-net-delay.py")
VULKAN_API_COUNTERS = (
    "submit", "acquire", "draw", "draw_indexed", "draw_indirect", "draw_indexed_indirect",
    "draw_indirect_count", "draw_indexed_indirect_count", "dispatch", "dispatch_indirect",
)
VULKAN_API_TIMINGS = {
    "acquire": "acquire_timing(us)",
    "present": "present_timing(us)",
}
REGION_WINDOW_SECONDS = 2.0
# The native profile rounds frame durations to 0.01 ms and timeline durations to 0.001 ms.
FRAME_MATCH_MS = 0.00551
# The timeline rounds elapsed time to 0.00001 s. Compare interval lengths in milliseconds.
TIMELINE_CLOCK_MS = 0.012
PROFILE_READY_S = 0.0051
PROFILE_CLOCK_S = 0.0001
PROFILE_WARMUP_S = 5.0
PROFILE_WINDOW_FRAMES = 28_800
SCENARIOS = {
    "explorer-city": ("capital", 36_000_000, "0200000000000000", None),
    "outer-forest": ("outer-forest", 39_600_000, "0300000000000000", None),
    "river-basin": ("river-basin", 36_000_000, "0300000000000000", (-1710, 2500)),
    "ancient-highlands": ("ancient-highlands", 57_600_000, "0300000000000000", None),
    "city-night": ("capital", 73_800_000, "a36b010000000000", (-20, 4390)),
    "basin-storm": ("river-basin", 54_000_000, "0700000000000000", (4250, 2210)),
}
SETTINGS = {
    "language": "EnUs",
    "appearance": "frontier_soldier",
    "detail": "Ultra",
    "detail_auto": False,
    "auto_adapter": "NVIDIA GeForce RTX 4060 Laptop GPU",
    "passage_energy": True,
    "camera": {
        "mode": "ThirdPerson",
        "horizontal_fov_deg": 85.0,
        "sensitivity_deg": 0.115,
        "pitch_down_deg": 73.0,
        "pitch_up_deg": 76.0,
        "smoothing_ms": 15.0,
        "secondary_motion": 0.18,
        "stabilization": 0.78,
        "transition_ms": 240.0,
    },
    "muted": True,
}


def clean_env():
    drop = {"DOCKER_HOST", "DOCKER_CONTEXT", "RUST_LOG", "WGPU_ADAPTER_NAME"}
    return {
        k: v
        for k, v in os.environ.items()
        if not k.startswith(("TBG_", "WGPU_")) and k not in drop
    }


def read_json(path):
    return json.loads(Path(path).read_text())


def write_json(path, value):
    Path(path).write_text(json.dumps(value, indent=1) + "\n")


def scenario(content, key):
    region, clock, seed, position = SCENARIOS[key]
    if position is None:
        source = read_json(Path(content) / "regions" / f"{region}.json")
        pad = next(p for p in source["spawn_pads"] if p["id"] == source["default_spawn_pad"])
        b = pad["bounds"]
        position = tuple((b[f"min_{a}_cm"] + b[f"max_{a}_cm"]) // 2 for a in "xz")
    return {"id": key, "region": region, "clock_ms": clock, "seed": seed, "position": position}


def arguments():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest="action", required=True)
    run = sub.add_parser("run")
    for name in ("client", "server", "out"):
        run.add_argument(f"--{name}", required=True, type=Path)
    run.add_argument("--loadtest", type=Path)
    run.add_argument("--repo", type=Path, required=True)
    run.add_argument("--scenario", choices=tuple(SCENARIOS), default="explorer-city")
    run.add_argument("--position", help="override X,Z in cm")
    run.add_argument("--detail", default="Ultra")
    run.add_argument("--size", default="1920x1080", choices=("1920x1080", "1280x720"))
    run.add_argument("--crowd", type=int, default=0)
    run.add_argument("--seconds", type=int, default=30)
    run.add_argument("--walk", action="store_true")
    run.add_argument("--still", action="store_true", help="freeze gameplay and save still.png")
    run.add_argument("--farm", action="store_true")
    run.add_argument("--env", action="append", default=[])
    run.add_argument("--beside", help="command run on the private display while the client runs, "
                     "such as an input script; TBG_LAB_OUT names the run folder")
    run.add_argument("--delay", type=float, default=0, help="one-way ms through a loopback relay")
    run.add_argument("--jitter", type=float, default=0, help="extra uniform one-way ms")
    run.add_argument("--sway-root", type=Path, help="prefix with bin/sway and its libraries")
    report = sub.add_parser("report")
    report.add_argument("runs", nargs="+", type=Path)
    report.add_argument("--json", action="store_true")
    report.add_argument("--region-epochs", action="store_true",
                        help="include pacing around authoritative region epoch changes in --json")
    options = cli.parse_args()
    if options.action == "run" and options.still and (options.walk or options.farm):
        run.error("--still freezes gameplay and cannot be combined with --walk or --farm")
    if options.action == "report" and options.region_epochs and not options.json:
        report.error("--region-epochs requires --json")
    return options


def run(options):
    out = options.out.resolve()
    repo = options.repo.resolve(strict=True)
    scene = scenario(repo / "content", options.scenario)
    if options.position:
        scene["position"] = tuple(int(v) for v in options.position.split(","))
    plan = {
        "client": str(options.client.resolve(strict=True)),
        "server": str(options.server.resolve(strict=True)),
        "loadtest": str(options.loadtest.resolve(strict=True)) if options.loadtest else None,
        "repo": str(repo),
        "scenario": scene,
        "detail": options.detail,
        "size": options.size,
        "crowd": options.crowd,
        "seconds": options.seconds,
        "walk": options.walk,
        "still": options.still,
        "farm": options.farm,
        "env": dict(item.split("=", 1) for item in options.env),
        "beside": options.beside,
        "sway_root": str(options.sway_root.resolve(strict=True)) if options.sway_root else None,
        "delay": options.delay,
        "jitter": options.jitter,
        "out": str(out),
    }
    out.mkdir(parents=True, exist_ok=False)
    lock = open(f"/tmp/tbg-gpu-capture-{os.getuid()}.lock", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        print("GPU capture lock is busy", file=sys.stderr)
        out.rmdir()
        sys.exit(75)
    write_json(out / "plan.json", plan)
    subprocess.run(
        [repo / "scripts" / "origins-db-fixture.sh", sys.executable, __file__, "_fixture", out / "plan.json"],
        check=True,
        cwd=repo,
        env=clean_env(),
        pass_fds=(),
    )


def ports():
    with socket.socket() as a, socket.socket() as b:
        a.bind(("127.0.0.1", 0))
        b.bind(("127.0.0.1", 0))
        return a.getsockname()[1], b.getsockname()[1]


def seed_world(plan, container, characters):
    scene = plan["scenario"]
    x, z = scene["position"]
    query = """
BEGIN;
WITH anchor AS (SELECT (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint AS clock_ms)
UPDATE tbg_origins.world_climate
SET clock_epoch_utc_ms = anchor.clock_ms, world_epoch_utc_ms = anchor.clock_ms,
    clock_phase_virtual_ms = :'phase'::bigint, climate_seed = decode(:'seed', 'hex')
FROM anchor
WHERE world_id = 1;
UPDATE tbg_origins.character_locations
SET region_id = (SELECT region_id FROM tbg_origins.regions
                 WHERE world_id = 1 AND region_content_id = :'region'),
    x_cm = :'x'::integer, z_cm = :'z'::integer
WHERE world_id = 1;
COMMIT;
"""
    command = ["docker", "exec", "-i", container, "psql", "-X", "-U", "tbg_origins_bootstrap",
               "-d", "tbg_origins_test", "-v", "ON_ERROR_STOP=1",
               "-v", f"phase={scene['clock_ms']}", "-v", f"seed={scene['seed']}",
               "-v", f"region={scene['region']}", "-v", f"x={x}", "-v", f"z={z}"]
    result = subprocess.check_output(command, input=query, text=True)
    if result.splitlines() != ["BEGIN", "UPDATE 1", f"UPDATE {characters}", "COMMIT"]:
        raise ValueError(f"unexpected seed result: {result!r}")


@contextmanager
def process(command, log, env, cwd):
    with open(log, "w") as output, subprocess.Popen(
        command, env=env, cwd=cwd, stdout=output, stderr=subprocess.STDOUT
    ) as child:
        try:
            yield child
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    child.kill()


def wait_healthy(server, port):
    for _ in range(150):
        if server.poll() is not None:
            break
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=0.3)
        try:
            conn.request("GET", "/health")
            if conn.getresponse().status == 200:
                return
        except (OSError, http.client.HTTPException):
            pass
        finally:
            conn.close()
        time.sleep(0.1)
    raise ValueError("the authority did not become healthy")


def metrics(port):
    conn = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    try:
        conn.request("GET", "/metrics")
        return conn.getresponse().read().decode()
    except (OSError, http.client.HTTPException):
        return ""
    finally:
        conn.close()


def client_rss_mib(exe):
    for entry in os.scandir("/proc"):
        if not entry.name.isdigit():
            continue
        try:
            if os.readlink(f"/proc/{entry.name}/exe") != exe:
                continue
            for line in open(f"/proc/{entry.name}/status"):
                if line.startswith("VmRSS:"):
                    return int(line.split()[1]) // 1024
        except OSError:
            pass
    return ""


def sysfs_number(path):
    try:
        return Path(path).read_text().strip()
    except OSError:
        return ""


def cpu_package_temp():
    for zone in Path("/sys/class/thermal").glob("thermal_zone*"):
        if sysfs_number(zone / "type") == "x86_pkg_temp":
            millidegrees = sysfs_number(zone / "temp")
            return f"{int(millidegrees) / 1000:.0f}" if millidegrees else ""
    return ""


def intel_gt_frequency_sensor():
    for card in sorted(Path("/sys/class/drm").glob("card*")):
        sensor = card / "gt_act_freq_mhz"
        if sensor.is_file() and sysfs_number(card / "device" / "vendor") == "0x8086":
            return sensor
    return None


def gpu_slowdown_ms():
    """The driver's running totals of time spent power capped and thermally slowed."""
    try:
        text = subprocess.check_output(["nvidia-smi", "-q"], text=True, timeout=5)
    except Exception:
        return {}
    totals = {}
    for key, label in (("power_cap", "SW Power Capping"), ("thermal", "SW Thermal Slowdown")):
        found = re.search(rf"{label}\s*:\s*(\d+) us", text)
        if found:
            totals[key] = int(found.group(1)) // 1000
    return totals


def host_sampler(path, stop, exe):
    throttle = "/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_total_time_ms"
    slowdown = gpu_slowdown_ms()
    intel_sensor = intel_gt_frequency_sensor()
    with open(path, "w") as out:
        out.write("t,load1,gpu_temp,gpu_util,vram_mib,power_w,clock_mhz,cpu_mhz_max,rss_mib,"
                  "cpu_temp,throttle_ms,intel_gt_mhz\n")
        start = time.time()
        while not stop.is_set():
            try:
                gpu = subprocess.check_output(
                    ["nvidia-smi", "--query-gpu=temperature.gpu,utilization.gpu,memory.used,power.draw,clocks.gr",
                     "--format=csv,noheader,nounits"], text=True, timeout=3).strip().replace(" ", "")
            except Exception:
                gpu = ",,,,"
            load = Path("/proc/loadavg").read_text().split()[0]
            freqs = re.findall(r"cpu MHz\s*:\s*([\d.]+)", Path("/proc/cpuinfo").read_text())
            top = max(map(float, freqs)) if freqs else 0
            intel_clock = sysfs_number(intel_sensor) if intel_sensor else ""
            out.write(f"{time.time() - start:.1f},{load},{gpu},{top:.0f},{client_rss_mib(exe)},"
                      f"{cpu_package_temp()},{sysfs_number(throttle)},{intel_clock}\n")
            out.flush()
            stop.wait(1.0)
    spent = {key: total - slowdown[key] for key, total in gpu_slowdown_ms().items() if key in slowdown}
    Path(path).with_name("gpu-slowdown.json").write_text(json.dumps(spent))


def fixture(plan_path):
    plan = read_json(plan_path)
    out = Path(plan["out"])
    repo = Path(plan["repo"])
    game, ops = ports()
    container = os.environ["TBG_ORIGINS_TEST_POSTGRES_CONTAINER"]
    env = clean_env()
    env.update(
        TBG_ORIGINS_DB_URL=os.environ["TBG_ORIGINS_TEST_RUNTIME_URL"],
        TBG_ORIGINS_MIGRATOR_URL=os.environ["TBG_ORIGINS_TEST_MIGRATOR_URL"],
        TBG_ORIGINS_GAME_BIND=f"127.0.0.1:{game}",
        TBG_ORIGINS_OPS_BIND=f"127.0.0.1:{ops}",
        TBG_ORIGINS_CONTENT_DIR=str(repo / "content"),
    )
    with tempfile.TemporaryDirectory(prefix="tbg-fluid-") as temp:
        temp = Path(temp)
        with open(out / "migrate.log", "w") as log:
            subprocess.run([plan["server"], "migrate"], cwd=repo, env=env, check=True,
                           stdout=log, stderr=subprocess.STDOUT)
        token = temp / "client.token"
        bots = temp / "bots"
        bots.mkdir()
        for path in [token] + [bots / f"{n}.hex" for n in range(1, plan["crowd"] + 1)]:
            subprocess.run([plan["server"], "issue", "--dev", path], cwd=repo, env=env,
                           check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        seed_world(plan, container, plan["crowd"] + 1)
        launch = temp / "launch.json"
        write_json(launch, {**plan, "token": str(token), "bots": str(bots), "game": game, "ops": ops})
        display_env = clean_env()
        if plan["sway_root"]:
            root = Path(plan["sway_root"])
            display_env["PATH"] = f"{root / 'bin'}:{display_env['PATH']}"
            display_env["LD_LIBRARY_PATH"] = str(root / "lib" / "x86_64-linux-gnu")
        stop = threading.Event()
        sampler = threading.Thread(target=host_sampler, args=(out / "host.csv", stop, os.path.realpath(plan["client"])))
        with process([plan["server"], "serve", "--dev"], out / "server.log", env, repo) as authority:
            wait_healthy(authority, ops)
            sampler.start()
            try:
                with open(out / "display.log", "w") as display:
                    subprocess.run(
                        [sys.executable, repo / "scripts" / "origins-private-display.py",
                         sys.executable, __file__, "_capture", launch],
                        cwd=repo, check=True, env=display_env, stdout=display,
                        stderr=subprocess.STDOUT)
            finally:
                stop.set()
                sampler.join()
                (out / "metrics-after.txt").write_text(metrics(ops))


def capture(plan_path):
    plan = read_json(plan_path)
    out = Path(plan["out"])
    repo = Path(plan["repo"])
    config = Path(plan_path).parent / "settings"
    settings = config / "tbg-origins" / "settings.json"
    settings.parent.mkdir(parents=True)
    write_json(settings, {**SETTINGS, "detail": plan["detail"]})
    env = clean_env()
    env.pop("LD_LIBRARY_PATH", None)
    env.update(
        XDG_CONFIG_HOME=str(config),
        ALSOFT_DRIVERS="null",
        WGPU_BACKEND="vulkan",
        WGPU_ADAPTER_NAME="NVIDIA",
        TBG_PRIVATE_SWAY_DISPLAY=os.environ["DISPLAY"],
        RUST_LOG="warn,bevy_render::renderer=info,tbg_world_client=info",
        TBG_FRAME_TIMELINE=str(out / "timeline.csv"),
    )
    env.update(plan["env"])
    if "TBG_SYSTEM_TRACE" in env and "bevy_ecs=" not in env["RUST_LOG"]:
        # The per-system trace times the ECS spans, which exist only at this level.
        env["RUST_LOG"] += ",bevy_ecs=info"
    endpoint = f"127.0.0.1:{plan['game']}"
    relay, via = None, endpoint
    if plan["delay"] or plan["jitter"]:
        port = ports()[0]
        relay = subprocess.Popen([sys.executable, str(RELAY), str(port),
                                  str(plan["game"]), str(plan["delay"]), str(plan["jitter"])], env=clean_env())
        via = f"127.0.0.1:{port}"
        time.sleep(0.4)
    command = [plan["client"], "--connect", f"ws://{via}/ws", "--asset-root",
               str(repo / "assets"), "--token-file", plan["token"], "--profile",
               str(plan["seconds"]), "--profile-report", str(out / "profile.json")]
    if plan["walk"]:
        command.append("--profile-walk")
    if plan["farm"]:
        command.append("--farm")
    if plan.get("still"):
        command += ["--profile-still", str(out / "still.png")]
    started = time.time()
    with process(command, out / "client.log", env, repo) as client:
        with open(out / "geometry.txt", "w") as geo:
            subprocess.run([sys.executable, repo / "scripts" / "origins-profile-window.py", plan.get("size", "1920x1080")],
                           check=True, timeout=60, env=env, stdout=geo)
        beside = None
        if plan.get("beside"):
            beside = subprocess.Popen(
                shlex.split(plan["beside"]), cwd=repo, env={**env, "TBG_LAB_OUT": str(out)},
                stdout=open(out / "beside.log", "w"), stderr=subprocess.STDOUT)
        crowd = None
        if plan["crowd"]:
            # Load scenarios stop at 60 s. A longer session keeps up to eight wandering
            # companions instead, which the loadtest allows for hours.
            clients, seconds, scenario = (plan["crowd"], 60, "concentrated")
            if plan["seconds"] > 30:
                clients, seconds, scenario = (min(plan["crowd"], 8), plan["seconds"] + 30, "companions")
            crowd = subprocess.Popen(
                [plan["loadtest"], "--endpoint", endpoint, "--token-dir", plan["bots"],
                 "--clients", str(clients), "--seconds", str(seconds), "--scenario", scenario],
                cwd=repo, env=clean_env(), stdout=open(out / "loadtest.json", "w"),
                stderr=open(out / "loadtest.log", "w"))
        code = client.wait(timeout=plan["seconds"] + 200)
        (out / "elapsed.txt").write_text(f"{time.time() - started:.1f}\n")
        if beside and beside.poll() is None:
            beside.kill()
        if crowd:
            try:
                crowd.wait(timeout=70)
            except subprocess.TimeoutExpired:
                crowd.kill()
        if relay:
            relay.terminate()
        if code:
            raise ValueError(f"the client failed with {code}")
        log = (out / "client.log").read_text(errors="replace")
        if re.search(
            r"OutOfMemory RenderError|Caught rendering error: (?:Validation Error|Out of Memory)"
            r"|Error encountered while rendering the shadow phase",
            log,
        ):
            raise ValueError("The renderer failed during capture; see client.log")
        expected = out / ("still.png" if plan["still"] else "profile.json")
        if not expected.is_file() or expected.stat().st_size == 0:
            raise ValueError(f"The client exited before producing {expected.name}")


def pct(values, share):
    if not values:
        return float("nan")
    ordered = sorted(values)
    at = (len(ordered) - 1) * share / 100
    low_at, high_at = math.floor(at), math.ceil(at)
    return ordered[low_at] + (ordered[high_at] - ordered[low_at]) * (at - low_at)


def low_frame_count(total, share):
    return max(1, int(total * share))


def low_fps(frame_ms, share):
    """Convert the mean duration of the slowest `share` of frames to FPS."""
    slowest = sorted(frame_ms, reverse=True)[:low_frame_count(len(frame_ms), share)]
    return 1000 / statistics.fmean(slowest)


def speed_spread(speeds):
    """How evenly something moved on screen: variation and frames that stalled or surged."""
    median = statistics.median(speeds) if speeds else 0
    moving = [v for v in speeds if v > 0.2 * median] if median > 5 else []
    if len(moving) < 50:
        return None
    median = statistics.median(moving)
    return {
        "frames": len(moving),
        "median_cm_s": round(median, 1),
        "cv_pct": round(statistics.pstdev(moving) / statistics.fmean(moving) * 100, 1),
        "stalled_frames_pct": round(sum(v < 0.5 * median for v in moving) / len(moving) * 100, 2),
        "surge_frames_pct": round(sum(v > 1.5 * median for v in moving) / len(moving) * 100, 2),
    }


def number(value):
    """Normalize optional numeric samples from CSV and JSON."""
    if value is None or value == "" or isinstance(value, bool):
        return None
    try:
        sample = float(value)
    except (TypeError, ValueError):
        return None
    return sample if math.isfinite(sample) else None


def read_samples(path):
    with path.open() as source:
        return [{key: (int(value) if value and value.isdecimal() else None)
                      if key in IDENTIFIERS else number(value)
                 for key, value in row.items()} for row in csv.DictReader(source)]


def samples(rows, field):
    return [row[field] for row in rows if row.get(field) is not None]


def render_adapter(path):
    if path.is_file():
        with path.open(errors="replace") as log:
            for line in log:
                match = re.search(
                    r'AdapterInfo \{ name: "(?P<name>[^"]*)".*?, driver: "(?P<driver>[^"]*)", '
                    r'driver_info: "(?P<driver_info>[^"]*)", backend: (?P<backend>\w+)',
                    line,
                )
                if match:
                    return match.groupdict()
    return None


def render_attribution(profile):
    metrics = {
        "elapsed_cpu": "cpu_ms",
        "elapsed_gpu": "gpu_ms",
        "vertex_shader_invocations": "vertex_shader_invocations",
        "clipper_invocations": "clipper_invocations",
        "clipper_primitives_out": "clipped_primitives_out",
        "fragment_shader_invocations": "fragment_shader_invocations",
        "compute_shader_invocations": "compute_shader_invocations",
    }
    scopes = {}
    for path, raw in (profile.get("render_passes") or {}).items():
        scope, _, timer = path.rpartition("/")
        value = number(raw)
        if timer in metrics and value is not None:
            scopes.setdefault(scope, {})[metrics[timer]] = value

    def scope_sum(metric):
        # Bevy records nested timings, e.g. both FXAA and its pass. Count the measured
        # parent, falling back to children when the parent's timestamp is unavailable.
        measured = {scope: times[metric] for scope, times in scopes.items() if metric in times}
        total = 0
        for scope, elapsed in measured.items():
            parts = scope.split("/")
            if not any("/".join(parts[:depth]) in measured for depth in range(1, len(parts))):
                total += elapsed
        return round(total, 3) if measured else None

    return {
        "cpu_scope_sum_ms": scope_sum("cpu_ms"),
        "gpu_scope_sum_ms": scope_sum("gpu_ms"),
        "scopes": scopes,
        "draw_calls": number(profile.get("draw_calls")),
        "present_wait_ms": number(profile.get("present_wait_ms")),
    }


def read_vulkan_api_counters(path):
    with path.open() as source:
        reader = csv.DictReader(source, skipinitialspace=True)
        fields = set(reader.fieldnames or ())
        counters = tuple(name for name in VULKAN_API_COUNTERS if name in fields)
        timings = {name: column for name, column in VULKAN_API_TIMINGS.items() if column in fields}
        totals = dict.fromkeys((*counters, *timings.values()), 0)
        if "frame" not in fields or not totals or len(fields) != len(reader.fieldnames):
            raise ValueError(f"{path}: expected Mesa Vulkan frame and API counters")
        presents = intervals = 0
        for row in reader:
            values = [row[name] for name in ("frame", *totals)]
            if None in row or any(value is None or not value.isdecimal() for value in values):
                raise ValueError(f"{path}:{reader.line_num}: invalid Vulkan counter row")
            frames, *calls = map(int, values)
            if frames <= 0:
                raise ValueError(f"{path}:{reader.line_num}: expected a positive present count")
            presents += frames
            intervals += 1
            for name, count in zip(totals, calls, strict=True):
                totals[name] += count
        if not presents:
            raise ValueError(f"{path}: no completed Vulkan capture intervals")
        counts = {name: totals[name] for name in counters}
        result = {
            "recorded_intervals": intervals,
            "presents": presents,
            "api_calls": counts,
            "api_calls_per_present": {name: round(count / presents, 4) for name, count in counts.items()},
        }
        if timings:
            result["api_duration_ms_per_present"] = {
                name: round(totals[column] / presents / 1000, 4)
                for name, column in timings.items()
            }
        return result


def summarize_region_epochs(rows):
    if not rows or not any(row.get("p_epoch") for row in rows):
        return None
    times = [row["t"] for row in rows]
    if any(before > after for before, after in itertools.pairwise(times)):
        raise ValueError("region epoch intervals require chronological frame samples")
    transitions = []
    for before, after in itertools.pairwise(rows):
        previous, current = before.get("p_epoch"), after.get("p_epoch")
        if not previous or not current or previous == current:
            continue
        center = after["t"]
        start, end = center - REGION_WINDOW_SECONDS, center + REGION_WINDOW_SECONDS
        transition = {
            "from_epoch": previous,
            "to_epoch": current,
            "t": center,
            "epoch_change_frame_ms": after["dt_ms"],
        }
        transitions.append(transition)
        if times[0] > start or times[-1] < end:
            transition["status"] = "incomplete_window"
            continue
        frame_ms = samples(rows[bisect_left(times, start):bisect_right(times, end)], "dt_ms")
        transition.update(
            status="complete",
            window_seconds=2 * REGION_WINDOW_SECONDS,
            frames=len(frame_ms),
            fps_mean=round(1000 / statistics.fmean(frame_ms), 1),
            ft_p95=round(pct(frame_ms, 95), 2),
            ft_p99=round(pct(frame_ms, 99), 2),
            over_33_33_ms=sum(ms > 33.33 for ms in frame_ms),
        )
    return transitions


def profile_samples(profile, series, summary):
    """Use a profile series only when it includes every recorded sample."""
    values = profile.get(series)
    counts = profile.get(summary)
    if not isinstance(values, list) or not isinstance(counts, dict) or len(values) != counts.get("frames"):
        return []
    values = [number(value) for value in values]
    return values if all(value is not None and value >= 0 for value in values) and any(values) else []


def align_profile_frames(rows, frame_ms, ready, duration):
    """Identify the unique contiguous CSV frames represented by the ordered profile."""
    if not rows:
        return [], "no_timeline"
    times = [row.get("t") for row in rows]
    count = len(frame_ms)
    probes = (0, count // 2, count - 1)
    observed = [row.get("dt_ms") for row in rows]

    def matches(index, expected):
        actual, time = observed[index], times[index]
        if actual is None or time is None or actual <= 0 or abs(actual - expected) > FRAME_MATCH_MS:
            return False
        if index == 0:
            return True
        preceding = times[index - 1]
        return (preceding is not None and preceding < time
                and abs((time - preceding) * 1000 - actual) <= TIMELINE_CLOCK_MS)

    aligned = []
    for start in range(len(rows) - count + 1):
        end = start + count - 1
        if not all(matches(start + offset, frame_ms[offset]) for offset in probes):
            continue
        if ready is not None:
            lower, upper = ready - PROFILE_READY_S, ready + PROFILE_READY_S
            # A full ring may have dropped its first frames, so only its end can anchor it.
            if count < PROFILE_WINDOW_FRAMES:
                preceding = times[start - 1] if start else times[start] - observed[start] / 1000
                lower = max(lower, preceding - PROFILE_WARMUP_S - PROFILE_CLOCK_S)
                upper = min(upper, times[start] - PROFILE_WARMUP_S + PROFILE_CLOCK_S)
            if duration is not None and duration > 0:
                preceding = times[end - 1] if end else times[end] - observed[end] / 1000
                finish = PROFILE_WARMUP_S + duration
                lower = max(lower, preceding - finish - PROFILE_CLOCK_S)
                upper = min(upper, times[end] - finish + PROFILE_CLOCK_S)
            if lower > upper:
                continue
        if not all(matches(start + offset, value) for offset, value in enumerate(frame_ms)):
            continue
        if aligned:
            return [], "ambiguous_profile_match"
        aligned = rows[start:end + 1]
    if aligned:
        return aligned, "matched"
    if any(time is None for time in times) or any(a >= b for a, b in itertools.pairwise(times)):
        return [], "invalid_timeline_clock"
    return [], "profile_mismatch"


def summarize(run, region_epochs=False):
    run = Path(run)
    plan = read_json(run / "plan.json") if (run / "plan.json").is_file() else {}
    profile_path = run / "profile.json"
    profile = read_json(profile_path) if profile_path.is_file() else {}
    render = render_attribution(profile)
    vulkan_csv = run / "vulkan.csv"
    if vulkan_csv.is_file():
        render["vulkan_api"] = read_vulkan_api_counters(vulkan_csv)
    detail = (profile.get("graphics") or {}).get("detail")
    images = profile.get("gpu_image_assets") or {}
    image_bytes = number(images.get("descriptor_bytes"))
    out = {
        "status": "no_frame_samples",
        "conditions": {
            **{key: plan.get(key) for key in ("scenario", "size", "crowd", "walk", "farm", "still", "delay", "jitter")},
            "requested_detail": plan.get("detail"),
            "requested_seconds": plan.get("seconds"),
            "viewport": profile.get("viewport"),
            "build": profile.get("build"),
            "adapter": render_adapter(run / "client.log"),
        },
        "entities": profile.get("entities"),
        "mesh_entities": profile.get("mesh_entities"),
        "vsync": profile.get("vsync"),
        "detail": detail,
        "ready_after_seconds": profile.get("ready_after_seconds"),
        "gpu_ms": render["gpu_scope_sum_ms"],
        "render": render,
        "resident_images_mib": round(image_bytes / 2**20, 2) if image_bytes is not None else None,
    }
    timeline = run / "timeline.csv"
    timeline_error = None
    try:
        raw_rows = read_samples(timeline) if timeline.is_file() else []
    except UnicodeDecodeError:
        raw_rows = []
        timeline_error = "unreadable_timeline"
    chronological = [row for row in raw_rows if row.get("t") is not None and (row.get("dt_ms") or 0) > 0]
    if region_epochs:
        out["region_epoch_changes"] = None
        if timeline_error:
            out["region_epoch_error"] = timeline_error
        else:
            try:
                out["region_epoch_changes"] = summarize_region_epochs(chronological)
            except ValueError:
                out["region_epoch_error"] = "invalid_timeline_clock"

    seconds = number(plan.get("seconds"))
    recorded = profile_samples(profile, "frame_ms_samples", "frames")
    if recorded:
        rows, alignment = align_profile_frames(raw_rows, recorded, number(profile.get("ready_after_seconds")), seconds)
        source = "profile_aligned_timeline" if rows else "profile_samples"
        frame_ms = samples(rows, "dt_ms") if rows else recorded
        update_ms = samples(rows, "update_ms") if rows else profile_samples(profile, "update_ms_samples", "main_world_update")
    else:
        rows = chronological
        if rows and seconds is not None and seconds > 0:
            rows = [row for row in rows if row["t"] >= rows[-1]["t"] - seconds]
        alignment = "no_profile_samples"
        if any(a["t"] >= b["t"] for a, b in itertools.pairwise(rows)):
            rows = []
            alignment = "invalid_timeline_clock"
        source = "timeline_estimate" if rows else None
        frame_ms = samples(rows, "dt_ms")
        update_ms = samples(rows, "update_ms")
    out["frame_source"] = source
    out["frame_alignment"] = timeline_error or alignment
    if not frame_ms:
        return out

    span = sum(frame_ms) / 1000
    median = statistics.median(frame_ms)
    out.update({
        "status": "complete" if profile_path.is_file() else "timeline_only",
        "frames": len(frame_ms),
        "seconds": round(span, 2),
        "fps_mean": round(len(frame_ms) / span, 1),
        "ft_p50": round(median, 2),
        "ft_p95": round(pct(frame_ms, 95), 2),
        "ft_p99": round(pct(frame_ms, 99), 2),
        "ft_p999": round(pct(frame_ms, 99.9), 2),
        "ft_max": round(max(frame_ms), 2),
        "low_1pct_fps": round(low_fps(frame_ms, 0.01), 1),
        "low_01pct_fps": round(low_fps(frame_ms, 0.001), 1),
        "low_1pct_frames": low_frame_count(len(frame_ms), 0.01),
        "low_01pct_frames": low_frame_count(len(frame_ms), 0.001),
        "over_8.33": sum(ms > 8.33 for ms in frame_ms),
        "over_16.67": sum(ms > 16.67 for ms in frame_ms),
        "over_33.33": sum(ms > 33.33 for ms in frame_ms),
        "over_50": sum(ms > 50 for ms in frame_ms),
        "spikes_per_min": round(sum(ms > max(1.6 * median, median + 3) for ms in frame_ms) / span * 60, 1),
        **{f"update_p{share}": round(pct(update_ms, share), 2) if update_ms else None for share in (50, 95, 99)},
    })

    def rate(key):
        observed = samples(rows, key)
        return round(sum(observed) / span, 2) if observed else None

    def above(key, limit):
        observed = samples(rows, key)
        return sum(value > limit for value in observed) if observed else None

    gaps = samples([row for row in rows if (row.get("snaps") or 0) > 0 and (row.get("gap_ms") or 0) > 0], "gap_ms")
    out["net"] = {
        "snap_per_s": rate("snaps"),
        "gap_p50": round(pct(gaps, 50), 1) if gaps else None,
        "gap_p95": round(pct(gaps, 95), 1) if gaps else None,
        "gap_max": round(max(gaps), 1) if gaps else None,
        "burst_frames": above("snaps", 1),
        "underrun_frames": above("under", 0),
    }
    corrections = samples([row for row in rows if (row.get("corr") or 0) > 0], "corr_cm")
    out["prediction"] = {
        "sent_per_s": rate("sent"),
        "gated_per_s": rate("gated"),
        "corrections_per_s": rate("corr"),
        "correction_cm_max": round(max(corrections), 1) if corrections else None,
    }
    local, remote = [], []
    for before, after in zip(rows, rows[1:]):
        per_second = 1000 / after["dt_ms"]
        if all(row.get(key) is not None for row in (before, after) for key in ("lx", "lz")):
            local.append(math.hypot(after["lx"] - before["lx"], after["lz"] - before["lz"]) * per_second)
        if before.get("rid") and before["rid"] == after.get("rid") and all(
            row.get(key) is not None for row in (before, after) for key in ("rx", "rz")
        ):
            remote.append(math.hypot(after["rx"] - before["rx"], after["rz"] - before["rz"]) * per_second)
    out["motion"] = speed_spread(local) or {}
    out["remote"] = speed_spread(remote) or {}
    if player := summarize_player_motion(rows):
        out["remote_player"] = player
    host_path = run / "host.csv"
    if host_path.is_file():
        host = read_samples(host_path)[5:]

        def average(key, digits):
            observed = samples(host, key)
            return round(statistics.fmean(observed), digits) if observed else None

        rss = samples(host, "rss_mib")
        throttle = samples(host, "throttle_ms")
        intel_clock = [clock for clock in samples(host, "intel_gt_mhz") if clock > 0]
        if host:
            out["host"] = {
                "load1": average("load1", 1),
                "gpu_counter_source": "nvidia-smi" if samples(host, "vram_mib") else None,
                "gpu_temp_max": max(samples(host, "gpu_temp"), default=None),
                "gpu_util": average("gpu_util", 0),
                "vram_max_mib": max(samples(host, "vram_mib"), default=None),
                "gpu_clock_min_mhz": min(samples(host, "clock_mhz"), default=None),
                "gpu_power_w": average("power_w", 0),
                "intel_gt_range_mhz": [min(intel_clock), max(intel_clock)] if intel_clock else None,
                "client_rss_mib": [rss[0], rss[-1]] if rss else None,
                "cpu_temp_max": max(samples(host, "cpu_temp"), default=None),
                "cpu_throttled_ms": throttle[-1] - throttle[0] if len(throttle) >= 2 else None,
            }
            if (run / "gpu-slowdown.json").is_file():
                out["host"]["gpu_slowdown_ms"] = read_json(run / "gpu-slowdown.json")
    return out


def report(options):
    summaries = {str(run): summarize(run, region_epochs=options.region_epochs)
                 for run in options.runs}
    if options.json:
        print(json.dumps(summaries, indent=1, allow_nan=False))
        return

    def cell(value, width, digits):
        return f"{'n/a':>{width}}" if value is None else f"{value:{width}.{digits}f}"

    print(f"{'run':34} {'fps':>6} {'p50':>6} {'p95':>6} {'p99':>6} {'p99.9':>6} {'max':>6} {'1%low':>6} "
          f"{'0.1%low':>7} {'>16.7':>5} {'>33.3':>5} {'up50':>5} {'up99':>6} {'GPU-ms':>6} {'CPU-ms':>6} "
          f"{'corr/s':>6} {'cv%':>5} {'rcv%':>5} {'load':>5} {'vram':>5}")
    for run in options.runs:
        s = summaries[str(run)]
        if s["status"] == "no_frame_samples":
            print(f"{run.name:34} no frame samples")
            continue
        motion, remote, host = s["motion"], s["remote"], s.get("host", {})
        name = run.name if s["status"] == "complete" else f"{run.name} (timeline only)"
        print(f"{name:34} {s['fps_mean']:6.1f} {s['ft_p50']:6.2f} {s['ft_p95']:6.2f} {s['ft_p99']:6.2f} "
              f"{s['ft_p999']:6.2f} {s['ft_max']:6.1f} {s['low_1pct_fps']:6.1f} {s['low_01pct_fps']:7.1f} "
              f"{s['over_16.67']:5d} {s['over_33.33']:5d} {cell(s['update_p50'], 5, 2)} {cell(s['update_p99'], 6, 2)} "
              f"{cell(s['gpu_ms'], 6, 2)} {cell(s['render']['cpu_scope_sum_ms'], 6, 2)} "
              f"{cell(s['prediction']['corrections_per_s'], 6, 2)} {cell(motion.get('cv_pct'), 5, 1)} "
              f"{cell(remote.get('cv_pct'), 5, 1)} {cell(host.get('load1'), 5, 1)} "
              f"{cell(host.get('vram_max_mib'), 5, 0)}")
        if s["frame_alignment"] != "matched":
            print(f"  Frame source: {s['frame_source']} ({s['frame_alignment']})")
    print("GPU-ms and CPU-ms sum measured render scopes without counting a measured parent and its children twice.")
    print("up50/up99 time the main world. The vram column uses NVIDIA host counters when available.")


def main():
    if len(sys.argv) == 3 and sys.argv[1] in ("_fixture", "_capture"):
        (fixture if sys.argv[1] == "_fixture" else capture)(Path(sys.argv[2]))
        return
    options = arguments()
    (run if options.action == "run" else report)(options)


if __name__ == "__main__":
    main()
