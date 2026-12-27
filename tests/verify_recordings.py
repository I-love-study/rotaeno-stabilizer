"""Check full decodability, packet timestamps and duration after timing is complete."""
import argparse
from fractions import Fraction
import json
from pathlib import Path
import subprocess


def stream(streams, kind):
    return next(s for s in streams if s["codec_type"] == kind)


def check(path, row):
    src = stream(row["input_streams"], "video")
    video = stream(row["streams"], "video")
    audio = stream(row["streams"], "audio")
    rate = float(Fraction(video["avg_frame_rate"]))
    packets = subprocess.check_output([
        "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
        "packet=pts_time", "-of", "csv=p=0", path])
    pts = sorted(float(line.split(b",")[0]) for line in packets.splitlines() if line)
    # B-frames can put packets in a different order from presentation.
    progress = subprocess.check_output([
        "ffmpeg", "-nostdin", "-v", "error", "-xerror", "-progress", "pipe:1",
        "-i", path, "-map", "0:v:0", "-map", "0:a:0", "-fps_mode", "passthrough",
        "-f", "null", "-"])
    decoded = int(progress.rsplit(b"frame=", 1)[1].splitlines()[0])
    duration = float(video["duration"])
    original = float(src["duration"])
    audio_end = float(audio["start_time"]) + float(audio["duration"])
    return dict(decoded=decoded, packets=len(pts), fps=rate, first_pts=pts[0],
                max_interval_error_ms=max(abs(b-a-1/rate) for a, b in zip(pts, pts[1:])) * 1000,
                duration_delta_ms=(duration-original)*1000,
                av_end_delta_ms=(duration+float(video["start_time"])-audio_end)*1000,
                speed=original / row["seconds"], input_fps=int(src["nb_frames"]) / row["seconds"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    args = parser.parse_args()
    failed = False
    for folder in args.folders:
        for file in sorted(folder.glob("*/result.json")):
            row = json.loads(file.read_text(encoding="utf-8"))
            if "error" in row:
                print(file.parent, "export failed")
                failed = True
                continue
            try:
                result = check(file.with_name("out.mp4"), row)
                if result["decoded"] != result["packets"] or result["max_interval_error_ms"] > 0.1:
                    result["error"] = "check decoded count and PTS intervals"
            except (subprocess.CalledProcessError, StopIteration, ValueError, KeyError, IndexError) as exc:
                result = {"error": repr(exc)}
            failed |= "error" in result
            file.with_name("verification.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
            print(file.parent, result, flush=True)
    raise SystemExit(int(failed))
