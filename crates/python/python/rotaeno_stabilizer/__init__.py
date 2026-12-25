"""Video stabilization and per-frame rotation analysis. Requires FFmpeg and ffprobe."""

from ._rotaeno_stabilizer import (
    ProcessingResult,
    Progress,
    VideoInfo,
    extract_rotation,
    probe,
    stabilize,
)

__all__ = ["ProcessingResult", "Progress", "VideoInfo", "extract_rotation", "probe", "stabilize"]
