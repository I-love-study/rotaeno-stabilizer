"""Export the original 0.1 CLI and a separate copy with its event initialization fixed."""
from pathlib import Path
import shutil
import subprocess
import textwrap
import zipfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / "target"


def prepare():
    original = TARGET / "version0"
    fixed = TARGET / "version0-fixed"
    TARGET.mkdir(exist_ok=True)
    if not original.exists():
        archive = TARGET / "version0.zip"
        subprocess.run(["git", "archive", "-o", archive, "e712f7c", "rotaeno_stablizer",
                        "config.toml", "requirements.txt"], cwd=ROOT, check=True)
        with zipfile.ZipFile(archive) as files:
            files.extractall(original)
    shutil.copytree(original, fixed, ignore=shutil.ignore_patterns("__pycache__"))
    path = fixed / "rotaeno_stablizer/__init__.py"
    code = path.read_text(encoding="utf-8")
    start = code.index("            event = threading.Event()", code.index("    def run("))
    end = code.index("        with Progress(", start)
    block = textwrap.indent(textwrap.dedent(code[start:end]), "        ")
    path.write_text(code[:start] + block + code[end:], encoding="utf-8", newline="\n")


if __name__ == "__main__":
    prepare()
