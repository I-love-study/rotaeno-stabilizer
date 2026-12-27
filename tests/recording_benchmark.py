"""Serial full-recording CLI benchmark. Keep outputs for independent verification."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

from version_benchmark import APP, ROOT

TARGET = ROOT / "target"
BACKENDS = ("v0", "v1", "legacy", "pipeline", "libplacebo")


def probe(path):
    return json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-show_entries",
        "stream=codec_type,codec_name,width,height,avg_frame_rate,nb_frames,duration,start_time:stream_side_data=rotation",
        "-of", "json", path]))["streams"]


def monitor(proc, work):
    import psutil

    root = psutil.Process(proc.pid)
    peak = [0, 0, 0]
    start = time.monotonic()
    with (work / "memory.csv").open("w", encoding="ascii", buffering=1) as csv:
        csv.write("seconds,main_rss,tree_rss,tree_private\n")
        while proc.poll() is None:
            try:
                main = root.memory_info()
                group = [main] + [p.memory_info() for p in root.children(recursive=True)]
                sample = [main.rss, sum(m.rss for m in group), sum(m.private for m in group)]
                peak = list(map(max, peak, sample))
                csv.write(f"{time.monotonic()-start:.3f}," + ",".join(map(str, sample)) + "\n")
            except psutil.NoSuchProcess:
                pass
            try:
                proc.wait(timeout=0.2)
            except subprocess.TimeoutExpired:
                if time.monotonic() - start > 3600:
                    proc.kill()
                    raise
    return dict(zip(("main_rss", "tree_rss", "tree_private"), peak))


def export(args, source, name, work, codec):
    work.mkdir(parents=True)
    output = work / "out.mp4"
    options = ["--rotation-version", "2", "--bitrate", "8000k", "-o", output.name]
    env = dict(os.environ, PYTHONIOENCODING="utf-8", RUST_LOG="info")
    if name in ("v0", "v1"):
        package = args.v0 if name == "v0" else args.v1
        env["PYTHONPATH"] = os.pathsep.join(map(str, [package.resolve(), TARGET / "benchdeps"]))
        if name == "v0":
            shutil.copyfile(package / "config.toml", work / "config.toml")
            flags = ["--codec", args.encoder]
        else:
            flags = ["--cli", "--encoder", args.encoder, "--decoder", codec]
        command = [sys.executable, "-m", "rotaeno_stablizer", *options, *flags, source]
    else:
        command = [args.app.resolve(), "--cli", *options, "--encoder", args.encoder,
                   "--decoder", codec, "--backend", name, "--cfr", "-i", source]
    print(time.ctime(), work.name, flush=True)
    with (work / "log.txt").open("wb") as log:
        start = time.perf_counter()
        with subprocess.Popen(command, cwd=work, env=env, stdout=log, stderr=subprocess.STDOUT,
                              stdin=subprocess.DEVNULL) as result:
            try:
                if args.memory:
                    peak = monitor(result, work)
                else:
                    result.wait(timeout=3600)
            except BaseException:
                result.kill()
                raise
        elapsed = time.perf_counter() - start
    row = dict(backend=name, seconds=elapsed, exit_code=result.returncode, encoder=args.encoder)
    if args.memory:
        row["peak_bytes"] = peak
    if result.returncode == 0 and output.exists():
        row["streams"] = probe(output)
    else:
        row["error"] = "export failed, see log.txt"
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", nargs="+", type=Path)
    parser.add_argument("--v0", type=Path, default=TARGET / "version0")
    parser.add_argument("--v1", type=Path, default=ROOT.parent / "rotaeno-stabilizer-v1")
    parser.add_argument("--app", type=Path, default=APP)
    parser.add_argument("--encoder", default="h264_nvenc")
    parser.add_argument("--memory", action="store_true", help="sample Windows memory with psutil every 200 ms")
    parser.add_argument("--backends", choices=BACKENDS, nargs="+", default=BACKENDS)
    parser.add_argument("--out", type=Path, default=TARGET / "recordings")
    args = parser.parse_args()
    if args.memory:
        if sys.platform != "win32":
            parser.error("--memory requires Windows private byte counters")
        try:
            import psutil
        except ImportError:
            parser.error("--memory requires psutil")
    failed = False
    for i, path in enumerate(args.inputs):
        source = path.resolve(strict=True)
        streams = probe(source)
        codec = next(s["codec_name"] for s in streams if s["codec_type"] == "video")
        for name in args.backends:
            work = args.out / f"{i}-{name}"
            try:
                row = export(args, source, name, work, codec)
            except (subprocess.SubprocessError, ValueError) as exc:
                row = dict(backend=name, error=str(exc))
            failed |= "error" in row
            row.update(source=source.name, input_streams=streams)
            (work / "result.json").write_text(json.dumps(row, indent=2), encoding="utf-8")
            print(row.get("seconds"), row.get("error", row.get("streams")), flush=True)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
