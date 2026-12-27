"""Compare the v1 Python CLI and all v2 native backends on a CFR fixture."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
APP = ROOT / "target/release" / ("rotaeno-stabilizer.exe" if os.name == "nt" else "rotaeno-stabilizer")


def run(args, work, env=None):
    result = subprocess.run(args, cwd=work, capture_output=True, env=env,
                            stdin=subprocess.DEVNULL, timeout=300)
    if result.returncode:
        raise RuntimeError((result.stderr or result.stdout).decode(errors="replace")[-1000:])
    return result.stdout


def fixture(work, size, frames, silent):
    filters = [f"drawbox={x}:{y}:32:32:black:fill"
               for x in ("0", "iw-32") for y in ("0", "ih-32")]
    # Cycle the three most significant RotationV2 bits every 8 frames.
    for i, color in enumerate(["blue", "lime", "cyan", "red", "magenta", "yellow", "white"], 1):
        filters.append(f"drawbox=0:0:32:32:{color}:fill:enable='eq(mod(floor(n/8),8),{i})'")
    run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", f"testsrc2=s={size}:r=60",
         "-vf", ",".join(filters), "-frames:v", str(frames), "-c:v", "libx264",
         "-preset", "ultrafast", "-crf", "15", "input.mp4" if silent else "video.mp4"], work)
    if not silent:
        run(["ffmpeg", "-v", "error", "-i", "video.mp4", "-f", "lavfi", "-i",
             f"sine=sample_rate=48000:duration={frames/60}", "-c:v", "copy", "-c:a", "aac", "input.mp4"], work)


def validate(work, frames):
    info = json.loads(run(["ffprobe", "-v", "error", "-select_streams", "v:0",
        "-show_entries", "stream=width,height:frame=best_effort_timestamp_time",
        "-of", "json", "out.mp4"], work))
    pts = [float(f["best_effort_timestamp_time"]) for f in info["frames"]]
    digest = run(["ffmpeg", "-v", "error", "-xerror", "-i", "out.mp4",
                  "-map", "0:v:0", "-f", "hash", "-"], work)
    result = dict(**info["streams"][0], digest=digest.decode().strip(), output_frames=len(pts))
    if len(pts) != frames or any(abs(t - i / 60) > 0.000002 for i, t in enumerate(pts)):
        result["error"] = f"unexpected timeline ({len(pts)} frames)"
    return result


def benchmark(args, work):
    fixture(work, args.size, args.frames, args.silent)
    common = ["--cli", "--rotation-version", "2", "--encoder", "libx264",
              "--decoder", "h264", "--bitrate", "8000k", "-o", "out.mp4"]
    commands = {"v1": [sys.executable, "-m", "rotaeno_stablizer", *common, "input.mp4"]}
    for backend in ("legacy", "pipeline", "libplacebo"):
        commands[backend] = [args.app.resolve(), *common, "--backend", backend, "--cfr", "-i", "input.mp4"]
    env = dict(os.environ, PYTHONPATH=os.pathsep.join(map(str, [args.v1.resolve(), ROOT / "target/benchdeps"])),
               PYTHONIOENCODING="utf-8", RUST_LOG="info")
    data = {"size": args.size, "frames": args.frames, "app_sha256": hashlib.sha256(args.app.read_bytes()).hexdigest(),
            "silent": args.silent, "version": run([args.app.resolve(), "--version"], work).decode().strip(), "runs": []}
    names = list(commands)
    for i in range(-1, args.rounds):
        for name in names[i % len(names):] + names[:i % len(names)]:
            (work / "out.mp4").unlink(missing_ok=True)
            row = dict(backend=name, round=i)
            try:
                start = time.perf_counter()
                run(commands[name], work, env)
                row["seconds"] = time.perf_counter() - start
                row.update(validate(work, args.frames))
            except (RuntimeError, subprocess.TimeoutExpired, ValueError, KeyError, IndexError) as e:
                row["error"] = str(e)
            data["runs"].append(row)
            print(i, name, row.get("error", row.get("seconds")), flush=True)
            args.json.write_text(json.dumps(data, indent=2), encoding="utf-8")
    for name in names:
        rows = [r for r in data["runs"] if r["backend"] == name and r["round"] >= 0]
        times = [r["seconds"] for r in rows if "seconds" in r]
        print(name, len(times), "completed,", sum("error" not in r for r in rows), "/", args.rounds, "passed")
        if times:
            median = statistics.median(times)
            print(f"  {median:.3f}s {args.frames/median:.1f} input fps",
                  len({r["digest"] for r in rows if "digest" in r}), "distinct hashes")
    return data


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--v1", type=Path, default=ROOT.parent / "rotaeno-stabilizer-v1")
    parser.add_argument("--app", type=Path, default=APP)
    parser.add_argument("--size", default="1280x720")
    parser.add_argument("--silent", action="store_true")
    parser.add_argument("--frames", type=int, default=120)
    parser.add_argument("--rounds", type=int, default=4)
    parser.add_argument("--json", type=Path, default=ROOT / "target/version-benchmark.json")
    args = parser.parse_args()
    if min(args.frames, args.rounds) < 1:
        parser.error("frames and rounds must be positive")
    with tempfile.TemporaryDirectory() as work:
        result = benchmark(args, Path(work))
    sys.exit(int(any("error" in row for row in result["runs"])))
