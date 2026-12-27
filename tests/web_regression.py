"""Compare production Web and native V2 exports on the same deterministic clip."""
import argparse
import json
import math
import re
import subprocess

from processing_regression import APP, ROOT, probe, raw_frames, run, timestamps

WORK = ROOT / "target" / "web-regression"
SOURCE = WORK / "source.mp4"
FRAMES = 24
SIDE = 720


def fixture():
    frames = bytearray()
    for n in range(FRAMES):
        image = bytearray([0, 170, 0] * (320 * 180))

        def rect(x, y, w, h, rgb):
            for row in range(y, y + h):
                start = (row * 320 + x) * 3
                image[start:start + w * 3] = bytes(rgb) * w

        rect(204, 78, 24, 24, [245, 0, 0])
        code = (n * 512) % 4096
        for corner, (x, y) in enumerate([(0, 0), (308, 0), (0, 168), (308, 168)]):
            rect(x, y, 12, 12, [255 if code & (1 << (11 - corner * 3 - c)) else 0 for c in range(3)])
        frames.extend(image)
    run(["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "320x180",
         "-framerate", "24", "-i", "-", "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
         "-vf", "scale=out_color_matrix=bt709", "-colorspace", "bt709",
         "-color_primaries", "bt709", "-color_trc", "bt709", "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p", "-c:a", "aac", SOURCE], frames)


def check(path, reference):
    info = probe(path)
    stream = info["streams"][0]
    assert (stream["width"], stream["height"]) == (SIDE, SIDE), path
    pts = timestamps(info)
    assert len(pts) == FRAMES and all(abs(t - n / 24) < 0.002 for n, t in enumerate(pts)), (path, pts)
    audio = json.loads(run(["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
                            "stream=start_time,duration", "-of", "json", path]))["streams"][0]
    assert abs(float(audio["start_time"]) - pts[0]) < .05 and abs(float(audio["duration"]) - 1) < .05, audio
    rgb = raw_frames(path)
    for n in range(FRAMES):
        def pixel(x, y):
            start = ((n * SIDE + y) * SIDE + x) * 3
            return rgb[start:start + 3]
        angle = -n * math.pi / 4
        red = pixel(round(360 + 126 * math.cos(angle)), round(360 + 126 * math.sin(angle)))
        assert red[0] > 180 and red[1] < 60, (path, n, red)
        assert max(pixel(5, 5)) < 25 and pixel(360, 360)[1] > 110, (path, n)
        # The white ring is visible perpendicular to the foreground strip.
        ring = pixel(round(360 - 318 * math.sin(angle)), round(360 + 318 * math.cos(angle)))
        assert min(ring) > 125, (path, n, ring)
    # Browser exports may be full-range. Compare in one range and matrix.
    normalize = "scale=out_range=tv:out_color_matrix=bt709,format=yuv420p"
    graph = f"[0:v]{normalize}[a];[1:v]{normalize}[b];[a][b]ssim"
    result = subprocess.run(["ffmpeg", "-i", str(reference), "-i", str(path), "-lavfi", graph,
                             "-f", "null", "-"], check=True, capture_output=True, timeout=60)
    score = float(re.search(rb"All:([0-9.]+)", result.stderr).group(1))
    assert score >= .95, (path, score)
    print(f"PASS {path.stem}: orientation, mask, ring, timestamps, audio, SSIM {score:.5f}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--libplacebo", action="store_true", help="also require Vulkan and FFmpeg libplacebo")
    parser.add_argument("--webgpu", action="store_true", help="also require a working WebGPU adapter")
    args = parser.parse_args()
    WORK.mkdir(parents=True, exist_ok=True)
    fixture()
    native = ["legacy", "pipeline"] + (["libplacebo"] if args.libplacebo else [])
    for backend in native:
        run([APP, "--cli", "--force", "--backend", backend, "-i", SOURCE, "-o", WORK / f"{backend}.mp4",
             "--height", SIDE, "--display-all", "--circle-crop", "--auto-crop", "--rotation-version", "2",
             "--encoder", "libx264", "--decoder", "h264", "--cfr"])
    web = ["gl", "auto"] + (["gpu"] if args.webgpu else [])
    subprocess.run(["node", "tests/check-export.ts", str(WORK), *web], cwd=ROOT / "web", check=True, timeout=240)
    for backend in native + web:
        check(WORK / f"{backend}.mp4", WORK / "gl.mp4")


if __name__ == "__main__":
    main()
