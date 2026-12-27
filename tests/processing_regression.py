"""End-to-end checks using real frame timestamps and pixels.

Run after cargo build: python tests/processing_regression.py [--libplacebo]
Requires FFmpeg/ffprobe on PATH; --libplacebo also requires a working Vulkan GPU.
Artifacts are kept in target/processing-regression for inspection.
"""

import argparse
import json
import math
import os
import re
from pathlib import Path
import subprocess
import shutil
import tempfile


ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "target" / "processing-regression"
APP = ROOT / "target" / "debug" / ("rotaeno-stabilizer.exe" if os.name == "nt" else "rotaeno-stabilizer")


def run(args, data=None, env=None):
    result = subprocess.run([str(arg) for arg in args], input=data, capture_output=True, cwd=ROOT, timeout=90, env=env)
    assert result.returncode == 0, f"Command failed: {args}\n{result.stderr.decode(errors='replace')}"
    return result.stdout


def probe(path):
    return json.loads(run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_streams",
                           "-show_frames", "-show_entries", "stream=width,height,duration:frame=best_effort_timestamp_time",
                           "-of", "json", path]))


def timestamps(info):
    return [float(frame["best_effort_timestamp_time"]) for frame in info["frames"]]


def raw_frames(path, pixel_format="rgb24"):
    return run(["ffmpeg", "-v", "error", "-i", path, "-map", "0:v:0", "-fps_mode", "passthrough",
                "-f", "rawvideo", "-pix_fmt", pixel_format, "-"])


def fixture(path, width=96, height=54, rate="25", marker=False):
    frames = bytearray()
    for index in range(12):
        frame = bytearray([0, 180, 0] * (width * height))
        if marker:
            # Red square centered at (+24, -8) relative to the frame center.
            for y in range(height // 2 - 14, height // 2 - 2):
                start = (y * width + width // 2 + 18) * 3
                frame[start:start + 36] = bytes([255, 0, 0]) * 12
        code = (index % 8) * 512  # 0, 45, 90, ... degrees
        for corner, (left, top) in enumerate([(0, 0), (width - 8, 0), (0, height - 8), (width - 8, height - 8)]):
            rgb = bytes(255 if code & (1 << (11 - corner * 3 - channel)) else 0 for channel in range(3))
            for y in range(top, top + 8):
                for x in range(left, left + 8):
                    start = (y * width + x) * 3
                    frame[start:start + 3] = rgb
        frames.extend(frame)
    run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{width}x{height}",
         "-framerate", rate, "-i", "-", "-vf", "setpts=N+floor(N/2)", "-fps_mode", "vfr",
         "-enc_time_base", "1:30000", "-c:v", "libx264", "-crf", "0", "-pix_fmt", "yuv444p", path], frames)


def process(source, backend, name, *options, env=None):
    video, mask = WORK / f"{name}.mp4", WORK / f"{name}-mask.mp4"
    log = run([APP, "--cli", "--force", "--encoder", "libx264", "--decoder", "h264", "--extra-params", "-crf 0 -preset ultrafast",
         "-i", source, "-o", video, "--mask", mask, *backend, *options], env=env)
    assert re.search(rb"Progress: [\d.]+% \(\d+/\d+\)", log), (name, log)
    return video, mask


def check(backend, name):
    source = WORK / "source.mp4"
    expected = timestamps(probe(source))
    if name != "pipeline":
        video, mask = process(source, backend, f"{name}-vfr", "--vfr")
        for path in (video, mask):
            actual = timestamps(probe(path))
            assert len(actual) == len(expected), (name, len(actual), len(expected))
            assert all(abs(a - b) < 0.000002 for a, b in zip(actual, expected)), (name, actual, expected)
    video, mask = process(source, backend, f"{name}-cfr", "--cfr", "--fps", "25")
    actual = timestamps(probe(video))
    assert len(actual) == 17, (name, len(actual), actual)
    assert all(abs(b - a - 0.04) < 0.000002 for a, b in zip(actual, actual[1:])), (name, actual)
    assert timestamps(probe(mask)) == actual, name

    # A mask contains alpha coverage; its center is white even for green RGB.
    info = probe(mask)["streams"][0]
    width, height = info["width"], info["height"]
    pixels = raw_frames(mask)
    center = (height // 2 * width + width // 2) * 3
    assert min(pixels[center:center + 3]) > 245, (name, pixels[center:center + 3])
    assert max(pixels[:3]) < 10, (name, pixels[:3])

    # A 45-degree rectangle needs a canvas larger than its original width.
    video, mask = process(source, backend, f"{name}-full", "--fps", "25", "--no-circle-crop")
    info = probe(mask)["streams"][0]
    assert (info["width"], info["height"]) == (112, 112), (name, info)
    pixels = raw_frames(mask, "gray")
    size = info["width"] * info["height"]
    areas = [sum(pixels[start:start + size]) / 255 for start in range(0, len(pixels), size)]
    assert min(areas) > areas[0] * 0.94, (name, areas)

    # Auto-crop + explicit height + a short output canvas used to erase the pipeline foreground.
    video, _ = process(WORK / "wide.mp4", backend, f"{name}-cropped", "--fps", "25", "--height", "54", "--no-display-all")
    info = probe(video)["streams"][0]
    assert (info["width"], info["height"]) == (96, 54), (name, info)
    pixels = raw_frames(video)
    center = (27 * 96 + 48) * 3
    assert pixels[center + 1] > 120, (name, pixels[center:center + 3])

    video, _ = process(source, backend, f"{name}-cover", "--fps", "25", "--cover", WORK / "cover.png")
    pixels = raw_frames(video)
    top = (10 * 96 + 48) * 3
    assert 35 <= pixels[top] <= 65 and max(pixels[top + 1:top + 3]) < 10, (name, pixels[top:top + 3])
    video, _ = process(source, backend, f"{name}-transparent-cover", "--fps", "25", "--cover", WORK / "transparent-cover.png")
    pixels = raw_frames(video)
    assert 15 <= pixels[top] <= 35 and max(pixels[top + 1:top + 3]) < 10, (name, pixels[top:top + 3])
    print(f"PASS {name}: timestamps, shared outputs, masks, cropping, full rotation, cover alpha")


def check_pipeline_rendering(sampling):
    # Exercise the scaled crop path and compare separate outputs with the
    # combined job. The mask must not pick up any opaque background pixels.
    source = WORK / "marked.mp4"
    fixture(source, 120, marker=True)
    options = ["--fps", "25", "--height", "72", "--rotation-filter", sampling]
    video, mask = process(source, ["--pipeline"], f"pipeline-scaled-{sampling}", *options)
    info = probe(video)["streams"][0]
    assert (info["width"], info["height"]) == (72, 72)
    for flag, reference in [("-o", video), ("--mask", mask)]:
        path = WORK / f"single-{reference.name}"
        run([APP, "--cli", "--pipeline", "--force", "-i", source, flag, path,
             "--encoder", "libx264", "--decoder", "h264",
             "--extra-params", "-crf 0 -preset ultrafast", *options])
        assert raw_frames(path) == raw_frames(reference), flag
    gray = raw_frames(mask, "gray")
    rgb = raw_frames(video)
    assert len(gray) == 17 * 72 * 72
    for offset in range(0, len(gray), 72 * 72):
        center = offset + 36 * 72 + 36
        assert gray[offset] < 10 and gray[center] > 245
        assert rgb[center * 3 + 1] > 120
    # The fixture's source PTS is N + floor(N/2) at 25 Hz. Check all
    # eight directions, including the sign of rotation and crop origin.
    for n in range(8):
        angle = -n * math.pi / 4
        x = 36 + 18 * math.cos(angle) + 6 * math.sin(angle)
        y = 36 + 18 * math.sin(angle) - 6 * math.cos(angle)
        start = (n + n // 2) * 72 * 72 * 3
        red = [i for i in range(72 * 72) if rgb[start + i * 3] > 160
               and rgb[start + i * 3 + 1] < 80]
        assert red, n
        cx = sum(i % 72 + 0.5 for i in red) / len(red)
        cy = sum(i // 72 + 0.5 for i in red) / len(red)
        assert math.hypot(cx - x, cy - y) < 1.5, (n, cx, cy, x, y)
    print(f"PASS pipeline: scaled {sampling} sampling, eight rotations, mask-only and video-only outputs")


def check_libplacebo_video_only():
    # Single-pass rendering must preserve the timeline and draw the ring even
    # where the rotated source rectangle does not cover the output canvas.
    source = WORK / "source.mp4"
    for mode in ["vfr", "cfr"]:
        output = WORK / f"libplacebo-single-{mode}.mp4"
        options = ["--vfr"] if mode == "vfr" else ["--cfr", "--fps", "25"]
        run([APP, "--cli", "--force", "--libplacebo", "-i", source, "-o", output,
             "--encoder", "libx264", "--decoder", "h264", "--extra-params", "-crf 0 -preset ultrafast", *options])
        expected = timestamps(probe(WORK / f"libplacebo-{mode}.mp4"))
        actual = timestamps(probe(output))
        assert len(actual) == len(expected) and all(abs(a-b) < 0.000002 for a, b in zip(actual, expected))
        pixels = raw_frames(output)
        assert max(pixels[:3]) < 10
        center = (48 * 96 + 48) * 3
        assert pixels[center + 1] > 120
        ring = [(y * 96 + 48) * 3 for y in range(4, 8)]
        assert max(min(pixels[i:i + 3]) for i in ring) > 120
    print("PASS libplacebo: single-pass timestamps, foreground and ring")


def timing_edges(backend, name):
    if name != "pipeline":
        source = WORK / "fractional.mp4"
        expected = timestamps(probe(source))
        video, mask = process(source, backend, f"{name}-fractional", "--vfr")
        for path in (video, mask):
            actual = timestamps(probe(path))
            assert len(actual) == len(expected) and all(abs(a - b) < 0.000002 for a, b in zip(actual, expected)), (name, actual, expected)
        pixels = raw_frames(mask, "gray")
        size = 96 * 96
        bounds = []
        for index in [0, 2]:  # known rotations: 0 and 90 degrees
            covered = [i for i, value in enumerate(pixels[index * size:(index + 1) * size]) if value > 128]
            xs, ys = [i % 96 for i in covered], [i // 96 for i in covered]
            bounds.append((max(xs) - min(xs) + 1, max(ys) - min(ys) + 1))
        assert abs(bounds[0][0] - bounds[1][1]) <= 2 and abs(bounds[0][1] - bounds[1][0]) <= 2, (name, bounds)
        assert bounds[0][0] > bounds[0][1] + 30, (name, bounds)
        expected = timestamps(probe(WORK / "offset.mp4"))
        video, mask = process(WORK / "offset.mp4", backend, f"{name}-offset", "--vfr")
        for path in (video, mask):
            actual = timestamps(probe(path))
            assert len(actual) == len(expected) and all(abs(a - b) < 0.000002 for a, b in zip(actual, expected)), (name, actual, expected)
    for length in ["long", "short"]:
        video, mask = process(WORK / f"audio-{length}.mp4", backend, f"{name}-audio-{length}", "--fps", "25")
        info = probe(video)
        assert len(info["frames"]) == 17 and abs(float(info["streams"][0]["duration"]) - 0.68) < 0.001, (name, info)
        assert timestamps(probe(mask)) == timestamps(info)
    print(f"PASS {name}: audio duration" + (", fractional/offset VFR and rotation alignment" if name != "pipeline" else ""))


def check_legacy_tail_duration():
    source = WORK / "fractional-long-tail.mp4"
    # Keep every PTS and extend the final packet from 1001 to 5500 ticks.
    run(["ffmpeg", "-v", "error", "-y", "-i", WORK / "fractional.mp4", "-c:v", "copy",
         "-bsf:v", r"setts=duration=if(eq(N\,11)\,5500\,DURATION)", source])
    expected = probe(source)
    video, mask = process(source, [], "legacy-long-tail", "--vfr")
    for path in (video, mask):
        actual = probe(path)
        assert len(actual["frames"]) == len(expected["frames"])
        assert all(abs(a - b) < 0.000002 for a, b in zip(timestamps(actual), timestamps(expected)))
        assert abs(float(actual["streams"][0]["duration"]) - float(expected["streams"][0]["duration"])) < 0.000002
    print("PASS legacy: VFR video and mask preserve a longer final frame")


def review_edges(backend, name):
    with tempfile.TemporaryDirectory(prefix="paths ' [;], space ", dir=WORK) as directory:
        special = Path(directory)
        source = special / "input's video.mp4"
        cover = special / "cover's image.png"
        shutil.copyfile(WORK / "source.mp4", source)
        shutil.copyfile(WORK / "cover.png", cover)
        env = os.environ.copy()
        env.update(TEMP=str(special), TMP=str(special))
        options = ["--cmd", special / "rotation's [;], file.cmd"] if name == "legacy" else []
        video, mask = process(source, backend, f"{name} paths ' [;],", "--fps", "25", "--cover", cover,
                              *options, env=env)
        assert len(probe(video)["frames"]) == 17
        assert timestamps(probe(mask)) == timestamps(probe(video))
        if name == "legacy":
            before = source.read_bytes()
            alias = special / "alias.cmd"
            os.link(source, alias)
            result = subprocess.run([str(APP), "--cli", "--force", "-i", str(source), "--cmd", str(alias)],
                                    capture_output=True, timeout=15)
            assert result.returncode != 0 and b"must not overwrite the input" in result.stderr
            assert source.read_bytes() == before
    result = subprocess.run([str(APP), "--cli", "-i", str(WORK / "source.mp4"),
                             "-o", str(WORK / f"{name}-oversized.mp4"), *backend, "--height", "2147483647",
                             "--encoder", "libx264", "--decoder", "h264"], capture_output=True, timeout=30)
    assert result.returncode != 0 and b"out of range" in result.stderr and b"panicked" not in result.stderr
    print(f"PASS {name}: special paths, oversized dimensions" + (", hard-link protection" if name == "legacy" else ""))


def configuration_edges():
    with tempfile.TemporaryDirectory(dir=WORK) as directory:
        root = Path(directory)
        env = os.environ.copy()
        env.pop("RUST_LOG", None)
        def rejected(*args):
            result = subprocess.run([str(APP), *map(str, args)], capture_output=True,
                                    cwd=root, env=env, timeout=10)
            assert result.returncode != 0
            return result.stderr
        assert b"Input video required" in rejected("--backend", "legacy")  # CLI without --cli
        assert b"Input video required" in rejected("--cli")  # compatibility with existing scripts
        config = root / "config.toml"
        assert b"Cannot read configuration" in rejected("--config", config)
        config.write_text("[video]\nheight = 'bad'", encoding="utf-8")
        assert b"Invalid configuration" in rejected("--config", config)
        config.write_text("[other]\ndefault_gui = false\nloglevel = 'warn'", encoding="utf-8")
        error = rejected("--config", config)
        assert b"Input video required" in error and b"Rotaeno Stabilizer v" not in error
        env["RUST_LOG"] = "info"
        assert b"Rotaeno Stabilizer v" in rejected("--config", config)
        env["RUST_LOG"] = "rotaeno_stabilizer=info/Rotaeno Stabilizer"
        assert b"Rotaeno Stabilizer v" in rejected("--config", config)
        env["RUST_LOG"] = "info/Rotaeno.*Stabilizer"
        assert b"Rotaeno Stabilizer v" not in rejected("--config", config)
        assert b"unexpected argument" in rejected("--gui")
    print("PASS configuration errors, default CLI mode, logging and environment override")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--libplacebo", action="store_true")
    args = parser.parse_args()
    WORK.mkdir(parents=True, exist_ok=True)
    fixture(WORK / "source.mp4")
    fixture(WORK / "wide.mp4", 120)
    fixture(WORK / "fractional.mp4", rate="30000/1001")
    for length, seconds in [("long", "1.2"), ("short", "0.25")]:
        run(["ffmpeg", "-v", "error", "-y", "-i", WORK / "source.mp4", "-f", "lavfi", "-i", f"sine=duration={seconds}",
             "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", WORK / f"audio-{length}.mp4"])
    run(["ffmpeg", "-v", "error", "-y", "-itsoffset", "0.1", "-i", WORK / "source.mp4", "-f", "lavfi",
         "-i", "sine=duration=0.9", "-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", WORK / "offset.mp4"])
    run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=red:s=64x64", "-frames:v", "1", WORK / "cover.png"])
    run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=red@0.5:s=64x64,format=rgba", "-frames:v", "1", WORK / "transparent-cover.png"])
    check([], "legacy")
    timing_edges([], "legacy")
    check_legacy_tail_duration()
    review_edges([], "legacy")
    check(["--pipeline"], "pipeline")
    for sampling in ["nearest", "bilinear"]:
        check_pipeline_rendering(sampling)
    timing_edges(["--pipeline"], "pipeline")
    review_edges(["--pipeline"], "pipeline")
    if args.libplacebo:
        check(["--libplacebo"], "libplacebo")
        check_libplacebo_video_only()
        timing_edges(["--libplacebo"], "libplacebo")
        review_edges(["--libplacebo"], "libplacebo")
    result = subprocess.run([str(APP), "--cli", "--pipeline", "--vfr", "--force", "-i", str(WORK / "source.mp4"),
                             "-o", str(WORK / "unsupported.mp4")], capture_output=True, timeout=15)
    assert result.returncode != 0 and b"only supports CFR" in result.stderr
    print("PASS pipeline VFR rejection")
    result = subprocess.run([str(APP), "--cli", "--force", "-i", str(WORK / "source.mp4"), "-o", str(WORK / "source.mp4")], capture_output=True, timeout=15)
    assert result.returncode != 0 and b"must not overwrite the input" in result.stderr
    result = subprocess.run([str(APP), "--cli", "-i", str(WORK / "source.mp4"), "-o", str(WORK / "legacy-cfr.mp4")], capture_output=True, timeout=15)
    assert result.returncode != 0 and b"already exists" in result.stderr
    print("PASS input/output overwrite protection")
    configuration_edges()


if __name__ == "__main__":
    main()
