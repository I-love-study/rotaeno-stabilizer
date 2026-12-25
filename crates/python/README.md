# rotaeno_stabilizer

Python 3.12+ bindings for [Rotaeno Stabilizer](../../README.en.md). Install FFmpeg and ffprobe on your PATH. From the repository root, run `python -m pip install ./crates/python` in a virtual environment.

```python
import rotaeno_stabilizer as rs

rs.stabilize("recording.mp4", "stable.mp4")
```

See the [API signatures](python/rotaeno_stabilizer/__init__.pyi) for output options, progress callbacks and rotation data.

## 安装与使用

使用 Python 3.12 或更高版本，在虚拟环境中从仓库根目录安装。确保系统能找到 `ffmpeg` 和 `ffprobe`。自由线程版 3.13t 需要从源码构建。并发处理时请为各任务选择不同的输出路径，进度回调在调用任务的线程上执行。

```powershell
python -m pip install ./crates/python
python -m unittest discover -s crates/python/tests -v
```

```python
from pathlib import Path
import rotaeno_stabilizer as rs

source = Path("recording.mp4")
info = rs.probe(source)
print(info.width, info.height, info.fps, info.duration)

def on_progress(p: rs.Progress):
    if p.fraction is not None:
        print(f"{p.stage} {p.fraction:.0%}  {p.current_frame} 帧")

result = rs.stabilize(source, "output.mp4", backend="pipeline", progress=on_progress)
print(result.output, result.frames_processed, result.elapsed)
```

- `stabilize` 现在返回只读的 `ProcessingResult`。至少指定一个输出，已有文件默认受保护。仅 Legacy 支持 `rotation_data="rotation.cmd"`。
- `progress` 在调用线程同步执行。回调抛出的异常会中止任务并原样传回。进度最多显示 99%，只有函数成功返回才代表输出已保存。总帧数和速度未知时对应字段为 `None`。`stage_remaining` 和 `elapsed` 的单位均为秒。
- 只需分析角度时，可单独调用 `rs.extract_rotation(source)`，返回按时间排列的 `(时间戳秒数, 旋转角度（度）)` 列表。默认保留源时间戳，可通过 `fps=60` 重采样。
- `fps` 和 `vfr=True` 互斥。Pipeline 仅支持恒定帧率。参数错误抛出 `ValueError`，文件已存在抛出 `FileExistsError`。完整签名见 [类型声明](python/rotaeno_stabilizer/__init__.pyi)。
