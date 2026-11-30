"""Measure fresh Spectrum processes on macOS. Run from a logged-in desktop.

Build in release and give this script the binary path. Each launch has its own
empty Projects Home, and normal OS file caching remains enabled.
"""

import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile
import time


def run(binary):
    with tempfile.TemporaryDirectory(prefix="sp-", dir="/tmp") as home:
        data = Path(home) / "Library/Application Support/com.beyond3345.spectrum"
        data.mkdir(parents=True)
        (data / "registry.json").write_text('{"version":1,"projects":[]}', encoding="utf-8")
        (data / "default-handler-claimed").touch()
        (data / "settings.json").write_text('{"updateCheck":false}', encoding="utf-8")
        log_path = Path(home) / "startup.log"
        env = dict(os.environ, HOME=home, RUST_LOG="info,spectrum=debug", NO_COLOR="1")
        with log_path.open("wb") as log, subprocess.Popen(
            [binary], env=env, stdout=log, stderr=log
        ) as app:
            try:
                deadline = time.monotonic() + 15
                while time.monotonic() < deadline:
                    log_text = log_path.read_text(encoding="utf-8", errors="replace")
                    if re.search(r"window open", log_text):
                        break
                    if app.poll() is not None:
                        raise RuntimeError(f"Spectrum exited ({app.returncode})\n{log_text}")
                    time.sleep(0.025)
                else:
                    raise RuntimeError(f"Spectrum did not draw Projects Home\n{log_text}")
                time.sleep(3)
                rss = subprocess.run(
                    ["/bin/ps", "-o", "rss=", "-p", str(app.pid)],
                    capture_output=True, text=True, check=False,
                )
                timing = re.search(r"window open[^\n]*elapsed_us=(\d+)", log_text)
                start_ms = int(timing[1]) / 1000 if timing else int(
                    re.search(r"window open[^\n]*elapsed_ms=(\d+)", log_text)[1]
                )
                phases = {
                    phase: int(micros) / 1000
                    for phase, micros in re.findall(
                        r'elapsed_us=(\d+)[^\n]*phase="([^"]+)"', log_text
                    )
                }
                return {
                    "start_ms": start_ms,
                    "idle_mb": int(rss.stdout.strip()) * 1024 / 1_000_000
                    if rss.returncode == 0 and rss.stdout.strip() else None,
                    "phase_ms_from_main": phases,
                }
            finally:
                if app.poll() is None:
                    app.terminate()
                    try:
                        app.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        app.kill()
                        app.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--runs", type=int, default=10)
    arguments = parser.parse_args()
    if arguments.runs < 1:
        parser.error("--runs must be positive")
    samples = [run(arguments.binary.resolve()) for _ in range(arguments.runs)]
    rss = [sample["idle_mb"] for sample in samples if sample["idle_mb"] is not None]
    print(json.dumps({
        "samples": samples,
        "median_start_ms": statistics.median(sample["start_ms"] for sample in samples),
        "median_idle_mb": statistics.median(rss) if rss else None,
    }, indent=2))


if __name__ == "__main__":
    main()
