"""Run with unittest after installing the wheel. Requires ffmpeg and ffprobe."""
import subprocess
import sys
import sysconfig
import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import get_ident

import rotaeno_stabilizer as rs


class ApiTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.directory = Path(tmp.name)
        self.source = self.directory / "录制 01.mp4"
        self.output = self.directory / "output.mp4"
        subprocess.run([
            "ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=blue:s=96x64:r=12:d=1",
            "-c:v", "libx264", str(self.source),
        ], check=True)

    def test_probe_and_rotation(self):
        info = rs.probe(self.source)
        self.assertEqual((info.width, info.height, info.fps), (96, 64, 12))
        samples = rs.extract_rotation(str(self.source))
        self.assertEqual(len(samples), 12)
        self.assertAlmostEqual(samples[-1][0], 11 / 12, places=5)

    def test_progress_and_report(self):
        events = []
        result = rs.stabilize(self.source, self.output, backend="pipeline",
                              encoder="libx264", progress=events.append)
        self.assertEqual(result.output, self.output)
        self.assertEqual(result.frames_processed, 12)
        self.assertTrue(self.output.is_file())
        self.assertIsNone(events[0].fraction)
        fractions = [p.fraction for p in events if p.fraction is not None]
        self.assertEqual(fractions, sorted(fractions))
        self.assertEqual(fractions[-1], 0.99)
        with self.assertRaises(FileExistsError):
            rs.stabilize(self.source, self.output)

    def test_commands_only(self):
        cmd = self.directory / "rotation.cmd"
        result = rs.stabilize(self.source, rotation_data=cmd)
        self.assertEqual(result.rotation_data, cmd)
        self.assertEqual(result.frames_processed, 12)
        self.assertTrue(cmd.stat().st_size)

    def test_callback_error_preserves_output(self):
        def stop(event):
            if event.current_frame:
                raise LookupError("stopped")

        self.output.write_bytes(b"original")
        for backend in ("pipeline", "legacy"):
            with self.subTest(backend=backend):
                with self.assertRaisesRegex(LookupError, "stopped"):
                    rs.stabilize(self.source, self.output, force=True, backend=backend,
                                 encoder="libx264", decoder="h264", progress=stop)
                self.assertEqual(self.output.read_bytes(), b"original")
                self.assertFalse(list(self.directory.glob(".rotaeno-*")))

    def test_errors(self):
        with self.assertRaises(FileNotFoundError):
            rs.probe(self.output)
        with self.assertRaises(ValueError):
            rs.stabilize(self.source, self.output, fps=30, vfr=True)
        with self.assertRaises(ValueError):
            rs.extract_rotation(self.source, rotation_version=3)
        with self.assertRaises(ValueError):
            rs.extract_rotation(self.source, rotation_version=4)
        with self.assertRaises(TypeError):
            rs.stabilize(self.source, self.output, progress=1)

    def test_concurrent_progress(self):
        if sysconfig.get_config_var("Py_GIL_DISABLED"):
            self.assertFalse(sys._is_gil_enabled(), "import enabled the GIL")

        def run(index):
            seen = []
            caller = get_ident()
            commands = self.directory / f"rotation-{index}.cmd"
            result = rs.stabilize(self.source, rotation_data=commands,
                                  progress=lambda event: seen.append(get_ident()))
            self.assertEqual(set(seen), {caller})
            self.assertEqual(result.frames_processed, 12)
            return commands.read_bytes()

        with ThreadPoolExecutor(max_workers=2) as pool:
            first, second = pool.map(run, range(2))
        self.assertEqual(first, second)

    def test_mask_matches_dual_output(self):
        mask = self.directory / "mask.mp4"
        single = self.directory / "single.mp4"
        options = dict(backend="pipeline", encoder="libx264", display_all=False)
        rs.stabilize(self.source, self.output, mask=mask, **options)
        rs.stabilize(self.source, mask=single, **options)

        def decode(path):
            return subprocess.check_output([
                "ffmpeg", "-v", "error", "-i", str(path),
                "-pix_fmt", "gray", "-f", "rawvideo", "-",
            ])

        pixels = decode(mask)
        self.assertEqual(len(pixels), 96 * 54 * 12)
        self.assertLess(min(pixels), 10)
        self.assertGreater(max(pixels), 245)
        self.assertEqual(pixels, decode(single))
