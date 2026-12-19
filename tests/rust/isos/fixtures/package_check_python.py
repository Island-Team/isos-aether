"""Assemble a disposable Python checker runtime from the test host's CPython."""

import json
import re
import shutil
import subprocess
import sys
import sysconfig
from pathlib import Path
from zipfile import ZIP_STORED, ZipFile


def build(root: Path, helper: Path) -> None:
    interpreter = Path(sys.executable).resolve(strict=True)
    library = root / "lib"
    (root / "bin").mkdir(parents=True)
    library.mkdir()
    shutil.copyfile(interpreter, root / f"bin/python3.{sys.version_info.minor}")
    dependencies = subprocess.check_output(["ldd", interpreter], text=True)
    for line in dependencies.splitlines():
        if "=>" in line:
            match = re.fullmatch(r"\s*(\S+) => (/\S+) \([^)]+\)\s*", line)
            if match is None:
                raise ValueError(f"unresolved test interpreter dependency: {line}")
            soname, source = match.groups()
            shutil.copyfile(source, library / soname)
        elif line.lstrip().startswith("/"):
            loader = line.split()[0]
            shutil.copyfile(loader, library / "loader.so")

    stdlib = Path(sysconfig.get_path("stdlib"))
    with ZipFile(library / f"python3{sys.version_info.minor}.zip", "w", compression=ZIP_STORED) as archive:
        for path in sorted(stdlib.rglob("*.py")):
            relative = path.relative_to(stdlib)
            if not {"site-packages", "dist-packages", "test", "tests"}.intersection(
                relative.parts
            ):
                archive.write(path, relative.as_posix())
    with ZipFile(library / "checker.zip", "w", compression=ZIP_STORED) as archive:
        archive.write(helper, "isos_package_check.py")
    print(
        json.dumps(
            sorted(
                path.relative_to(root).as_posix()
                for path in root.rglob("*")
                if path.is_file()
            )
        )
    )


if __name__ == "__main__":
    if not (3, 10) <= sys.version_info[:2] <= (3, 14):
        raise SystemExit("test fixture requires CPython 3.10–3.14")
    build(Path(sys.argv[1]), Path(sys.argv[2]))
