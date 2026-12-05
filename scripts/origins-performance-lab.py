#!/usr/bin/env python3
"""Capture fixed native Origins scenarios on disposable PostgreSQL and private Sway."""

import argparse
import hashlib
import http.client
import os
import platform
import re
import socket
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager, nullcontext
from pathlib import Path
from urllib.parse import urlsplit

from origins_performance_report import (
    compare,
    normalized,
    pacing_problems,
    read_json,
    run_problems,
    unverified,
    write_json,
)

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent
# These seeds select real weather through the shipped climate engine. Virtual time is
# set once on the fixture; the authoritative clock runs normally during the capture.
SCENARIOS = {
    "explorer-city": ("capital", 36_000_000, "0200000000000000", None),
    "outer-forest": ("outer-forest", 39_600_000, "0300000000000000", None),
    "river-basin": ("river-basin", 36_000_000, "0300000000000000", (-1710, 2500)),
    "ancient-highlands": ("ancient-highlands", 57_600_000, "0300000000000000", None),
    "city-night": ("capital", 73_800_000, "a36b010000000000", (-20, 4390)),
    "basin-storm": ("river-basin", 54_000_000, "0700000000000000", (4250, 2210)),
}


# Frame limit names of the client's settings file and their FPS (None is unlimited).
FRAME_LIMITS = {
    "unlimited": ("Unlimited", None),
    **{str(fps): (f"Fps{fps}", fps) for fps in (30, 60, 90, 120, 144, 165, 240)},
}


def bounded_integer(minimum, maximum):
    def parse(value):
        number = int(value)
        if minimum <= number <= maximum:
            return number
        raise argparse.ArgumentTypeError(f"expected {minimum}–{maximum}")

    return parse


def arguments():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest="action", required=True)
    sub.add_parser("list", help="list the prepared native scenarios")
    run = sub.add_parser("run", help="record one scenario into a new output directory")
    for name in ("client", "server", "out"):
        run.add_argument(f"--{name}", required=True, type=Path)
    run.add_argument("--assets", type=Path, default=ROOT / "assets")
    run.add_argument("--content", type=Path, default=ROOT / "content")
    run.add_argument("--scenario", choices=tuple(SCENARIOS), required=True)
    run.add_argument(
        "--preset", choices=("Low", "Medium", "High", "Extra-High", "Auto"), default="High"
    )
    run.add_argument("--resolution", choices=("1920x1080", "1280x720"), default="1920x1080")
    run.add_argument("--duration", type=bounded_integer(1, 120), default=60)
    run.add_argument("--warmup", type=bounded_integer(1, 120))
    run.add_argument("--repeat", type=bounded_integer(1, 10), default=3)
    run.add_argument(
        "--revision", help="source commit corresponding to the supplied release client"
    )
    run.add_argument("--adapter", help="optional case-sensitive wgpu adapter selector")
    run.add_argument(
        "--crowd",
        type=bounded_integer(0, 25),
        default=0,
        help="loopback load-test bots patrolling in view during the capture",
    )
    run.add_argument("--loadtest", type=Path, help="tbg-world-loadtest binary for --crowd")
    run.add_argument("--walk", action="store_true", help="use the built-in scripted walk")
    run.add_argument(
        "--still",
        metavar="HH:MM[,WEATHER]",
        help="also save a deterministic still.png under this pinned sky (overcast, mist, rain, storm)",
    )
    run.add_argument(
        "--legacy", action="store_true", help="use the legacy profile CLI and its 5s warm-up"
    )
    run.add_argument(
        "--capture-mode",
        choices=("capacity", "presented"),
        default="capacity",
        help="capacity ignores VSync and frame limits; presented keeps the chosen ones",
    )
    run.add_argument("--vsync", choices=("on", "off"), default="on", help="presented captures only")
    run.add_argument(
        "--frame-limit",
        choices=tuple(FRAME_LIMITS),
        default="unlimited",
        help="presented captures only",
    )
    report = sub.add_parser("compare", help="write a report for strictly matched native captures")
    report.add_argument("baseline", type=Path)
    report.add_argument("candidate", type=Path)
    report.add_argument("--out", required=True, type=Path)
    report.add_argument(
        "--diagnostic",
        action="store_true",
        help="compare assets and ECS only, including software presentation",
    )
    return cli.parse_args()


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def cleaner_environment():
    excluded = {"DOCKER_HOST", "DOCKER_CONTEXT", "RUST_LOG", "WGPU_ADAPTER_NAME"}
    return {
        key: value
        for key, value in os.environ.items()
        if not key.startswith(("TBG_", "WGPU_")) and key not in excluded
    }


def local_docker_environment():
    env = cleaner_environment()
    runtime = env.get("XDG_RUNTIME_DIR")
    rootless = Path(runtime) / "docker.sock" if runtime else None
    socket_path = rootless if rootless and rootless.is_socket() else Path("/var/run/docker.sock")
    env["DOCKER_HOST"] = f"unix://{socket_path}"
    return env


def scenario(content, key):
    region, clock, seed, position = SCENARIOS[key]
    if position is None:
        source = read_json(content / "regions" / f"{region}.json")
        pad = next(pad for pad in source["spawn_pads"] if pad["id"] == source["default_spawn_pad"])
        bounds = pad["bounds"]
        position = tuple(
            (bounds[f"min_{axis}_cm"] + bounds[f"max_{axis}_cm"]) // 2 for axis in "xz"
        )
    return {
        "id": key,
        "region": region,
        "clock_ms": clock,
        "seed_le_hex": seed,
        "position_cm": position,
    }


def host():
    cpu_info = Path("/proc/cpuinfo").read_text()
    cpu = re.search(r"^(?:model name|Hardware)\s*:\s*(.+)$", cpu_info, re.MULTILINE)
    return {
        "platform": platform.platform(),
        "cpu": cpu[1] if cpu else platform.machine(),
        "logical_cpu_count": os.cpu_count(),
    }


def run(options):
    if platform.system() != "Linux":
        raise ValueError("the private Sway benchmark runner requires Linux")
    warmup = options.warmup or (5 if options.legacy else 15)
    if options.legacy and warmup != 5:
        raise ValueError("--legacy requires a 5-second warm-up")
    if options.legacy and options.capture_mode != "capacity":
        raise ValueError("--legacy clients can only record capacity captures")
    if options.capture_mode == "capacity" and (
        options.vsync != "on" or options.frame_limit != "unlimited"
    ):
        raise ValueError("--vsync and --frame-limit need --capture-mode presented")
    if options.revision is not None and not re.fullmatch(r"[a-f0-9]{7,64}", options.revision):
        raise ValueError("--revision must be a commit hash")
    out = options.out.resolve()
    paths = {
        name: getattr(options, name).resolve(strict=True)
        for name in ("client", "server", "assets", "content")
    }
    match = {
        "scenario": scenario(paths["content"], options.scenario),
        "host": host(),
        "presentation": "sway-headless-vulkan-144hz",
        "compositor_render_device": os.environ.get("WLR_RENDER_DRM_DEVICE"),
        "compositor_renderer_requested": os.environ.get("WLR_RENDERER"),
        "preset": options.preset,
        "resolution": options.resolution,
        "duration": options.duration,
        "warmup": warmup,
        "walk": options.walk,
        "still": options.still,
        "audio": "muted",
        "capture_mode": options.capture_mode,
        "crowd": options.crowd,
        **(
            {
                "vsync": options.vsync,
                "frame_limit": FRAME_LIMITS[options.frame_limit][1],
            }
            if options.capture_mode == "presented"
            else {}
        ),
        "server_sha256": digest(paths["server"]),
        "content_catalog_sha256": digest(paths["content"] / "catalog.json"),
        "asset_registry_sha256": digest(paths["assets"] / "registry.json"),
    }
    manifest = {
        "schema_version": 1,
        "comparison": match,
        "revision": options.revision,
        "client_sha256": digest(paths["client"]),
        "runs": [],
    }
    out.mkdir(mode=0o700, parents=True, exist_ok=False)
    for index in range(1, options.repeat + 1):
        folder = out / f"run-{index:02}"
        folder.mkdir(mode=0o700)
        report = folder / "profile.json"
        plan = {
            **{key: str(path) for key, path in paths.items()},
            **match,
            "legacy": options.legacy,
            "adapter": options.adapter,
            "loadtest": str(options.loadtest.resolve(strict=True)) if options.crowd else None,
            "out": str(folder),
        }
        with tempfile.TemporaryDirectory(prefix="tbg-perf-plan-") as temp:
            plan_path = Path(temp) / "plan.json"
            write_json(plan_path, plan)
            subprocess.run(
                [
                    SCRIPTS / "origins-db-fixture.sh",
                    sys.executable,
                    __file__,
                    "_fixture",
                    plan_path,
                ],
                check=True,
                cwd=ROOT,
                env=local_docker_environment(),
            )
        presentation = presentation_status(folder / "display.log")
        manifest["runs"].append(
            {
                "report": str(report.relative_to(out)),
                "presentation": presentation,
                "adapter": adapter_info(folder / "client.log"),
            }
        )
        if presentation != "accelerated":
            print(f"{folder.name}: {presentation} presentation. Use --diagnostic to compare.")
    write_json(out / "manifest.json", manifest)


def fixture_url(name, port):
    value = os.environ.get(f"TBG_ORIGINS_TEST_{name}_URL", "")
    parsed = urlsplit(value)
    if (
        parsed.scheme != "postgresql"
        or parsed.hostname != "127.0.0.1"
        or parsed.port != port
        or parsed.username != f"tbg_origins_{name.lower()}"
        or not parsed.password
        or parsed.path != "/tbg_origins_test"
    ):
        raise ValueError("a disposable local PostgreSQL fixture is required")
    return value


def game_ports():
    with socket.socket() as game, socket.socket() as ops:
        game.bind(("127.0.0.1", 0))
        ops.bind(("127.0.0.1", 0))
        return game.getsockname()[1], ops.getsockname()[1]


def fixture_container(docker_env):
    container = os.environ.get("TBG_ORIGINS_TEST_POSTGRES_CONTAINER", "")
    if not re.fullmatch(r"[a-f0-9]{12,64}", container):
        raise ValueError("a disposable PostgreSQL container is required")
    labels = subprocess.check_output(
        [
            "docker",
            "inspect",
            "--format",
            '{{ index .Config.Labels "com.docker.compose.project" }}',
            container,
        ],
        text=True,
        env=docker_env,
    ).strip()
    if not re.fullmatch(r"tbg-origins-fixture-[a-f0-9]{12}", labels):
        raise ValueError("the database must belong to the Origins fixture")
    mapping = subprocess.check_output(
        ["docker", "port", container, "5432/tcp"], text=True, env=docker_env
    ).strip()
    loopback = re.fullmatch(r"127\.0\.0\.1:(\d+)", mapping)
    if not loopback:
        raise ValueError("fixture PostgreSQL must be published only on loopback")
    return container, int(loopback[1])


def seed_world(plan, container, docker_env):
    scene = plan["scenario"]
    x, z = scene["position_cm"]
    # Legacy (main-line) servers have no Living Skies clock, so their sky is not pinned.
    climate = "" if plan["legacy"] else """
WITH anchor AS (SELECT (EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint AS clock_ms)
UPDATE tbg_origins.world_climate
SET clock_epoch_utc_ms = anchor.clock_ms, world_epoch_utc_ms = anchor.clock_ms,
    clock_phase_virtual_ms = :'phase'::bigint, climate_seed = decode(:'seed', 'hex')
FROM anchor
WHERE world_id = 1;
"""
    query = "BEGIN;" + climate + """
UPDATE tbg_origins.character_locations
SET region_id = (SELECT region_id FROM tbg_origins.regions
                 WHERE world_id = 1 AND region_content_id = :'region'),
    x_cm = :'x'::integer, z_cm = :'z'::integer
WHERE world_id = 1;
COMMIT;
"""
    command = [
        "docker",
        "exec",
        "-i",
        container,
        "psql",
        "-X",
        "-U",
        "tbg_origins_bootstrap",
        "-d",
        "tbg_origins_test",
        "-v",
        "ON_ERROR_STOP=1",
        "-v",
        f"phase={scene['clock_ms']}",
        "-v",
        f"seed={scene['seed_le_hex']}",
        "-v",
        f"region={scene['region']}",
        "-v",
        f"x={x}",
        "-v",
        f"z={z}",
    ]
    result = subprocess.check_output(command, input=query, text=True, env=docker_env)
    actors = f"UPDATE {1 + plan.get('crowd', 0)}"
    updates = [actors] if plan["legacy"] else ["UPDATE 1", actors]
    if result.splitlines() != ["BEGIN", *updates, "COMMIT"]:
        raise ValueError("expected one fixture world and one actor")


@contextmanager
def process(command, log, env):
    with (
        log.open("w") as output,
        subprocess.Popen(
            command, env=env, cwd=ROOT, stdout=output, stderr=subprocess.STDOUT
        ) as child,
    ):
        try:
            yield child
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    child.kill()


def wait_for_authority(server, port):
    for _ in range(100):
        if server.poll() is not None:
            break
        connection = http.client.HTTPConnection("127.0.0.1", port, timeout=0.3)
        try:
            connection.request("GET", "/health")
            if connection.getresponse().status == 200:
                return
        except (OSError, http.client.HTTPException):
            pass
        finally:
            connection.close()
        time.sleep(0.1)
    raise ValueError("the fixture authority did not become healthy")


def fixture(plan_path):
    plan = read_json(plan_path)
    out = Path(plan["out"])
    game, ops = game_ports()
    docker_env = local_docker_environment()
    container, database_port = fixture_container(docker_env)
    env = cleaner_environment()
    env.update(
        TBG_ORIGINS_DB_URL=fixture_url("RUNTIME", database_port),
        TBG_ORIGINS_MIGRATOR_URL=fixture_url("MIGRATOR", database_port),
        TBG_ORIGINS_GAME_BIND=f"127.0.0.1:{game}",
        TBG_ORIGINS_OPS_BIND=f"127.0.0.1:{ops}",
        TBG_ORIGINS_CONTENT_DIR=plan["content"],
    )
    with tempfile.TemporaryDirectory(prefix="tbg-perf-session-") as temp:
        token = Path(temp) / "client.token"
        with (out / "migrate.log").open("w") as log:
            subprocess.run(
                [plan["server"], "migrate"],
                cwd=ROOT,
                env=env,
                check=True,
                stdout=log,
                stderr=subprocess.STDOUT,
            )
        subprocess.run(
            [plan["server"], "issue", "--dev", token],
            cwd=ROOT,
            env=env,
            check=True,
            stdout=subprocess.DEVNULL,
        )
        bots = Path(temp) / "bots"
        if plan.get("crowd"):
            bots.mkdir(mode=0o700)
            for ordinal in range(1, plan["crowd"] + 1):
                subprocess.run(
                    [plan["server"], "issue", "--dev", bots / f"{ordinal}.hex"],
                    cwd=ROOT,
                    env=env,
                    check=True,
                    stdout=subprocess.DEVNULL,
                )
        seed_world(plan, container, docker_env)
        private_plan = Path(temp) / "launch.json"
        write_json(private_plan, {**plan, "token": str(token), "game_port": game})
        display_env = cleaner_environment()
        display_env["TBG_PRIVATE_SWAY_DEBUG"] = "1"
        with (
            process([plan["server"], "serve", "--dev"], out / "server.log", env) as authority,
            (out / "display.log").open("w") as display,
        ):
            wait_for_authority(authority, ops)
            crowd = (
                process(
                    [
                        plan["loadtest"],
                        "--endpoint",
                        f"127.0.0.1:{game}",
                        "--token-dir",
                        str(bots),
                        "--clients",
                        str(plan["crowd"]),
                        "--seconds",
                        "60",
                        "--scenario",
                        "concentrated",
                    ],
                    out / "crowd.log",
                    env,
                )
                if plan.get("crowd")
                else nullcontext()
            )
            with crowd:
                subprocess.run(
                    [
                        sys.executable,
                        SCRIPTS / "origins-private-display.py",
                        sys.executable,
                        __file__,
                        "_capture",
                        private_plan,
                    ],
                    cwd=ROOT,
                    check=True,
                    env=display_env,
                    stdout=display,
                    stderr=subprocess.STDOUT,
                )


def capture(plan_path):
    display = os.environ.get("DISPLAY")
    runtime = Path(os.environ.get("XDG_RUNTIME_DIR", ""))
    if (
        not display
        or display != os.environ.get("TBG_PRIVATE_SWAY_DISPLAY")
        or not runtime.name.startswith("tbg-sway-")
    ):
        raise ValueError("a private Sway display is required")
    plan = read_json(plan_path)
    out = Path(plan["out"])
    config = Path(plan_path).parent / "settings"
    settings = config / "tbg-origins" / "settings.json"
    settings.parent.mkdir(parents=True)
    preset = plan["preset"]
    if preset == "Extra-High":
        preset = "Ultra" if plan["legacy"] else "ExtraHigh"
    # Clients that detect a profile on their own must keep the one the capture asks for;
    # `Auto` stores none, as on a first launch, so the client picks it from the hardware.
    stored = {"language": "EnUs", "muted": True}
    if preset != "Auto":
        stored.update(detail=preset, detail_auto=False)
    if plan["capture_mode"] == "presented":
        limit = next(name for name, fps in FRAME_LIMITS.values() if fps == plan["frame_limit"])
        stored["display"] = {
            "vsync": "On" if plan["vsync"] == "on" else "Off",
            "frame_limit": limit,
            "fullscreen": False,
            "background_saver": False,
        }
    write_json(settings, stored)
    env = cleaner_environment()
    env.update(
        XDG_CONFIG_HOME=str(config),
        ALSOFT_DRIVERS="null",
        WGPU_BACKEND="vulkan",
        TBG_PRIVATE_SWAY_DISPLAY=display,
        RUST_LOG="bevy_render::renderer=info,tbg_world_client::profile=info",
    )
    if plan["adapter"]:
        env["WGPU_ADAPTER_NAME"] = plan["adapter"]
    report = out / "profile.json"
    command = [
        plan["client"],
        "--connect",
        f"ws://127.0.0.1:{int(plan['game_port'])}/ws",
        "--asset-root",
        plan["assets"],
        "--token-file",
        plan["token"],
        "--profile",
        str(plan["duration"]),
        "--profile-report",
        report,
    ]
    if not plan["legacy"]:
        command += ["--profile-warmup", str(plan["warmup"])]
    if plan["walk"]:
        command += ["--profile-walk"]
    if plan["capture_mode"] == "presented":
        command += ["--profile-respect-display"]
    if plan.get("still"):
        # A deterministic still pins the sky through the loopback-only climate preview.
        command += ["--profile-still", str(out / "still.png")]
        time_of_day, _, weather = plan["still"].partition(",")
        env.update(TBG_CLIMATE_PREVIEW="1", TBG_TIME_OF_DAY=time_of_day, TBG_WEATHER=weather)
    with (
        process(command, out / "client.log", env) as client,
        (out / "geometry.txt").open("w") as geo,
    ):
        subprocess.run(
            [sys.executable, SCRIPTS / "origins-profile-window.py", plan["resolution"]],
            check=True,
            timeout=30,
            env=env,
            stdout=geo,
        )
        if client.wait(timeout=plan["duration"] + plan["warmup"] + 180):
            raise ValueError(f"the profile client failed. See {out / 'client.log'}")
    measured = read_json(report)
    if not measured["frame_ms_samples"]:
        raise ValueError("the profiler recorded no frame samples")
    # Intent is not evidence: the report must show the requested conditions were observed.
    problems = run_problems(measured, normalized(plan)) + pacing_problems(
        measured, normalized(plan)
    )
    if not plan["legacy"] and measured["graphics"]["configuration"]["render_scale"] != 1.0:
        problems.append("the internal render scale is not 100%")
    if problems:
        raise ValueError(f"the capture is not valid for comparison: {'; '.join(problems)}")
    for gap in unverified([measured]):
        print(f"note: {gap}", file=sys.stderr)


def adapter_info(log):
    adapter = re.search(
        r'AdapterInfo \{ name: "([^"]+)",.*?driver: "([^"]*)", '
        r'driver_info: "([^"]*)", backend: (\w+)',
        log.read_text(),
    )
    if (
        not adapter
        or adapter[4] != "Vulkan"
        or re.search(r"llvmpipe|lavapipe|swiftshader", adapter[1], re.IGNORECASE)
    ):
        raise ValueError("the profile did not report a hardware Vulkan adapter")
    return dict(zip(("name", "driver", "driver_info", "backend"), adapter.groups()))


def presentation_status(log):
    display = log.read_text()
    software = r"falling back to sw\b|failed to initialize glamor(?:,|\s*$)|llvmpipe|lavapipe|swrast|creating pixman renderer"
    if re.search(software, display, re.IGNORECASE):
        return "software"
    if re.search(
        r"glamor(?: X acceleration)? (?:initialized|enabled)|GL renderer: .+",
        display,
        re.IGNORECASE,
    ):
        return "accelerated"
    return "unconfirmed"


def main():
    # The outer wrapper creates private plans for these subprocesses.
    if len(sys.argv) == 3 and sys.argv[1] in ("_fixture", "_capture"):
        launcher = fixture if sys.argv[1] == "_fixture" else capture
        launcher(Path(sys.argv[2]))
        return
    options = arguments()
    if options.action == "list":
        for name, (region, clock, _, _) in SCENARIOS.items():
            hours, remainder = divmod(clock // 60_000, 60)
            print(f"{name:20} {region:20} {hours:02}:{remainder:02} virtual start")
    elif options.action == "run":
        run(options)
    elif options.action == "compare":
        compare(options.baseline, options.candidate, options.out, options.diagnostic)


if __name__ == "__main__":
    try:
        main()
    except (KeyError, OSError, ValueError, subprocess.SubprocessError) as error:
        sys.exit(f"Performance lab failed: {error}")
