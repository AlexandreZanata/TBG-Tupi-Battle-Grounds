#!/usr/bin/env python3
"""Measure one short Origins benchmark with fixture credentials and local process metrics."""

import argparse
import datetime
import json
import os
from pathlib import Path
import platform
import socket
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from urllib.error import URLError
from urllib.request import ProxyHandler, build_opener


def listener_addresses():
    with socket.socket() as game, socket.socket() as operations:
        game.bind(("127.0.0.1", 0))
        operations.bind(("127.0.0.1", 0))
        return game.getsockname()[1], operations.getsockname()[1]


def request(port, path):
    opener = build_opener(ProxyHandler({}))
    with opener.open(f"http://127.0.0.1:{port}/{path}", timeout=1) as response:
        return response.read(262144).decode("ascii")


def await_ready(process, port):
    end = time.monotonic() + 10
    while process.poll() is None and time.monotonic() < end:
        try:
            if request(port, "health").strip() == "ready":
                return
        except URLError:
            pass
        time.sleep(.05)
    raise RuntimeError("the isolated Origins server did not become ready")


def metrics(port):
    result = {}
    for line in request(port, "metrics").splitlines():
        name, number = line.split()
        if name.startswith("tbg_origins_"):
            result[name.removeprefix("tbg_origins_")] = int(number)
    return result


def process_sample(pid):
    stat = (Path("/proc") / str(pid) / "stat").read_text().rsplit(")", 1)[1].split()
    return {"cpu_ticks": int(stat[11]) + int(stat[12]), "rss_bytes": int(stat[21]) * os.sysconf("SC_PAGE_SIZE")}


def postgres_metrics(pid):
    """Measure the disposable container, including PostgreSQL's workers."""
    groups = Path(f"/proc/{pid}/cgroup").read_text().splitlines()
    for group in groups:
        if group.startswith("0::/") and group != "0::/":
            path = Path("/sys/fs/cgroup") / group.removeprefix("0::/")
            if (path / "cpu.stat").is_file() and (path / "memory.current").is_file():
                return path
    raise RuntimeError("the disposable PostgreSQL cgroup could not be measured")


def database_sample(path):
    cpu = dict(line.split() for line in (path / "cpu.stat").read_text().splitlines())
    return {"cpu_usec": int(cpu["usage_usec"]), "memory_bytes": int((path / "memory.current").read_text())}


def interface_sample():
    for line in Path("/proc/net/dev").read_text().splitlines():
        if line.lstrip().startswith("lo:"):
            fields = line.split(":", 1)[1].split()
            return {"rx_bytes": int(fields[0]), "tx_bytes": int(fields[8])}
    raise RuntimeError("Linux loopback counters were unavailable")


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=20)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def measure(server, command, operations, postgres_group):
    before = metrics(operations)
    db_before = database_sample(postgres_group)
    server_before = process_sample(server.pid)
    network_before = interface_sample()
    peak_db = db_before["memory_bytes"]
    peak_server = server_before["rss_bytes"]
    peak_sessions = 0
    now = time.monotonic()
    with subprocess.Popen(command, stdout=subprocess.PIPE, text=True) as bots:
        try:
            while bots.poll() is None:
                peak_db = max(peak_db, database_sample(postgres_group)["memory_bytes"])
                peak_server = max(peak_server, process_sample(server.pid)["rss_bytes"])
                peak_sessions = max(peak_sessions, metrics(operations)["sessions"])
                if time.monotonic() - now > 100:
                    raise RuntimeError("the harness exceeded its time budget")
                time.sleep(.5)
            output = bots.communicate(timeout=2)[0]
            exit_status = bots.returncode
        finally:
            stop(bots)
    elapsed = time.monotonic() - now
    server_after = process_sample(server.pid)
    db_after = database_sample(postgres_group)
    network_after = interface_sample()
    tick_hz = os.sysconf("SC_CLK_TCK")
    return {
        "elapsed_seconds": elapsed,
        "harness_exit_status": exit_status,
        "bots": json.loads(output) if output.strip() else None,
        "local_metrics_baseline": before,
        "local_metrics_after": metrics(operations),
        "peak_sessions": peak_sessions,
        "process": {
            "server": {
                "cpu_seconds": (server_after["cpu_ticks"] - server_before["cpu_ticks"]) / tick_hz,
                "peak_rss_bytes": peak_server,
            },
            "postgres_container": {
                "cpu_seconds": (db_after["cpu_usec"] - db_before["cpu_usec"]) / 1_000_000,
                "peak_memory_bytes": peak_db,
            },
        },
        "host_loopback": {name: amount - network_before[name] for name, amount in network_after.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", required=True, type=Path)
    parser.add_argument("--report", required=True, type=Path)
    parser.add_argument("--clients", required=True, type=int, choices=range(1, 129), metavar="1..128")
    parser.add_argument("--seconds", required=True, type=int, choices=range(1, 121), metavar="1..120")
    parser.add_argument("--seed", required=True, type=int)
    options = parser.parse_args()
    if not sys.platform.startswith("linux"):
        parser.error("the process and loopback measurements require Linux")
    env = os.environ.copy()
    env["TBG_ORIGINS_CONTENT_DIR"] = str(Path(__file__).resolve().parents[1] / "content")
    for variable, fixture in (
        ("TBG_ORIGINS_MIGRATOR_URL", "TBG_ORIGINS_TEST_MIGRATOR_URL"),
        ("TBG_ORIGINS_DB_URL", "TBG_ORIGINS_TEST_RUNTIME_URL"),
    ):
        if not (env.get(fixture) or "").endswith("/tbg_origins_test"):
            parser.error("run inside scripts/origins-db-fixture.sh")
        env[variable] = env[fixture]
    container_id = env.get("TBG_ORIGINS_TEST_POSTGRES_CONTAINER")
    if not container_id:
        parser.error("the disposable PostgreSQL process is required")
    postgres_pid = int(subprocess.check_output(
        ["docker", "inspect", "--format", "{{.State.Pid}}", container_id], text=True
    ).strip())
    postgres_group = postgres_metrics(postgres_pid)
    game_port, operations_port = listener_addresses()
    env["TBG_ORIGINS_GAME_BIND"] = f"127.0.0.1:{game_port}"
    env["TBG_ORIGINS_OPS_BIND"] = f"127.0.0.1:{operations_port}"
    env.pop("TBG_ORIGINS_BROWSER_ORIGIN", None)
    binary_dir = options.bin_dir.resolve()
    server = binary_dir / "tbg-world-server"
    with TemporaryDirectory(prefix="tbg-origins-load-") as temp:
        credentials = Path(temp)
        subprocess.run([server, "migrate"], env=env, check=True, timeout=30)
        for ordinal in range(1, options.clients + 1):
            subprocess.run([server, "issue", "--dev", credentials / f"{ordinal}.hex"], env=env,
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True, timeout=10)
        process = subprocess.Popen([server, "serve", "--dev"], env=env)
        try:
            await_ready(process, operations_port)
            start = datetime.datetime.now(datetime.timezone.utc).isoformat()
            command = [
                str(binary_dir / "tbg-world-loadtest"),
                "--endpoint", f"127.0.0.1:{game_port}", "--token-dir", str(credentials),
                "--clients", str(options.clients), "--seconds", str(options.seconds), "--seed",
                str(options.seed), "--scenario", "spread", "--distribution", "split",
            ]
            report = measure(process, command, operations_port, postgres_group)
            report["utc_started_at"] = start
            report["linux"] = platform.release()
            report["cpu_count"] = os.cpu_count()
        finally:
            stop(process)
        report["drained"] = process.returncode == 0
        with options.report.open("x", encoding="utf-8") as output:
            json.dump(report, output, indent=2, sort_keys=True)
            output.write("\n")
    return 0 if report["drained"] and report["harness_exit_status"] == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
