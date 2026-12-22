"""Verify one current-run attempt's four downloads before combining any files."""
import argparse
from pathlib import Path
import re
import shutil
import tempfile

from release import TARGETS, name, verify


def collect(tag: str, attempt: str, source: Path, destination: Path) -> None:
    if not re.fullmatch(r"[1-9][0-9]*", attempt):
        raise ValueError("invalid run attempt")
    if destination.exists() or destination.is_symlink():
        raise ValueError("destination must not already exist")
    targets = {f"native-{attempt}-{target}": target for target in TARGETS}
    if source.is_symlink() or not source.is_dir() or {p.name for p in source.iterdir()} != targets.keys():
        raise ValueError("expected exactly four current-attempt target artifacts")
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        staged = Path(tmp) / "dist"
        staged.mkdir()
        for directory, target in targets.items():
            parent = source / directory
            archive = name(tag, target)
            if (parent.is_symlink() or not parent.is_dir()
                    or {p.name for p in parent.iterdir()} != {archive, archive + ".sha256"}):
                raise ValueError("target payload does not match artifact identity")
            for p in parent.iterdir():
                if p.is_symlink() or not p.is_file():
                    raise ValueError("expected regular artifact files")
                shutil.copyfile(p, staged / p.name)
        (staged / "SHA256SUMS").write_text(verify(tag, staged))
        staged.rename(destination)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("tag"); p.add_argument("attempt"); p.add_argument("source", type=Path)
    p.add_argument("destination", type=Path)
    a = p.parse_args()
    collect(a.tag, a.attempt, a.source, a.destination)
