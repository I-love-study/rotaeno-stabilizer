"""Compare release CLI binaries on deterministic H.264 footage and check decoded hashes."""
import argparse
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def run(args, cwd):
    return subprocess.run(args, cwd=cwd, check=True, env={**os.environ, "RUST_LOG": "error"}, stdout=subprocess.PIPE, timeout=180).stdout


def benchmark(binaries, rounds, work):
    results = {}
    for size, frames, extra in [
        ("1280x720", 120, []),
        ("2414x1080", 60, ["--mask", "mask.mp4"]),
        ("1280x720", 120, ["--height", "540"]),
    ]:
        key = " ".join([size, *extra])
        run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"testsrc2=s={size}:r=60",
             "-frames:v", str(frames), "-c:v", "libx264", "-preset", "ultrafast", "input.mp4"], work)
        times = {str(b): [] for b in binaries}
        expected = {}
        for i in range(-1, rounds):
            start = i % len(binaries)
            for binary in binaries[start:] + binaries[:start]:
                args = [str(binary), "--cli", "--pipeline", "--force", "--encoder", "libx264",
                        "--decoder", "h264", "--extra-params", "-preset ultrafast -crf 0",
                        "-i", "input.mp4", "-o", "out.mp4", *extra]
                t = time.perf_counter()
                run(args, work)
                elapsed = time.perf_counter() - t
                if i >= 0:
                    times[str(binary)].append(elapsed)
                    continue
                for file in ["out.mp4"] + (["mask.mp4"] if "--mask" in extra else []):
                    digest = run(["ffmpeg", "-v", "error", "-i", file, "-map", "0:v",
                                  "-f", "framemd5", "-"], work)
                    rows = [line for line in digest.splitlines() if not line.startswith(b"#")]
                    if len(rows) != frames or expected.setdefault(file, rows) != rows:
                        raise RuntimeError(f"{binary} changed frames or timestamps in {key} {file}")
        results[key] = times
        print(key, {Path(b).name: round(statistics.median(t), 4) for b, t in times.items()}, flush=True)
    return results


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binaries", type=Path, nargs="+")
    parser.add_argument("--rounds", type=int, default=6)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.rounds < 1:
        parser.error("--rounds must be positive")
    with tempfile.TemporaryDirectory() as work:
        data = benchmark([p.resolve(strict=True) for p in args.binaries], args.rounds, work)
    if args.json:
        args.json.write_text(json.dumps(data, indent=2))
